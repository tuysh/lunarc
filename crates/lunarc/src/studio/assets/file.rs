//! Validate the local candidate independently of Studio's view of its filesystem.

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};

use crate::Result;

const LIMIT: u64 = 20_000_000;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Model {
	pub file: PathBuf,
	pub bytes: usize,
	pub sha256: String,
	pub content_type: &'static str,
	pub studio_path: Option<String>,
	pub name: String,
	pub description: String,
	pub owner: Option<String>,
}

impl Model {
	pub fn inspect(
		path: &Path,
		studio_path: Option<String>,
		name: Option<String>,
		description: Option<String>,
		owner: Option<String>,
	) -> Result<Self> {
		let original = path
			.file_name()
			.and_then(|n| n.to_str())
			.ok_or("El nombre del modelo debe ser UTF-8.")?;
		let file = path
			.canonicalize()
			.map_err(|err| format!("{}: {err}", path.display()))?;
		if path.is_symlink() || !file.is_file() {
			return Err("El modelo debe ser un archivo normal, sin enlaces simbólicos.".into());
		}
		let bytes = read(&file)?;
		let content_type = match file
			.extension()
			.and_then(|ext| ext.to_str())
			.unwrap_or_default()
			.to_ascii_lowercase()
			.as_str()
		{
			"fbx"
				if bytes.len() > 26
					&& (bytes.starts_with(b"Kaydara FBX Binary  \0\x1a\0")
						|| bytes.starts_with(b"; FBX ")
						|| bytes.starts_with(b"FBXHeaderExtension:")) =>
			{
				"model/fbx"
			}
			"glb"
				if bytes.len() >= 20
					&& bytes.starts_with(b"glTF\x02\0\0\0")
					&& bytes.get(8..12) == Some(u32::try_from(bytes.len())?.to_le_bytes().as_slice())
					&& bytes.get(16..20) == Some(b"JSON") =>
			{
				"model/gltf-binary"
			}
			"glb" | "fbx" => {
				return Err("Cabecera o tamaño de modelo inválido. Revisa la exportación de Blender.".into());
			}
			_ => return Err("Usa un modelo .fbx o .glb.".into()),
		};
		if let Some(value) = &studio_path {
			check_path(value, original)?;
		}
		if let Some(value) = &owner {
			creator(value)?;
		}
		let name = name.unwrap_or_else(|| {
			file.file_stem()
				.and_then(|stem| stem.to_str())
				.unwrap_or_default()
				.to_owned()
		});
		let description = description.unwrap_or_default();
		if name.trim().is_empty() || name.chars().count() > 50 || name.chars().any(char::is_control) {
			return Err("Indica --name con un nombre de 1 a 50 caracteres sin saltos de línea.".into());
		}
		if description.chars().count() > 1000 || description.chars().any(char::is_control) {
			return Err("Usa una descripción corta sin saltos de línea en --description.".into());
		}
		Ok(Self {
			file,
			bytes: bytes.len(),
			sha256: crate::sha256(&bytes)?,
			content_type,
			studio_path,
			name,
			description,
			owner,
		})
	}

	pub fn unchanged(&self) -> Result<()> {
		if self.file.is_symlink() || !self.file.is_file() || crate::sha256(&read(&self.file)?)? != self.sha256 {
			return Err("El archivo local cambió mientras se comprobaban los permisos. Revisa el modelo.".into());
		}
		Ok(())
	}

	pub fn metadata(&self) -> Result<Value> {
		let owner = self
			.owner
			.as_deref()
			.ok_or("Falta --owner user:ID o --owner group:ID.")?;
		Ok(json!({
			"assetType": "Model",
			"displayName": self.name,
			"description": self.description,
			"creationContext": { "creator": creator(owner)? }
		}))
	}
}

fn read(path: &Path) -> Result<Vec<u8>> {
	let file = fs::File::open(path)?;
	if !(1..=LIMIT).contains(&file.metadata()?.len()) {
		return Err("El modelo debe tener contenido y ocupar como máximo 20 MB para Open Cloud.".into());
	}
	let mut bytes = Vec::new();
	file.take(LIMIT + 1).read_to_end(&mut bytes)?;
	if bytes.is_empty() || bytes.len() as u64 > LIMIT {
		return Err("El tamaño del archivo cambió durante la lectura.".into());
	}
	Ok(bytes)
}

fn creator(value: &str) -> Result<Value> {
	let message = "Usa --owner user:ID o --owner group:ID con el ID numérico del propietario del juego.";
	let (kind, id) = value.split_once(':').ok_or(message)?;
	if !id.bytes().all(|b| b.is_ascii_digit()) || id.starts_with('0') || id.parse::<u64>().is_err() {
		return Err(message.into());
	}
	match kind {
		"user" => Ok(json!({ "userId": id })),
		"group" => Ok(json!({ "groupId": id })),
		_ => Err(message.into()),
	}
}

fn check_path(path: &str, filename: &str) -> Result<()> {
	let windows = path.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
		&& (path.get(1..3) == Some(":\\") || path.get(1..3) == Some(":/"));
	let tail = if windows { path.get(3..) } else { path.strip_prefix('/') };
	let Some(tail) = tail.filter(|s| !s.is_empty()) else {
		return Err(
			"Usa --studio-path con la ruta absoluta tal como la ve Studio, incluida la unidad en Windows.".into(),
		);
	};
	if path.chars().any(char::is_control)
		|| tail.split(['/', '\\']).any(|part| matches!(part, "" | "." | ".."))
		|| (windows && tail.contains(':'))
	{
		return Err("Usa la ruta exacta de Studio sin componentes vacíos o relativos.".into());
	}
	if tail.rsplit(['/', '\\']).next() != Some(filename) {
		return Err("La ruta de Studio debe acabar en el mismo archivo, respetando mayúsculas y extensión.".into());
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn studio_paths_are_absolute_and_preserved() {
		for path in [r"C:\Mi carpeta\Árbol.fbx", "/home/a/Árbol.fbx", "Z:/home/a/Árbol.fbx"] {
			assert!(check_path(path, "Árbol.fbx").is_ok());
		}
		for path in [
			"Árbol.fbx",
			"~/Árbol.fbx",
			"/Árbol.FBX",
			r"C:Árbol.fbx",
			r"D:\..\Árbol.fbx",
			"/dir//Árbol.fbx",
			"/my\ndir/Árbol.fbx",
		] {
			assert!(check_path(path, "Árbol.fbx").is_err());
		}
	}

	#[test]
	fn owner_requires_one_kind_and_a_decimal_id() {
		for owner in [
			"user:0",
			"user:007",
			"alice",
			"user:+1",
			"group:-1",
			"group:",
			"username:1",
			"user:1/group:2",
		] {
			assert!(creator(owner).is_err());
		}
	}
}
