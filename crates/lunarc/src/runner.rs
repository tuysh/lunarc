//! Local, explicitly requested tests. Every file runs in its own Lune process.

#[cfg(target_os = "linux")]
mod group;
mod watch;

use std::env;
use std::fs::File;
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::json;

use crate::manifest::{Config, Language, ProjectDir};
use crate::{INTERRUPTED, Inputs, Result, luau, run_for};

/// Run bundled Luau only in a private directory with a bounded lifetime.
/// The place itself is data. No project code or user paths enter the script.
pub fn snapshot(stage: &Path, code: &str) -> Result<()> {
	let path = crate::studio::client::launcher()?
		.canonicalize()?
		.with_file_name("target")
		.join("lunarc/bin/lune");
	if !path.is_file() {
		return Err("Falta Lune. Ejecuta lunarc setup.".into());
	}
	std::fs::write(stage.join("solve.luau"), code)?;
	let mut cmd = Command::new(path);
	cmd.args(["run", "solve.luau"])
		.env_clear()
		.current_dir(stage)
		.stdin(Stdio::null())
		.stdout(Stdio::null())
		.stderr(Stdio::null());
	if review(cmd, Duration::from_secs(25))? != 0 {
		return Err("Lune no pudo leer o verificar la escena. Comprueba la copia del lugar y la instalación.".into());
	}
	Ok(())
}

#[derive(Debug, usage_rs::Args)]
struct Trials {
	/// Expone esta semilla a las pruebas mediante `LUNARC_SEED`.
	#[usage(long, value_name = "N")]
	seed: Option<u32>,
	/// Repite la selección con semillas consecutivas, empezando en --seed o 1.
	#[usage(long, value_name = "VECES")]
	repeat: Option<u32>,
	/// Detiene la ejecución tras el primer fallo.
	#[usage(long)]
	fail_fast: bool,
	/// Muestra los archivos seleccionados sin compilar ni ejecutar el proyecto.
	#[usage(long)]
	list: bool,
	/// Repite las pruebas al guardar fuentes, datos o pruebas. Con --json emite una línea por ejecución.
	#[usage(long, short = 'w', conflicts = "--list")]
	watch: bool,
}

#[derive(Debug, usage_rs::Args)]
pub struct Tests {
	#[usage(flatten)]
	project: ProjectDir,
	/// Selecciona solo archivos cuya ruta contiene este texto.
	#[usage(long, short = 'f', value_name = "TEXTO")]
	filter: Option<String>,
	#[usage(flatten)]
	trials: Trials,
	/// Usa el Luau ya generado por una sesión activa de dev.
	#[usage(long)]
	no_compile: bool,
	/// Tiempo máximo por archivo en segundos. Usa 0 para desactivarlo.
	#[usage(long, default = "30")]
	timeout: u32,
	/// Resume los resultados para CI, con la salida de cada prueba.
	#[usage(long)]
	json: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
	pub code: u8,
	pub duration_ms: u128,
	pub output: String,
}

pub fn execute(command: Command, timeout: Option<Duration>, capture: bool) -> Result<Outcome> {
	collect(command, capture, |cmd| run_for(&mut [cmd], false, timeout))
}

// Agent diagnostics require separate stdin, JSON stdout and private stderr.
pub fn review(command: Command, limit: Duration) -> Result<u8> {
	#[cfg(target_os = "linux")]
	{
		group::run(command, Some(limit), &AtomicBool::new(false))
	}
	#[cfg(not(target_os = "linux"))]
	{
		run_for(&mut [command], false, Some(limit))
	}
}

fn collect(mut command: Command, capture: bool, run: impl FnOnce(Command) -> Result<u8>) -> Result<Outcome> {
	let log = if capture {
		let file = tempfile::tempfile()?;
		command.stdout(file.try_clone()?).stderr(file.try_clone()?);
		Some(file)
	} else {
		None
	};
	command.stdin(Stdio::null());
	let start = Instant::now();
	let code = run(command)?;
	let duration_ms = start.elapsed().as_millis();
	let output = log.map_or_else(|| Ok(String::new()), read_output)?;
	Ok(Outcome {
		code,
		duration_ms,
		output,
	})
}

fn read_output(mut file: File) -> io::Result<String> {
	// Keep one noisy test from filling the aggregate report in memory.
	const MAX: u64 = 64 * 1024;
	let mut bytes = Vec::new();
	file.rewind()?;
	file.take(MAX + 1).read_to_end(&mut bytes)?;
	if bytes.len() as u64 > MAX {
		bytes.pop();
		bytes.extend_from_slice(b"\n[...]");
	}
	Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub fn files(filter: Option<&str>) -> Result<Vec<PathBuf>> {
	files_in(Path::new("tests"), filter)
}

pub fn files_in(root: &Path, filter: Option<&str>) -> Result<Vec<PathBuf>> {
	if !root.is_dir() {
		return Err("No hay carpeta tests. Crea tests/ejemplo.test.luau para empezar.".into());
	}
	let mut files = luau::scripts(root)?;
	files.retain(|path| {
		let name = path.to_string_lossy();
		(name.ends_with(".test.luau") || name.ends_with(".test.lua")) && filter.is_none_or(|text| name.contains(text))
	});
	if files.is_empty() {
		return Err("No se encontraron pruebas. Comprueba --filter y los archivos tests/*.test.luau.".into());
	}
	Ok(files)
}

pub fn test_file(path: &Path, seed: Option<u32>, limit: Option<Duration>, capture: bool) -> Result<Outcome> {
	test_file_in(Path::new("."), path, seed, limit, capture, &INTERRUPTED)
}

pub fn test_file_in(
	root: &Path,
	path: &Path,
	seed: Option<u32>,
	limit: Option<Duration>,
	capture: bool,
	cancelled: &AtomicBool,
) -> Result<Outcome> {
	let mut command = Command::new("lune");
	command.current_dir(root).arg("run").arg(path);
	if root.is_absolute() {
		command.env("PWD", root);
	}
	if let Some(value) = seed {
		command.env("LUNARC_SEED", value.to_string());
	}
	#[cfg(target_os = "linux")]
	{
		collect(command, capture, |cmd| group::run(cmd, limit, cancelled))
	}
	#[cfg(not(target_os = "linux"))]
	{
		if cancelled.load(Ordering::Relaxed) {
			return Ok(Outcome {
				code: 130,
				duration_ms: 0,
				output: String::new(),
			});
		}
		execute(command, limit, capture)
	}
}

impl Tests {
	pub fn run(&self) -> Result<u8> {
		env::set_current_dir(self.project.root()?)?;
		let count = self.trials.repeat.unwrap_or(1);
		let first = self.trials.seed.or_else(|| self.trials.repeat.map(|_| 1));
		if count == 0 || first.is_some_and(|seed| seed.checked_add(count - 1).is_none()) {
			return Err("Usa --repeat mayor que cero y semillas entre 0 y 4294967295.".into());
		}
		if self.trials.watch {
			ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::Relaxed))?;
			return self.watch(count, first);
		}
		let files = files(self.filter.as_deref())?;
		if self.trials.list {
			if self.json {
				writeln!(io::stdout(), "{}", json!({"files":files, "repeat":count, "seed":first}))?;
			} else {
				for file in files {
					writeln!(io::stdout(), "{}", file.display())?;
				}
			}
			return Ok(0);
		}

		ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::Relaxed))?;
		self.run_once(&Config::load()?, &files, count, first)
	}

	fn run_once(&self, config: &Config, files: &[PathBuf], count: u32, first: Option<u32>) -> Result<u8> {
		if config.project.language == Language::Typescript && !self.no_compile {
			let mut inputs = Inputs::default();
			let compiler = inputs.compiler(config, &crate::compiler_path())?;
			let result = execute(compiler, None, self.json)?;
			if result.code != 0 {
				if self.json {
					writeln!(io::stdout(), "{}", json!({"ok":false, "compiler":result, "tests":[]}))?;
				}
				return Ok(result.code);
			}
		}
		self.run_files(files, count, first)
	}

	fn run_files(&self, files: &[PathBuf], count: u32, first: Option<u32>) -> Result<u8> {
		let mut passed = 0u64;
		let mut failed = 0u64;
		// Spool JSON instead of retaining every trial's output in memory.
		let mut tests = self.json.then(tempfile::tempfile).transpose()?;
		let timeout = (self.timeout != 0).then(|| Duration::from_secs(u64::from(self.timeout)));
		'trials: for trial in 0..count {
			let seed = first.map(|n| n + trial);
			for path in files {
				let result = test_file(path, seed, timeout, self.json)?;
				if INTERRUPTED.load(Ordering::Relaxed) {
					return Ok(130);
				}
				let ok = result.code == 0;
				if let Some(log) = &mut tests {
					if passed + failed > 0 {
						log.write_all(b",")?;
					}
					serde_json::to_writer(
						log,
						&json!({
							"file":path, "ok":ok, "result":result, "seed":seed, "iteration":trial+1
						}),
					)?;
				} else {
					let status = match result.code {
						0 => "OK",
						124 => "TIEMPO AGOTADO",
						_ => "ERROR",
					};
					let suffix = seed.map_or_else(String::new, |n| format!(" · semilla {n}"));
					writeln!(
						io::stdout(),
						"{status} · {} · {} ms{suffix}",
						path.display(),
						result.duration_ms
					)?;
					if !ok && let Some(n) = seed {
						writeln!(
							io::stderr(),
							"Para reproducir la semilla ejecuta lunarc test --seed {n}"
						)?;
					}
				}
				if ok {
					passed += 1;
				} else {
					failed += 1;
					if self.trials.fail_fast {
						break 'trials;
					}
				}
			}
		}
		if let Some(mut log) = tests {
			let planned = u64::try_from(files.len())? * u64::from(count);
			let stopped = passed + failed < planned;
			let mut out = io::stdout().lock();
			write!(
				out,
				r#"{{"ok":{},"passed":{passed},"failed":{failed},"stoppedEarly":{stopped},"tests":["#,
				failed == 0
			)?;
			log.rewind()?;
			io::copy(&mut log, &mut out)?;
			writeln!(out, "]}}")?;
		} else {
			let good = crate::cli::count(passed, "correcta", "correctas");
			let bad = crate::cli::count(failed, "fallida", "fallidas");
			writeln!(io::stdout(), "Pruebas · {good} · {bad}")?;
		}
		Ok(u8::from(failed != 0))
	}
}
