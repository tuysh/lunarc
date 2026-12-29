//! Declarative asset sync for Luau and TypeScript, with an offline plan and
//! content-addressed receipts shared by developers of the same project.

mod catalog;
mod delivery;
mod module;
mod state;
mod sync;

use std::env;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use catalog::Catalog;
use module::Module;
use serde::Deserialize;
use serde_json::{Value, json};
use state::{LOCK, Receipt, Store};

use super::{creator, decimal, local};
use crate::manifest::{self, Config, ProjectDir};
use crate::{Result, sha256};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
	owner: String,
	directory: Option<PathBuf>,
	module: Option<PathBuf>,
	map_mode: Option<delivery::Mode>,
}

impl Settings {
	fn root(&self) -> &Path {
		self.directory.as_deref().unwrap_or_else(|| Path::new("assets"))
	}
}

#[derive(Debug, usage_rs::Args)]
#[expect(
	clippy::struct_excessive_bools,
	reason = "Independent switches for local review, CI and confirmed actions."
)]
pub struct Assets {
	#[usage(flatten)]
	project: ProjectDir,
	/// Revisa los archivos sin guardar el módulo ni usar Open Cloud. Es el modo predeterminado.
	#[usage(long, conflicts = "--apply")]
	dry_run: bool,
	/// Solo revisa. Devuelve 1 si faltan recursos, resultados o cambios del módulo.
	#[usage(long, conflicts = "--apply")]
	check: bool,
	/// Incluye los recursos ya sincronizados en el informe.
	#[usage(long)]
	all: bool,
	/// Ejecuta únicamente un plan revisado. Las subidas requieren `ROBLOX_API_KEY`.
	#[usage(long, requires = "--confirm")]
	apply: bool,
	/// Huella del plan que muestra la revisión local.
	#[usage(long, value_name = "HUELLA", requires = "--apply")]
	confirm: Option<String>,
	/// Límite de nuevos contenidos permitidos. Usa 0 para evitar cualquier subida.
	#[usage(long, value_name = "N")]
	max_uploads: Option<usize>,
	/// Con --apply, espera adicional por operación en segundos (0 a 300).
	#[usage(long, value_name = "SEGUNDOS", requires = "--apply")]
	wait: Option<u64>,
	/// Solo consulta las operaciones del inventario. No envía archivos ni toca el módulo.
	#[usage(long, conflicts = "--resolve")]
	pending_only: bool,
	/// Tras comprobar el panel, prepara una corrección local de una subida incierta.
	#[usage(long, value_name = "SHA256=ID|SHA256=retry")]
	resolve: Option<String>,
	/// Imprime el plan o los resultados en JSON sin incluir la clave.
	#[usage(long)]
	json: bool,
}

#[derive(Default)]
struct Counts {
	files: usize,
	uploads: usize,
	pending: usize,
	ready: usize,
	blocked: usize,
}

fn describe(catalog: &Catalog, store: &Store, all: bool, report: &mut Value) -> Result<Counts> {
	let mut counts = Counts::default();
	let mut items = Vec::new();
	for (key, group) in &catalog.groups {
		let record = store.get(key);
		if record.is_some_and(|saved| saved.kind != group.kind) {
			return Err("El tipo en el inventario no coincide con el archivo.".into());
		}
		counts.files += group.keys.len();
		let mut item = match record.map(|r| &r.receipt) {
			Some(Receipt::Ready { id }) => {
				counts.ready += 1;
				if !all {
					continue;
				}
				json!({"action":"reuse","assetId":id})
			}
			Some(Receipt::Pending { operation }) => {
				counts.pending += 1;
				json!({"action":"query","operation":operation})
			}
			Some(Receipt::Uncertain) => {
				counts.blocked += 1;
				json!({"action":"resolve"})
			}
			None => {
				counts.uploads += 1;
				json!({"action":"create","displayName":group.display_name})
			}
		};
		item["kind"] = json!(group.kind);
		item["sha256"] = json!(key);
		item["bytes"] = json!(group.file.bytes);
		item["paths"] = json!(group.keys);
		items.push(item);
	}
	report["items"] = json!(items);
	report["maps"] = json!(catalog.maps);
	report["ignored"] = json!(catalog.ignored);
	report["summary"] = json!({
		"files": counts.files, "unique":catalog.groups.len(), "uploads":counts.uploads,
		"pending":counts.pending, "cached":counts.ready, "blocked":counts.blocked,
	});
	Ok(counts)
}

impl Assets {
	fn confirm(&self, plan: &Value, report: &mut Value) -> Result<()> {
		let fingerprint = sha256(&serde_json::to_vec(plan)?)?;
		if self.apply && self.confirm.as_deref() != Some(fingerprint.as_str()) {
			return Err(
				"La huella no coincide. Revisa de nuevo los archivos, el propietario, el módulo y el inventario."
					.into(),
			);
		}
		report["confirmation"] = json!(fingerprint);
		Ok(())
	}

	fn resolve(&self, text: &str, settings: &Settings, store: &mut Store, report: &mut Value) -> Result<()> {
		if self.check || self.wait.is_some() {
			return Err("Revisa --resolve sin --check ni --wait.".into());
		}
		let (key, choice) = text.split_once('=').ok_or("Usa --resolve HUELLA=ID o HUELLA=retry.")?;
		let item = store.get(key).ok_or("No se encontró esa huella en el inventario.")?;
		let kind = item.kind;
		if matches!(item.receipt, Receipt::Ready { .. }) {
			return Err("La huella ya tiene un ID confirmado.".into());
		}
		let next = if choice == "retry" {
			if matches!(item.receipt, Receipt::Pending { .. }) {
				return Err("La operación sigue pendiente. Consulta su resultado antes de enviar nada.".into());
			}
			None
		} else {
			Some(Receipt::Ready {
				id: decimal(choice).ok_or("Indica un ID numérico verificado o retry.")?,
			})
		};
		report["resolution"] = json!({"sha256":key, "result":choice, "kind": kind});
		self.confirm(
			&json!({
				"schema":1, "command":"resolve", "owner":settings.owner,
				"lock":store.stamp, "resolution": report["resolution"],
			}),
			report,
		)?;
		if self.apply {
			store.record(key, kind, next)?;
			report["state"] = json!("resolved");
		}
		Ok(())
	}

	fn execute(&self, report: &mut Value) -> Result<()> {
		if self.wait.is_some_and(|n| n > 300) {
			return Err("Usa --wait entre 0 y 300 segundos.".into());
		}
		env::set_current_dir(self.project.root()?)?;
		let manifest = local::open(Path::new(manifest::FILE))?;
		if self.apply {
			manifest
				.try_lock()
				.map_err(|_| "Ya hay una operación activa o no se pudo bloquear lunarc.toml.")?;
		}
		let config = Config::load().map_err(|_| "Revisa lunarc.toml y la sección [assets].")?;
		let settings = config
			.assets
			.as_ref()
			.ok_or("Añade [assets] con owner = \"user:ID\" o \"group:ID\" en lunarc.toml.")?;
		creator(&settings.owner).map_err(|_| "assets.owner debe ser user:ID o group:ID.")?;
		let mut store = Store::load(&settings.owner)?;
		report["owner"] = json!(settings.owner);
		if let Some(text) = &self.resolve {
			return self.resolve(text, settings, &mut store, report);
		}
		if self.pending_only {
			return self.pending(&settings.owner, &mut store, report);
		}
		let catalog = Catalog::read(settings.root(), settings.map_mode)?;
		let (module, current) = Module::review(&config.project, settings.module.as_deref(), &catalog, &store)?;
		let counts = describe(&catalog, &store, self.all, report)?;
		report["directory"] = json!(settings.root());
		report["module"] = json!({"path": module.path,"current":current});
		if counts.blocked > 0 {
			report["state"] = json!("blocked");
			report["ok"] = json!(false);
			report["error"] = json!(
				"Revisa en Creator Dashboard los recursos sin confirmar. Usa --resolve para conciliar el inventario."
			);
			return Ok(());
		}
		if self.max_uploads.is_some_and(|max| counts.uploads > max) {
			return Err("El plan supera --max-uploads. No se inició la sincronización.".into());
		}
		self.confirm(
			&json!({
				"schema":1, "command":"assets", "owner":settings.owner, "directory":settings.root(),
				"catalog":catalog, "lock":store.stamp, "module":module.path, "previous":module.previous,
			}),
			report,
		)?;
		if current {
			report["state"] = json!("current");
			return Ok(());
		}
		if !self.apply {
			report["ok"] = json!(!self.check);
			return Ok(());
		}
		if counts.uploads + counts.pending > 0 {
			sync::run(
				&settings.owner,
				sync::Selection::Files(&catalog),
				&mut store,
				report,
				self.wait.unwrap_or(0),
			)?;
			if report["state"] != "planned" {
				return Ok(());
			}
			if serde_json::to_vec(&Catalog::read(settings.root(), settings.map_mode)?)? != serde_json::to_vec(&catalog)?
			{
				return Err("Los recursos cambiaron durante el envío. Se conservaron los recibos. Revisa antes de generar el módulo.".into());
			}
		}
		module.write(&catalog, &mut store)?;
		report["module"]["current"] = json!(true);
		report["state"] = json!("synced");
		Ok(())
	}

	fn pending(&self, owner: &str, store: &mut Store, report: &mut Value) -> Result<()> {
		if self.check || self.all {
			return Err("Usa --pending-only sin --check ni --all.".into());
		}
		let items: Vec<_> = store
			.pending()
			.map(|(key, kind, operation)| json!({"sha256":key,"kind":kind,"operation":operation,"action":"query"}))
			.collect();
		report["pendingOnly"] = json!(true);
		report["items"] = json!(items);
		self.confirm(
			&json!({"schema":1, "command":"pending", "owner":owner, "lock":store.stamp}),
			report,
		)?;
		if self.apply && !items.is_empty() {
			sync::run(owner, sync::Selection::Pending, store, report, self.wait.unwrap_or(0))?;
		}
		if (self.apply || items.is_empty()) && report["state"] == "planned" {
			report["state"] = json!("queried");
		}
		Ok(())
	}

	pub fn run(self) -> Result<u8> {
		let mut report = json!({
			"kind":"assets", "ok":true, "state":"planned","uploadAttempted":false,
			"lock":LOCK, "results":[],
		});
		let code = if let Err(e) = self.execute(&mut report) {
			report["ok"] = json!(false);
			report["error"] = json!(e.to_string());
			if report["uploadAttempted"] == true || report["results"][0].is_object() {
				report["state"] = json!("interrupted");
				1
			} else {
				report["state"] = json!("invalid");
				2
			}
		} else {
			u8::from(report["ok"] != true)
		};
		if self.json {
			writeln!(io::stdout(), "{report}")?;
		} else {
			display(&report)?;
		}
		Ok(code)
	}
}

fn display(report: &Value) -> io::Result<()> {
	let mut out = io::stdout().lock();
	if let Some(owner) = report["owner"].as_str() {
		writeln!(out, "Propietario · {owner}")?;
	}
	if let Some(summary) = report.get("summary") {
		writeln!(
			out,
			"{} archivos · {} contenidos · {} subidas previstas · {} en caché · {} pendientes · {} sin confirmar",
			summary["files"],
			summary["unique"],
			summary["uploads"],
			summary["cached"],
			summary["pending"],
			summary["blocked"]
		)?;
		writeln!(out, "Módulo · {} · Inventario · {LOCK}", report["module"]["path"])?;
	}
	for map in report["maps"].as_array().into_iter().flatten() {
		writeln!(
			out,
			"Mapa · {} · {} · {} GLB elegidos · {} excluidos",
			map["path"], map["mode"], map["selected"], map["excluded"]
		)?;
	}
	if let Some(items) = report["items"].as_array() {
		for item in items {
			if let Some(op) = item["operation"].as_str() {
				writeln!(out, "Consultar · {} · {op}", item["kind"])?;
				continue;
			}
			let action = match item["action"].as_str() {
				Some("create") => "Crear",
				Some("query") => "Consultar",
				Some("reuse") => "Reutilizar",
				_ => "Revisar",
			};
			writeln!(
				out,
				"{action} · {} · {} · {} bytes",
				item["kind"], item["paths"], item["bytes"]
			)?;
			if item["action"] == "resolve" {
				writeln!(out, "  SHA-256 · {}", item["sha256"].as_str().unwrap_or_default())?;
			}
		}
	}
	if let Some(ignored) = report["ignored"].as_array().filter(|v| !v.is_empty()) {
		writeln!(out, "Omitidos · {}", json!(ignored))?;
	}
	if let Some(resolution) = report.get("resolution") {
		writeln!(
			out,
			"Corrección local · {} · {}",
			resolution["sha256"], resolution["result"]
		)?;
	}
	for item in report["results"].as_array().into_iter().flatten() {
		if let Some(op) = item["operation"].as_str() {
			writeln!(out, "Operación · {op} · {}", item["state"])?;
		}
	}
	if let Some(err) = report["error"].as_str() {
		return writeln!(out, "{err}");
	}
	match report["state"].as_str() {
		Some("current") => writeln!(out, "Al día. No hay cambios."),
		Some("synced") => writeln!(
			out,
			"Módulo actualizado. Verifica la moderación y los permisos en Roblox."
		),
		Some("pending") => writeln!(
			out,
			"Operaciones pendientes. Revisa de nuevo el plan para consultar sus resultados."
		),
		Some("resolved") => writeln!(
			out,
			"Inventario corregido. Revisa de nuevo los recursos antes de sincronizar."
		),
		Some("queried") => writeln!(
			out,
			"Sin operaciones pendientes. Revisa el plan de archivos para actualizar el módulo."
		),
		_ => writeln!(
			out,
			"Revisión local · huella del plan · {}",
			report["confirmation"].as_str().unwrap_or_default()
		),
	}
}
