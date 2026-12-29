//! Check native Luau without executing it.

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use notify::{RecommendedWatcher, RecursiveMode, Watcher as _};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{INTERRUPTED, Result};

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
		let mut child = Command::new("lune")
			.args(["run", "-"])
			.args(batch)
			.stdin(Stdio::piped())
			.stdout(Stdio::piped())
			.spawn()
			.map_err(|e| format!("No se pudo iniciar Lune. Ejecuta lunarc setup. {e}"))?;
		let sent = child
			.stdin
			.take()
			.ok_or("Lune no acepta entrada")?
			.write_all(include_bytes!("syntax.luau"));
		let output = child.wait_with_output()?;
		sent?;
		if !output.status.success() {
			return Err(format!("Lune terminó con {} al comprobar la sintaxis.", output.status).into());
		}
		for line in std::str::from_utf8(&output.stdout)?.lines() {
			diagnostics.push(serde_json::from_str::<Diagnostic>(line)?);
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
	let files = scripts(source)?;
	let mut diagnostics = compile(&files)?;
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
		writeln!(
			out,
			"Luau · {} archivos · {} errores de sintaxis",
			files.len(),
			diagnostics.len()
		)?;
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
	let (tx, rx) = mpsc::channel();
	let mut watcher = RecommendedWatcher::new(
		move |event: notify::Result<notify::Event>| {
			if !matches!(&event, Ok(e) if e.kind.is_access()) {
				let _ = tx.send(event);
			}
		},
		notify::Config::default().with_follow_symlinks(false),
	)?;
	let root = std::env::current_dir()?;
	watcher.watch(&root.join(source), RecursiveMode::Recursive)?;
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
				if event.need_rescan() || event.paths.is_empty() {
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
			pass(source, as_json, Some(&changes), io::stdout().lock())?;
			changes.clear();
		}
	}
	Ok(130)
}
