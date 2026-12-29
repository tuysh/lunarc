//! Resolve declarative placement intents without asking a client for a
//! `CFrame`, Luau code or an arbitrary edit to the `DataModel`.
mod kit;
mod local;
mod mcp;
mod plugin;
mod preview;
mod xml;

use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tempfile::NamedTempFile;

use crate::{Result, sha256};

pub const KERNEL: &str = concat!(
	include_str!("tree.luau"),
	"\n",
	include_str!("geometry.luau"),
	"\n",
	include_str!("plan.luau")
);
pub const CHANGED: &str = "La escena o la propuesta ha cambiado. Vuelve a previsualizar la colocación.";

#[derive(Debug, usage_rs::Args)]
pub struct Scene {
	#[usage(subcommand)]
	command: Action,
}

#[derive(Debug, usage_rs::Subcommands)]
enum Action {
	/// Crea una plaza editable sin scripts para probar la colocación.
	Demo(Demo),
	/// Crea un taller con la plaza, el complemento, ejercicios y una copia resuelta.
	Kit(kit::Kit),
	/// Genera un complemento local de Studio con vista 3D y confirmación manual.
	Plugin(plugin::Plugin),
	/// Imprime o guarda una petición JSON para revisar en el complemento, sin abrir el lugar.
	Intent(Box<plugin::Intent>),
	/// Explora modelos, piezas, carpetas y puntos de encaje de Workspace.
	List(List),
	/// Sirve herramientas MCP limitadas a este lugar. Por defecto de solo lectura.
	Mcp(mcp::Mcp),
	/// Previsualiza dónde mover o duplicar un objeto. Solo aplica con confirmación.
	Place(Box<Place>),
}

#[derive(Debug, usage_rs::Args)]
struct Demo {
	/// Lugar .rbxlx nuevo para la plaza.
	#[usage(long, short = 'o', value_name = "LUGAR", value_hint = usage_rs::ValueHint::FilePath)]
	output: PathBuf,
}

#[derive(Debug, usage_rs::Args)]
struct Source {
	#[usage(flatten)]
	target: Target,
	/// Escribe un informe JSON.
	#[usage(long)]
	json: bool,
}

#[derive(Debug, usage_rs::Args)]
struct Target {
	/// Copia local .rbxlx o .rbxl del lugar.
	#[usage(long, value_name = "LUGAR", value_hint = usage_rs::ValueHint::FilePath)]
	input: Option<PathBuf>,
	/// Ventana concreta de Studio, de lunarc mcp studios. Requiere modo edición.
	#[usage(long, value_name = "ID", conflicts = "--input")]
	studio_id: Option<String>,
	/// Proyecto con el perfil MCP de Studio. Se busca desde la carpeta actual.
	#[usage(long, value_name="PROYECTO",value_hint=usage_rs::ValueHint::DirPath)]
	project: Option<PathBuf>,
	/// Límite de la sesión MCP en segundos, entre 1 y 120. Por defecto 30.
	#[usage(long)]
	timeout: Option<u16>,
}

enum Binding {
	File(PathBuf),
	Studio(crate::studio::scene::Target),
}

impl Target {
	fn bind(self) -> Result<Binding> {
		match (self.input, self.studio_id) {
			(Some(path), None) if self.project.is_none() && self.timeout.is_none() => {
				Ok(Binding::File(local::bind(&path)?))
			}
			(None, Some(id)) => Ok(Binding::Studio(crate::studio::scene::Target::bind(
				id,
				self.project,
				self.timeout,
			)?)),
			_ => Err("Elige --input LUGAR o --studio-id ID con --project y --timeout opcionales.".into()),
		}
	}
}

impl Binding {
	fn read(&self, request: &Value) -> Result<Value> {
		match self {
			Self::File(path) => local::execute(path, request, None),
			Self::Studio(studio) => studio.execute(request, None),
		}
	}
}

#[derive(Debug, usage_rs::Args)]
struct List {
	#[usage(flatten)]
	source: Source,
	#[usage(flatten)]
	query: Query,
}

const fn page() -> usize {
	12
}

#[derive(Clone, Debug, usage_rs::Args, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
	/// Ruta de la carpeta o modelo a explorar antes de buscar.
	#[usage(long)]
	under: Option<String>,
	/// Busca este fragmento de nombre también en descendientes.
	#[usage(long)]
	find: Option<String>,
	/// Número de filas, de 1 a 40.
	#[usage(long, default = "12")]
	#[serde(default = "page")]
	limit: usize,
	/// Omite los primeros resultados.
	#[usage(long, default = "0")]
	#[serde(default)]
	offset: usize,
}

#[derive(Debug, usage_rs::Args)]
struct Place {
	#[usage(flatten)]
	source: Source,
	#[usage(flatten)]
	placement: Placement,
	/// Guarda un plano SVG de la propuesta en un archivo nuevo.
	#[usage(long,value_name="PLANO.svg",value_hint=usage_rs::ValueHint::FilePath, conflicts="--apply")]
	preview: Option<PathBuf>,
	/// Confirma la propuesta con --confirm. En local requiere una salida nueva.
	#[usage(long)]
	apply: bool,
	/// Huella devuelta por la vista previa.
	#[usage(long, value_name = "SHA256")]
	confirm: Option<String>,
	/// Copia .rbxlx nueva. No se modifica el original.
	#[usage(long, short = 'o', value_name = "LUGAR", value_hint = usage_rs::ValueHint::FilePath)]
	output: Option<PathBuf>,
}

#[derive(Clone, Debug, usage_rs::Args, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Placement {
	/// Modelo o pieza. Usa una ruta de scene list relativa a Workspace.
	#[usage(arg, value_name = "OBJETO")]
	object: String,
	/// Desplaza también este segundo grupo, por ejemplo las colisiones de la zona.
	#[usage(long, value_name = "GRUPO")]
	with: Option<String>,
	/// Apóyalo sobre la cara superior de esta pieza rectangular.
	#[usage(long, value_name = "BASE")]
	on: Option<String>,
	/// Céntralo en la proyección de un objeto o Attachment sobre la base.
	#[usage(long, value_name = "MARCA")]
	at: Option<String>,
	/// Busca la posición libre más próxima a la referencia en la cuadrícula de la base.
	#[usage(long, value_name = "REFERENCIA")]
	near: Option<String>,
	/// Sitúalo al lado de una referencia sobre la base.
	#[usage(long, value_name = "REFERENCIA")]
	beside: Option<String>,
	/// Lado local de la referencia. Requiere --beside.
	#[usage(long, choices("left", "right", "front", "back"))]
	side: Option<String>,
	/// Distancia entre los bordes, en studs.
	#[usage(long)]
	gap: Option<f64>,
	/// Orienta el frente del pivote hacia el objeto o Attachment.
	#[usage(long, value_name = "DESTINO")]
	face: Option<String>,
	/// Pieza o Attachment que marca el frente dentro del objeto, por ejemplo su puerta.
	#[usage(long, value_name = "MARCA")]
	front: Option<String>,
	/// Giro adicional alrededor de Y local en grados.
	#[usage(long, allow_negative_numbers)]
	turn: Option<f64>,
	/// Copia el objeto con este nombre nuevo en su carpeta.
	#[usage(long, value_name = "NOMBRE")]
	copy: Option<String>,
	/// Exige conservar el contacto con las piezas externas que tenían colisión.
	#[usage(long)]
	#[serde(default)]
	keep_contacts: bool,
	/// Busca un hueco si la primera opción no cabe.
	#[usage(long)]
	#[serde(default)]
	find_free: bool,
	/// Separación de la búsqueda en studs, por defecto 1.
	#[usage(long)]
	step: Option<f64>,
	/// Inicio del tramo sobre --on. Con --to centra el objeto entre ambos extremos.
	#[usage(long, value_name = "INICIO")]
	from: Option<String>,
	/// Copias equidistantes entre --from y --to (1 a 16). Para varias indica --copy.
	#[usage(long, value_name = "CANTIDAD")]
	count: Option<usize>,
	/// Encaja este Attachment del objeto en el de destino.
	#[usage(long, value_name = "ORIGEN")]
	snap: Option<String>,
	/// Final del tramo para --from o Attachment de destino para --snap.
	#[usage(long, value_name = "DESTINO")]
	to: Option<String>,
	/// Con --snap, enfrenta los dos conectores girando 180° en Y.
	#[usage(long)]
	#[serde(default)]
	opposed: bool,
}

pub fn label(text: &str) -> bool {
	!text.trim().is_empty() && text.len() <= 512 && !text.chars().any(char::is_control)
}

fn encode<T: Serialize>(params: &T, action: &str) -> Result<Value> {
	let mut value = serde_json::to_value(params)?;
	let object = value.as_object_mut().ok_or("Parámetros de escena inválidos.")?;
	object.retain(|_, v| !v.is_null());
	if object.values().filter_map(Value::as_str).any(|p| !label(p)) {
		return Err("Revisa los nombres y rutas. Usa entre 1 y 512 bytes sin caracteres de control.".into());
	}
	value["action"] = action.into();
	Ok(value)
}

impl Query {
	fn request(&self) -> Result<Value> {
		if !(1..=40).contains(&self.limit) || self.offset > 100_000 {
			return Err("Usa --limit entre 1 y 40 y --offset hasta 100000.".into());
		}
		encode(self, "list")
	}
}

impl Placement {
	fn request(mut self) -> Result<Value> {
		if let Some(reference) = self.near.take() {
			if self.at.is_some() || self.beside.is_some() {
				return Err("Elige una sola referencia entre --near, --at y --beside.".into());
			}
			self.at = Some(reference);
			self.find_free = true;
		}
		if self.keep_contacts && self.copy.is_some() {
			return Err("--keep-contacts solo se aplica a movimientos. Una copia conserva el original.".into());
		}
		let beside = self.beside.is_some();
		if self.front.is_some() && self.face.is_none() {
			return Err("Indica --face DESTINO para orientar la marca de --front.".into());
		}
		if self.with.as_ref() == Some(&self.object) {
			return Err("Elige otro grupo para --with.".into());
		}
		let on = self.on.is_some();
		let snap = self.snap.is_some();
		let line = self.from.is_some();
		if line {
			if !on
				|| snap
				|| self.to.is_none()
				|| self.from == self.to
				|| self.at.is_some()
				|| beside
				|| self.find_free
				|| self.step.is_some()
			{
				return Err(
					"Para un tramo usa --on BASE --from INICIO --to FIN, sin otra ubicación ni búsqueda.".into(),
				);
			}
			if let Some(n) = self.count
				&& (!(1..=16).contains(&n)
					|| (n > 1
						&& self
							.copy
							.as_ref()
							.is_none_or(|s| s.len() + 1 + n.to_string().len() > 100)))
			{
				return Err(
					"Usa --count de 1 a 16. Para varias posiciones indica --copy con espacio para el número.".into(),
				);
			}
		} else if self.count.is_some() {
			return Err("--count requiere --from INICIO --to FIN.".into());
		}
		if (!line && snap != self.to.is_some())
			|| self.opposed && !snap
			|| snap && (on || self.face.is_some() || self.turn.is_some())
		{
			return Err("Usa --snap ORIGEN --to DESTINO por separado. Puedes añadir --opposed.".into());
		}
		if beside != self.side.is_some()
			|| self
				.side
				.as_deref()
				.is_some_and(|s| !matches!(s, "left" | "right" | "front" | "back"))
			|| (self.gap.is_some() && !beside)
			|| (self.at.is_some() && beside)
		{
			return Err("Usa --at o bien --beside con --side y un --gap opcional.".into());
		}
		if (beside || self.at.is_some() || self.find_free) && !on || self.step.is_some() && !self.find_free {
			return Err("Indica --on BASE para apoyar un objeto. --step necesita --find-free o --near.".into());
		}
		if !snap && !on && self.face.is_none() && self.turn.is_none() {
			return Err("Elige --on, --face, --turn o --snap con --to.".into());
		}
		if self.gap.is_some_and(|n| !(0.0..=10000.0).contains(&n))
			|| self.turn.is_some_and(|n| !(-360.0..=360.0).contains(&n))
			|| self.step.is_some_and(|n| !(0.05..=100.0).contains(&n))
			|| self.copy.as_ref().is_some_and(|s| s.len() > 100 || s.trim() != s)
		{
			return Err(
				"Revisa el giro (±360°), el margen (0–10000), el paso (0,05–100) y el nombre de la copia (100 bytes)."
					.into(),
			);
		}
		encode(&self, "place")
	}
}

pub fn intent(request: &Value, source: &str) -> Result<String> {
	let mut args = request.clone();
	if let Some(opts) = args.as_object_mut() {
		opts.remove("draw");
	}
	sha256(&serde_json::to_vec(&(
		env!("CARGO_PKG_VERSION"),
		sha256(KERNEL.as_bytes())?,
		args,
		source,
	))?)
}

fn save(path: &Path, data: &[u8], extension: &str) -> Result<()> {
	if path.extension().is_none_or(|s| s != extension) || path.ancestors().any(Path::is_symlink) || path.try_exists()? {
		return Err(format!("Elige un archivo .{extension} nuevo, sin enlaces simbólicos.").into());
	}
	let mut file = NamedTempFile::new_in(path.parent().unwrap_or_else(|| Path::new(".")))?;
	file.write_all(data)?;
	file.persist_noclobber(path)?;
	Ok(())
}

pub fn reason(code: &str) -> &'static str {
	match code {
		"editOnly" => "Usa Studio en modo edición. Detén Play, incluida una partida en pausa.",
		"studioError" => "No se pudo examinar el modelo en la ventana de Studio indicada.",
		"noRevision" => "Studio no permite identificar la revisión. Solo se puede previsualizar.",
		"history" => "Studio no permitió iniciar el historial. No se hicieron cambios. Prueba una copia local .rbxlx.",
		"cancelled" => "Studio canceló la colocación tras un error de verificación. Revisa la escena.",
		"uncertain" => crate::studio::scene::UNKNOWN,
		"stale" => CHANGED,
		"notFound" => "Revisa las rutas con scene list. Se escriben desde Workspace.",
		"ambiguous" => "Hay nombres repetidos. Usa la ruta con el sufijo #N de scene list.",
		"target" | "empty" => "Elige una pieza o un modelo con piezas.",
		"segment" => "Los extremos coinciden al proyectarlos sobre la base. Elige dos puntos separados.",
		"support" => "Elige como apoyo una pieza rectangular, por ejemplo un Part de tipo Block.",
		"selfReference" => "La referencia debe estar fuera del objeto y de sus antecesores.",
		"direction" => "La dirección no está definida sobre el plano. Elige otra referencia.",
		"front" => "Elige una pieza o un Attachment del objeto que marque el frente desde su centro.",
		"group" => "Usa dos objetos independientes. Si los duplicas, deben estar en carpetas distintas.",
		"linkedZone" => {
			"La maqueta y sus colisiones están separadas. Usa la zona completa y añade --with con la ruta del otro grupo."
		}
		"lostContacts" => "Se perderían contactos. Revisa los apoyos o prueba otra posición.",
		"collision" => "Hay solapamientos. Revisa los obstáculos o prueba --find-free.",
		"outside" => "El objeto sobresale del apoyo. Revisa el tamaño o busca otra posición.",
		"duplicate" => "Ya existe un objeto con el nombre de la copia en esta carpeta.",
		"locked" => "El objeto contiene una pieza bloqueada.",
		"unsafeCopy" => "El modelo contiene código o elementos que no se pueden duplicar.",
		"externalLink" => "Revisa las uniones con objetos externos antes de mover este modelo.",
		"attachment" | "socket" => {
			"Elige un Attachment directamente bajo una pieza. El origen debe estar dentro del objeto."
		}
		"invalidTransform" => "Revisa la orientación y el tamaño de las piezas.",
		"tooLarge" | "tooManyParts" | "tooManyChecks" | "tooDeep" => {
			"La selección o el lugar excede los límites. Prueba con una sección más pequeña."
		}
		_ => "No se pudo completar la colocación. Revisa la escena.",
	}
}

fn decorate(report: &mut Value) {
	report["kind"] = "scene".into();
	report["schemaVersion"] = 1.into();
	if let Some(code) = report["reason"].as_str() {
		report["hint"] = match (code, report["segment"].is_array()) {
			("collision", true) => {
				"Hay solapamientos. Aleja las marcas, cambia su posición o reduce el número de copias."
			}
			_ => reason(code),
		}
		.into();
	}
}

fn count(n: u32, noun: &str) -> String {
	let suffix = if n == 1 { "" } else { "s" };
	format!("{n} {noun}{suffix}")
}

fn amount(value: &Value, noun: &str) -> String {
	count(
		value.as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or_default(),
		noun,
	)
}

fn summarize(out: &mut impl io::Write, report: &Value) -> Result<()> {
	if let Some(positions) = report["placements"].as_array() {
		writeln!(out, "Fila · {} posiciones entre las referencias", positions.len())?;
		if let Some(i) = report["failedIndex"].as_u64() {
			writeln!(out, "Revisa la posición {i}. No se aplica la fila.")?;
		}
	}
	if let Some(lost) = report["lostContacts"].as_array() {
		writeln!(
			out,
			"Contactos que se pierden · {} de {}",
			report["lostCount"], report["contactCount"]
		)?;
		for name in lost.iter().filter_map(Value::as_str) {
			writeln!(out, "  · {name}")?;
		}
	}
	Ok(())
}

fn show(mut report: Value, json: bool) -> Result<u8> {
	decorate(&mut report);
	let mut out = io::stdout().lock();
	if !json {
		summarize(&mut out, &report)?;
	}
	if json {
		writeln!(out, "{report}")?;
	} else if let Some(hint) = report["hint"].as_str() {
		writeln!(out, "{hint}")?;
		if let (Some(group), Some(peer)) = (report["group"].as_str(), report["pairedWith"].as_str()) {
			writeln!(out, "  {group} · {peer}")?;
		}
		if let Some(items) = report["blockers"].as_array() {
			for item in items.iter().filter_map(Value::as_str) {
				writeln!(out, "  · {item}")?;
			}
		}
	} else if report["action"] == "list" {
		writeln!(out, "Workspace · {}", amount(&report["count"], "resultado"))?;
		for row in report["items"].as_array().into_iter().flatten() {
			writeln!(
				out,
				"  {} · {}",
				row["path"].as_str().unwrap_or("?"),
				row["class"].as_str().unwrap_or("?")
			)?;
			if let Some(other) = row["pairedWith"].as_str() {
				writeln!(out, "    Zona vinculada · {other}")?;
			}
		}
	} else {
		let live = report["source"] == "studio";
		let status = if report["applied"] == true && live {
			"Cambio en Studio · usa Deshacer para revertir"
		} else if report["applied"] == true {
			"Copia verificada"
		} else {
			"Vista previa"
		};
		writeln!(
			out,
			"{status} · {} · {} · {}",
			report["destination"].as_str().unwrap_or("?"),
			amount(&report["parts"], "pieza"),
			amount(&report["attempts"], "intento")
		)?;
		let p = &report["after"];
		if let Some(other) = report["withDestination"].as_str() {
			writeln!(out, "Segundo grupo · {other}")?;
		}
		if let Some(items) = report["placements"].as_array() {
			for item in items {
				writeln!(
					out,
					"  {} · {}",
					item["destination"].as_str().unwrap_or("?"),
					item["after"]
				)?;
			}
		} else {
			writeln!(
				out,
				"Centro en studs · {:.3}, {:.3}, {:.3}",
				p[0].as_f64().unwrap_or_default(),
				p[1].as_f64().unwrap_or_default(),
				p[2].as_f64().unwrap_or_default()
			)?;
		}
		if live && let Some(hash) = report["confirmation"].as_str() {
			writeln!(
				out,
				"Para cambiar esta ventana repite la orden con --apply --confirm {hash}"
			)?;
		} else if live && report["editable"] == false {
			writeln!(out, "{}", reason("noRevision"))?;
		} else if let Some(hash) = report["confirmation"].as_str() {
			writeln!(
				out,
				"Para guardar, repite la orden con --apply --confirm {hash} -o Propuesta.rbxlx"
			)?;
		} else if report["editable"] == false {
			writeln!(out, "Guarda el lugar como .rbxlx para poder generar otra copia.")?;
		}
		writeln!(
			out,
			"Comprobación por cajas orientadas. Revisa terreno y formas irregulares en Studio."
		)?;
	}
	Ok(u8::from(report["ok"] != true))
}

impl Scene {
	pub fn run(self) -> Result<u8> {
		match self.command {
			Action::Kit(course) => course.run(),
			Action::Mcp(server) => server.run(),
			Action::Plugin(generator) => generator.run(),
			Action::Intent(intent) => intent.run(),
			Action::Demo(d) => {
				local::demo(&d.output)?;
				Ok(0)
			}
			Action::List(args) => show(
				args.source.target.bind()?.read(&args.query.request()?)?,
				args.source.json,
			),
			Action::Place(p) => {
				let target = p.source.target.bind()?;
				let mut request = p.placement.request()?;
				if p.preview.is_some() {
					request["draw"] = Value::Bool(true);
				}
				let mut report = match (&target, p.apply, p.confirm.as_deref(), p.output.as_deref()) {
					(_, false, None, None) => target.read(&request)?,
					(Binding::File(path), true, Some(code), Some(output)) => {
						local::execute(path, &request, Some((code, output)))?
					}
					(Binding::Studio(studio), true, Some(code), None) => studio.execute(&request, Some(code))?,
					_ => return Err("Usa --apply --confirm HUELLA. Añade -o NUEVO.rbxlx solo para --input.".into()),
				};
				// A rejected object (locked, wrong mode, etc.) has no geometry.
				// Preserve that diagnostic instead of failing to draw an empty plan.
				if let Some(path) = p.preview
					&& (report["ok"] == true || report.get("boxes").is_some())
				{
					preview::save(&path, &report)?;
					if let Some(map) = report.as_object_mut() {
						map.remove("boxes");
					}
				}
				show(report, p.source.json)
			}
		}
	}
}
