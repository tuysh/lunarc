//! Emit inspectable, read-only Play code. Tags are deliberately a narrow
//! alphabet and are replaced in a single pass, never interpreted as Luau.
use std::io::{self, Write as _};
use std::path::PathBuf;

use super::input::{BLOCK, tag};
use crate::Result;

#[derive(Debug, usage_rs::Args)]
pub(super) struct Probe {
	/// Contexto de Play. Mide `FrameTime` en el cliente y `HeartbeatTime` en el servidor.
	#[usage(long, choices("client", "server"))]
	side: String,
	/// Recorrido reproducible, por ejemplo Puente.
	#[usage(long, value_name = "RECORRIDO")]
	scene: String,
	/// Mismo identificador para la máquina, calidad y configuración de ambas pruebas.
	#[usage(long, value_name = "EQUIPO")]
	setup: String,
	/// Nombre de revisión, sin datos privados.
	#[usage(long, value_name = "REVISION")]
	build: String,
	/// Muestras de cada vuelta, entre 60 y 3600.
	#[usage(long, default = "300")]
	frames: usize,
	/// Pulsos iniciales sin medir en cada vuelta, de 0 a 1800.
	#[usage(long, default = "60")]
	warmup: usize,
	/// Vueltas seguidas en la misma sesión de Play, de 1 a 9.
	#[usage(long, default = "1")]
	runs: usize,
	/// Devuelve las líneas juntas a `execute_luau` en vez de enviarlas a Output.
	#[usage(long = "return")]
	return_result: bool,
	/// Archivo .luau nuevo. Si lo omites se imprime la consulta.
	#[usage(long,short='o',value_name="ARCHIVO",value_hint=usage_rs::ValueHint::FilePath)]
	output: Option<PathBuf>,
}

impl Probe {
	pub(super) fn run(&self) -> Result<u8> {
		if ![&self.scene, &self.setup, &self.build].iter().all(|s| tag(s)) {
			return Err(
				"Usa etiquetas de 1 a 48 caracteres ASCII con letras, dígitos, puntos, guiones o subrayados.".into(),
			);
		}
		if !(60..=3600).contains(&self.frames) || self.warmup > 1800 || !(1..=9).contains(&self.runs) {
			return Err("Indica 60–3600 muestras, 0–1800 de calentamiento y 1–9 vueltas.".into());
		}
		let result = if self.return_result {
			"return table.concat(lines, \"\\n\")"
		} else {
			"for _, line in lines do print(line) end"
		};
		let source = include_str!("probe.luau")
			.replace("__BLOCK__", &BLOCK.to_string())
			.replace("__FRAMES__", &self.frames.to_string())
			.replace("__WARMUP__", &self.warmup.to_string())
			.replace("__REPETITIONS__", &self.runs.to_string())
			.replace("__SIDE__", &self.side)
			.replace(
				"__LABELS__",
				&format!("\"{}\", \"{}\", \"{}\"", self.scene, self.setup, self.build),
			);
		let code = format!("{source}\n{result}\n");
		if let Some(file) = &self.output {
			if file.extension().is_none_or(|e| e != "luau") || file.ancestors().any(std::path::Path::is_symlink) {
				return Err("Elige un archivo .luau nuevo sin enlaces.".into());
			}
			let mut temp = tempfile::NamedTempFile::new_in(file.parent().ok_or("Falta la carpeta de destino.")?)?;
			temp.write_all(code.as_bytes())?;
			temp.persist_noclobber(file)?;
		} else {
			io::stdout().write_all(code.as_bytes())?;
		}
		Ok(0)
	}
}
