//! Watch project inputs and their ancestors for tests, Luau syntax checks and protected sync.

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

pub struct Edit {
	pub paths: Vec<PathBuf>,
	pub reload: bool,
}

pub fn watch(
	roots: &[PathBuf],
	files: Vec<PathBuf>,
	links: Links,
	mut report: impl FnMut(notify::Result<Edit>) + Send + 'static,
) -> Result<RecommendedWatcher> {
	let cwd = env::current_dir()?;
	// Watch ancestor directories too, so deleting tests/ or atomically
	// replacing a source directory doesn't silence future notifications.
	let mut parents = BTreeSet::new();
	for path in roots.iter().chain(&files) {
		for parent in path.ancestors().skip(1).take_while(|p| p.starts_with(&cwd)) {
			parents.insert(parent.to_owned());
		}
	}
	let inputs = roots.to_vec();
	let mut watcher = RecommendedWatcher::new(
		move |result: notify::Result<notify::Event>| {
			let event = match result {
				Ok(event) if event.kind.is_access() => return,
				Ok(event) => event,
				Err(err) => {
					report(Err(err));
					return;
				}
			};
			let reload = event.need_rescan()
				|| event.paths.is_empty()
				|| event
					.paths
					.iter()
					.any(|p| files.iter().chain(&inputs).any(|input| input.starts_with(p)));
			let paths: Vec<_> = event
				.paths
				.into_iter()
				.filter(|path| {
					inputs
						.iter()
						.any(|dir| path.strip_prefix(dir).is_ok_and(|local| !ignored(local)))
				})
				.collect();
			if reload || !paths.is_empty() {
				report(Ok(Edit { paths, reload }));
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
	Ok(watcher)
}

impl Listener {
	// One pending save suffices when a command rereads a complete revision.
	pub fn open(roots: &[PathBuf], files: Vec<PathBuf>, links: Links) -> Result<Self> {
		let (send, saves) = mpsc::sync_channel(1);
		let reload = Arc::new(AtomicBool::new(false));
		let signal = Arc::clone(&reload);
		let watcher = watch(roots, files, links, move |event| {
			let result = event.map(|edit| {
				if edit.reload {
					signal.store(true, Ordering::Relaxed);
				}
			});
			let _ = send.try_send(result);
		})?;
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
