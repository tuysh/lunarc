//! One local preflight. Never pass the user's place destinations to Rojo.

use std::env;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::json;

use crate::inputs::{Inputs, RojoTask};
use crate::manifest::{Config, Language, ProjectDir};
use crate::runner::{self, Outcome};
use crate::{INTERRUPTED, Result, analyze, compiler_path, luau};

#[derive(Debug, usage_rs::Args)]
pub struct Verify {
	#[usage(flatten)]
	project: ProjectDir,
	/// Omite las pruebas de Lune. Por defecto se exige al menos una prueba.
	#[usage(long)]
	skip_tests: bool,
	/// Tiempo máximo por prueba en segundos. Usa 0 para desactivarlo.
	#[usage(long, default = "30")]
	timeout: u32,
	/// Límite de bytes de código fuente por lugar, incluidas sus dependencias.
	#[usage(long, value_name = "BYTES")]
	max_bytes: Option<u64>,
	/// Imprime las fases, los códigos de salida y los tiempos en JSON.
	#[usage(long)]
	json: bool,
}

#[derive(Serialize)]
struct Step {
	kind: &'static str,
	target: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	summary: Option<serde_json::Value>,
	#[serde(skip_serializing_if = "Option::is_none")]
	issues: Option<serde_json::Value>,
	#[serde(flatten)]
	result: Outcome,
}

struct Report {
	json: bool,
	steps: Vec<Step>,
}

impl Report {
	fn record(&mut self, kind: &'static str, target: &str, mut result: Outcome) -> Result<u8> {
		let code = result.code;
		if self.json {
			let mut issues = None;
			let summary = if matches!(kind, "inspect" | "contract") && code <= 1 {
				let data: serde_json::Value = serde_json::from_str(&result.output)
					.map_err(|e| format!("Informe de {kind} para {target} inválido. {e}"))?;
				issues = data.get("issues").cloned();
				result.output.clear();
				Some(data["summary"].clone())
			} else {
				None
			};
			self.steps.push(Step {
				kind,
				target: target.into(),
				summary,
				issues,
				result,
			});
		} else {
			let status = match code {
				0 => "OK",
				124 => "TIEMPO AGOTADO",
				130 => "INTERRUMPIDO",
				_ => "ERROR",
			};
			writeln!(io::stdout(), "{status} · {kind} · {target} · {} ms", result.duration_ms)?;
		}
		Ok(code)
	}

	fn command(&mut self, kind: &'static str, target: &str, command: Command, timeout: Option<Duration>) -> Result<u8> {
		let result = runner::execute(command, timeout, self.json)?;
		self.record(kind, target, result)
	}

	fn sources(&mut self, config: &Config) -> Result<u8> {
		if config.project.language == Language::Typescript {
			let mut inputs = Inputs::default();
			let binary = compiler_path();
			let code = self.command("check", config.name(), inputs.check(config, &binary)?, None)?;
			if code != 0 {
				return Ok(code);
			}
			return self.command("compile", config.name(), inputs.compiler(config, &binary)?, None);
		}
		let start = Instant::now();
		let mut buffer = Vec::new();
		let code = luau::pass(config.project.source(), false, None, &mut buffer)?;
		let duration_ms = start.elapsed().as_millis();
		if !self.json {
			io::stdout().write_all(&buffer)?;
		}
		let result = Outcome {
			code,
			duration_ms,
			output: String::from_utf8(buffer)?,
		};
		self.record("check", config.name(), result)?;
		if code != 0 {
			return Ok(code);
		}
		analyze::analyze(config, None, |place, command| {
			self.command("analyze", place, command, None)
		})
	}

	fn tests(&mut self, files: &[PathBuf], timeout: u32) -> Result<u8> {
		let limit = (timeout != 0).then(|| Duration::from_secs(u64::from(timeout)));
		let mut failed = false;
		for file in files {
			let result = runner::test_file(file, None, limit, self.json)?;
			match self.record("test", &file.to_string_lossy(), result)? {
				0 => {}
				130 => return Ok(130),
				_ => failed = true,
			}
		}
		Ok(u8::from(failed))
	}

	fn places(&mut self, config: &Config, max_bytes: Option<u64>, inspector: &Path) -> Result<u8> {
		let dir = tempfile::tempdir()?;
		for place in &config.places {
			let mut inputs = Inputs::default();
			let output = dir
				.path()
				.join("place")
				.with_extension(place.output.extension().ok_or("Falta la extensión del lugar.")?);
			let command = inputs.rojo_task(config, place, RojoTask::Build(&output))?;
			let code = self.command("build", &place.alias, command, None)?;
			if code != 0 {
				return Ok(code);
			}
			let mut inspect = Command::new("lune");
			inspect.arg("run").arg(inspector).arg(&output).arg("--summary");
			if self.json {
				inspect.arg("--json");
			}
			if let Some(limit) = max_bytes {
				inspect.arg("--max-bytes").arg(limit.to_string());
			}
			let code = self.command("inspect", &place.alias, inspect, None)?;
			if code != 0 {
				return Ok(code);
			}
			if config.contract.applies(&place.alias) {
				let (command, _rules) = config.contract.command(&place.alias, &output, self.json)?;
				let code = self.command("contract", &place.alias, command, None)?;
				if code != 0 {
					return Ok(code);
				}
			}
			std::fs::remove_file(output)?;
		}
		Ok(0)
	}
}

impl Verify {
	fn verify(&self, report: &mut Report) -> Result<u8> {
		env::set_current_dir(self.project.root()?)?;
		ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::Relaxed))?;
		if self.max_bytes.is_some_and(|n| n > 9_007_199_254_740_991) {
			return Err("Indica un límite entre 0 y 9007199254740991 bytes.".into());
		}
		let config = Config::load()?;
		if config.places.is_empty() {
			return Err("Define al menos un mapa de Rojo para verificar el juego.".into());
		}
		let inspector = crate::contract::script("inspect.luau")?;
		let files = if self.skip_tests {
			Vec::new()
		} else {
			runner::files(None)?
		};
		let code = report.sources(&config)?;
		if code != 0 {
			return Ok(code);
		}
		let code = report.tests(&files, self.timeout)?;
		if code != 0 {
			return Ok(code);
		}
		report.places(&config, self.max_bytes, &inspector)
	}

	pub fn run(&self) -> Result<u8> {
		let start = Instant::now();
		let mut report = Report {
			json: self.json,
			steps: Vec::new(),
		};
		let result = self.verify(&mut report);
		let elapsed = start.elapsed().as_millis();
		if self.json {
			let code = result.as_ref().copied().unwrap_or(2);
			let value = json!({"ok":code == 0, "code":code, "durationMs":elapsed, "skipTests":self.skip_tests,
				"steps":report.steps, "maxBytes":self.max_bytes, "error":result.err().map(|e| e.to_string())});
			writeln!(io::stdout(), "{value}")?;
			return Ok(code);
		}
		let code = result?;
		let status = if code == 0 {
			"Verificación correcta"
		} else {
			"Verificación fallida"
		};
		let tests = if self.skip_tests { " · sin pruebas" } else { "" };
		writeln!(io::stdout(), "{status}{tests} · {elapsed} ms")?;
		Ok(code)
	}
}
