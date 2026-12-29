//! Share filesystem events between test --watch and protected sync.
//! One pending save suffices because both commands read a complete revision.

use std::collections::BTreeSet;
use std::env;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use notify::{RecommendedWatcher, RecursiveMode, Watcher as _};

use crate::{INTERRUPTED, Result};

#[derive(Clone, Copy)]
pub enum Links {
	Reject,
	// Keep listening to the parent while validation rejects linked inputs.
	Skip,
}

pub struct Listener {
	_watcher: RecommendedWatcher,
	saves: Receiver<notify::Result<()>>,
	reload: Arc<AtomicBool>,
}

fn ignored(path: &Path) -> bool {
	path.iter().any(|part| {
		matches!(
			part.to_str(),
			Some(".git" | ".lune" | ".lunarc" | ".rotor" | "node_modules")
		)
	})
}

impl Listener {
	pub fn open(roots: &[PathBuf], files: Vec<PathBuf>, links: Links) -> Result<Self> {
		let cwd = env::current_dir()?;
		// Watch ancestor directories too, so deleting tests/ or atomically
		// replacing a source directory doesn't silence future notifications.
		let mut parents = BTreeSet::new();
		for path in roots.iter().chain(&files) {
			for parent in path.ancestors().skip(1).take_while(|p| p.starts_with(&cwd)) {
				parents.insert(parent.to_owned());
			}
		}
		let (send, saves) = mpsc::sync_channel(1);
		let reload = Arc::new(AtomicBool::new(false));
		let signal = Arc::clone(&reload);
		let inputs = roots.to_vec();
		let mut watcher = RecommendedWatcher::new(
			move |result: notify::Result<notify::Event>| {
				let event = match result {
					Ok(event) if event.kind.is_access() => return,
					Ok(event) => event,
					Err(err) => {
						let _ = send.try_send(Err(err));
						return;
					}
				};
				let reload = event.need_rescan()
					|| event.paths.is_empty()
					|| event
						.paths
						.iter()
						.any(|p| files.iter().chain(&inputs).any(|input| input.starts_with(p)));
				if reload {
					signal.store(true, Ordering::Relaxed);
				}
				if reload
					|| event.paths.iter().any(|path| {
						inputs
							.iter()
							.any(|dir| path.strip_prefix(dir).is_ok_and(|local| !ignored(local)))
					}) {
					let _ = send.try_send(Ok(()));
				}
			},
			notify::Config::default().with_follow_symlinks(false),
		)?;

		for path in parents.iter().filter(|p| !roots.contains(*p)).chain(roots) {
			if path.is_symlink() || (path.is_dir() && path.canonicalize()? != *path) {
				match links {
					Links::Reject => {
						return Err(format!("Para --watch usa carpetas sin enlaces: {}", path.display()).into());
					}
					Links::Skip => continue,
				}
			}
			if path.is_dir() {
				let mode = if roots.contains(path) {
					RecursiveMode::Recursive
				} else {
					RecursiveMode::NonRecursive
				};
				watcher.watch(path, mode)?;
			}
		}
		Ok(Self {
			_watcher: watcher,
			saves,
			reload,
		})
	}

	pub fn reload(&self) -> bool {
		self.reload.load(Ordering::Relaxed)
	}

	pub fn pending(&self) -> Result<bool> {
		match self.saves.try_recv() {
			Ok(event) => Ok(event.map(|()| true)?),
			Err(TryRecvError::Empty) => Ok(false),
			Err(TryRecvError::Disconnected) => Err("Se interrumpió la vigilancia de las fuentes.".into()),
		}
	}

	pub fn changed(&self) -> Result<bool> {
		let mut first = None;
		let mut last = Instant::now();
		while !INTERRUPTED.load(Ordering::Relaxed) {
			match self.saves.recv_timeout(Duration::from_millis(40)) {
				Ok(event) => {
					event?;
					last = Instant::now();
					first.get_or_insert(last);
				}
				Err(RecvTimeoutError::Timeout) => {}
				Err(RecvTimeoutError::Disconnected) => {
					return Err("Se interrumpió la vigilancia de las pruebas.".into());
				}
			}
			if let Some(start) = first
				&& (last.elapsed() >= Duration::from_millis(120) || start.elapsed() >= Duration::from_millis(600))
			{
				return Ok(true);
			}
		}
		Ok(false)
	}
}
