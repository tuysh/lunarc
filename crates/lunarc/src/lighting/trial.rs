//! A local script for one explicit experiment. The MCP service has no
//! route to create or execute trials.
use crate::{Result, stage};
use std::io::{self, Write as _};
use std::path::PathBuf;

#[derive(Debug, usage_rs::Args)]
pub(super) struct Trial {
	/// Un solo factor. `reflection` exige seleccionar una pieza en el cliente.
	#[usage(
		arg,
		choices("exposure", "sun", "bloom", "correction", "rays", "glare", "reflection")
	)]
	mode: String,
	/// Tiempo del ensayo en segundos de simulación, de 3 a 30.
	#[usage(long, default = "8")]
	seconds: u8,
	/// Crea un .luau nuevo. Sin esta opción se muestra el código para revisarlo.
	#[usage(long,short='o',value_name="ARCHIVO",value_hint=usage_rs::ValueHint::FilePath)]
	output: Option<PathBuf>,
}

pub(super) const MODES: [&str; 7] = ["exposure", "sun", "bloom", "correction", "rays", "glare", "reflection"];

pub(super) fn source(mode: &str, seconds: u8) -> Result<String> {
	if !(3..=30).contains(&seconds) || !MODES.contains(&mode) {
		return Err("Elige un solo ensayo de luz y una duración entre 3 y 30 segundos.".into());
	}
	Ok(include_str!("trial.luau")
		.replace("__MODE__", mode)
		.replace("__SECONDS__", &seconds.to_string()))
}

impl Trial {
	pub(super) fn run(&self) -> Result<u8> {
		let code = source(&self.mode, self.seconds)?;
		if let Some(path) = &self.output {
			stage::save(path, code.as_bytes(), "luau")?;
		} else {
			io::stdout().write_all(code.as_bytes())?;
		}
		Ok(0)
	}
}
