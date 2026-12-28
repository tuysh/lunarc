//! Install only the pinned Rojo release into a user-selected directory.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use tempfile::NamedTempFile;

use super::paths;
use crate::Result;

const PLUGIN: &str = "Rojo.rbxm";
const DIGEST: &str = include_str!("rojo.sha256");

#[derive(Debug, usage_rs::Args)]
pub struct Plugin {
	/// Directorio local de plugins o carpeta donde preparar la copia para otro equipo.
	#[usage(long, value_name = "CARPETA")]
	dir: Option<PathBuf>,
	/// Copia Rojo.rbxm en la carpeta elegida. Conserva las versiones existentes.
	#[usage(long, requires = "--dir")]
	install: bool,
	/// Imprime rutas y estado en JSON.
	#[usage(long)]
	json: bool,
}

#[derive(Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum State {
	Available,
	Missing,
	Installed,
	Conflict,
}

fn bundled() -> Result<(PathBuf, Vec<u8>)> {
	let exe = env::current_exe()?;
	let target = exe
		.parent()
		.and_then(Path::parent)
		.ok_or("Falta el directorio de Lunarc.")?;
	let path = target.join("lunarc").join(PLUGIN);
	if path.is_symlink() || !path.is_file() {
		return Err("Falta Rojo.rbxm. Ejecuta lunarc setup.".into());
	}
	let bytes = fs::read(&path)?;
	if super::sha256(&bytes)? != DIGEST.trim() {
		return Err("Rojo.rbxm no coincide con la suma SHA-256 esperada. Repite lunarc setup.".into());
	}
	Ok((path, bytes))
}

fn detected() -> Result<BTreeSet<PathBuf>> {
	let mut dirs = BTreeSet::new();
	for (_, root) in paths::vinegar()? {
		dirs.insert(root.join("appdata/Roblox/Plugins"));
	}
	for (_, root) in paths::tuxblox()? {
		dirs.insert(root.join("RobloxStudio/Plugins"));
	}
	dirs.retain(|dir| !dir.is_symlink() && dir.is_dir());
	Ok(dirs)
}

fn copy(dir: &Path, bytes: &[u8], install: bool) -> Result<(State, PathBuf)> {
	if dir.is_symlink() || !dir.is_dir() {
		return Err("--dir requiere una carpeta existente sin enlace simbólico.".into());
	}
	let dir = dir.canonicalize()?;
	let mut versions = Vec::new();
	for entry in fs::read_dir(&dir)? {
		let entry = entry?;
		let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
		if name.starts_with("rojo")
			&& matches!(
				Path::new(&name).extension().and_then(|s| s.to_str()),
				Some("rbxm" | "rbxmx")
			) {
			versions.push(entry.path());
		}
	}
	versions.sort();
	if let Some(existing) = versions.first() {
		let same = versions.len() == 1
			&& !existing.is_symlink()
			&& existing.is_file()
			&& existing.metadata()?.len() == bytes.len() as u64
			&& fs::read(existing)? == bytes;
		return Ok((if same { State::Installed } else { State::Conflict }, existing.clone()));
	}
	let destination = dir.join(PLUGIN);
	if !install {
		return Ok((State::Missing, destination));
	}
	let mut tmp = NamedTempFile::new_in(&dir)?;
	tmp.write_all(bytes)?;
	tmp.persist_noclobber(&destination)?;
	Ok((State::Installed, destination))
}

impl Plugin {
	pub fn run(&self) -> Result<u8> {
		let (source, bytes) = bundled()?;
		let mut dirs = BTreeSet::new();
		let (state, destination) = if let Some(dir) = &self.dir {
			let (state, destination) = copy(dir, &bytes, self.install)?;
			(state, Some(destination))
		} else {
			dirs = detected()?;
			(State::Available, None)
		};
		let conflict = state == State::Conflict;
		if self.json {
			let result = serde_json::json!({
				"source": source, "sha256": DIGEST.trim(), "directories": dirs, "state": state, "destination": destination,
			});
			writeln!(io::stdout(), "{result}")?;
		} else {
			writeln!(io::stdout(), "Plugin de Rojo verificado · {}", source.display())?;
			for folder in dirs {
				writeln!(io::stdout(), "Carpeta detectada · {}", folder.display())?;
			}
			if let Some(path) = destination {
				let message = match state {
					State::Installed => "Plugin instalado. Reinicia Studio si estaba abierto",
					State::Conflict => "Se conserva la instalación existente. Revisa las versiones de Rojo",
					_ => "Destino disponible. Añade --install para copiar",
				};
				writeln!(io::stdout(), "{message} · {}", path.display())?;
			} else {
				writeln!(
					io::stdout(),
					"Confirma la carpeta de plugins en Studio y usa lunarc studio plugin --dir CARPETA --install."
				)?;
			}
		}
		Ok(u8::from(conflict))
	}
}
