//! Stateless cursors for a user-selected Studio log. Keep a bounded prefix
//! of the new frames for stack severity, e.g. if Stack Begin preceded a save.

use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::Path;

use serde_json::json;

use super::review::Review;
use super::{Answer, Server, regular};
use crate::trace::logs;
use crate::{Result, context, sha256};

const MAX: u64 = 2 * 1024 * 1024;
const ROWS: usize = 1000;
const HINT: &str = "Comprueba el registro autorizado, el mapa local y las herramientas de Lunarc.";

struct Window {
	data: Vec<u8>,
	next: String,
	reset: bool,
	trimmed: bool,
	partial: bool,
	previous: usize,
	long: usize,
}

fn mark(identity: &str, offset: u64, bytes: &[u8]) -> Result<String> {
	let mut stamp = format!("{identity}:{offset}:").into_bytes();
	stamp.extend_from_slice(&bytes[bytes.len().saturating_sub(128)..]);
	Ok(sha256(&stamp)?[..24].to_owned())
}

fn window(path: &Path, cursor: Option<&str>, scope: &str) -> Result<Window> {
	if !regular(path) {
		return Err(HINT.into());
	}
	let mut file = logs::open_file(path)?;
	let stat = file.metadata()?;
	#[cfg(unix)]
	let identity = {
		use std::os::unix::fs::MetadataExt as _;
		format!("{scope}:{}:{}", stat.dev(), stat.ino())
	};
	#[cfg(not(unix))]
	let identity = format!("{scope}:{:?}", stat.created().ok());
	let mut offset = stat.len().saturating_sub(MAX);
	file.seek(SeekFrom::Start(offset))?;
	let mut data = Vec::new();
	file.take(stat.len() - offset).read_to_end(&mut data)?;
	if data.len() as u64 != stat.len() - offset {
		return Err(HINT.into());
	}
	let end = data.iter().rposition(|b| *b == b'\n').map_or(0, |n| n + 1);
	let partial = end != data.len();
	data.truncate(end);
	let first = match data.iter().enumerate().rev().filter(|(_, b)| **b == b'\n').nth(ROWS) {
		Some((n, _)) => n + 1,
		None if offset > 0 => data.iter().position(|b| *b == b'\n').map_or(0, |n| n + 1),
		None => 0,
	};
	data.drain(..first);
	offset += first as u64;
	let mut found = match cursor {
		None => true,
		Some(id) => offset == 0 && id == mark(&identity, 0, &[])?,
	};
	let mut previous = 0;
	let mut long = 0;
	let mut n = 0;
	for (index, row) in data.split_inclusive(|&b| b == b'\n').enumerate() {
		n += row.len();
		long += usize::from(row.len() > 64 * 1024 + 1);
		if !found
			&& let Some(id) = cursor
			&& id == mark(&identity, offset + n as u64, &data[..n])?
		{
			previous = index + 1;
			long = 0;
			found = true;
		}
	}
	let next = mark(&identity, offset + data.len() as u64, &data)?;
	Ok(Window {
		data,
		next,
		reset: !found,
		trimmed: offset > 0 && previous == 0,
		partial,
		previous,
		long,
	})
}

impl Server {
	pub(super) fn logs(&self, path: &Path, place: Option<&str>, level: &str, cursor: Option<&str>) -> Answer {
		if cursor.is_some_and(|s| s.len() != 24 || !s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
		{
			return Err("Usa el nextCursor de una consulta anterior o empieza sin cursor.");
		}
		let window = window(path, cursor, &format!("{}:{level}", place.unwrap_or_default())).map_err(|_| HINT)?;
		let mut data = self
			.run(Review::Logs {
				level,
				place,
				bytes: &window.data,
			})
			.map_err(|_| HINT)?;
		if data["kind"] != "logs" {
			return Err(HINT);
		}
		data["lines"] = json!(
			data["lines"]
				.as_u64()
				.ok_or(HINT)?
				.saturating_sub(window.previous as u64)
		);
		data["oversized"] = json!(window.long);
		data["trimmed"] = json!(window.trimmed || window.reset);
		let events = data["events"].as_array_mut().ok_or(HINT)?;
		events.retain(|e| e["row"].as_u64().is_some_and(|n| n > window.previous as u64));
		let count = events.len();
		let mut result = context::agent_report(&data, None, self.budget).map_err(|_| HINT)?;
		result["frames"] = json!(count);
		result["nextCursor"] = json!(window.next);
		result["reset"] = json!(window.reset);
		result["incompleteLine"] = json!(window.partial);
		result["scope"] = json!("Solo trazas con ubicación. La ausencia de trazas no confirma que el juego arrancó.");
		Ok(result)
	}
}
