use std::collections::BTreeSet;
use std::io::{self, IsTerminal as _, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{LIMIT, MAX_CONTROLS};
use crate::{Result, trace::logs};

const MAX_LOG: u64 = 16 * 1024 * 1024;
const MAX_LINE: usize = 32 * 1024;
const MARKER: &str = "LunarcUI1";
const INVALID: &str =
	"Captura de interfaz incompleta o inválida. Repite la consulta en el cliente y guarda la línea LunarcUI1 completa.";

pub(super) type Rect = [f64; 4];

// A sweep is printed as separate lines so it can travel via Studio Output.
// A log tail or truncated MCP response must not lower its coverage requirement.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Sweep {
	pub id: String,
	pub index: usize,
	pub total: usize,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Capture {
	schema: String,
	#[serde(default)]
	pub example: bool,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub sweep: Option<Sweep>,
	pub label: String,
	pub screen: [u32; 2],
	pub safe: Rect,
	pub controls: Vec<Control>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Control {
	pub path: String,
	pub state: State,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub bounds: Option<Rect>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub clip: Option<Rect>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub scroll: Option<bool>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub button: Option<bool>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub text_fits: Option<bool>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub(super) enum State {
	Visible,
	Missing,
	Ambiguous,
	Hidden,
	Rotated,
	Unsupported,
}

pub(super) fn label(value: &str) -> Result<()> {
	if value.len() > 32
		|| value.trim() != value
		|| !value
			.chars()
			.all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-' | '.'))
	{
		return Err("Usa una etiqueta de hasta 32 bytes con letras, números, espacios, puntos o guiones.".into());
	}
	Ok(())
}

pub(super) fn paths<'a>(items: impl Iterator<Item = &'a str>) -> Result<()> {
	let mut seen = BTreeSet::new();
	for p in items {
		if p.len() > 160
			|| !p.contains('/')
			|| !seen.insert(p)
			|| p.starts_with("PlayerGui/")
			|| p.split('/').any(|s| s.trim() != s || matches!(s, "" | "." | ".."))
			|| p.chars()
				.any(|c| c.is_control() || matches!(c,'\\' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
		{
			return Err("Indica rutas diferentes de hasta 160 bytes desde PlayerGui. Empieza por el nombre del ScreenGui, por ejemplo Rumbo/Bitacora.".into());
		}
	}
	if !(1..=MAX_CONTROLS).contains(&seen.len()) {
		return Err("Elige entre 1 y 12 controles de interfaz.".into());
	}
	Ok(())
}

fn valid(rect: Rect) -> bool {
	rect.iter().all(|v| v.is_finite() && v.abs() <= 16_777_216.0) && rect[2] >= 0.0 && rect[3] >= 0.0
}

// Quantize once, before comparing edges. Multiples of 1/256 px survive
// JSON round-trips and stay well below the half-pixel tolerance.
fn normalize(rect: Rect) -> Rect {
	rect.map(|n| (n * 256.0).round() / 256.0)
}

impl Capture {
	pub fn validate(&mut self) -> Result<()> {
		if let Some(run) = &self.sweep
			&& (!matches!(run.total, 3 | 4)
				|| !(1..=run.total).contains(&run.index)
				|| run.id.len() != 32
				|| !run.id.bytes().all(|ch| ch.is_ascii_hexdigit()))
		{
			return Err(INVALID.into());
		}
		let [w, h] = self.screen;
		if !valid(self.safe) {
			return Err(INVALID.into());
		}
		self.safe = normalize(self.safe);
		let [x, y, sw, sh] = self.safe;
		if self.schema != "lunarc-ui-1"
			|| !(1..=65536).contains(&w)
			|| !(1..=65536).contains(&h)
			|| x < 0.0
			|| y < 0.0
			|| sw <= 0.0
			|| sh <= 0.0
			|| x + sw > f64::from(w) + 0.5
			|| y + sh > f64::from(h) + 0.5
		{
			return Err(INVALID.into());
		}
		if self.label.is_empty() {
			self.label = format!("{w}x{h}");
		}
		label(&self.label)?;
		paths(self.controls.iter().map(|c| c.path.as_str()))?;
		for c in &mut self.controls {
			if c.state == State::Visible {
				if !c.bounds.is_some_and(valid) || !c.clip.is_some_and(valid) || c.scroll.is_none() {
					return Err(INVALID.into());
				}
				c.bounds = c.bounds.map(normalize);
				c.clip = c.clip.map(normalize);
			} else if c.bounds.is_some()
				|| c.clip.is_some()
				|| c.scroll.is_some()
				|| c.button.is_some()
				|| c.text_fits.is_some()
			{
				return Err(INVALID.into());
			}
		}
		Ok(())
	}
}

fn parse(data: &[u8], out: &mut Vec<Capture>) -> Result<()> {
	let before = out.len();
	let mut push = |bytes: &[u8]| -> Result<()> {
		if out.len() >= LIMIT {
			return Err("Selecciona como máximo seis capturas de interfaz.".into());
		}
		if bytes.len() > MAX_LINE {
			return Err(INVALID.into());
		}
		out.push(serde_json::from_slice(bytes).map_err(|_| INVALID)?);
		Ok(())
	};
	if data.trim_ascii_start().starts_with(b"{") {
		return push(data);
	}
	for raw in data.split(|b| *b == b'\n') {
		let s = String::from_utf8_lossy(raw);
		// A literal log prefix can also be part of a control's name. Do
		// not split a line that already starts with the measurement.
		let line = client_line(&s);
		let line = if line.starts_with("LunarcUI") {
			line
		} else if let Some((_, body)) = line.split_once("[FLog::Output]") {
			client_line(body)
		} else {
			continue;
		};
		if let Some(rest) = line.strip_prefix(MARKER) {
			if !rest.starts_with(char::is_whitespace) || matches!(s, std::borrow::Cow::Owned(_)) {
				return Err(INVALID.into());
			}
			push(rest.trim_start().as_bytes())?;
		} else if line.starts_with("LunarcUI") {
			return Err(INVALID.into());
		}
	}
	if out.len() == before {
		return Err("Falta la línea LunarcUI1 en uno de los archivos.".into());
	}
	Ok(())
}

fn client_line(text: &str) -> &str {
	let line = text.trim();
	line.strip_prefix("[Client]").unwrap_or(line).trim_start()
}

pub(super) fn read(files: &[PathBuf], example: bool) -> Result<Vec<Capture>> {
	if example {
		if !files.is_empty() {
			return Err("Usa --example sin registros de Studio.".into());
		}
		let mut out = Vec::new();
		parse(include_bytes!("example.txt"), &mut out)?;
		return Ok(out);
	}
	if !(1..=LIMIT).contains(&files.len()) {
		return Err("Indica de uno a seis registros o capturas JSON.".into());
	}
	let mut remaining = MAX_LOG;
	let mut out = Vec::new();
	for file in files {
		let mut data = Vec::new();
		if file == Path::new("-") {
			if files.len() != 1 || io::stdin().is_terminal() {
				return Err("Para usar -, pasa una tubería como única entrada.".into());
			}
			io::stdin().lock().take(remaining + 1).read_to_end(&mut data)?;
		} else {
			if file.ancestors().any(Path::is_symlink) {
				return Err("Usa registros normales sin enlaces simbólicos.".into());
			}
			logs::open_file(file)?.take(remaining + 1).read_to_end(&mut data)?;
		}
		remaining = remaining
			.checked_sub(data.len() as u64)
			.ok_or("Selecciona registros de hasta 16 MiB en total.")?;
		parse(&data, &mut out)?;
	}
	Ok(out)
}
