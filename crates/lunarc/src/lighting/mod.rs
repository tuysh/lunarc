//! Diagnose highlights without sending a place, screenshot, object names or
//! asset identifiers to an agent. Render summaries only from typed facts.
mod audit;
mod capture;
mod kit;
mod probe;
mod trial;

use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::{Result, cloud, stage};

const INVALID: &str = "Revisa la medición de iluminación. Usa la salida completa de una sola versión de Lunarc.";

#[derive(Debug, usage_rs::Args)]
pub struct Lighting {
	#[usage(subcommand)]
	command: Action,
}

#[derive(Debug, usage_rs::Subcommands)]
enum Action {
	/// Mide albedo, rugosidad y metalicidad sobre las superficies reales de un GLB.
	Pbr(Pbr),
	/// Crea un visor HTML local para elegir la región de `lighting diff`.
	Viewer(Viewer),
	/// Crea un taller de luz con un patio sin scripts, informe, ensayos y guía.
	Kit(kit::Kit),
	/// Muestra o guarda una consulta de solo lectura para la cámara actual y los materiales.
	Probe(probe::Probe),
	/// Genera un ensayo temporal y reversible para ejecutarlo manualmente en un cliente de Play.
	Trial(trial::Trial),
	/// Examina un lugar local o la salida de la consulta de Studio.
	Audit(Audit),
	/// Compara la misma zona de dos capturas PNG con encuadre y calidad fijos.
	Diff(capture::Diff),
}

#[derive(Debug, usage_rs::Args)]
struct Viewer {
	/// Archivo .html nuevo. Las capturas se eligen al abrirlo.
	#[usage(long,short='o',value_name="ARCHIVO",value_hint=usage_rs::ValueHint::FilePath)]
	output: PathBuf,
}

const VIEWER: &[u8] = include_bytes!("viewer.html");

#[derive(Debug, usage_rs::Args)]
struct Pbr {
	/// GLB 2.0 estático y autocontenido con imágenes PNG o JPEG.
	#[usage(arg,value_name="GLB",value_hint=usage_rs::ValueHint::FilePath)]
	input: PathBuf,
	/// Limita el análisis a un índice del visor (P1) o un código de la entrega (`Z001_0004`).
	#[usage(long, value_name = "PIEZA")]
	focus: Option<String>,
	#[usage(flatten)]
	output: Output,
}

#[derive(Debug, usage_rs::Args)]
struct Audit {
	/// Copia local .rbxl o .rbxlx. Lee los datos guardados sin ejecutar scripts del juego.
	#[usage(long,conflicts="--from",value_name="LUGAR",value_hint=usage_rs::ValueHint::FilePath)]
	input: Option<PathBuf>,
	/// Registro de Studio con una medición de `lighting probe`.
	#[usage(long,conflicts="--input",value_name="REGISTRO",value_hint=usage_rs::ValueHint::FilePath)]
	from: Option<PathBuf>,
	#[usage(flatten)]
	output: Output,
}

#[derive(Debug, usage_rs::Args)]
struct Output {
	/// Guarda el informe sin imágenes ni identificadores en un archivo .json nuevo.
	#[usage(long,short='o', value_name="INFORME",value_hint=usage_rs::ValueHint::FilePath)]
	output: Option<PathBuf>,
	/// Devuelve el informe como JSON.
	#[usage(long)]
	json: bool,
}

fn complete(action: &str, values: Value) -> Value {
	let mut report = json!({"kind":"lighting","ok":true,"schemaVersion":1,"action":action});
	report["sample"] = values;
	report
}

// Do not reuse messages from a supplied report. Render these from numbers
// and booleans again at every CLI, context and MCP boundary.
pub fn describe(report: &Value) -> Result<(String, Vec<String>)> {
	describe_focus(report, None)
}

pub fn describe_focus(report: &Value, focus: Option<&str>) -> Result<(String, Vec<String>)> {
	if report["kind"] != "lighting" || report["ok"] != true || report["schemaVersion"] != 1 {
		return Err(INVALID.into());
	}
	let values = report["sample"].clone();
	match report["action"].as_str() {
		Some("pbr") => crate::model::pbr::describe(values, focus),
		_ if focus.is_some() => Err(INVALID.into()),
		Some("audit") => audit::describe(values),
		Some("diff") => capture::describe(values),
		_ => Err(INVALID.into()),
	}
}

pub fn materials(file: &Path, focus: Option<&str>, limit: usize) -> Result<Value> {
	let report = match file.extension().and_then(|s| s.to_str()) {
		Some("glb") => complete("pbr", crate::model::pbr::inspect(file, focus)?),
		Some("json") => serde_json::from_slice(&cloud::local::read_bound(file, 4 * 1024 * 1024)?)?,
		_ => return Err(INVALID.into()),
	};
	if report["kind"] != "lighting" || report["action"] != "pbr" {
		return Err(INVALID.into());
	}
	crate::context::agent_report(&report, focus, limit)
}

pub fn for_agent(file: &Path, limit: usize) -> Result<Value> {
	let report = match file.extension().and_then(|s| s.to_str()) {
		Some("rbxlx" | "rbxl") => audit::place(file)?,
		Some("log" | "txt") => probe::log(file)?,
		Some("json") => serde_json::from_slice(&cloud::local::read_bound(file, 64 * 1024)?)?,
		_ => return Err(INVALID.into()),
	};
	if report["kind"] != "lighting" {
		return Err(INVALID.into());
	}
	crate::context::agent_report(&report, None, limit)
}

#[derive(serde::Serialize)]
struct Report {
	#[serde(flatten)]
	data: Value,
	summary: String,
	observations: Vec<String>,
}

fn enrich(data: Value) -> Result<Report> {
	let (summary, observations) = describe(&data)?;
	Ok(Report {
		data,
		summary,
		observations,
	})
}

impl Output {
	fn show(&self, report: Value) -> Result<u8> {
		let report = enrich(report)?;
		let mut bytes = serde_json::to_vec(&report)?;
		bytes.push(b'\n');
		if let Some(path) = &self.output {
			stage::save(path, &bytes, "json")?;
		}
		let mut out = io::stdout().lock();
		if self.json {
			out.write_all(&bytes)?;
		} else {
			writeln!(out, "{}", report.summary)?;
			for row in report.observations {
				writeln!(out, "  · {row}")?;
			}
		}
		Ok(0)
	}
}

impl Lighting {
	pub fn run(&self) -> Result<u8> {
		match &self.command {
			Action::Pbr(query) => query.output.show(complete(
				"pbr",
				crate::model::pbr::inspect(&query.input, query.focus.as_deref())?,
			)),
			Action::Kit(kit) => kit.run(),
			Action::Viewer(viewer) => {
				stage::save(&viewer.output, VIEWER, "html")?;
				writeln!(io::stdout(), "Visor listo. Abre el HTML y elige las dos capturas PNG.")?;
				Ok(0)
			}
			Action::Probe(query) => query.run(),
			Action::Trial(query) => query.run(),
			Action::Audit(query) => {
				let data = match (&query.input, &query.from) {
					(Some(file), None) => audit::place(file)?,
					(None, Some(log)) => probe::log(log)?,
					_ => return Err("Elige --input LUGAR o --from REGISTRO.".into()),
				};
				query.output.show(data)
			}
			Action::Diff(query) => query.run(),
		}
	}
}
