//! Preserve Luau configuration between the game root and project.source.
//! Files inside the source directory are already part of each revision.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::{Result, analyze};

pub(super) struct Settings {
	files: Vec<PathBuf>,
}

impl Settings {
	pub(super) fn new(source: &Path) -> Self {
		let files = source
			.ancestors()
			.skip(1)
			.flat_map(|dir| [dir.join(".luaurc"), dir.join(".config.luau")])
			.collect();
		Self { files }
	}

	pub(super) fn watch(&self) -> Result<Vec<PathBuf>> {
		let cwd = env::current_dir()?;
		Ok(self.files.iter().map(|file| cwd.join(file)).collect())
	}

	pub(super) fn prepare(&self, dir: &Path, source: &Path) -> Result<analyze::Workspace> {
		for file in &self.files {
			if file.is_symlink() || (file.try_exists()? && !file.is_file()) {
				return Err(format!("Usa una configuración de Luau sin enlaces: {}", file.display()).into());
			}
			if file.is_file() {
				fs::copy(file, dir.join(file))?;
			}
		}
		analyze::Workspace::new(dir, source)
	}
}
