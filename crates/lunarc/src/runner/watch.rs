//! Coalesce saves while Lune is running. Do not watch the compiler's own output
//! unless another session is responsible for producing it (--no-compile).

use std::collections::BTreeSet;
use std::env;
use std::io::{self, Write as _};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use notify::{RecommendedWatcher, RecursiveMode, Watcher as _};
use serde_json::json;

use super::Tests;
use crate::manifest::{Config, FILE, Language};
use crate::{INTERRUPTED, Result};

struct Listener {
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
	fn open(config: &Config, no_compile: bool) -> Result<Self> {
		let cwd = env::current_dir()?;
		let ts = config.project.language == Language::Typescript;
		let code = if ts && no_compile {
			config.project.mount_root()
		} else {
			config.project.source()
		};
		let roots = [cwd.join("tests"), cwd.join(code)];
		let mut files = vec![cwd.join(FILE)];
		if ts && !no_compile {
			files.push(
				cwd.join(
					config
						.project
						.tsconfig
						.as_deref()
						.unwrap_or_else(|| Path::new("tsconfig.json")),
				),
			);
			files.push(
				cwd.join(
					config
						.compiler
						.rojo
						.as_deref()
						.unwrap_or_else(|| Path::new("default.project.json")),
				),
			);
		}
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
		let inputs = roots.clone();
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

		for path in parents.iter().filter(|p| !roots.contains(*p)).chain(&roots) {
			if path.is_symlink() {
				return Err(format!("Para --watch usa carpetas sin enlaces: {}", path.display()).into());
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

	fn changed(&self) -> Result<bool> {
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

impl Tests {
	pub(super) fn watch(&self, count: u32, first: Option<u32>) -> Result<u8> {
		let mut config = Config::load()?;
		let mut listener = Listener::open(&config, self.no_compile)?;
		if !self.json {
			writeln!(io::stdout(), "Pruebas al guardar · Ctrl+C para terminar")?;
		}
		loop {
			let result = (|| -> Result<u8> {
				if listener.reload.load(Ordering::Relaxed) {
					let next = Config::load()?;
					listener = Listener::open(&next, self.no_compile)?;
					config = next;
				}
				let files = super::files(self.filter.as_deref())?;
				self.run_once(&config, &files, count, first)
			})();
			if let Err(err) = result {
				if self.json {
					let details = json!({"ok":false,"error":err.to_string(),"tests":[]});
					writeln!(io::stdout(), "{details}")?;
				} else {
					writeln!(io::stderr(), "Lunarc · {err}")?;
				}
			}
			if !listener.changed()? {
				return Ok(130);
			}
		}
	}
}
