//! Emit a standalone viewer with inert geometry data, no network and no external scripts.

mod geometry;
pub use geometry::{pbr, validate_asset};

use std::fs;
use std::io::{self, Read as _, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};
use tempfile::NamedTempFile;

use crate::Result;

const TEMPLATE: &str = include_str!("../../../templates/model/viewer.html");
const LIMIT: usize = 80 * 1024 * 1024;

#[derive(Debug, usage_rs::Args)]
pub struct View {
	/// Uno o varios modelos GLB estáticos.
	#[usage(arg, value_name = "GLB", value_hint = usage_rs::ValueHint::FilePath)]
	models: Vec<PathBuf>,
	/// Visor autónomo .html en una carpeta existente.
	#[usage(long, short = 'o', value_name = "HTML", value_hint = usage_rs::ValueHint::FilePath)]
	output: PathBuf,
	/// Usa el mismo encuadre para comparar varios GLB que comparten origen y escala.
	#[usage(long)]
	aligned: bool,
	/// Imprime el resumen en JSON.
	#[usage(long)]
	json: bool,
}

#[derive(Serialize)]
struct Model {
	aligned: bool,
	name: String,
	parts: Vec<geometry::Part>,
	images: Vec<geometry::Embedded>,
	bytes: usize,
	triangles: usize,
	#[serde(skip_serializing_if = "Option::is_none")]
	zones: Option<Vec<Value>>,
}

fn read(path: &Path, limits: &mut geometry::Limits, remaining: &mut usize) -> Result<Model> {
	super::blender::extension(path, &["glb"])?;
	let name = path
		.file_stem()
		.and_then(|stem| stem.to_str())
		.ok_or("Usa nombres de archivo UTF-8.")?;
	if path.is_symlink() || !path.is_file() {
		return Err(format!("Usa un GLB normal sin enlaces. Revisa {}.", path.display()).into());
	}
	let mut bytes = Vec::new();
	fs::File::open(path)?
		.take(*remaining as u64 + 1)
		.read_to_end(&mut bytes)?;
	*remaining = remaining
		.checked_sub(bytes.len())
		.ok_or("Elige hasta 80 MiB de modelos para un solo visor.")?;
	let (parts, images) = geometry::decode(&bytes, limits).map_err(|error| format!("{} · {error}", path.display()))?;
	let triangles = parts.iter().map(geometry::Part::triangles).sum();
	Ok(Model {
		aligned: false,
		name: name.to_owned(),
		parts,
		images,
		triangles,
		bytes: bytes.len(),
		zones: None,
	})
}

pub(super) fn for_map(models: Vec<PathBuf>, output: PathBuf, zones: &[Value]) -> Result<()> {
	View {
		models,
		output,
		aligned: false,
		json: false,
	}
	.create(Some(zones))?;
	Ok(())
}

impl View {
	fn create(&self, zones: Option<&[Value]>) -> Result<Value> {
		if self.models.is_empty() {
			return Err("Indica al menos un GLB. Por ejemplo, lunarc model view Faro.glb -o Taller.html.".into());
		}
		if self.aligned && self.models.len() < 2 {
			return Err("Para usar --aligned, indica al menos dos GLB con el mismo origen y escala.".into());
		}
		let (destination, _) = super::blender::destination("view", &self.output)?;
		let mut budget = LIMIT;
		let mut limits = geometry::Limits::default();
		let mut catalog = Vec::new();
		let mut summary = Vec::new();
		for path in &self.models {
			let mut model = read(path, &mut limits, &mut budget)?;
			model.aligned = self.aligned;
			if zones.is_none()
				&& self
					.models
					.iter()
					.filter(|other| other.file_stem() == path.file_stem())
					.nth(1)
					.is_some()
			{
				model.name = format!("{} · {}", catalog.len() + 1, model.name);
			}
			if let Some(zones) = zones {
				let mut catalog = Vec::new();
				if model.name == "Mapa" {
					for zone in zones.iter().filter(|z| z["file"].is_string()) {
						catalog.push(json!({"id": zone["id"], "name": zone["name"], "bytes":zone["bytesGLB"]}));
					}
				} else if let Some(zone) = zones.iter().find(|z| z["id"] == model.name) {
					model.name = zone["name"].as_str().unwrap_or(&model.name).to_string();
				}
				model.zones = Some(catalog);
			}
			summary.push(
				json!({"name":model.name,"triangles":model.triangles,"meshCount":model.parts.len(),
				"textures":model.images.len()}),
			);
			catalog.push(model);
		}
		let (before, after) = TEMPLATE
			.split_once("<!--LUNARC_MODELS-->")
			.ok_or("Plantilla incompleta.")?;
		let mut output = NamedTempFile::new_in(destination.parent().ok_or("Falta la carpeta del visor.")?)?;
		output.write_all(before.as_bytes())?;
		output.write_all(b"[")?;
		for (i, model) in catalog.iter().enumerate() {
			if i > 0 {
				output.write_all(b",")?;
			}
			// Keep arbitrary node and file names inside the JSON script element.
			let data = serde_json::to_string(model)?
				.replace('<', "\\u003c")
				.replace('>', "\\u003e")
				.replace('&', "\\u0026");
			output.write_all(data.as_bytes())?;
		}
		output.write_all(b"]")?;
		output.write_all(after.as_bytes())?;
		let bytes = output.as_file().metadata()?.len();
		output.persist_noclobber(&destination)?;
		Ok(json!({"ok":true,"output":destination,"aligned":self.aligned,"models":summary,"bytes":bytes}))
	}

	pub fn run(&self) -> Result<u8> {
		match self.create(None) {
			Ok(report) if self.json => writeln!(io::stdout(), "{report}")?,
			Ok(_) => writeln!(
				io::stdout(),
				"Visor 3D · {} · {}",
				self.output.display(),
				crate::cli::count(self.models.len() as u64, "modelo", "modelos")
			)?,
			Err(error) if self.json => {
				writeln!(io::stdout(), "{}", json!({"ok":false,"error":error.to_string()}))?;
				return Ok(1);
			}
			Err(err) => {
				writeln!(io::stderr(), "Visor 3D · {err}")?;
				return Ok(1);
			}
		}
		Ok(0)
	}
}
