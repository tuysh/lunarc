//! Inspect controls at their measured positions. Studio does layout and text
//! shaping. Linux compares bounded snapshots without executing any game code.

mod input;
mod layout;

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::Result;

const LIMIT: usize = 6;
const MAX_CONTROLS: usize = 12;

#[derive(Debug, usage_rs::Args)]
pub struct Ui {
	#[usage(subcommand)]
	command: Action,
}

#[derive(Debug, usage_rs::Subcommands)]
enum Action {
	/// Escribe una consulta Luau de solo lectura para ejecutar en el cliente de Play.
	Probe(Probe),
	/// Revisa medidas de Studio y, con -o, genera ui.json y Comparar.html.
	Check(Check),
}

#[derive(Debug, usage_rs::Args)]
struct Probe {
	/// Hasta doce rutas desde `PlayerGui`, por ejemplo Rumbo/Bitacora/Coral.
	#[usage(arg, value_name = "RUTA")]
	paths: Vec<String>,
	/// Etiqueta opcional de la pantalla. Si se omite se usa su tamaño.
	#[usage(long, value_name = "NOMBRE")]
	label: Option<String>,
	/// Archivo .luau nuevo. Sin esta opción se imprime la consulta.
	#[usage(long, short = 'o', value_name = "ARCHIVO", value_hint = usage_rs::ValueHint::FilePath)]
	output: Option<PathBuf>,
}

#[derive(Debug, usage_rs::Args)]
struct Check {
	/// Líneas `LunarcUI1` en registros de Studio, capturas JSON o - para una tubería.
	#[usage(arg, value_name = "ARCHIVO", value_hint = usage_rs::ValueHint::FilePath)]
	files: Vec<PathBuf>,
	/// Demostración sin Studio. Cuatro pantallas simuladas con dos avisos deliberados.
	#[usage(long)]
	example: bool,
	/// Mínimo de tamaños distintos para aprobar, entre 1 y 6.
	#[usage(long, default = "1")]
	min_screens: usize,
	/// Lado mínimo en píxeles para los botones elegidos. 0 desactiva este control.
	#[usage(long, default = "0")]
	min_button: u16,
	/// Carpeta nueva para el informe y el comparador sin conexión.
	#[usage(long, short = 'o', value_name = "CARPETA", value_hint = usage_rs::ValueHint::DirPath)]
	output: Option<PathBuf>,
	/// Imprime el informe completo como JSON.
	#[usage(long)]
	json: bool,
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
	if path.ancestors().any(Path::is_symlink) {
		return Err("Usa una carpeta sin enlaces simbólicos.".into());
	}
	let mut options = File::options();
	options.create_new(true).write(true);
	#[cfg(unix)]
	{
		use std::os::unix::fs::OpenOptionsExt as _;
		options.mode(0o600);
	}
	options.open(path)?.write_all(bytes)?;
	Ok(())
}

impl Probe {
	fn emit(&self) -> Result<u8> {
		let label = self.label.as_deref().unwrap_or_default();
		input::label(label)?;
		input::paths(self.paths.iter().map(String::as_str))?;
		let quoted = self
			.paths
			.iter()
			.map(serde_json::to_string)
			.collect::<std::result::Result<Vec<_>, _>>()?;
		let code = format!(
			"local paths = {{ {} }}\nlocal label = {}\n{}",
			quoted.join(", "),
			serde_json::to_string(label)?,
			include_str!("probe.luau")
		);
		match &self.output {
			Some(path) if path.extension().is_some_and(|ext| ext == "luau") => write(path, code.as_bytes())?,
			Some(_) => return Err("Elige un nuevo archivo .luau para la consulta.".into()),
			None => io::stdout().write_all(code.as_bytes())?,
		}
		Ok(0)
	}
}

fn save(folder: &Path, report: &Value) -> Result<()> {
	if folder.ancestors().any(Path::is_symlink) || folder.try_exists()? {
		return Err("Elige una carpeta nueva sin enlaces para la revisión de interfaz.".into());
	}
	let data = serde_json::to_string(report)?;
	// Embed inert JSON. Data never becomes HTML, CSS or executable JavaScript.
	let safe = data
		.replace('<', "\\u003c")
		.replace('>', "\\u003e")
		.replace('&', "\\u0026");
	let html = include_str!("compare.html").replacen("__LUNARC_UI__", &safe, 1);
	fs::create_dir(folder)?;
	write(&folder.join("ui.json"), data.as_bytes())?;
	write(&folder.join("Comparar.html"), html.as_bytes())
}

impl Check {
	fn check(&self) -> Result<Value> {
		let screens = input::read(&self.files, self.example)?;
		let report = layout::analyze(screens, self.min_screens, self.min_button)?;
		if let Some(folder) = &self.output {
			save(folder, &report)?;
		}
		Ok(report)
	}
}

impl Ui {
	pub fn run(self) -> Result<u8> {
		let args = match self.command {
			Action::Probe(probe) => return probe.emit(),
			Action::Check(args) => args,
		};
		match args.check() {
			Ok(report) => {
				if args.json {
					writeln!(io::stdout(), "{report}")?;
				} else {
					let (heading, items) = describe(&report, None)?;
					writeln!(io::stdout(), "{heading}")?;
					for item in items {
						writeln!(io::stdout(), "{item}")?;
					}
					// Print paths once for humans. Agents opt in to each
					// name separately by requesting an individual control.
					let issues = report["issues"].as_array().ok_or("Faltan avisos de interfaz.")?;
					let controls = report["views"][0]["controls"].as_array().ok_or("Faltan controles.")?;
					for (n, control) in controls.iter().enumerate() {
						let id = format!("C{}", n + 1);
						if issues.iter().any(|i| i["control"] == id || i["other"] == id) {
							writeln!(
								io::stdout(),
								"{id} · {}",
								control["path"].as_str().ok_or("Falta la ruta.")?
							)?;
						}
					}
					if args.output.is_some() {
						writeln!(io::stdout(), "Abre Comparar.html en la carpeta nueva.")?;
					}
				}
				Ok(u8::from(report["ok"] != true))
			}
			Err(err) if args.json => {
				let report = json!({"kind":"ui","ok":false,"state":"invalid","error":err.to_string()});
				writeln!(io::stdout(), "{report}")?;
				Ok(2)
			}
			Err(err) => Err(err),
		}
	}
}

pub fn describe(report: &Value, focus: Option<&str>) -> Result<(String, Vec<String>)> {
	layout::describe(report, focus)
}
