//! A command-bar probe never changes Lighting or object properties. Carry
//! a bounded payload in numbered lines to detect truncated or mixed output.
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{INVALID, audit};
use crate::{Result, cloud, stage};

const MARKER: &[u8] = b"LUNARC_LIGHT_1 ";
const CHUNK: usize = 480;
const INCOMPLETE: &str =
	"Falta una parte de la última consulta de iluminación. Repite lighting probe y guarda todas sus líneas.";

#[derive(Debug, usage_rs::Args)]
pub(super) struct Probe {
	/// Solo mide materiales de la selección del Explorador. Conserva los efectos globales.
	#[usage(long)]
	selection: bool,
	/// Devuelve los datos a `execute_luau` en lugar de imprimirlos en Output.
	#[usage(long = "return")]
	return_result: bool,
	/// Crea un archivo .luau. Sin esta opción se muestra el código.
	#[usage(long,short='o',value_name="ARCHIVO",value_hint=usage_rs::ValueHint::FilePath)]
	output: Option<PathBuf>,
}

pub(super) fn source(selection: bool, return_result: bool) -> String {
	let selected = if selection {
		r#"game:GetService("Selection"):Get()"#
	} else {
		"nil"
	};
	let output = if return_result {
		r#"return table.concat(lines, "\n")"#
	} else {
		"for _,line in lines do print(line) end"
	};
	format!("{}\n{}", audit::SAMPLE, include_str!("studio.luau"))
		.replace("__SELECTION__", selected)
		.replace("__OUTPUT__", output)
		.replace("__CHUNK__", &CHUNK.to_string())
}

impl Probe {
	pub(super) fn run(&self) -> Result<u8> {
		let code = source(self.selection, self.return_result);
		if let Some(path) = &self.output {
			stage::save(path, code.as_bytes(), "luau")?;
		} else {
			io::stdout().write_all(code.as_bytes())?;
		}
		Ok(0)
	}
}

fn decode(line: &[u8]) -> Result<(&str, usize, usize, &str)> {
	let text = std::str::from_utf8(&line[..line.len().min(CHUNK + 100)]).map_err(|_| INVALID)?;
	let (prefix, _) = text.split_once(" !").ok_or(INCOMPLETE)?;
	let (key, rest) = prefix.split_once(' ').ok_or(INVALID)?;
	let (numbers, data) = rest.split_once(' ').ok_or(INVALID)?;
	let (part, count) = numbers.split_once('/').ok_or(INVALID)?;
	let i: usize = part.parse().map_err(|_| INVALID)?;
	let n: usize = count.parse().map_err(|_| INVALID)?;
	if !(1..=12).contains(&n)
		|| !(1..=n).contains(&i)
		|| !(1..=64).contains(&key.len())
		|| !key.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-')
		|| !(1..=CHUNK).contains(&data.len())
		|| (i < n && data.len() != CHUNK)
		|| !data.is_ascii()
	{
		return Err(INVALID.into());
	}
	Ok((key, i, n, data))
}

pub(super) fn log(path: &Path) -> Result<Value> {
	let bytes = cloud::local::read_bound(&std::path::absolute(path)?, 32 * 1024 * 1024)?;
	let mut expected = None;
	let mut output = String::new();
	// Work backwards, ignoring unrelated log noise. Never silently fall back
	// to an older capture when the last one is incomplete.
	for line in bytes.rsplit(|b| *b == b'\n') {
		let Some(start) = line.windows(MARKER.len()).rposition(|w| w == MARKER) else {
			continue;
		};
		let (id, i, total, part) = decode(&line[start + MARKER.len()..])?;
		if expected.unwrap_or((id, total, total)) != (id, i, total) {
			return Err(INCOMPLETE.into());
		}
		output.insert_str(0, part);
		if i == 1 {
			return audit::report(output.as_bytes(), true);
		}
		expected = Some((id, i - 1, total));
	}
	Err(INCOMPLETE.into())
}
