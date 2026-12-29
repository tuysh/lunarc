//! Run user tests in a disposable copy, never in the tree mounted by Rojo.
//! The copy protects ordinary relative writes. Lune still runs trusted code.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use tempfile::TempDir;

use crate::{INTERRUPTED, Result, runner};

pub(super) struct Batch {
	work: TempDir,
	files: Vec<PathBuf>,
}

impl Batch {
	pub(super) fn prepare(snapshot: &Path, source: &Path, tests: &Path) -> Result<Self> {
		let parent = snapshot.parent().ok_or("Falta la carpeta temporal de la sesión.")?;
		let work = tempfile::Builder::new()
			.prefix("trial-")
			.tempdir_in(parent.canonicalize()?)?;
		let target = work.path().join(source);
		fs::create_dir_all(target.parent().ok_or("Falta la ruta de fuentes.")?)?;
		super::copy_tree(&snapshot.join("workspace").join(source).canonicalize()?, &target, true)?;
		let data = work.path().join("tests");
		super::copy_tree(tests, &data, false)?;
		let files = runner::files_in(&data, None)?;
		Ok(Self { work, files })
	}

	fn run(self, stop: &AtomicBool) -> Result<u8> {
		let root = self.work.path();
		let limit = Some(Duration::from_secs(30));
		writeln!(io::stderr(), "Pruebas de la revisión · {} archivos", self.files.len())?;
		for file in self.files {
			if stop.load(Ordering::Relaxed) || INTERRUPTED.load(Ordering::Relaxed) {
				return Ok(130);
			}
			let path = file.strip_prefix(root)?;
			let outcome = runner::test_file_in(root, path, None, limit, true, stop)?;
			if outcome.code != 0 {
				if outcome.code != 130 {
					let issue = if outcome.code == 124 {
						"Tiempo agotado"
					} else {
						"Prueba fallida"
					};
					let output = outcome.output.trim().replace(&*root.to_string_lossy(), ".");
					writeln!(io::stderr(), "{issue} · {}\n{output}", path.display())?;
				}
				return Ok(outcome.code);
			}
		}
		Ok(0)
	}

	// Keep the session loop responsive to Ctrl+C, SSH disconnects and edits
	// while a slow test owns the working copy.
	pub(super) fn start(self, candidate: TempDir) -> Result<Pending> {
		let cancelled = Arc::new(AtomicBool::new(false));
		let stop = Arc::clone(&cancelled);
		let handle = thread::Builder::new()
			.name("lunarc-tests".into())
			.spawn(move || self.run(&stop).map_err(|e| e.to_string()))?;
		Ok(Pending {
			task: Task {
				cancelled,
				handle: Some(handle),
			},
			candidate,
		})
	}
}

pub(super) struct Pending {
	task: Task,
	candidate: TempDir,
}

impl Pending {
	pub(super) fn finished(&self) -> bool {
		self.task.handle.as_ref().is_some_and(JoinHandle::is_finished)
	}

	pub(super) fn finish(mut self) -> (TempDir, Result<u8>) {
		(self.candidate, self.task.join())
	}
}

struct Task {
	cancelled: Arc<AtomicBool>,
	handle: Option<JoinHandle<std::result::Result<u8, String>>>,
}

impl Task {
	fn join(&mut self) -> Result<u8> {
		let handle = self.handle.take().ok_or("La revisión ya terminó.")?;
		Ok(handle
			.join()
			.map_err(|_| "Se interrumpió la prueba de la revisión.")??)
	}
}

impl Drop for Task {
	fn drop(&mut self) {
		if self.handle.is_some() {
			self.cancelled.store(true, Ordering::Relaxed);
			let _ = self.join();
		}
	}
}
