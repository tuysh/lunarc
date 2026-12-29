//! Read an existing artifact once, without following links or trusting its suffix.
//! The contract checker and curl both consume the resulting private copy.

use std::fs::{self, File};
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use tempfile::TempDir;

use crate::{Result, sha256};

pub(super) fn open(path: &Path) -> Result<File> {
	if path
		.components()
		.any(|p| !matches!(p, Component::Normal(_) | Component::CurDir))
	{
		return Err("Se requiere una ruta relativa dentro del proyecto.".into());
	}
	open_checked(path)
}

fn open_checked(path: &Path) -> Result<File> {
	#[cfg(unix)]
	let file = {
		use rustix::fs::{Mode, OFlags, open, openat};
		let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::NOFOLLOW;
		let (base, path) = path.strip_prefix("/").map_or((".", path), |rest| ("/", rest));
		let mut fd = open(base, flags | OFlags::DIRECTORY, Mode::empty())?;
		let mut parts = path.components().peekable();
		while let Some(part) = parts.next() {
			let mode = if parts.peek().is_some() {
				flags | OFlags::DIRECTORY
			} else {
				flags
			};
			fd = openat(&fd, part.as_os_str(), mode, Mode::empty())?;
		}
		File::from(fd)
	};
	#[cfg(not(unix))]
	let file = {
		if path.ancestors().any(Path::is_symlink) {
			return Err("El archivo o una de sus carpetas es un enlace simbólico.".into());
		}
		File::open(path)?
	};
	if !file.metadata()?.is_file() {
		return Err("El origen debe ser un archivo normal.".into());
	}
	Ok(file)
}

pub fn read(path: &Path, limit: u64) -> Result<Vec<u8>> {
	read_file(open(path)?, limit)
}

// For a file explicitly selected by the owner outside the project. Cloud
// uploads keep the relative-path check in open().
pub fn read_bound(path: &Path, limit: u64) -> Result<Vec<u8>> {
	if !path.is_absolute() {
		return Err("Se requiere una ruta absoluta.".into());
	}
	read_file(open_checked(path)?, limit)
}

fn read_file(file: File, limit: u64) -> Result<Vec<u8>> {
	let len = file.metadata()?.len();
	if len == 0 || len > limit {
		return Err(format!("El archivo debe tener entre 1 y {limit} bytes.").into());
	}
	let mut bytes = Vec::new();
	file.take(limit + 1).read_to_end(&mut bytes)?;
	if bytes.len() as u64 != len {
		return Err("El tamaño del archivo cambió durante la lectura. Repite la revisión.".into());
	}
	Ok(bytes)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Artifact {
	pub path: PathBuf,
	pub content_type: &'static str,
	pub bytes: usize,
	pub sha256: String,
}

impl Artifact {
	pub fn new(path: &Path, bytes: &[u8], content_type: &'static str) -> Result<Self> {
		Ok(Self {
			path: path.to_owned(),
			content_type,
			bytes: bytes.len(),
			sha256: sha256(bytes)?,
		})
	}
}

pub(super) struct Snapshot {
	pub dir: TempDir,
	pub name: String,
	pub content_type: &'static str,
}

impl Snapshot {
	pub fn write(bytes: &[u8], artifact: &Artifact) -> Result<Self> {
		let ext = artifact
			.path
			.extension()
			.and_then(|s| s.to_str())
			.filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric()))
			.ok_or("Extensión de archivo no válida.")?;
		let name = format!("data.{}", ext.to_ascii_lowercase());
		let mut builder = tempfile::Builder::new();
		#[cfg(unix)]
		{
			use std::os::unix::fs::PermissionsExt as _;
			builder.permissions(fs::Permissions::from_mode(0o700));
		}
		let dir = builder.prefix("lunarc-cloud-").tempdir()?;
		fs::write(dir.path().join(&name), bytes)?;
		Ok(Self {
			dir,
			name,
			content_type: artifact.content_type,
		})
	}

	pub fn path(&self) -> PathBuf {
		self.dir.path().join(&self.name)
	}
}
