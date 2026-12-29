//! Summarise only validated local matches. Never copy a console message, thread,
//! timestamp or runtime instance name into the agent's short report.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde_json::Value;

use super::{Digest, INVALID, Result, flag, number, target};

fn position(entry: &Value) -> Result<String> {
	let mut text = format!("{} · ", target(&entry["place"])?);
	let (at, suffix) = if entry["source"].is_null() {
		let reason = match entry["reason"].as_str() {
			Some("missingLine") => "sin línea",
			Some("missingMap") => "sin mapa",
			Some("invalidMap") => "mapa inválido",
			Some("missingSource") => "sin fuente",
			Some("stale") => "fuente modificada",
			Some("unmapped") => "sin traducción",
			Some("light") => "edición ligera",
			_ => return Err(INVALID.into()),
		};
		(&entry["generated"], format!(" ({reason})"))
	} else {
		(&entry["source"], String::new())
	};
	let line = number(&at["line"])?;
	if line == 0 {
		return Err(INVALID.into());
	}
	write!(text, "{}:{line}", target(&at["file"])?)?;
	if !at["column"].is_null() {
		write!(text, ":{}", number(&at["column"])?)?;
	}
	Ok(text + &suffix)
}

pub(super) fn summarize(data: &Value, ok: bool) -> Result<Digest> {
	let events = data["events"].as_array().ok_or(INVALID)?;
	let lines = number(&data["lines"])?;
	let skipped = number(&data["oversized"])?;
	let limited = flag(&data["limited"])?;
	let trimmed = flag(&data["trimmed"])?;
	let mapped = flag(&data["mapping"])?;
	if lines < (events.len() as u64).saturating_add(skipped) || skipped > lines {
		return Err(INVALID.into());
	}
	let mut counts = [0; 3];
	let mut groups = BTreeMap::<(usize, String), usize>::new();
	for event in events {
		let level = match event["level"].as_str() {
			Some("error") => 0,
			Some("warning") => 1,
			Some("info") => 2,
			_ => return Err(INVALID.into()),
		};
		counts[level] += 1;
		if event.get("matches").is_none() {
			continue;
		}
		let matches = event["matches"].as_array().ok_or(INVALID)?;
		if matches.is_empty() {
			let brief = if mapped { "sin coincidencias" } else { "sin mapa local" };
			*groups.entry((level, brief.to_owned())).or_default() += 1;
		}
		for entry in matches {
			let mut text = position(entry)?;
			if matches.len() > 1 {
				text.push_str(" (candidata)");
			}
			*groups.entry((level, text)).or_default() += 1;
		}
	}
	let part = if limited || trimmed || skipped > 0 {
		" parcial"
	} else {
		""
	};
	let [errors, warnings, info] = counts;
	let mut digest = Digest::new(
		"logs",
		ok,
		format!(
			"lectura{part} · líneas={lines} eventos={} error={errors} aviso={warnings} info={info} largas={skipped}",
			events.len()
		),
	);
	for ((level, location), count) in groups {
		let name = ["error", "aviso", "info"][level];
		digest.push(format!("{count}× {name} · {location}"));
	}
	Ok(digest)
}
