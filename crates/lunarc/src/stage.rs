//! Expose an entire, verified artifact directory without replacing an
//! existing folder. The caller stages it beside its final destination.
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
