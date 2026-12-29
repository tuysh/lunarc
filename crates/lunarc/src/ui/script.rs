//! Produce inspectable Luau. These commands never start Studio or send code.
use std::io::{self, Write as _};
use std::path::PathBuf;

use super::{input, write};
use crate::Result;

#[derive(Debug, usage_rs::Args)]
pub(super) struct Output {
	/// Devuelve el resultado de Luau a `execute_luau` en lugar de imprimirlo en Output.
	#[usage(long = "return")]
	return_result: bool,
	/// Archivo .luau nuevo. Sin esta opción se imprime la consulta.
	#[usage(long, short = 'o', value_name = "ARCHIVO", value_hint = usage_rs::ValueHint::FilePath)]
	output: Option<PathBuf>,
}

#[derive(Debug, usage_rs::Args)]
pub(super) struct Probe {
	/// Hasta doce rutas desde `PlayerGui`, por ejemplo Rumbo/Bitacora/Coral.
	#[usage(arg, value_name = "RUTA")]
	paths: Vec<String>,
	/// Etiqueta opcional de la pantalla. Si se omite se usa su tamaño.
	#[usage(long, value_name = "NOMBRE")]
	label: Option<String>,
	#[usage(flatten)]
	target: Output,
}

#[derive(Debug, usage_rs::Args)]
pub(super) struct Sweep {
	/// Hasta doce rutas desde `PlayerGui` en el cliente de Play.
	#[usage(arg, value_name = "RUTA")]
	paths: Vec<String>,
	/// ID del móvil de ui devices. Se mide en vertical y horizontal.
	#[usage(long, value_name = "ID")]
	phone: String,
	/// ID opcional de otro dispositivo para una vista horizontal adicional.
	#[usage(long, value_name = "ID")]
	tablet: Option<String>,
	#[usage(flatten)]
	target: Output,
}

impl Output {
	fn emit(&self, script: &str, contents: &str) -> Result<u8> {
		let action = if self.return_result {
			"return table.concat(lines, \"\\n\")"
		} else {
			"for _, line in lines do print(line) end"
		};
		let code = format!("{script}\n{contents}\n{action}\n");
		match &self.output {
			Some(path) if path.extension().is_some_and(|ext| ext == "luau") => write(path, code.as_bytes())?,
			Some(_) => return Err("Elige un nuevo archivo .luau para la consulta.".into()),
			None => io::stdout().write_all(code.as_bytes())?,
		}
		Ok(0)
	}

	pub(super) fn devices(&self) -> Result<u8> {
		self.emit(
			"assert(game:GetService(\"RunService\"):IsStudio(), \"Ejecuta la consulta en Studio.\")",
			"local ids = game:GetService(\"StudioDeviceSimulatorService\"):GetDeviceListAsync()\n\
			 local lines = {game:GetService(\"HttpService\"):JSONEncode(ids)}",
		)
	}
}

fn measure(paths: &[String]) -> Result<String> {
	input::paths(paths.iter().map(String::as_str))?;
	let quoted = paths
		.iter()
		.map(serde_json::to_string)
		.collect::<std::result::Result<Vec<_>, _>>()?;
	Ok(format!(
		"local paths = {{ {} }}\n{}",
		quoted.join(", "),
		include_str!("probe.luau")
	))
}

impl Probe {
	pub(super) fn emit(&self) -> Result<u8> {
		let label = self.label.as_deref().unwrap_or_default();
		input::label(label)?;
		self.target.emit(
			&measure(&self.paths)?,
			&format!(
				"local label = {}\nlocal lines = {{encode(measure(label))}}",
				serde_json::to_string(label)?
			),
		)
	}
}

fn device(id: &str) -> Result<String> {
	if id.trim() != id
		|| id.is_empty()
		|| id == "default"
		|| id.len() > 160
		|| id
			.chars()
			.any(|c| c.is_control() || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
	{
		return Err("Elige un ID del simulador de Studio con lunarc ui devices.".into());
	}
	Ok(serde_json::to_string(id)?)
}

impl Sweep {
	pub(super) fn emit(&self) -> Result<u8> {
		if self.tablet.as_ref() == Some(&self.phone) {
			return Err("Elige dos dispositivos distintos u omite --tablet.".into());
		}
		let phone = device(&self.phone)?;
		let tablet = self
			.tablet
			.as_deref()
			.map(device)
			.transpose()?
			.unwrap_or_else(|| "nil".to_owned());
		let code = format!(
			"-- Changes the Play client device temporarily. Start with simulation off.\n\
			 local phone = {phone}\nlocal tablet: string? = {tablet}\n{}",
			measure(&self.paths)?
		);
		self.target.emit(&code, include_str!("sweep.luau"))
	}
}
