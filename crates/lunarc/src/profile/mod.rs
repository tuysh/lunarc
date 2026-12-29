//! Compare observations made by the engine during matching runs in Play.
//! The manager never connects to a game or executes arbitrary profiler dumps.

mod compare;
mod input;
mod probe;
mod view;

use std::io::{self, Write as _};
use std::path::PathBuf;

use serde_json::Value;

use crate::Result;
use compare::{Limits, Report, Samples};

#[derive(Debug, usage_rs::Args)]
pub struct Profile {
	#[usage(subcommand)]
	command: Action,
}

#[derive(Debug, usage_rs::Subcommands)]
enum Action {
	/// Genera una consulta de solo lectura para Play de Studio.
	Probe(probe::Probe),
	/// Compara medidas de dos versiones del mismo recorrido. Usa --example para practicar.
	Diff(Diff),
}

#[derive(Debug, usage_rs::Args)]
struct Diff {
	/// Dos registros en orden base y candidato o uno solo con --base y --candidate.
	#[usage(arg,value_name="REGISTRO",value_hint=usage_rs::ValueHint::FilePath)]
	files: Vec<PathBuf>,
	/// Datos simulados de tres vueltas por versión, sin acceder a Studio.
	#[usage(long)]
	example: bool,
	/// Etiqueta de referencia en un registro común.
	#[usage(long, value_name = "REVISION")]
	base: Option<String>,
	/// Etiqueta que se compara con --base en el registro común.
	#[usage(long, value_name = "REVISION")]
	candidate: Option<String>,
	/// Mínimo de vueltas por revisión, entre 1 y 30.
	#[usage(long, default = "1")]
	min_runs: usize,
	/// Aumento máximo del p95 principal en milisegundos.
	#[usage(long, value_name = "MS")]
	max_regression_ms: Option<String>,
	/// Límite absoluto del p95 de la revisión candidata en milisegundos.
	#[usage(long, value_name = "MS")]
	max_p95_ms: Option<String>,
	/// Límite del p95 de `PhysicsStepTime` en la revisión candidata.
	#[usage(long, value_name = "MS")]
	max_physics_ms: Option<String>,
	/// Carpeta nueva para profile.json y Comparar.html.
	#[usage(long,short='o',value_name="CARPETA",value_hint=usage_rs::ValueHint::DirPath)]
	output: Option<PathBuf>,
	/// Imprime el informe en JSON con tiempos en microsegundos.
	#[usage(long)]
	json: bool,
}

fn micros(text: &str) -> Result<u32> {
	const BAD: &str = "Usa milisegundos entre 0 y 60000, con un punto y hasta tres decimales.";
	let (ms, fraction) = text.split_once('.').unwrap_or((text, "0"));
	if ms.is_empty()
		|| fraction.is_empty()
		|| fraction.len() > 3
		|| !ms.bytes().chain(fraction.bytes()).all(|b| b.is_ascii_digit())
	{
		return Err(BAD.into());
	}
	let number = format!("{ms}{fraction:0<3}").parse::<u32>().map_err(|_| BAD)?;
	if number > input::MAX_US {
		return Err(BAD.into());
	}
	Ok(number)
}

impl Diff {
	fn analyze(self) -> Result<Report> {
		let limits = Limits {
			min_runs: self.min_runs,
			max_regression_us: self.max_regression_ms.as_deref().map(micros).transpose()?,
			max_p95_us: self.max_p95_ms.as_deref().map(micros).transpose()?,
			max_physics_us: self.max_physics_ms.as_deref().map(micros).transpose()?,
		};
		if !(1..=input::MAX_RUNS).contains(&limits.min_runs) {
			return Err("Usa --min-runs entre 1 y 30.".into());
		}
		let labels = match (self.base, self.candidate) {
			(Some(a), Some(b)) => Some([a, b]),
			(None, None) => None,
			_ => return Err("Usa --base y --candidate juntos.".into()),
		};
		let samples = if self.example {
			if labels.is_some() || !self.files.is_empty() {
				return Err("Usa --example sin registros ni etiquetas.".into());
			}
			Samples::demo()?
		} else {
			input::read(&self.files, labels)?
		};
		samples.report(limits, self.example)
	}
}

impl Profile {
	pub fn run(self) -> Result<u8> {
		match self.command {
			Action::Probe(p) => p.run(),
			Action::Diff(mut d) => {
				let output = d.output.take();
				let json = d.json;
				let report = d.analyze()?;
				if let Some(path) = output {
					view::save(&path, &report)?;
				}
				let mut out = io::stdout().lock();
				if json {
					serde_json::to_writer(&mut out, &report)?;
					writeln!(out)?;
				} else {
					let c = &report.samples.conditions;
					writeln!(
						out,
						"{} · {} · {} · {} → {}",
						c.scene, c.setup, c.side, report.samples.base.build, report.samples.candidate.build
					)?;
					let (header, rows) = view::summary(&report);
					writeln!(out, "{header}")?;
					for row in rows {
						writeln!(out, "  {row}")?;
					}
				}
				Ok(u8::from(!report.ok))
			}
		}
	}
}

/// Recompute all decisions and summarize only numbers and fixed vocabulary.
/// Even project labels, run identifiers and build names stay out of prompts.
pub fn describe(data: &Value) -> Result<(String, Vec<String>)> {
	Ok(view::summary(&compare::validate(data)?))
}
