//! Discover only known Studio log directories. Never crawl Wine prefixes.

use std::cmp::Reverse;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;

use crate::Result;
use crate::studio::{open::Launcher, paths};

const WINDOW: u64 = 8 * 1024 * 1024;

#[derive(Serialize)]
pub(super) struct Source {
	pub launcher: &'static str,
	pub path: PathBuf,
	pub bytes: u64,
	#[serde(skip)]
	modified: SystemTime,
}

fn scan(dir: &Path, launcher: &'static str, files: &mut Vec<Source>) -> Result<()> {
	if dir.is_symlink() || !dir.is_dir() {
		return Ok(());
	}
	for entry in fs::read_dir(dir)? {
		let entry = entry?;
		let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
		if Path::new(&name).extension().is_none_or(|ext| ext != "log") || !name.contains("_studio_") {
			continue;
		}
		let Ok(metadata) = entry.metadata() else { continue };
		if metadata.is_file() {
			files.push(Source {
				launcher,
				path: entry.path(),
				bytes: metadata.len(),
				modified: metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
			});
		}
	}
	Ok(())
}

pub(super) fn discover(filter: Option<Launcher>) -> Result<Vec<Source>> {
	let mut files = Vec::new();
	if !matches!(filter, Some(Launcher::Tuxblox | Launcher::TuxbloxFlatpak)) {
		for (flatpak, root) in paths::vinegar()? {
			if filter.is_none() || flatpak == matches!(filter, Some(Launcher::VinegarFlatpak)) {
				let name = if flatpak { "vinegar-flatpak" } else { "vinegar" };
				scan(&root.join("appdata/Roblox/logs"), name, &mut files)?;
			}
		}
	}
	if !matches!(filter, Some(Launcher::Vinegar | Launcher::VinegarFlatpak)) {
		for (flatpak, root) in paths::tuxblox()? {
			if filter.is_none() || flatpak == matches!(filter, Some(Launcher::TuxbloxFlatpak)) {
				let name = if flatpak { "tuxblox-flatpak" } else { "tuxblox" };
				scan(&root.join("RobloxStudio/logs"), name, &mut files)?;
			}
		}
	}
	files.sort_by(|a, b| (Reverse(a.modified), &a.path).cmp(&(Reverse(b.modified), &b.path)));
	files.dedup_by(|a, b| a.path == b.path);
	Ok(files)
}

pub fn open_file(path: &Path) -> io::Result<File> {
	#[cfg(unix)]
	let file = {
		use rustix::fs::{Mode, OFlags, open};
		let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY;
		File::from(open(path, flags, Mode::empty())?)
	};
	#[cfg(not(unix))]
	let file = {
		if path.is_symlink() {
			return Err(io::Error::other("El registro es un enlace simbólico."));
		}
		File::open(path)?
	};
	if !file.metadata()?.is_file() {
		return Err(io::Error::other("Elige un archivo de registro normal."));
	}
	Ok(file)
}

// Seek backwards in blocks. A final newline terminates the last record, it does
// not create another one. Never return a partial first line at the byte limit.
fn start(file: &mut File, end: u64, tail: usize) -> io::Result<u64> {
	if tail == 0 {
		return Ok(end);
	}
	let mut pos = end;
	let lower = end.saturating_sub(WINDOW);
	let mut remaining = tail;
	let mut buf = [0; 8192];
	let mut first = end;
	while pos > lower {
		let n = (pos - lower).min(buf.len() as u64);
		pos -= n;
		file.seek(SeekFrom::Start(pos))?;
		let block = &mut buf[..usize::try_from(n).map_err(io::Error::other)?];
		file.read_exact(block)?;
		for (i, &byte) in block.iter().enumerate().rev() {
			if byte == b'\n' {
				first = pos + i as u64 + 1;
				if first != end {
					remaining -= 1;
					if remaining == 0 {
						return Ok(first);
					}
				}
			}
		}
	}
	Ok(if lower == 0 { 0 } else { first })
}

// Reopen the same path on each poll. Detect both replacement and copy-truncate,
// even when new data has already grown past the old cursor.
pub(super) struct Cursor {
	path: PathBuf,
	file: File,
	pub offset: u64,
	anchor: Vec<u8>,
}

impl Cursor {
	pub fn open(path: PathBuf, tail: usize) -> Result<Self> {
		let mut file = open_file(&path)?;
		let end = file.metadata()?.len();
		let offset = start(&mut file, end, tail)?;
		let mut cursor = Self {
			path,
			file,
			offset,
			anchor: Vec::new(),
		};
		cursor.anchor = cursor.previous()?;
		Ok(cursor)
	}

	pub fn partial(&self) -> bool {
		self.anchor.last().is_some_and(|&b| b != b'\n')
	}

	fn previous(&mut self) -> io::Result<Vec<u8>> {
		let previous = self.offset.saturating_sub(64);
		self.file.seek(SeekFrom::Start(previous))?;
		let mut bytes = Vec::new();
		(&mut self.file).take(self.offset - previous).read_to_end(&mut bytes)?;
		Ok(bytes)
	}

	pub fn read(&mut self, block: &mut [u8]) -> io::Result<usize> {
		let n = self.file.read(block)?;
		if n > 0 {
			self.anchor.extend_from_slice(&block[..n]);
			self.anchor.drain(..self.anchor.len().saturating_sub(64));
			self.offset += n as u64;
		}
		Ok(n)
	}

	pub fn remaining(&self) -> io::Result<u64> {
		Ok(self.file.metadata()?.len().saturating_sub(self.offset))
	}

	pub fn refresh(&mut self) -> io::Result<bool> {
		let next = match open_file(&self.path) {
			Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
			other => other?,
		};
		#[cfg(unix)]
		let replaced = {
			use std::os::unix::fs::MetadataExt as _;
			let a = self.file.metadata()?;
			let b = next.metadata()?;
			(a.dev(), a.ino()) != (b.dev(), b.ino())
		};
		#[cfg(not(unix))]
		let replaced = self.file.metadata()?.created().ok() != next.metadata()?.created().ok();
		self.file = next;
		if replaced || self.previous()? != self.anchor {
			self.offset = 0;
			self.anchor.clear();
			self.file.rewind()?;
			return Ok(true);
		}
		Ok(false)
	}
}
