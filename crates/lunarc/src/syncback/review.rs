//! Three-way review of script edits. Studio changes are compared with the
//! original build first. A local-only change must never become a proposed undo.

mod model;
mod patch;

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::json;

use self::model::{Mounts, Script};
use crate::manifest::{Config, Language, Place};
use crate::{Result, sha256, sourcemap};

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum State {
	Ready,
	AlreadyApplied,
	Conflict,
	Added,
	Removed,
	Ambiguous,
	Properties,
	InvalidSyntax,
	Unmapped,
	UnsupportedText,
}

impl State {
	const fn blocked(self) -> bool {
		!matches!(self, Self::Ready | Self::AlreadyApplied)
	}

	const fn label(self) -> &'static str {
		match self {
			Self::Ready => "Listo",
			Self::AlreadyApplied => "Ya incorporado",
			Self::Conflict => "Conflicto con cambios locales",
			Self::Added => "Script nuevo en Studio",
			Self::Removed => "Script eliminado en Studio",
			Self::Ambiguous => "Ruta de instancia ambigua",
			Self::Properties => "Cambió la clase o el modo de ejecución",
			Self::InvalidSyntax => "Error de sintaxis en Studio",
			Self::Unmapped => "Sin fuente local única y segura",
			Self::UnsupportedText => "Contenido no apto para un parche de texto",
		}
	}
}

#[derive(Serialize)]
struct Change {
	path: Vec<String>,
	file: Option<PathBuf>,
	status: State,
	#[serde(skip)]
	sources: Option<(Vec<u8>, Vec<u8>)>,
}

fn text(value: &str) -> bool {
	!value.chars().any(|c| c.is_control() && !matches!(c, '\t' | '\n'))
}

// Match Rojo's LF form, but only emit a patch if the original line endings
// can be reconstructed exactly. A mixed file needs a manual review.
fn normalize(local: &[u8]) -> Option<(String, bool)> {
	let bytes = std::str::from_utf8(local).ok()?;
	let value = bytes.replace("\r\n", "\n");
	let crlf = bytes.len() != value.len();
	if !text(&value) || crlf && value.replace('\n', "\r\n") != bytes {
		return None;
	}
	Some((value, crlf))
}

fn compare(
	path: &[String],
	old: Option<&Script>,
	new: Option<&Script>,
	mounts: &Mounts,
	source: &Path,
) -> Result<Option<Change>> {
	let mut change = Change {
		path: path.to_vec(),
		file: None,
		status: State::Ambiguous,
		sources: None,
	};
	if old.is_some_and(|script| script.ambiguous) || new.is_some_and(|script| script.ambiguous) {
		return Ok(Some(change));
	}
	let (Some(base), Some(studio)) = (old, new) else {
		change.status = if new.is_some() { State::Added } else { State::Removed };
		return Ok(Some(change));
	};
	if base.classes != studio.classes || base.disabled != studio.disabled || base.run_context != studio.run_context {
		change.status = State::Properties;
		return Ok(Some(change));
	}
	if base.sha256 == studio.sha256 {
		return Ok(None);
	}
	let Some(file) = mounts.resolve(path, &base.classes, source) else {
		change.status = State::Unmapped;
		return Ok(Some(change));
	};
	let local = fs::read(&file)?;
	change.file = Some(file);
	let Some((normalized, crlf)) = normalize(&local) else {
		change.status = State::UnsupportedText;
		return Ok(Some(change));
	};
	let hash = sha256(normalized.as_bytes())?;
	change.status = if hash == studio.sha256 {
		State::AlreadyApplied
	} else if hash != base.sha256 {
		State::Conflict
	} else if !studio.syntax_ok {
		State::InvalidSyntax
	} else if !studio.text {
		State::UnsupportedText
	} else {
		if let Some(value) = &studio.source {
			if !text(value) || sha256(value.as_bytes())? != studio.sha256 {
				return Err("El contenido no coincide con la huella del script guardado.".into());
			}
			let replacement = if crlf {
				value.replace('\n', "\r\n").into_bytes()
			} else {
				value.as_bytes().to_vec()
			};
			change.sources = Some((local, replacement));
		}
		State::Ready
	};
	Ok(Some(change))
}

pub(super) fn run(config: &Config, place: &Place, base: &Path, input: &Path, options: &super::Preview) -> Result<u8> {
	if config.project.language != Language::Luau {
		return Err("La comparación con --base requiere Luau. Para revisar la salida generada de TypeScript, usa syncback sin --base.".into());
	}
	let original = model::load(base, false)?;
	let saved = model::load(input, options.patch)?;
	let tree = sourcemap::read(config, place)?;
	let mounts = Mounts::new(&tree);
	let mut changes = Vec::new();
	let paths = original.keys().chain(saved.keys()).collect::<BTreeSet<_>>();
	let compared = paths.len();
	for path in paths {
		if let Some(change) = compare(
			path,
			original.get(path),
			saved.get(path),
			&mounts,
			config.project.source(),
		)? {
			changes.push(change);
		}
	}
	let ready = changes.iter().filter(|change| change.status == State::Ready).count();
	let blocked = changes.iter().filter(|change| change.status.blocked()).count();
	let applied = changes.len() - ready - blocked;
	if options.json {
		let summary = json!({
			"place":place.alias, "dryRun":true, "scope":"scripts", "compared":compared, "changed":!changes.is_empty(),
			"ready":ready, "alreadyApplied":applied, "blocked":blocked, "changes":changes,
		});
		writeln!(io::stdout(), "{summary}")?;
	} else {
		let mut out: Box<dyn Write> = if options.patch {
			Box::new(io::stderr())
		} else {
			Box::new(io::stdout())
		};
		writeln!(
			out,
			"Revisión de scripts · {} · {compared} rutas · Sin aplicar cambios.",
			place.alias
		)?;
		for change in &changes {
			write!(
				out,
				"{} · {}",
				change.status.label(),
				serde_json::to_string(&change.path)?
			)?;
			if let Some(file) = &change.file {
				write!(out, " → {}", file.display())?;
			}
			writeln!(out)?;
		}
		writeln!(out, "Listos {ready} · Incorporados {applied} · Por revisar {blocked}")?;
	}
	if options.patch {
		if blocked != 0 {
			writeln!(io::stderr(), "Hay cambios por revisar. Se omitió el parche completo.")?;
		} else {
			let code = patch::emit(&changes, config.project.source())?;
			if code != 0 {
				return Ok(code);
			}
		}
	}
	Ok(u8::from(
		blocked != 0 || (options.fail_on_change && !changes.is_empty()),
	))
}
