//! Small agent inputs from existing evidence. Never start tools or traverse source directories.

mod reports;

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::manifest::{FILE, ProjectDir};
use crate::{Config, Language, Layout, Result};

const MAX_INPUT: u64 = 16 * 1024 * 1024;

#[derive(Debug, usage_rs::Args)]
pub struct Context {
	#[usage(flatten)]
	project: ProjectDir,
	/// Resume solo este mapa del manifiesto.
	#[usage(long, value_name = "MAPA", complete = crate::shell::places)]
	place: Option<String>,
	/// Lee un informe JSON de Lunarc en lugar de un proyecto. Usa - para la entrada estándar.
	#[usage(long, value_name = "INFORME", conflicts = "--place", value_hint = usage_rs::ValueHint::FilePath)]
	from: Option<PathBuf>,
	/// Pieza de lighting pbr (P1), control de ui.json (C1), zona (Z002), malla (`Z002_0001`) o marcador (`COL_Suelo`) de map.json.
	#[usage(long, value_name = "ID")]
	focus: Option<String>,
	/// Presupuesto de salida en bytes UTF-8, entre 256 y 65536, incluido el salto final.
	#[usage(long, default = "1600")]
	max_bytes: usize,
	/// Devuelve un objeto JSON compacto, también cuando falle el informe.
	#[usage(long)]
	json: bool,
}

impl Context {
	pub fn run(&self) -> Result<u8> {
		let budget = self.max_bytes;
		if !(256..=65_536).contains(&budget) {
			return Err("Elige --max-bytes entre 256 y 65536.".into());
		}
		let (digest, bytes) = if let Some(file) = self.from.as_deref() {
			if self.project.explicit() {
				return Err("Usa --from sin la carpeta del proyecto.".into());
			}
			let source = if file == Path::new("-") {
				if io::stdin().is_terminal() {
					return Err("Pasa un informe JSON por la entrada estándar o indica un archivo.".into());
				}
				read(io::stdin().lock())?
			} else {
				read_file(file)?
			};
			let data = serde_json::from_slice(&source).map_err(|_| "Se esperaba un único informe JSON de Lunarc.")?;
			let digest = if let Some(id) = &self.focus {
				reports::focus(&data, id)?
			} else {
				reports::summarize(&data)?
			};
			(digest, source.len())
		} else {
			if self.focus.is_some() {
				return Err("Usa --focus con --from y un informe de mapas, interfaz o lighting pbr.".into());
			}
			env::set_current_dir(self.project.root()?)?;
			let source = read_file(Path::new(FILE))?;
			let config = Config::parse(std::str::from_utf8(&source)?)?;
			(project(&config, self.place.as_deref())?, source.len())
		};
		let output = digest.render(bytes, budget, self.json)?;
		io::stdout().write_all(output.as_bytes())?;
		Ok(u8::from(!digest.ok))
	}
}

fn read_file(path: &Path) -> Result<Vec<u8>> {
	if !fs::symlink_metadata(path)?.is_file() {
		return Err("Elige un archivo normal sin enlaces simbólicos.".into());
	}
	read(fs::File::open(path)?)
}

fn read(source: impl Read) -> Result<Vec<u8>> {
	let mut bytes = Vec::new();
	source.take(MAX_INPUT + 1).read_to_end(&mut bytes)?;
	if bytes.len() as u64 > MAX_INPUT {
		return Err("El informe supera los 16 MiB. Limita la selección antes de generar el JSON.".into());
	}
	Ok(bytes)
}

/// These fields are names and relative paths, never messages or raw output.
/// Do not let an untrusted name add terminal escapes, extra lines or bidi overrides.
fn label(value: &str) -> String {
	let mut output = String::new();
	for ch in value.chars() {
		if output.len() + ch.len_utf8() > 76 {
			output.push('…');
			break;
		}
		output.push(
			if ch.is_control() || matches!(ch, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
				' '
			} else {
				ch
			},
		);
	}
	output
}

fn project(config: &Config, selected: Option<&str>) -> Result<Digest> {
	let lang = match config.project.language {
		Language::Luau => "Luau",
		Language::Typescript => "TypeScript",
	};
	let mut digest = Digest::new("project", true, format!("{lang} · mapas={}", config.places.len()));
	if let Some(alias) = selected
		&& !config.places.iter().any(|place| place.alias == alias)
	{
		return Err("Mapa desconocido. Consulta lunarc list.".into());
	}
	digest.push(format!(
		"{} · fuente={}",
		label(config.name()),
		label(&config.project.source().to_string_lossy())
	));
	for place in &config.places {
		if selected.is_some_and(|alias| alias != place.alias) {
			continue;
		}
		let alias = label(&place.alias);
		match &place.layout {
			Layout::File(path) => digest.push(format!("{alias} · Rojo {}", label(&path.to_string_lossy()))),
			Layout::Paths(paths) => {
				for (target, path) in paths {
					digest.push(format!(
						"{alias} · {} → {}",
						label(&path.to_string_lossy()),
						label(target)
					));
				}
			}
		}
	}
	Ok(digest)
}

pub fn agent_project(config: &Config, place: Option<&str>, limit: usize) -> Result<serde_json::Value> {
	let digest = project(config, place)?;
	let mut value: serde_json::Value = serde_json::from_str(&digest.render(0, limit, true)?)?;
	value.as_object_mut().ok_or("Resumen inválido.")?.remove("inputBytes");
	Ok(value)
}

pub fn agent_report(data: &serde_json::Value, focus: Option<&str>, limit: usize) -> Result<serde_json::Value> {
	let digest = match focus {
		Some(id) => reports::focus(data, id)?,
		None => reports::summarize(data)?,
	};
	Ok(serde_json::from_str(&digest.render(
		serde_json::to_vec(data)?.len(),
		limit,
		true,
	)?)?)
}

struct Digest {
	kind: &'static str,
	ok: bool,
	summary: String,
	items: Vec<String>,
	total: usize,
	captured: usize,
}

impl Digest {
	const fn new(kind: &'static str, ok: bool, summary: String) -> Self {
		Self {
			kind,
			ok,
			summary,
			items: Vec::new(),
			total: 0,
			captured: 0,
		}
	}

	fn push(&mut self, text: String) {
		self.total = self.total.saturating_add(1);
		if self.captured < 65_536 {
			self.captured += text.len() + 1;
			self.items.push(text);
		}
	}

	/// Keep a prefix of complete records. Count escaping and the final newline in both formats.
	fn render(&self, bytes: usize, budget: usize, json: bool) -> Result<String> {
		let print = |count: usize| {
			let items = &self.items[..count];
			let omitted = self.total - count;
			if json {
				let data = json!({
					"kind": self.kind, "ok": self.ok, "inputBytes": bytes,
					"summary": self.summary, "items": items, "omitted": omitted,
				});
				return format!("{data}\n");
			}
			let state = if self.ok { "OK" } else { "FALLO" };
			let mut text = format!("{} · {state} · {}\n", self.kind, self.summary);
			for item in items {
				text.push_str(item);
				text.push('\n');
			}
			if omitted > 0 {
				let _ = writeln!(text, "omitted={omitted}");
			}
			text
		};
		let mut high = self.items.len();
		let full = print(high);
		if full.len() <= budget {
			return Ok(full);
		}
		let mut low = 0;
		while high > low + 1 {
			let mid = low.midpoint(high);
			if print(mid).len() <= budget {
				low = mid;
			} else {
				high = mid;
			}
		}
		let result = print(low);
		if result.len() > budget {
			return Err("Presupuesto insuficiente para la cabecera. Aumenta --max-bytes.".into());
		}
		Ok(result)
	}
}
