//! Content-addressed receipts for one creator. Journal a possible write before
//! sending it so interruption cannot silently turn into a duplicate POST.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::super::{decimal, local, operation_id};
use super::catalog::{Kind, valid_path};
use crate::{Result, sha256};

pub(super) const LOCK: &str = "lunarc.assets.lock.json";
const LIMIT: u64 = 16 * 1024 * 1024;
const INVALID: &str =
	"El inventario lunarc.assets.lock.json no es válido. Recupera una copia verificada antes de continuar.";

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
	pub kind: Kind,
	pub receipt: Receipt,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum Receipt {
	Ready {
		#[serde(rename = "assetId")]
		id: String,
	},
	Pending {
		operation: String,
	},
	Uncertain,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Generated {
	pub path: PathBuf,
	pub sha256: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ledger {
	version: u32,
	owner: String,
	records: BTreeMap<String, Record>,
	module: Option<Generated>,
}

pub(super) struct Store {
	data: Ledger,
	pub stamp: Option<String>,
}

pub(super) fn optional(path: &Path) -> Result<Option<Vec<u8>>> {
	match fs::symlink_metadata(path) {
		Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
		Ok(meta) if meta.is_file() => Ok(Some(local::read(path, LIMIT)?)),
		_ => Err(format!("Revisa {}. Se necesita un archivo normal sin enlaces.", path.display()).into()),
	}
}

pub(super) fn digest(bytes: Option<&[u8]>) -> Result<Option<String>> {
	bytes.map(sha256).transpose()
}

pub(super) fn replace(path: &Path, before: Option<&str>, bytes: &[u8]) -> Result<()> {
	if bytes.len() as u64 > LIMIT {
		return Err("El inventario o módulo supera 16 MiB.".into());
	}
	let parent = path
		.parent()
		.filter(|p| !p.as_os_str().is_empty())
		.unwrap_or_else(|| Path::new("."));
	if parent.ancestors().any(Path::is_symlink) || !parent.is_dir() {
		return Err(format!("Revisa la carpeta de {}.", path.display()).into());
	}
	let mut staged = tempfile::NamedTempFile::new_in(parent)?;
	staged.write_all(bytes)?;
	staged.as_file().sync_all()?;
	if digest(optional(path)?.as_deref())?.as_deref() != before {
		return Err(format!("{} cambió durante la operación. Repite la revisión.", path.display()).into());
	}
	if before.is_some() {
		staged.persist(path)?;
	} else {
		staged.persist_noclobber(path)?;
	}
	#[cfg(unix)]
	fs::File::open(parent)?.sync_all()?;
	Ok(())
}

fn hash(value: &str) -> bool {
	value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

impl Ledger {
	fn validate(&self, owner: &str) -> Result<()> {
		if self.version != 1 {
			return Err(INVALID.into());
		}
		if self.owner != owner {
			return Err("El propietario de [assets] no coincide con lunarc.assets.lock.json. Usa el inventario de ese propietario.".into());
		}
		for (key, item) in &self.records {
			let valid = match &item.receipt {
				Receipt::Ready { id } => decimal(id).is_some(),
				Receipt::Pending { operation } => operation_id(operation).is_ok_and(|id| id == operation),
				Receipt::Uncertain => true,
			};
			if !hash(key) || !valid {
				return Err(INVALID.into());
			}
		}
		if let Some(module) = &self.module
			&& (!valid_path(&module.path) || !hash(&module.sha256))
		{
			return Err(INVALID.into());
		}
		Ok(())
	}
}

impl Store {
	pub fn load(owner: &str) -> Result<Self> {
		let source = optional(Path::new(LOCK))?;
		let stamp = digest(source.as_deref())?;
		let data: Ledger = match source {
			None => Ledger {
				version: 1,
				owner: owner.to_owned(),
				records: BTreeMap::new(),
				module: None,
			},
			Some(bytes) => serde_json::from_slice(&bytes).map_err(|_| INVALID)?,
		};
		data.validate(owner)?;
		Ok(Self { data, stamp })
	}

	pub fn get(&self, key: &str) -> Option<&Record> {
		self.data.records.get(key)
	}

	pub fn pending(&self) -> impl Iterator<Item = (&str, Kind, &str)> {
		self.data.records.iter().filter_map(|(key, item)| {
			if let Receipt::Pending { operation } = &item.receipt {
				Some((key.as_str(), item.kind, operation.as_str()))
			} else {
				None
			}
		})
	}

	pub const fn module(&self) -> Option<&Generated> {
		self.data.module.as_ref()
	}

	pub fn record(&mut self, key: &str, kind: Kind, receipt: Option<Receipt>) -> Result<()> {
		if let Some(receipt) = receipt {
			self.data.records.insert(key.to_owned(), Record { kind, receipt });
		} else {
			self.data.records.remove(key);
		}
		self.save()
	}

	pub fn generated(&mut self, module: Generated) -> Result<()> {
		self.data.module = Some(module);
		self.save()
	}

	fn save(&mut self) -> Result<()> {
		let mut bytes = serde_json::to_vec_pretty(&self.data)?;
		bytes.push(b'\n');
		let next = sha256(&bytes)?;
		if self.stamp.as_deref() != Some(&next) {
			replace(Path::new(LOCK), self.stamp.as_deref(), &bytes)?;
			self.stamp = Some(next);
		}
		Ok(())
	}
}
