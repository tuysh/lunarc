//! Group local files by content. Keys in generated modules are always relative
//! to the configured directory, independent of the machine or account.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

use super::super::local::{self, Artifact};
use crate::Result;

const MAX_ENTRIES: usize = 4096;
const MAX_DEPTH: usize = 24;
pub(super) const MAX_BYTES: u64 = 20_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub(super) enum Kind {
	Image,
	Audio,
	Model,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Group {
	pub kind: Kind,
	pub file: Artifact,
	pub display_name: String,
	pub keys: Vec<String>,
}

#[derive(Serialize, Default)]
pub(super) struct Catalog {
	pub groups: BTreeMap<String, Group>,
	pub ignored: Vec<String>,
}

fn component_ok(text: &str) -> bool {
	!text.is_empty()
		&& text == text.trim()
		&& !text.starts_with('.')
		&& !text.contains('\\')
		&& !text
			.chars()
			.any(|c| c.is_control() || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
}

pub(super) fn valid_path(path: &Path) -> bool {
	!path.as_os_str().is_empty()
		&& path
			.components()
			.all(|part| matches!(part, Component::Normal(s) if s.to_str().is_some_and(component_ok)))
}

// Only classify standalone files supported by Create Asset. An unsupported
// extension is skipped, but a mislabeled file with a supported suffix fails.
fn format(ext: &str) -> Option<(Kind, &'static str)> {
	Some(match ext {
		"png" => (Kind::Image, "image/png"),
		"jpeg" | "jpg" => (Kind::Image, "image/jpeg"),
		"wav" => (Kind::Audio, "audio/wav"),
		"ogg" => (Kind::Audio, "audio/ogg"),
		"mp3" => (Kind::Audio, "audio/mpeg"),
		"flac" => (Kind::Audio, "audio/flac"),
		"glb" => (Kind::Model, "model/gltf-binary"),
		"fbx" => (Kind::Model, "model/fbx"),
		_ => return None,
	})
}

fn embedded_glb(data: &[u8]) -> bool {
	let Ok(size) = u32::try_from(data.len()) else {
		return false;
	};
	if data.len() < 20
		|| !data.starts_with(b"glTF\x02\0\0\0")
		|| data.get(8..12) != Some(size.to_le_bytes().as_slice())
		|| data.get(16..20) != Some(b"JSON")
	{
		return false;
	}
	let Ok(length) = <[u8; 4]>::try_from(&data[12..16]) else {
		return false;
	};
	let n = u32::from_le_bytes(length) as usize;
	let Some(json) = data[20..].get(..n) else { return false };
	let Ok(doc) = serde_json::from_slice::<serde_json::Value>(json) else {
		return false;
	};
	doc["asset"]["version"] == "2.0"
		&& doc["meshes"].as_array().is_some_and(|items| !items.is_empty())
		&& ["buffers", "images"].iter().all(|key| {
			doc[key].as_array().is_none_or(|items| {
				items.iter().all(|item| {
					item.get("uri")
						.is_none_or(|uri| uri.as_str().is_some_and(|s| s.starts_with("data:")))
				})
			})
		})
}

fn validate(mime: &str, bytes: &[u8]) -> Result<()> {
	let valid = match mime {
		"image/jpeg" | "image/png" => {
			let kind = imagesize::image_type(bytes);
			let correct = matches!(
				(mime, kind),
				("image/jpeg", Ok(imagesize::ImageType::Jpeg)) | ("image/png", Ok(imagesize::ImageType::Png))
			);
			correct
				&& imagesize::blob_size(bytes)
					.is_ok_and(|s| (1..8000).contains(&s.width) && (1..8000).contains(&s.height))
		}
		"audio/wav" => bytes.len() >= 44 && bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE"),
		"audio/ogg" => bytes.len() >= 27 && bytes.starts_with(b"OggS"),
		"audio/flac" => bytes.len() >= 42 && bytes.starts_with(b"fLaC"),
		"audio/mpeg" => bytes.len() > 10 && (bytes.starts_with(b"ID3") || bytes[0] == 0xff && bytes[1] & 0xe0 == 0xe0),
		"model/gltf-binary" => embedded_glb(bytes),
		"model/fbx" => {
			bytes.len() > 26
				&& (bytes.starts_with(b"Kaydara FBX Binary  \0\x1a\0")
					|| bytes.starts_with(b"; FBX ")
					|| bytes.starts_with(b"FBXHeaderExtension:"))
		}
		_ => false,
	};
	if !valid {
		return Err("Cabecera, tamaño o formato incompatible. Usa imágenes menores de 8000 × 8000 y GLB sin dependencias externas.".into());
	}
	Ok(())
}

fn files(dir: &Path, depth: usize, entries: &mut usize, out: &mut Vec<std::path::PathBuf>) -> Result<()> {
	if depth > MAX_DEPTH || !fs::symlink_metadata(dir)?.is_dir() {
		return Err("Carpeta de recursos no válida, con enlaces o demasiados niveles.".into());
	}
	for entry in fs::read_dir(dir)? {
		let entry = entry?;
		*entries += 1;
		if *entries > MAX_ENTRIES {
			return Err("Selecciona una carpeta con un máximo de 4096 entradas.".into());
		}
		let name = entry.file_name();
		let text = name.to_str().ok_or("Usa nombres de recurso UTF-8.")?;
		if text.starts_with('.') {
			continue;
		}
		if !component_ok(text) {
			return Err(
				"Revisa las barras, caracteres de control o espacios en los extremos de los nombres de recursos."
					.into(),
			);
		}
		let path = entry.path();
		let kind = entry.file_type()?;
		if kind.is_dir() {
			files(&path, depth + 1, entries, out)?;
		} else if kind.is_file() {
			out.push(path);
		} else {
			return Err(format!("Retira el enlace o archivo especial {}.", path.display()).into());
		}
	}
	Ok(())
}

impl Catalog {
	pub fn read(root: &Path) -> Result<Self> {
		if !valid_path(root) || root.ancestors().any(Path::is_symlink) {
			return Err("assets.directory debe ser una carpeta del proyecto sin enlaces ni rutas ocultas.".into());
		}
		let mut paths = Vec::new();
		let mut entries = 0;
		files(root, 0, &mut entries, &mut paths).map_err(|e| format!("Revisa {}. {e}", root.display()))?;
		paths.sort();
		let mut result = Self::default();
		for path in paths {
			let key = path.strip_prefix(root)?.to_string_lossy().replace('\\', "/");
			let ext = path
				.extension()
				.and_then(|s| s.to_str())
				.unwrap_or_default()
				.to_ascii_lowercase();
			let Some((kind, mime)) = format(&ext) else {
				result.ignored.push(key);
				continue;
			};
			let data = local::read(&path, MAX_BYTES).map_err(|e| format!("{key} · {e}"))?;
			validate(mime, &data).map_err(|e| format!("{key} · {e}"))?;
			let file = Artifact::new(&path, &data, mime)?;
			let group = result.groups.entry(file.sha256.clone()).or_insert_with(|| Group {
				kind,
				file,
				display_name: path
					.file_stem()
					.unwrap_or_default()
					.to_string_lossy()
					.chars()
					.take(50)
					.collect(),
				keys: Vec::new(),
			});
			if group.kind != kind || group.file.content_type != mime {
				return Err("Dos archivos iguales tienen formatos incompatibles.".into());
			}
			group.keys.push(key);
		}
		Ok(result)
	}
}
