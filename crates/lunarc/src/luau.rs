//! Check native Luau without executing it.

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, BufRead as _, BufReader, Seek as _, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{INTERRUPTED, Result, edits, run};

#[derive(Serialize, Deserialize)]
struct Diagnostic {
	file: String,
	line: u32,
	col: u32,
	code: String,
	severity: String,
	message: String,
}

pub fn source_file(path: &Path) -> bool {
	matches!(path.extension().and_then(|s| s.to_str()), Some("luau" | "lua"))
		&& !path
			.file_name()
			.is_some_and(|s| s.as_encoded_bytes().ends_with(b".d.luau"))
}

/// Share the same sorted, link-free walk with the explicit test runner.
pub fn scripts(root: &Path) -> Result<Vec<PathBuf>> {
	let mut files = Vec::new();
	let mut pending = vec![root.to_owned()];
	while let Some(dir) = pending.pop() {
		if dir.is_symlink() {
			return Err(format!("Usa una carpeta sin enlaces simbólicos: {}", dir.display()).into());
		}
		for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
			let entry = entry?;
			if matches!(
				entry.file_name().to_str(),
				Some(".git" | ".lune" | ".rotor" | ".lunarc" | "node_modules")
			) {
				continue;
			}
			let kind = entry.file_type()?;
			let path = entry.path();
			if kind.is_dir() {
				pending.push(path);
			} else if kind.is_file() && source_file(&path) {
				files.push(path);
			}
		}
	}
	files.sort();
	Ok(files)
}

fn compile(files: &[PathBuf]) -> Result<Vec<Diagnostic>> {
	let mut diagnostics = Vec::new();
	// Batch paths to stay below Linux's argument length limit, even with long names.
	for batch in files.chunks(256) {
		// Run through the same interruptible child supervisor as Rojo. Using
		// files avoids blocking on either pipe while the user stops a slow pass.
		let mut input = tempfile::tempfile()?;
		input.write_all(include_bytes!("syntax.luau"))?;
		input.rewind()?;
		let mut output = tempfile::tempfile()?;
		let mut command = Command::new("lune");
		command
			.args(["run", "-"])
			.args(batch)
			.stdin(input)
			.stdout(output.try_clone()?);
		let code = run(&mut [command], false)?;
		if INTERRUPTED.load(Ordering::Relaxed) {
			break;
		}
		if code != 0 {
			return Err(format!("Lune terminó con código {code} al comprobar la sintaxis.").into());
		}
		output.rewind()?;
		for line in BufReader::new(output).lines() {
			diagnostics.push(serde_json::from_str::<Diagnostic>(&line?)?);
		}
	}
	Ok(diagnostics)
}

pub fn pass(source: &Path, as_json: bool, changes: Option<&BTreeSet<PathBuf>>, out: impl Write) -> Result<u8> {
	pass_at(source, source, as_json, changes, out)
}

pub fn snapshot(source: &Path, original: &Path) -> Result<u8> {
	pass_at(source, original, false, None, io::stdout().lock())
}

fn pass_at(
	source: &Path,
	display: &Path,
	as_json: bool,
	changes: Option<&BTreeSet<PathBuf>>,
	mut out: impl Write,
) -> Result<u8> {
	let start = Instant::now();
	let version = env!("CARGO_PKG_VERSION");
	if as_json && let Some(files) = changes {
		let event =
			json!({"event":"buildStart", "at":jiff::Timestamp::now().to_string(), "version":version, "changed":files});
		writeln!(out, "{event}")?;
	}
	let missing = changes.is_some() && !source.is_dir();
	let (files, mut diagnostics) = if missing {
		(
			Vec::new(),
			vec![Diagnostic {
				file: display.display().to_string(),
				line: 1,
				col: 1,
				code: "MissingSource".to_owned(),
				severity: "error".to_owned(),
				message: "Falta la carpeta de fuentes. Esperando a que vuelva a estar disponible.".to_owned(),
			}],
		)
	} else {
		let files = scripts(source)?;
		let diagnostics = compile(&files)?;
		(files, diagnostics)
	};
	if INTERRUPTED.load(Ordering::Relaxed) {
		return Ok(130);
	}
	if source != display {
		for diagnostic in &mut diagnostics {
			if let Ok(file) = Path::new(&diagnostic.file).strip_prefix(source) {
				diagnostic.file = display.join(file).to_string_lossy().into_owned();
			}
		}
	}
	let ok = diagnostics.is_empty();
	if as_json {
		let mut result = json!({
			"version":version, "ok":ok, "files":files.len(),
			"durationMs": start.elapsed().as_millis(), "diagnostics":diagnostics,
		});
		if changes.is_some() {
			result["event"] = json!("buildEnd");
			result["at"] = json!(jiff::Timestamp::now().to_string());
		}
		writeln!(out, "{result}")?;
	} else {
		for d in &diagnostics {
			writeln!(out, "{}:{}:{} · {} · {}", d.file, d.line, d.col, d.code, d.message)?;
		}
		if !missing {
			let scripts = crate::cli::count(files.len() as u64, "archivo", "archivos");
			let errors = crate::cli::count(diagnostics.len() as u64, "error", "errores");
			writeln!(out, "Luau · {scripts} · {errors} de sintaxis")?;
		}
	}
	if changes.is_some_and(BTreeSet::is_empty) {
		if as_json {
			let event = json!({"event":"watching", "at":jiff::Timestamp::now().to_string(), "files":files.len()});
			writeln!(out, "{event}")?;
		} else {
			writeln!(out, "Observando cambios en {}. Ctrl+C para salir.", source.display())?;
		}
	}
	Ok(u8::from(!ok))
}

pub fn check(source: &Path, args: &[String], mut watch: bool) -> Result<u8> {
	let mut as_json = false;
	for arg in args {
		match arg.as_str() {
			"--json" => as_json = true,
			"--watch" | "-w" => watch = true,
			_ => return Err(format!("Opción desconocida en Luau: {arg}. Usa lunarc check [--watch] [--json].").into()),
		}
	}
	if !watch {
		return pass(source, as_json, None, io::stdout().lock());
	}
	let root = std::env::current_dir()?;
	let code = root.join(source);
	let listen = || -> Result<_> {
		let (tx, rx) = mpsc::channel();
		let watcher = edits::watch(std::slice::from_ref(&code), vec![], edits::Links::Reject, move |edit| {
			let _ = tx.send(edit);
		})?;
		Ok((watcher, rx))
	};
	let (mut _watcher, mut rx) = listen()?;
	let mut reload = false;
	let mut changes = BTreeSet::new();
	pass(source, as_json, Some(&changes), io::stdout().lock())?;
	let mut first = Instant::now();
	while !INTERRUPTED.load(Ordering::Relaxed) {
		match rx.recv_timeout(Duration::from_millis(50)) {
			Ok(event) => {
				let event = event?;
				if changes.is_empty() {
					first = Instant::now();
				}
				if event.reload {
					reload = true;
					changes.insert(source.to_owned());
				}
				for path in event.paths {
					if source_file(&path) || path.is_dir() || !path.exists() {
						changes.insert(path.strip_prefix(&root).unwrap_or(&path).to_owned());
					}
				}
				if first.elapsed() < Duration::from_millis(350) {
					continue;
				}
			}
			Err(RecvTimeoutError::Timeout) => {}
			Err(RecvTimeoutError::Disconnected) => return Err("Se interrumpió la vigilancia de archivos.".into()),
		}
		if !changes.is_empty() {
			if reload {
				// Rebind before taking the next snapshot, including when only
				// an ancestor of project.source currently exists.
				(_watcher, rx) = listen()?;
				reload = false;
			}
			pass(source, as_json, Some(&changes), io::stdout().lock())?;
			changes.clear();
		}
	}
	Ok(130)
}

// Keep Lune a direct child of dev. Killing a separate check --watch process
// could otherwise orphan an active syntax check on Ctrl+C or SSH disconnect.
pub struct Watch {
	handle: Option<JoinHandle<std::result::Result<u8, String>>>,
}

impl Watch {
	pub fn start(source: &Path) -> Result<Self> {
		let root = source.to_owned();
		let handle = thread::Builder::new()
			.name("lunarc-syntax".into())
			.spawn(move || check(&root, &[], true).map_err(|e| e.to_string()))?;
		Ok(Self { handle: Some(handle) })
	}

	pub fn update(&mut self) -> Result<()> {
		if self.handle.as_ref().is_some_and(JoinHandle::is_finished) {
			let handle = self.handle.take().ok_or("Se detuvo el análisis de Luau.")?;
			let _ = handle.join().map_err(|_| "Se interrumpió la vigilancia de Luau.")??;
		}
		Ok(())
	}
}

impl Drop for Watch {
	fn drop(&mut self) {
		if let Some(handle) = self.handle.take() {
			// The owning session is closing. Stop its current Lune child and
			// wait until the worker has reaped it before leaving the project.
			INTERRUPTED.store(true, Ordering::Relaxed);
			let _ = handle.join();
		}
	}
}
