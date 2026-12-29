//! Identify the saved map by its root and compare a normalized instance tree.
//! Paths from the saved map are data only. Rojo receives the selected manifest
//! entry, never an input path from .lunarc/sourcemap.json.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::read_local;
use crate::manifest::{Config, Language, Layout, Place};
use crate::sourcemap::{self, Node, OUTPUT};

const LIMIT: u64 = 16 * 1024 * 1024;

// Rojo does not guarantee sibling order. A set would hide duplicate instances,
// and sorted flat paths would lose the parent of identically named siblings.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Shape {
	name: String,
	class: String,
	files: Vec<PathBuf>,
	children: Vec<Self>,
}

impl Shape {
	fn new(mut node: Node) -> Self {
		node.file_paths.sort_unstable();
		let mut children: Vec<_> = node.children.into_iter().map(Self::new).collect();
		children.sort_unstable();
		Self {
			name: node.name,
			class: node.class_name,
			files: node.file_paths,
			children,
		}
	}

	fn scripts(&self) -> usize {
		let script = matches!(self.class.as_str(), "Script" | "LocalScript" | "ModuleScript");
		usize::from(script) + self.children.iter().map(Self::scripts).sum::<usize>()
	}
}

fn identifies(config: &Config, place: &Place, node: &Node) -> bool {
	match &place.layout {
		Layout::Paths(_) => {
			node.name == format!("{}-{}", config.name(), place.alias)
				&& matches!(node.file_paths.as_slice(), [file] if file == Path::new("lunarc.toml"))
		}
		Layout::File(file) => node
			.file_paths
			.iter()
			.any(|path| path == file.strip_prefix(".").unwrap_or(file)),
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
	NotNeeded,
	Current,
	Missing,
	MissingOutput,
	Unreadable,
	Invalid,
	Unknown,
	Ambiguous,
	OtherPlace,
	Unavailable,
	Stale,
}

impl State {
	pub const fn label(self) -> &'static str {
		match self {
			Self::NotNeeded => "el manifiesto no declara lugares",
			Self::Current => "coincide con el árbol de Rojo",
			Self::Missing => "aún no se ha guardado",
			Self::MissingOutput => "falta la salida de TypeScript",
			Self::Unreadable => "enlace, archivo especial, ilegible o mayor de 16 MiB",
			Self::Invalid => "el archivo no es un mapa de Rojo válido",
			Self::Unknown => "la raíz no corresponde a los lugares del manifiesto",
			Self::Ambiguous => "varios lugares usan el mismo proyecto de Rojo, indica --place",
			Self::OtherPlace => "está seleccionado otro lugar",
			Self::Unavailable => "no se pudo comparar con Rojo, revisa las rutas y la instalación",
			Self::Stale => "el árbol cambió, revisa si safe-sync conserva el último estado válido",
		}
	}
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Map<'a> {
	pub state: State,
	pub active_place: Option<&'a str>,
	pub selected_place: Option<&'a str>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub saved_scripts: Option<usize>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub expected_scripts: Option<usize>,
}

impl<'a> Map<'a> {
	pub fn inspect(config: &'a Config, place: Option<&'a Place>) -> Self {
		let mut map = Self {
			state: State::NotNeeded,
			active_place: None,
			selected_place: place.map(|p| p.alias.as_str()),
			saved_scripts: None,
			expected_scripts: None,
		};
		if !config.places.is_empty() {
			map.state = map.check(config, place);
		}
		map
	}

	fn check(&mut self, config: &'a Config, requested: Option<&'a Place>) -> State {
		let missing_output = config.project.language == Language::Typescript && !config.project.mount_root().is_dir();
		let bytes = match read_local(Path::new(OUTPUT), LIMIT) {
			Ok(Some(bytes)) => bytes,
			Ok(None) if missing_output => return State::MissingOutput,
			Ok(None) => return State::Missing,
			Err(()) => return State::Unreadable,
		};
		let Ok(node) = serde_json::from_slice::<Node>(&bytes) else {
			return State::Invalid;
		};
		let mut candidates = config.places.iter().filter(|p| identifies(config, p, &node));
		let Some(first) = candidates.next() else {
			return State::Unknown;
		};
		if candidates.next().is_none() {
			self.active_place = Some(&first.alias);
		} else if requested.is_none() {
			return State::Ambiguous;
		}
		let selected = requested.unwrap_or(first);
		self.selected_place = Some(&selected.alias);
		if !identifies(config, selected, &node) {
			return State::OtherPlace;
		}
		if missing_output {
			return State::MissingOutput;
		}
		let Ok(expected) = sourcemap::inspect(config, selected, LIMIT) else {
			return State::Unavailable;
		};
		let saved = Shape::new(node);
		let current = Shape::new(expected);
		self.saved_scripts = Some(saved.scripts());
		self.expected_scripts = Some(current.scripts());
		if current == saved { State::Current } else { State::Stale }
	}

	pub const fn ok(&self) -> bool {
		matches!(self.state, State::NotNeeded | State::Current)
	}

	pub fn suggestion(&self) -> Option<String> {
		match self.state {
			State::NotNeeded | State::Current => None,
			State::Unreadable | State::Unavailable => Some("lunarc doctor".into()),
			State::MissingOutput => Some("lunarc compile".into()),
			state => Some(self.selected_place.map_or_else(
				|| "lunarc list".into(),
				|name| {
					let write = if matches!(state, State::Missing | State::OtherPlace) {
						" --write"
					} else {
						""
					};
					format!("lunarc sourcemap --place {name}{write}")
				},
			)),
		}
	}
}
