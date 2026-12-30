//! Isolate Blender's preferences and writes, and publish completed files without overwriting.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::{Value, json};
use tempfile::NamedTempFile;

use crate::{INTERRUPTED, Result, runner};

const SCRIPTS: &[(&str, &str)] = &[
	("driver.py", include_str!("../../templates/model/driver.py")),
	("audit.py", include_str!("../../templates/model/audit.py")),
	("examples.py", include_str!("../../templates/model/examples.py")),
	("bird.py", include_str!("../../templates/model/bird.py")),
	("motion.py", include_str!("../../templates/model/motion.py")),
	("motion_clip.py", include_str!("../../templates/model/motion_clip.py")),
	("motion_fbx.py", include_str!("../../templates/model/motion_fbx.py")),
	("motion_io.py", include_str!("../../templates/model/motion_io.py")),
	(
		"motion_measure.py",
		include_str!("../../templates/model/motion_measure.py"),
	),
	("motion_rig.py", include_str!("../../templates/model/motion_rig.py")),
	("calibration.py", include_str!("../../templates/model/calibration.py")),
	("finishes.py", include_str!("../../templates/model/finishes.py")),
	("parts.py", include_str!("../../templates/model/parts.py")),
	(
		"map_selection.py",
		include_str!("../../templates/model/map_selection.py"),
	),
	("map_scene.py", include_str!("../../templates/model/map_scene.py")),
	("map_material.py", include_str!("../../templates/model/map_material.py")),
	("map_bake.py", include_str!("../../templates/model/map_bake.py")),
	("map_geometry.py", include_str!("../../templates/model/map_geometry.py")),
	("map_channels.py", include_str!("../../templates/model/map_channels.py")),
	("map_compare.py", include_str!("../../templates/model/map_compare.py")),
	(
		"studio_camera.luau",
		include_str!("../../templates/model/studio_camera.luau"),
	),
	("compare.html", include_str!("../../templates/model/compare.html")),
	("map_place.py", include_str!("../../templates/model/map_place.py")),
	("island.py", include_str!("../../templates/model/island.py")),
	("studio_light.py", include_str!("../../templates/model/studio_light.py")),
];

const MISSING: &str = "Instala Blender 4.0 o posterior para usar lunarc model. Si no está en PATH, indica la ruta del ejecutable con LUNARC_BLENDER.";

pub(super) fn extension(path: &Path, allowed: &[&str]) -> Result<String> {
	let ext = path
		.extension()
		.and_then(|v| v.to_str())
		.unwrap_or_default()
		.to_ascii_lowercase();
	if !allowed.contains(&ext.as_str()) {
		return Err(format!(
			"Formato no admitido en {}. Usa .{}.",
			path.display(),
			allowed.join(", .")
		)
		.into());
	}
	Ok(ext)
}

fn source_file(path: &Path) -> Result<PathBuf> {
	extension(path, &["blend", "glb", "fbx"])?;
	if path.is_symlink() || !path.is_file() || path.metadata()?.len() == 0 {
		return Err(format!(
			"Indica un modelo de confianza, sin enlaces, con contenido en {}.",
			path.display()
		)
		.into());
	}
	Ok(path.canonicalize()?)
}

pub(super) fn destination(action: &str, file: &Path) -> Result<(PathBuf, String)> {
	let formats: &[&str] = match action {
		"new" => &["blend"],
		"export" | "motion" => &["glb", "fbx"],
		"preview" => &["png"],
		"view" => &["html"],
		"map" => return Ok((new_path(file)?, "map".into())),
		_ => return Err("Este comando no admite salida.".into()),
	};
	let suffix = extension(file, formats)?;
	Ok((new_path(file)?, suffix))
}

fn new_path(file: &Path) -> Result<PathBuf> {
	if file.is_symlink() || file.try_exists()? {
		return Err(format!("Se conserva {}. Elige un nombre nuevo.", file.display()).into());
	}
	let name = file.file_name().ok_or("Falta el nombre de archivo.")?;
	let parent = file
		.parent()
		.filter(|p| !p.as_os_str().is_empty())
		.unwrap_or_else(|| Path::new("."));
	if !parent.is_dir() || parent.is_symlink() {
		return Err(format!(
			"Elige una carpeta existente sin enlaces para la salida. Revisa {}.",
			parent.display()
		)
		.into());
	}
	Ok(parent.canonicalize()?.join(name))
}

fn executable() -> Result<PathBuf> {
	match env::var_os("LUNARC_BLENDER") {
		Some(value) if !value.is_empty() => {
			let path = PathBuf::from(value);
			if !path.is_absolute() || !path.is_file() {
				return Err(format!("LUNARC_BLENDER debe ser una ruta absoluta ejecutable. {MISSING}").into());
			}
			Ok(path)
		}
		_ => Ok(PathBuf::from("blender")),
	}
}

fn run_blender(dir: &Path, timeout: u32) -> Result<()> {
	let program = executable()?;
	let mut query = Command::new(&program);
	query.arg("--version").current_dir(dir);
	let version = runner::execute(query, Some(Duration::from_secs(15)), true).map_err(|e| format!("{e}. {MISSING}"))?;
	let (major, minor) = version
		.output
		.lines()
		.find_map(|line| {
			let mut pieces = line.strip_prefix("Blender ")?.split('.');
			Some((pieces.next()?.parse::<u32>().ok()?, pieces.next()?.parse::<u32>().ok()?))
		})
		.ok_or(MISSING)?;
	if major < 4 || version.code != 0 {
		return Err(MISSING.into());
	}
	let mut cmd = Command::new(program);
	cmd.current_dir(dir)
		.env("BLENDER_USER_CONFIG", dir.join("config"))
		.env("BLENDER_USER_SCRIPTS", dir.join("scripts"))
		.env("BLENDER_USER_EXTENSIONS", dir.join("extensions"))
		.env("PYTHONNOUSERSITE", "1")
		.args(["--background", "--factory-startup", "--disable-autoexec"]);
	if (major, minor) >= (4, 2) {
		cmd.arg("--offline-mode");
	}
	cmd.args(["--python-exit-code", "2", "--python"])
		.arg(dir.join("driver.py"))
		.arg("--")
		.arg(dir.join("job.json"));
	let limit = (timeout > 0).then(|| Duration::from_secs(u64::from(timeout)));
	match runner::execute(cmd, limit, true)?.code {
		0 => Ok(()),
		124 => Err(format!("Blender superó {timeout} s. Revisa el modelo o amplía --timeout.").into()),
		code => Err(
			format!("Blender terminó con código {code}. Comprueba lunarc model doctor y el modelo original.").into(),
		),
	}
}

fn publish(source: &Path, path: &Path) -> Result<u64> {
	if source.is_symlink() || !source.is_file() || source.metadata()?.len() == 0 {
		return Err("Blender no produjo un archivo válido.".into());
	}
	let parent = path.parent().ok_or("Falta el directorio de salida.")?;
	let mut copy = NamedTempFile::new_in(parent)?;
	let bytes = io::copy(&mut fs::File::open(source)?, &mut copy)?;
	if INTERRUPTED.load(Ordering::Relaxed) {
		return Err("Operación cancelada.".into());
	}
	copy.persist_noclobber(path)
		.map_err(|e| format!("Se conservó {}. {e}", path.display()))?;
	Ok(bytes)
}

pub fn process(mut job: Value, source: Option<&Path>, output: Option<&Path>, timeout: u32) -> Result<Value> {
	let workspace = tempfile::Builder::new().prefix("lunarc-model-").tempdir()?;
	let dir = workspace.path().canonicalize()?;
	if let Some(path) = source {
		job["source"] = serde_json::to_value(source_file(path)?)?;
	}
	let destination = output
		.map(|file| destination(job["action"].as_str().unwrap_or_default(), file))
		.transpose()?;
	if let Some((path, suffix)) = &destination {
		path.to_str().ok_or("Usa nombres de archivo UTF-8.")?;
		job["output"] = serde_json::to_value(dir.join(format!("result.{suffix}")))?;
	}
	for (name, text) in SCRIPTS {
		fs::write(dir.join(name), text)?;
	}
	fs::write(dir.join("job.json"), serde_json::to_vec(&job)?)?;
	run_blender(&dir, timeout)?;
	let report = dir.join("report.json");
	if !report.is_file() || report.is_symlink() || report.metadata()?.len() > 32 * 1024 * 1024 {
		return Err("Falta el informe de Blender o supera 32 MiB.".into());
	}
	let mut result: Value = serde_json::from_slice(&fs::read(report)?)?;
	if let Some(error) = result["error"].as_str() {
		return Err(error.chars().filter(|c| !c.is_control()).collect::<String>().into());
	}
	if !result["ok"].is_boolean() || !result["blender"].is_object() {
		return Err("Informe de Blender incompleto.".into());
	}
	result["action"] = job["action"].take();
	if result["action"] == "new" {
		result["template"] = job["template"].take();
	}
	// Preserve the error string for existing callers alongside the new
	// structured selection diagnostics on an empty Blender map.
	if result["action"] == "map" && result["ok"] == false && result["meshCount"] == 0 {
		result["error"] = result["issues"][0]["message"].clone();
	}
	result["source"] = job["source"].take();
	if let Some((file, suffix)) = destination
		&& result["ok"] == true
	{
		let artifact = dir.join(format!("result.{suffix}"));
		let bytes = if suffix == "map" {
			super::map::publish(&artifact, &file, &mut result)?
		} else {
			publish(&artifact, &file)?
		};
		result["bytes"] = json!(bytes);
		result["output"] = json!(file);
	}
	Ok(result)
}
