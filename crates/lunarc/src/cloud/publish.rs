//! Declarative publication of an existing packaged place. Never builds a game,
//! edits a file in the project, or executes its scripts during review.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::io::{self, Write as _};
use std::num::NonZeroU64;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::http::{Api, Failure, KEY};
use super::local::{self, Artifact, Snapshot};
use super::{Receipt, operation_id};
use crate::manifest::{self, Config, Place, ProjectDir};
use crate::{Result, sha256};

#[derive(Default, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Mode {
	#[default]
	Save,
	Publish,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Environment {
	#[serde(default)]
	mode: Mode,
	places: BTreeMap<String, NonZeroU64>,
}

pub type Environments = BTreeMap<String, Environment>;

pub fn validate(environments: &Environments, places: &[Place]) -> Result<()> {
	for (name, env) in environments {
		manifest::check_alias(name)?;
		if env.places.is_empty() {
			return Err(format!("Añade un destino en publish.{name}.places.").into());
		}
		let mut seen = BTreeSet::new();
		for (alias, id) in &env.places {
			if !places.iter().any(|p| &p.alias == alias) {
				return Err(format!("El mapa {alias} de publish.{name} no existe en [rojo].").into());
			}
			if !seen.insert(id) {
				return Err(format!("Hay dos mapas con el mismo ID en publish.{name}.").into());
			}
		}
	}
	Ok(())
}

#[derive(Debug, usage_rs::Args)]
pub struct Publish {
	#[usage(flatten)]
	project: ProjectDir,
	/// Nombre del entorno en [publish.ENTORNO] dentro de lunarc.toml.
	#[usage(long, value_name = "ENTORNO", complete = crate::shell::environments)]
	env: String,
	/// Alias de Rojo. Obligatorio si el entorno tiene varios lugares.
	#[usage(long, value_name = "MAPA", complete = crate::shell::places)]
	place: Option<String>,
	/// Valida y muestra el plan local sin enviar nada. Es el modo predeterminado.
	#[usage(long, conflicts = "--apply")]
	dry_run: bool,
	/// Envía la versión revisada con `ROBLOX_API_KEY`. Requiere --confirm.
	#[usage(long, requires = "--confirm")]
	apply: bool,
	/// Huella del plan completo mostrado por la revisión, incluido el destino.
	#[usage(long, value_name = "HUELLA", requires = "--apply")]
	confirm: Option<String>,
	/// Consulta una operación existente. No requiere el archivo y nunca lo envía.
	#[usage(long, value_name = "ID", conflicts = "--apply")]
	operation: Option<String>,
	/// Tiempo de consulta adicional tras recibir una operación (0 a 300 segundos).
	#[usage(long, value_name = "SEGUNDOS")]
	wait: Option<u64>,
	/// Imprime estado, destino, huellas y resultado en JSON.
	#[usage(long)]
	json: bool,
}

struct Destination<'a> {
	place: &'a Place,
	id: u64,
	mode: Mode,
	env: &'a str,
}

impl Destination<'_> {
	fn target(&self) -> Value {
		json!({"environment": self.env, "place":self.place.alias, "placeId":self.id.to_string(),"mode":self.mode})
	}

	fn shared_with(&self, environments: &Environments) -> Vec<Value> {
		let mut shared = Vec::new();
		for (name, env) in environments {
			if name == self.env {
				continue;
			}
			for (alias, id) in &env.places {
				if id.get() == self.id {
					shared.push(json!({"environment":name, "place":alias, "mode":env.mode}));
				}
			}
		}
		shared
	}

	fn snapshot(&self) -> Result<(Artifact, Snapshot)> {
		let path = &self.place.output;
		let bytes = local::read(path, 100 * 1024 * 1024).map_err(|e| {
			format!(
				"Revisa {} o ejecuta lunarc build {}. {e}",
				path.display(),
				self.place.alias
			)
		})?;
		let binary = bytes.starts_with(b"<roblox!\x89\xff\r\n\x1a\n");
		let mime = match (binary, path.extension().and_then(|s| s.to_str())) {
			(true, Some("rbxl")) => "application/octet-stream",
			(false, Some("rbxlx")) => "application/xml",
			_ => return Err("La extensión y el formato del lugar no coinciden. Vuelve a empaquetarlo.".into()),
		};
		let artifact = Artifact::new(path, &bytes, mime)?;
		let copy = Snapshot::write(&bytes, &artifact)?;
		Ok((artifact, copy))
	}

	fn review(&self, config: &Config, report: &mut Value) -> Result<Snapshot> {
		let (artifact, copy) = self.snapshot()?;
		let alias = &self.place.alias;
		let (mut check, _rules) = config.contract.command(alias, &copy.path(), true)?;
		let result = check
			.arg("--cloud")
			.env_remove(KEY)
			.output()
			.map_err(|_| "No se pudo iniciar Lune. Ejecuta lunarc setup.")?;
		if !result.status.success() {
			return Err(format!(
				"No se pudo validar el lugar. Revisa lunarc contract --place {alias} --input {}.",
				artifact.path.display()
			)
			.into());
		}
		let verified: Value =
			serde_json::from_slice(&result.stdout).map_err(|_| "No se reconoce el informe de lunarc contract.")?;
		if verified["summary"]["smokeCopy"] == true {
			return Err(
				"El lugar tiene observadores de lunarc smoke. Vuelve a generar el original con lunarc build.".into(),
			);
		}
		if verified["ok"] != true || verified["place"] != *alias || verified["summary"]["violations"] != 0 {
			return Err("No se pudo confirmar el contrato del lugar.".into());
		}
		let rules = verified["summary"]["rules"]
			.as_u64()
			.ok_or("Falta el resumen del contrato.")?;
		report["file"] = json!(artifact);
		report["rules"] = json!(rules);
		let limited = &verified["summary"]["studioOnly"];
		if !limited.is_object() && !limited.as_array().is_some_and(Vec::is_empty) {
			return Err("Falta el análisis de compatibilidad con Open Cloud. Actualiza Lunarc y sus scripts.".into());
		}
		let classes = limited.as_object().cloned().unwrap_or_default();
		if !classes.is_empty() {
			report["warning"] =
				json!("Open Cloud no actualiza estas instancias. Si cambiaron, publica el lugar desde Studio.");
		}
		report["studioOnly"] = json!(classes);
		let plan = json!({"schema":1, "command":"publish", "target":self.target(),
			"file":artifact, "contract":config.contract, "studioOnly": classes,
			"sharedWith": report["sharedWith"]});
		report["confirmation"] = json!(sha256(&serde_json::to_vec(&plan)?)?);
		Ok(copy)
	}

	fn upload(&self, api: &Api, file: &Snapshot) -> Receipt {
		let metadata = json!({"assetType":"Place", "assetId":self.id, "published":self.mode == Mode::Publish});
		Receipt::decode(api.update(self.id, &metadata, file), None)
	}

	fn finish(&self, receipt: Receipt, report: &mut Value) {
		report["operation"] = json!(receipt.operation);
		let fail = |report: &mut Value, failure: Failure| {
			if matches!(failure, Failure::Unavailable) && report["operation"].is_null() {
				report["uploadAttempted"] = json!(false);
			}
			report["ok"] = json!(false);
			report["state"] = json!(match failure {
				Failure::Unavailable => "unavailable",
				Failure::OperationFailed => "failed",
				Failure::Mismatch => "mismatch",
				_ => "unconfirmed",
			});
			report["failure"] = json!(failure);
			report["error"] = json!(failure.hint());
		};
		match receipt.outcome {
			Ok(None) => report["state"] = json!("pending"),
			Ok(Some(asset)) => {
				if asset.id != self.id.to_string()
					|| asset.kind.as_deref().is_some_and(|kind| kind != "Place")
					|| asset.published.is_some_and(|p| p != (self.mode == Mode::Publish))
				{
					fail(report, Failure::Mismatch);
				} else if let (Some(revision), Some(published)) = (asset.revision, asset.published) {
					report["revisionId"] = json!(revision);
					report["state"] = json!(if published { "published" } else { "saved" });
				} else {
					fail(report, Failure::InvalidReceipt);
				}
			}
			Err(error) => fail(report, error),
		}
	}
}

impl Publish {
	fn destination<'a>(&'a self, config: &'a Config) -> Result<Destination<'a>> {
		let env = config
			.publish
			.get(&self.env)
			.ok_or("Entorno desconocido. Define [publish.ENTORNO] y places en lunarc.toml.")?;
		let (alias, id) = if let Some(alias) = &self.place {
			env.places
				.get_key_value(alias)
				.ok_or("Este mapa no está declarado en el entorno.")?
		} else if env.places.len() == 1 {
			env.places.first_key_value().ok_or("Falta el destino.")?
		} else {
			return Err("Hay varios destinos. Elige uno con --place MAPA.".into());
		};
		let place = config
			.places
			.iter()
			.find(|p| &p.alias == alias)
			.ok_or("Falta el mapa en [rojo].")?;
		Ok(Destination {
			place,
			id: id.get(),
			mode: env.mode,
			env: &self.env,
		})
	}

	fn execute(&self) -> Result<Value> {
		if self.wait.is_some_and(|s| s > 300) || (self.wait.is_some() && !self.apply && self.operation.is_none()) {
			return Err("Usa --wait entre 0 y 300 con --apply o --operation.".into());
		}
		if self.operation.is_some() && (self.dry_run || self.apply || self.confirm.is_some()) {
			return Err("Consulta --operation sin --dry-run, --apply ni --confirm.".into());
		}
		env::set_current_dir(self.project.root()?)?;
		let manifest = local::open(std::path::Path::new(manifest::FILE))?;
		if self.apply {
			manifest
				.try_lock()
				.map_err(|_| "Ya hay una publicación activa o no se pudo bloquear lunarc.toml.")?;
		}
		let config =
			Config::load().map_err(|_| "Revisa lunarc.toml, los mapas, las reglas y los destinos de publicación.")?;
		let target = self.destination(&config)?;
		let mut report = json!({
			"kind":"publish", "ok":true, "target":target.target(),
			"sharedWith":target.shared_with(&config.publish),
			"state":"planned", "uploadAttempted":false, "operation":null,
		});
		let wait = self.wait.unwrap_or(0);
		let (api, receipt) = if let Some(operation) = &self.operation {
			let id = operation_id(operation)?;
			let api = Api::load()?;
			let receipt = Receipt::query(&api, id, 30);
			(api, receipt)
		} else {
			let file = target.review(&config, &mut report)?;
			if !self.apply {
				return Ok(report);
			}
			if self.confirm.as_deref() != report["confirmation"].as_str() {
				return Err(
					"La huella no coincide. Revisa otra vez el archivo, el modo, las reglas y el destino.".into(),
				);
			}
			let api = Api::load()?;
			report["uploadAttempted"] = json!(true);
			let receipt = target.upload(&api, &file);
			(api, receipt)
		};
		target.finish(receipt.wait(&api, wait), &mut report);
		Ok(report)
	}

	pub fn run(self) -> Result<u8> {
		let (report, code) = match self.execute() {
			Ok(report) => {
				let code = u8::from(report["ok"] != true);
				(report, code)
			}
			Err(error) if self.json => (
				json!({
					"kind":"publish", "ok":false, "uploadAttempted":false, "state":"invalid", "error":error.to_string()
				}),
				2,
			),
			Err(error) => return Err(error),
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
	let target = &report["target"];
	let environment = target["environment"].as_str().unwrap_or_default();
	let place = target["place"].as_str().unwrap_or_default();
	let id = target["placeId"].as_str().unwrap_or_default();
	let mode = if target["mode"] == "publish" {
		"PUBLICAR"
	} else {
		"GUARDAR SIN PUBLICAR"
	};
	writeln!(out, "{mode} · {environment} · {place} · Place ID {id}")?;
	for other in report["sharedWith"].as_array().into_iter().flatten() {
		writeln!(
			out,
			"Aviso · El mismo lugar se usa en {} · mapa {} · modo {}.",
			other["environment"], other["place"], other["mode"]
		)?;
	}
	if let Some(warning) = report["warning"].as_str() {
		writeln!(out, "Aviso · {warning} · {}", report["studioOnly"])?;
	}
	if let Some(file) = report.get("file") {
		writeln!(
			out,
			"{} · {} bytes · {} reglas verificadas",
			file["path"], file["bytes"], report["rules"]
		)?;
		writeln!(
			out,
			"SHA-256 del archivo · {}",
			file["sha256"].as_str().unwrap_or_default()
		)?;
	}
	if let Some(id) = report["operation"].as_str() {
		writeln!(
			out,
			"Consulta desde el proyecto · lunarc publish --env {environment} --place {place} --operation operations/{id}"
		)?;
	}
	if let Some(status) = report["failure"]["status"].as_u64() {
		writeln!(out, "Open Cloud · HTTP {status}")?;
	}
	match report["state"].as_str() {
		Some("planned") => {
			writeln!(
				out,
				"Revisión local. No se envió el lugar. Comprueba el destino y usa la huella del plan con --apply --confirm."
			)?;
			writeln!(
				out,
				"Huella del plan · {}",
				report["confirmation"].as_str().unwrap_or_default()
			)
		}
		Some("published") => writeln!(
			out,
			"Versión publicada · {}",
			report["revisionId"].as_str().unwrap_or_default()
		),
		Some("saved") => writeln!(
			out,
			"Versión guardada sin publicar · {}",
			report["revisionId"].as_str().unwrap_or_default()
		),
		Some("pending") => writeln!(out, "Pendiente. Consulta la operación sin reenviar el lugar."),
		_ => writeln!(
			out,
			"{} Comprueba el resultado antes de volver a enviar.",
			report["error"].as_str().unwrap_or_default()
		),
	}
}
