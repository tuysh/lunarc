//! A Lunarc map may contain the same meshes twice: a combined GLB and one
//! GLB per zone. Require an explicit choice, and check the chosen artifacts
//! against their delivery manifest. Never open paths supplied by that manifest.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::super::local::{self, Artifact};
use crate::Result;

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Mode {
	Combined,
	Zones,
	Both,
}

#[derive(Deserialize)]
struct Entry {
	path: String,
	bytes: usize,
	sha256: String,
}

#[derive(Deserialize)]
struct Manifest {
	action: String,
	ok: bool,
	#[serde(rename = "schemaVersion")]
	schema: u32,
	artifacts: Vec<Entry>,
}

#[derive(Serialize)]
pub(super) struct Map {
	path: String,
	mode: Mode,
	selected: usize,
	excluded: usize,
}

#[derive(Default)]
pub(super) struct Deliveries {
	pub maps: Vec<Map>,
	include: BTreeMap<PathBuf, Entry>,
	exclude: BTreeSet<PathBuf>,
}

fn zone(path: &Path) -> bool {
	path.file_name()
		.and_then(|s| s.to_str())
		.and_then(|s| s.strip_prefix('Z'))
		.and_then(|s| s.strip_suffix(".glb"))
		.is_some_and(|n| n.len() >= 3 && n.bytes().all(|v| v.is_ascii_digit()))
		&& path.parent().and_then(Path::file_name).is_some_and(|s| s == "zonas")
}

fn parent(path: &Path) -> Option<&Path> {
	if path.file_name().is_some_and(|s| s == "Mapa.glb") {
		path.parent()
	} else if zone(path) {
		path.parent()?.parent()
	} else {
		None
	}
}

impl Deliveries {
	pub fn read(root: &Path, files: &[PathBuf], mode: Option<Mode>) -> Result<Self> {
		let mut sets = BTreeMap::<&Path, BTreeSet<&Path>>::new();
		for file in files {
			if let Some(folder) = parent(file).filter(|p| p.starts_with(root)) {
				sets.entry(folder).or_default().insert(file);
			}
		}
		let mut result = Self::default();
		for (folder, models) in sets {
			let path = folder.join("map.json");
			if files.binary_search(&path).is_err() {
				if models.len() > 1 && models.contains(folder.join("Mapa.glb").as_path()) {
					return Err(
						"Se encontraron Mapa.glb y sus zonas. Incluye map.json o elige una sola representación.".into(),
					);
				}
				continue;
			}
			let data = local::read(&path, 16 * 1024 * 1024)?;
			let manifest: Manifest = serde_json::from_slice(&data)
				.map_err(|_| format!("Revisa {}. Se esperaba un mapa de Lunarc.", path.display()))?;
			if manifest.action != "map" || !manifest.ok || manifest.schema != 1 {
				return Err(format!("Comprueba la entrega de {} con lunarc model verify.", path.display()).into());
			}
			let relative = path.strip_prefix(root)?.to_string_lossy().replace('\\', "/");
			result.choose(folder, relative, &models, manifest.artifacts, mode)?;
		}
		if result.maps.is_empty() && mode.is_some() {
			return Err("assets.map_mode necesita una entrega con map.json. Revisa assets.directory.".into());
		}
		Ok(result)
	}

	fn choose(
		&mut self,
		folder: &Path,
		path: String,
		files: &BTreeSet<&Path>,
		entries: Vec<Entry>,
		mode: Option<Mode>,
	) -> Result<()> {
		let mut assets = BTreeMap::new();
		for entry in entries {
			let name = Path::new(&entry.path);
			if name == Path::new("Mapa.glb") || (zone(name) && name.components().count() == 2) {
				let local = folder.join(name);
				if assets.insert(local, entry).is_some() {
					return Err(format!("Referencia de mapa duplicada en {path}.").into());
				}
			}
		}
		if files.iter().any(|p| !assets.contains_key(*p)) {
			return Err(format!("Hay GLB de mapa que no figuran en {path}. Verifica la entrega.").into());
		}
		let combined = assets.contains_key(&folder.join("Mapa.glb"));
		let zones = assets.keys().any(|p| zone(p));
		let choice = match (mode, combined, zones) {
			(Some(Mode::Both), true, true) => Mode::Both,
			(None, true, false) | (Some(Mode::Combined), true, _) => Mode::Combined,
			(None, false, true) | (Some(Mode::Zones), _, true) => Mode::Zones,
			(None, true, true) => return Err(format!("{path} contiene el mapa completo y sus zonas. Elige map_mode = \"combined\" o \"zones\" en [assets] para evitar subir las mismas mallas dos veces.").into()),
			_ => return Err(format!("La representación elegida no está disponible en {path}.").into()),
		};
		let total = assets.len();
		let mut selected = 0;
		for (file, entry) in assets {
			let skip = match choice {
				Mode::Combined => zone(&file),
				Mode::Zones => !zone(&file),
				Mode::Both => false,
			};
			if skip {
				self.exclude.insert(file);
			} else {
				if !files.contains(file.as_path()) {
					return Err(format!("Falta {} en la entrega {path}.", entry.path).into());
				}
				self.include.insert(file, entry);
				selected += 1;
			}
		}
		self.maps.push(Map {
			path,
			mode: choice,
			selected,
			excluded: total - selected,
		});
		Ok(())
	}

	pub fn excluded(&self, path: &Path) -> bool {
		self.exclude.contains(path)
	}

	pub fn check(&self, file: &Artifact) -> Result<()> {
		if let Some(expected) = self.include.get(&file.path)
			&& (file.bytes != expected.bytes || file.sha256 != expected.sha256)
		{
			return Err(format!(
				"{} difiere de map.json. Vuelve a exportar o revisa la entrega con lunarc model verify.",
				file.path.display()
			)
			.into());
		}
		Ok(())
	}
}
