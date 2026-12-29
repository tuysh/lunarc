//! Expose an entire, verified artifact directory without replacing an
//! existing folder. The caller stages it beside its final destination.
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::sync::atomic::Ordering;

use tempfile::TempDir;

use crate::{INTERRUPTED, Result};

/// Atomically create a new output file with the expected extension.
pub fn save(path: &Path, data: &[u8], extension: &str) -> Result<()> {
	if path.extension().is_none_or(|s| s != extension) || path.ancestors().any(Path::is_symlink) || path.try_exists()? {
		return Err(format!("Elige un archivo .{extension} nuevo, sin enlaces simbólicos.").into());
	}
	let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or_else(|| Path::new(".")))?;
	file.write_all(data)?;
	file.persist_noclobber(path)?;
	Ok(())
}

/// Stage a workshop next to its final location. Publish only after all
/// generated exercises have been checked and the checksums are complete.
pub fn workshop(output: &Path, build: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
	let output = std::path::absolute(output)?;
	if output.ancestors().any(Path::is_symlink) || output.try_exists()? {
		return Err("Elige una carpeta nueva sin enlaces para el taller.".into());
	}
	let temp = tempfile::Builder::new()
		.prefix(".lunarc-kit-")
		.tempdir_in(output.parent().ok_or("Falta la carpeta del taller.")?)?;
	let root = temp.path();
	build(root)?;
	let mut folders = vec![root.to_path_buf()];
	let mut paths = Vec::new();
	while let Some(folder) = folders.pop() {
		for entry in fs::read_dir(folder)? {
			let entry = entry?;
			let kind = entry.file_type()?;
			if kind.is_dir() {
				folders.push(entry.path());
			} else if kind.is_file() {
				paths.push(entry.path());
			} else {
				return Err("No se pueden incluir enlaces en el taller.".into());
			}
		}
	}
	paths.sort();
	let mut lines = String::new();
	for path in paths {
		let name = path
			.strip_prefix(root)?
			.to_str()
			.ok_or("Nombre del ejercicio no válido.")?
			.replace('\\', "/");
		writeln!(lines, "{}  {name}", crate::sha256(&fs::read(path)?)?)?;
	}
	fs::write(root.join("SHA256SUMS"), lines)?;
	finish(temp, &output)
}

pub fn finish(stage: TempDir, output: &Path) -> Result<()> {
	if INTERRUPTED.load(Ordering::Relaxed) {
		return Err("Operación cancelada.".into());
	}
	#[cfg(target_os = "linux")]
	{
		use rustix::fs::{CWD, RenameFlags, renameat_with};
		renameat_with(CWD, stage.path(), CWD, output, RenameFlags::NOREPLACE)?;
	}
	#[cfg(not(target_os = "linux"))]
	{
		if output.is_symlink() || output.try_exists()? {
			return Err("La carpeta de destino ya existe.".into());
		}
		std::fs::rename(stage.path(), output)?;
	}
	let _ = stage.keep();
	Ok(())
}
