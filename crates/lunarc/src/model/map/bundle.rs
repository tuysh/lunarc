//! Read a portable map as data. Derive every allowed path before opening an artifact.

use std::collections::BTreeSet;
use std::fs;
use std::io::Read as _;
use std::path::Path;

#[cfg(unix)]
use rustix::fs::{CWD, Mode, OFlags, openat};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::Result;

const MAX_MANIFEST: u64 = 32 * 1024 * 1024;
const BAD_MAP: &str = "map.json no describe una entrega completa de lunarc model map (esquema 1).";

// On Linux, hold the directory open across validation and reads. Neither replacing
// zonas/ with a symlink nor substituting a FIFO for a model should escape or hang.
#[cfg(unix)]
pub(super) const READ: OFlags = OFlags::RDONLY
	.union(OFlags::CLOEXEC)
	.union(OFlags::NOFOLLOW)
	.union(OFlags::NONBLOCK)
	.union(OFlags::NOCTTY);

pub(super) struct Directory {
	#[cfg(unix)]
	fd: fs::File,
	#[cfg(not(unix))]
	path: std::path::PathBuf,
}

impl Directory {
	pub(super) fn open(path: &Path) -> Result<Self> {
		let path = path.components().as_path();
		if !fs::symlink_metadata(path)?.is_dir() {
			return Err("Elige una carpeta de entrega sin enlaces simbólicos.".into());
		}
		Ok(Self {
			#[cfg(unix)]
			fd: openat(CWD, path, READ | OFlags::DIRECTORY, Mode::empty())?.into(),
			#[cfg(not(unix))]
			path: path.to_owned(),
		})
	}

	fn read(&self, path: &str) -> Result<fs::File> {
		#[cfg(unix)]
		let file = {
			let zones;
			let (dir, name) = if let Some(name) = path.strip_prefix("zonas/") {
				zones = fs::File::from(openat(&self.fd, "zonas", READ | OFlags::DIRECTORY, Mode::empty())?);
				(&zones, name)
			} else {
				(&self.fd, path)
			};
			fs::File::from(openat(dir, name, READ, Mode::empty())?)
		};
		#[cfg(not(unix))]
		let file = {
			let destination = self.path.join(path);
			if destination.is_symlink() || (path.starts_with("zonas/") && self.path.join("zonas").is_symlink()) {
				return Err(BAD_MAP.into());
			}
			fs::File::open(destination)?
		};
		if !file.metadata()?.is_file() {
			return Err(BAD_MAP.into());
		}
		Ok(file)
	}

	pub(super) fn manifest(&self, expected: Option<&str>) -> Result<(Bundle, String)> {
		let source = self
			.read("map.json")
			.map_err(|_| "Falta map.json o no es un archivo normal de la entrega.")?;
		let mut bytes = Vec::new();
		source.take(MAX_MANIFEST + 1).read_to_end(&mut bytes)?;
		if bytes.len() as u64 > MAX_MANIFEST {
			return Err("map.json supera los 32 MiB. Divide la entrega por colecciones.".into());
		}
		let digest = crate::sha256(&bytes)?;
		if expected.is_some_and(|value| !digest.eq_ignore_ascii_case(value)) {
			return Err(
				"La huella SHA-256 de map.json no coincide con --sha256. Comprueba el origen de la entrega.".into(),
			);
		}
		let data: Bundle = serde_json::from_slice(&bytes).map_err(|_| BAD_MAP)?;
		data.validate()?;
		Ok((data, digest))
	}
}

#[derive(Deserialize)]
struct Artifact {
	path: String,
	bytes: u64,
	sha256: String,
}

#[derive(Deserialize, Serialize)]
pub(super) struct Mesh {
	id: String,
	#[serde(skip_serializing)]
	name: Option<String>,
	center: [f64; 3],
	size: [f64; 3],
	triangles: u32,
	#[serde(default, rename = "textureChannels", skip_serializing_if = "Option::is_none")]
	pub(super) texture_channels: Option<Vec<String>>,
}

pub(super) fn valid_channels(channels: &[String]) -> bool {
	channels.len() <= 6
		&& channels.windows(2).all(|pair| pair[0] < pair[1])
		&& channels.iter().all(|name| {
			matches!(
				name.as_str(),
				"alpha" | "color" | "roughness" | "metalness" | "normal" | "emissive"
			)
		})
}

#[derive(Deserialize, Serialize)]
pub(super) struct Marker {
	name: String,
	class: String,
	center: [f64; 3],
	size: [f64; 3],
	rotation: [f64; 9],
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Zone {
	pub(super) id: String,
	file: Option<String>,
	mesh_count: usize,
	triangles: u64,
	pub(super) meshes: Vec<Mesh>,
	pub(super) markers: Vec<Marker>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
	clippy::struct_excessive_bools,
	reason = "Mirrors the independent flags in schema 1 of map.json"
)]
pub(super) struct Bundle {
	action: String,
	schema_version: u32,
	ok: bool,
	dry_run: bool,
	pub(super) zones: Vec<Zone>,
	zones_only: bool,
	file: Option<String>,
	mesh_count: usize,
	triangles: u64,
	collisions: usize,
	spawns: usize,
	viewer: bool,
	pub(super) visual: Option<[super::visual::Frame; 3]>,
	pub(super) visual_focus: Option<super::visual::Focus>,
	pub(super) visual_comparisons: Option<Vec<super::visual::Comparison>>,
	artifacts: Vec<Artifact>,
}

fn valid_center(center: [f64; 3]) -> bool {
	center.into_iter().all(|n| n.abs() <= f64::from(f32::MAX))
}

impl Bundle {
	fn has_visual(&self) -> Result<bool> {
		if let Some(pieces) = &self.visual_comparisons {
			if self.visual.is_some() || self.visual_focus.is_some() || !(2..=8).contains(&pieces.len()) {
				return Err(BAD_MAP.into());
			}
			let mut seen = BTreeSet::new();
			for piece in pieces {
				if !seen.insert(&piece.id)
					|| !super::visual::valid(&piece.views)
					|| !self
						.zones
						.iter()
						.flat_map(|z| &z.meshes)
						.any(|m| m.id == piece.id && m.name.as_deref() == Some(piece.name.as_str()))
				{
					return Err(BAD_MAP.into());
				}
			}
			return Ok(true);
		}
		if self.visual.as_ref().is_some_and(|frames| !super::visual::valid(frames)) {
			return Err(BAD_MAP.into());
		}
		if let Some(focus) = &self.visual_focus
			&& (self.visual.is_none()
				|| !self
					.zones
					.iter()
					.flat_map(|zone| &zone.meshes)
					.any(|mesh| mesh.id == focus.id))
		{
			return Err(BAD_MAP.into());
		}
		Ok(self.visual.is_some())
	}

	fn validate(&self) -> Result<()> {
		if self.action != "map" || self.schema_version != 1 || !self.ok || self.dry_run || self.mesh_count == 0 {
			return Err(BAD_MAP.into());
		}
		let mut expected: BTreeSet<String> = ["Maqueta.rbxlx", "Comprobar.luau", "IMPORTAR.md"]
			.into_iter()
			.map(str::to_owned)
			.collect();
		if self.file.as_deref() != (!self.zones_only).then_some("Mapa.glb") {
			return Err(BAD_MAP.into());
		}
		if !self.zones_only {
			expected.insert("Mapa.glb".into());
		}
		if self.viewer {
			expected.insert("Vista.html".into());
		}
		if self.has_visual()? {
			expected.insert("Comparar.html".into());
		}
		let separate = self.zones_only || self.zones.iter().filter(|z| !z.meshes.is_empty()).count() > 1;
		let (mut count, mut triangles, mut boxes, mut spawns) = (0, 0, 0, 0);
		let mut names = BTreeSet::new();
		for (i, zone) in self.zones.iter().enumerate() {
			let id = format!("Z{:03}", i + 1);
			let file = if separate {
				format!("zonas/{id}.glb")
			} else {
				"Mapa.glb".to_owned()
			};
			if zone.id != id
				|| zone.mesh_count != zone.meshes.len()
				|| zone.file.as_ref() != (!zone.meshes.is_empty()).then_some(&file)
				|| (zone.meshes.is_empty() && zone.markers.is_empty())
			{
				return Err(BAD_MAP.into());
			}
			if !zone.meshes.is_empty() {
				expected.insert(file);
			}
			let mut total = 0;
			for (j, mesh) in zone.meshes.iter().enumerate() {
				if mesh.id != format!("{id}_{:04}", j + 1)
					|| !valid_center(mesh.center)
					|| !mesh.size.iter().all(|n| (0.0..=2048.0).contains(n))
					|| mesh.triangles == 0
					|| mesh.texture_channels.as_deref().is_some_and(|c| !valid_channels(c))
				{
					return Err(BAD_MAP.into());
				}
				total += u64::from(mesh.triangles);
			}
			if total != zone.triangles {
				return Err(BAD_MAP.into());
			}
			count += zone.meshes.len();
			triangles += total;
			for marker in &zone.markers {
				if !names.insert(&marker.name)
					|| !valid_center(marker.center)
					|| !marker.size.iter().all(|n| (0.001..=2048.0).contains(n))
					|| !marker.rotation.iter().all(|n| n.abs() <= 1.00001)
				{
					return Err(BAD_MAP.into());
				}
				match marker.class.as_str() {
					"SpawnLocation" if marker.name.starts_with("SPAWN_") => spawns += 1,
					"Part" if marker.name.starts_with("COL_") => boxes += 1,
					_ => return Err(BAD_MAP.into()),
				}
			}
		}
		if (count, triangles, boxes, spawns) != (self.mesh_count, self.triangles, self.collisions, self.spawns) {
			return Err(BAD_MAP.into());
		}
		if !names.is_empty() {
			expected.insert("Colisiones.rbxmx".into());
		}
		// Removal enforces uniqueness, including the single combined-file case.
		for item in &self.artifacts {
			if !expected.remove(&item.path)
				|| item.bytes == 0
				|| item.sha256.len() != 64
				|| !item.sha256.bytes().all(|b| b.is_ascii_hexdigit())
			{
				return Err(BAD_MAP.into());
			}
		}
		if !expected.is_empty() {
			return Err(BAD_MAP.into());
		}
		Ok(())
	}

	pub(super) fn check(&self, directory: &Directory, digest: &str) -> Result<Value> {
		let mut issues = Vec::new();
		let mut verified = 0;
		for item in &self.artifacts {
			let failure = match directory.read(&item.path) {
				Err(_) => Some(("MAP_FILE", "Falta el archivo, no se puede leer o es un enlace.")),
				Ok(input) if input.metadata()?.len() != item.bytes => Some(("MAP_BYTES", "El tamaño no coincide.")),
				Ok(input) => {
					let (bytes, sha) = super::fingerprint(input)?;
					(bytes != item.bytes || !sha.eq_ignore_ascii_case(&item.sha256))
						.then_some(("MAP_SHA256", "La huella SHA-256 no coincide."))
				}
			};
			if let Some((code, message)) = failure {
				issues.push(json!({"severity":"error","code":code,"object":item.path,"message":message}));
			} else {
				verified += 1;
			}
		}
		Ok(json!({
			"ok":issues.is_empty(), "action":"verify-map", "issues":issues,
			"files": self.artifacts.len(), "verifiedFiles": verified, "manifestSha256":digest,
			"meshCount":self.mesh_count, "triangles":self.triangles, "zoneCount":self.zones.len(),
			"collisions":self.collisions, "spawns":self.spawns,
		}))
	}
}
