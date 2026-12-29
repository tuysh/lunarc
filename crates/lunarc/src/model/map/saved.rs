//! Compare only data from a saved Roblox place or model. The verifier source
//! comes from this binary, never from a file included in the delivery.

use std::fs;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::{Value, json};

use super::bundle::Zone;
use crate::{Result, runner};

const SCRIPT: &str = include_str!("../../../templates/model/saved_map.luau");
const MAX_INPUT: u64 = 512 * 1024 * 1024;
const INVALID: &str = "No se pudo leer la copia de Roblox. Comprueba el formato del lugar o modelo.";

#[derive(Debug, usage_rs::Args)]
pub(super) struct Saved {
	/// Compara el mapa con una copia .rbxl, .rbxlx, .rbxm o .rbxmx usando Lune.
	#[usage(long, value_name = "COPIA", value_hint = usage_rs::ValueHint::FilePath)]
	input: Option<PathBuf>,
	/// Comprueba las asignaciones de textura y el modo alfa en las mallas de la copia guardada.
	#[usage(long)]
	check_textures: bool,
	/// Revisa las mallas (meshes), los marcadores (markers) o ambos (all) con --input.
	#[usage(long, choices("meshes", "markers", "all"))]
	scope: Option<String>,
	/// Con --input limita la comparación a una zona, por ejemplo Z001.
	#[usage(long, value_name = "ID")]
	zone: Option<String>,
	/// Busca un único objeto con este nombre en Workspace o en el modelo y revisa solo su árbol.
	#[usage(long, value_name = "NOMBRE")]
	root: Option<String>,
	/// Tiempo límite de Lune en segundos. Usa 0 para desactivarlo.
	#[usage(long, default = "60")]
	timeout: u32,
}

impl Saved {
	pub(super) fn compare(&self, zones: &[Zone], report: &mut Value) -> Result<()> {
		let Some(path) = &self.input else {
			if self.zone.is_some() || self.root.is_some() || self.scope.is_some() || self.check_textures {
				return Err("Indica --input COPIA para usar --scope, --root, --zone o --check-textures.".into());
			}
			return Ok(());
		};
		let format = super::blender::extension(path, &["rbxl", "rbxlx", "rbxm", "rbxmx"])?;
		let zones: Vec<_> = zones
			.iter()
			.filter(|z| self.zone.as_ref().is_none_or(|id| id == &z.id))
			.collect();
		let scope = self.scope.as_deref().unwrap_or("meshes");
		if zones.is_empty() {
			return Err("Zona desconocida. Revisa los identificadores de map.json.".into());
		}
		if !zones
			.iter()
			.any(|z| (scope != "markers" && !z.meshes.is_empty()) || (scope != "meshes" && !z.markers.is_empty()))
		{
			return Err("No hay piezas para esta selección. Revisa --scope y --zone.".into());
		}
		if self.check_textures {
			if scope == "markers" {
				return Err("Para revisar texturas selecciona las mallas con --scope meshes o all.".into());
			}
			if zones
				.iter()
				.flat_map(|z| &z.meshes)
				.any(|m| m.texture_channels.is_none())
			{
				return Err("Falta la lista de canales por malla. Regenera la entrega con lunarc model map antes de usar --check-textures.".into());
			}
		}
		let mut spec =
			json!({"scope":scope,"model":format.starts_with("rbxm"),"zones":zones,"checkTextures":self.check_textures});
		if let Some(name) = &self.root {
			if name.trim().is_empty() {
				return Err("Indica un nombre de objeto en --root.".into());
			}
			spec["root"] = json!(name);
		}
		if let Some(zone) = &self.zone {
			spec["zone"] = json!(zone);
		}
		let mut result = inspect(path, &spec, self.timeout)?;
		let summary = &mut result["comparison"];
		let failures = summary["failures"].as_u64().ok_or(INVALID)?;
		summary["scope"] = json!(scope);
		summary["zone"] = json!(self.zone);
		report["ok"] = json!(failures == 0);
		report["comparison"] = summary.take();
		if failures > 0 {
			if !result["issues"].is_array() {
				return Err(INVALID.into());
			}
			report["issues"] = result["issues"].take();
		}
		Ok(())
	}
}

fn copy_input(path: &Path, dest: &Path) -> Result<()> {
	#[cfg(unix)]
	let file = fs::File::from(
		rustix::fs::open(path, super::bundle::READ, rustix::fs::Mode::empty())
			.map_err(|_| "Comprueba el archivo de --input. Usa una copia local sin enlaces.")?,
	);
	#[cfg(not(unix))]
	let file = {
		if path.is_symlink() {
			return Err("Elige un archivo de --input sin enlaces.".into());
		}
		fs::File::open(path)?
	};
	let metadata = file.metadata()?;
	let error = "Indica una copia de Roblox de hasta 512 MiB en un archivo normal con contenido.";
	if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_INPUT {
		return Err(error.into());
	}
	if io::copy(&mut file.take(MAX_INPUT + 1), &mut fs::File::create_new(dest)?)? != metadata.len() {
		return Err("El archivo cambió durante la lectura. Usa una copia guardada.".into());
	}
	Ok(())
}

fn inspect(path: &Path, spec: &Value, timeout: u32) -> Result<Value> {
	let dir = tempfile::Builder::new().prefix("lunarc-verify-map-").tempdir()?;
	let root = dir.path();
	copy_input(path, &root.join("copy"))?;
	fs::write(root.join("spec.json"), serde_json::to_vec(spec)?)?;
	fs::write(
		root.join("check.luau"),
		SCRIPT.replace("-- LUNARC_GEOMETRY", super::GEOMETRY),
	)?;
	let mut command = Command::new("lune");
	command.current_dir(root).args(["run", "check.luau"]);
	let limit = (timeout > 0).then(|| Duration::from_secs(u64::from(timeout)));
	let result = runner::execute(command, limit, true).map_err(|_| "No se pudo iniciar Lune. Revisa lunarc setup.")?;
	match result.code {
		0 => {}
		124 => return Err("Lune superó el tiempo de espera. Revisa la copia o amplía --timeout.".into()),
		_ => return Err(INVALID.into()),
	}
	let output: Value = serde_json::from_slice(&fs::read(root.join("result.json")).map_err(|_| INVALID)?)?;
	match output["error"].as_str() {
		Some("ROOT") => Err("Se necesita un único objeto con el nombre de --root en la copia indicada.".into()),
		Some(_) => Err(INVALID.into()),
		None => Ok(output),
	}
}
