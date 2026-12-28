//! Decode Sloptor's V3 maps. Reject stale snapshots, invalid offsets and non-local sources.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::{Location, Reason, local_file};

type Lookup<T> = Result<T, Reason>;

#[derive(Default)]
pub(super) struct Maps {
	files: HashMap<PathBuf, Lookup<Decoded>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Raw {
	version: u32,
	file: Option<PathBuf>,
	source_root: Option<PathBuf>,
	sources: Vec<PathBuf>,
	sources_content: Option<Vec<Option<String>>>,
	mappings: String,
}

struct Decoded {
	sources: Vec<Lookup<(PathBuf, usize)>>,
	lines: HashMap<u32, Vec<tsrs_sourcemap::Mapping>>,
}

impl Decoded {
	fn source(root: &Path, folder: &Path, path: &Path, snapshot: Option<&String>) -> Lookup<(PathBuf, usize)> {
		let source = local_file(root, &folder.join(path)).ok_or(Reason::MissingSource)?;
		if !matches!(source.extension().and_then(|s| s.to_str()), Some("ts" | "tsx")) {
			return Err(Reason::MissingSource);
		}
		let current = fs::read_to_string(&source).map_err(|_| Reason::MissingSource)?;
		if snapshot.is_some_and(|expected| *expected != current) {
			return Err(Reason::Stale);
		}
		Ok((source, current.lines().count()))
	}

	fn load(root: &Path, file: &Path) -> Lookup<Self> {
		let map = file.with_added_extension("map");
		let path = local_file(root, &map).ok_or(Reason::MissingMap)?;
		let bytes = fs::read(path).map_err(|_| Reason::InvalidMap)?;
		let raw: Raw = serde_json::from_slice(&bytes).map_err(|_| Reason::InvalidMap)?;
		if raw.version != 3 || raw.file.as_ref().is_some_and(|f| f.file_name() != file.file_name()) {
			return Err(Reason::InvalidMap);
		}
		let folder = file
			.parent()
			.ok_or(Reason::InvalidMap)?
			.join(raw.source_root.unwrap_or_default());
		let sources = raw
			.sources
			.iter()
			.enumerate()
			.map(|(i, path)| {
				let content = raw
					.sources_content
					.as_ref()
					.and_then(|items| items.get(i))
					.and_then(Option::as_ref);
				Self::source(root, &folder, path, content)
			})
			.collect();
		let mut lines = HashMap::<u32, Vec<tsrs_sourcemap::Mapping>>::new();
		let mut decoder = tsrs_sourcemap::decode_mappings(&raw.mappings);
		for mapping in decoder.values() {
			lines.entry(mapping.generated_line).or_default().push(mapping);
		}
		if decoder.error().is_some() {
			return Err(Reason::InvalidMap);
		}
		Ok(Self { sources, lines })
	}

	fn lookup(&self, generated: &Location) -> Lookup<Location> {
		// Output usually provides no column. In that case use the first mapped
		// segment of this exact line, never a mapping from a previous line.
		let segments = self.lines.get(&(generated.line - 1)).ok_or(Reason::Unmapped)?;
		let entry = generated
			.column
			.map_or_else(
				|| segments.iter().find(|m| m.is_source_mapping()),
				|column| segments.iter().rev().find(|m| m.generated_character < column),
			)
			.ok_or(Reason::Unmapped)?;
		let index = entry.source_index.get().ok_or(Reason::Unmapped)? as usize;
		let (file, lines) = self.sources.get(index).ok_or(Reason::InvalidMap)?.clone()?;
		let line = entry
			.source_line
			.and_then(|n| n.checked_add(1))
			.ok_or(Reason::InvalidMap)?;
		if line as usize > lines {
			return Err(Reason::InvalidMap);
		}
		let column = entry
			.source_character
			.and_then(|n| n.checked_add(1))
			.ok_or(Reason::InvalidMap)?;
		Ok(Location {
			file,
			line,
			column: Some(column),
		})
	}
}

impl Maps {
	pub(super) fn original(&mut self, root: &Path, generated: &Location) -> Lookup<Location> {
		let decoded = self
			.files
			.entry(generated.file.clone())
			.or_insert_with(|| Decoded::load(root, &generated.file));
		decoded.as_ref().map_err(|reason| *reason)?.lookup(generated)
	}
}
