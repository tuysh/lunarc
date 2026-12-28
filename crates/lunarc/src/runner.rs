//! Local, explicitly requested tests. Every file runs in its own Lune process.

use std::env;
use std::fs::File;
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::json;

use crate::manifest::{Config, Language, ProjectDir};
use crate::{INTERRUPTED, Inputs, Result, luau, run_for};

#[derive(Debug, usage_rs::Args)]
pub struct Tests {
	#[usage(flatten)]
	project: ProjectDir,
	/// Selecciona solo archivos cuya ruta contiene este texto.
	#[usage(long, short = 'f', value_name = "TEXTO")]
	filter: Option<String>,
	/// Muestra los archivos seleccionados sin compilar ni ejecutar el proyecto.
	#[usage(long)]
	list: bool,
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
struct Outcome {
	code: u8,
	duration_ms: u128,
	output: String,
}

fn execute(mut command: Command, timeout: Option<Duration>, capture: bool) -> Result<Outcome> {
	let log = if capture {
		let file = tempfile::tempfile()?;
		command.stdout(file.try_clone()?).stderr(file.try_clone()?);
		Some(file)
	} else {
		None
	};
	command.stdin(Stdio::null());
	let start = Instant::now();
	let code = run_for(&mut [command], false, timeout)?;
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

impl Tests {
	fn files(&self) -> Result<Vec<PathBuf>> {
		let root = Path::new("tests");
		if !root.is_dir() {
			return Err("No hay carpeta tests. Crea tests/ejemplo.test.luau para empezar.".into());
		}
		let mut files = luau::scripts(root)?;
		files.retain(|path| {
			let name = path.to_string_lossy();
			(name.ends_with(".test.luau") || name.ends_with(".test.lua"))
				&& self.filter.as_deref().is_none_or(|filter| name.contains(filter))
		});
		if files.is_empty() {
			return Err("No se encontraron pruebas. Comprueba --filter y los archivos tests/*.test.luau.".into());
		}
		Ok(files)
	}

	pub fn run(&self) -> Result<u8> {
		env::set_current_dir(self.project.root()?)?;
		let files = self.files()?;
		if self.list {
			if self.json {
				writeln!(io::stdout(), "{}", json!({"files":files}))?;
			} else {
				for file in files {
					writeln!(io::stdout(), "{}", file.display())?;
				}
			}
			return Ok(0);
		}

		ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::Relaxed))?;
		let config = Config::load()?;
		if config.project.language == Language::Typescript && !self.no_compile {
			let binary = env::var_os("LUNARC_BIN").unwrap_or_else(|| "sloptor".into());
			let mut inputs = Inputs::default();
			let compiler = inputs.compiler(&config, Path::new(&binary))?;
			let result = execute(compiler, None, self.json)?;
			if result.code != 0 {
				if self.json {
					writeln!(io::stdout(), "{}", json!({"ok":false, "compiler":result, "tests":[]}))?;
				}
				return Ok(result.code);
			}
		}
		self.run_files(&files)
	}

	fn run_files(&self, files: &[PathBuf]) -> Result<u8> {
		let mut passed = 0;
		let mut tests = Vec::new();
		let timeout = (self.timeout != 0).then(|| Duration::from_secs(u64::from(self.timeout)));
		for path in files {
			let mut command = Command::new("lune");
			command.arg("run").arg(path);
			let result = execute(command, timeout, self.json)?;
			if INTERRUPTED.load(Ordering::Relaxed) {
				return Ok(130);
			}
			let status = match result.code {
				0 => {
					passed += 1;
					"OK"
				}
				124 => "TIEMPO AGOTADO",
				_ => "ERROR",
			};
			if self.json {
				tests.push(json!({"file":path, "ok":result.code == 0, "result":result}));
			} else {
				writeln!(
					io::stdout(),
					"{status} · {} · {} ms",
					path.display(),
					result.duration_ms
				)?;
			}
		}
		let failed = files.len() - passed;
		if self.json {
			writeln!(
				io::stdout(),
				"{}",
				json!({"ok":failed == 0, "passed":passed, "failed":failed, "tests":tests})
			)?;
		} else {
			writeln!(io::stdout(), "Pruebas · {passed} correctas · {failed} fallidas")?;
		}
		Ok(u8::from(failed != 0))
	}
}
