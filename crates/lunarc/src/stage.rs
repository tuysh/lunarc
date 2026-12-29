//! Expose an entire, verified artifact directory without replacing an
//! existing folder. The caller stages it beside its final destination.
use std::path::Path;
use std::sync::atomic::Ordering;

use tempfile::TempDir;

use crate::{INTERRUPTED, Result};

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
