//! Read metadata through Lune without running the scripts in either place.
//! The only file paths eligible for a patch come from the current Rojo tree.

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufReader, Seek as _};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;

use crate::sourcemap::Node;
use crate::{Result, contract, luau, run};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Script {
	path: Vec<String>,
	pub classes: Vec<String>,
	pub sha256: String,
	pub ambiguous: bool,
	pub syntax_ok: bool,
	pub text: bool,
	pub disabled: Option<bool>,
	pub run_context: Option<String>,
	pub source: Option<String>,
}

pub(super) type Index = BTreeMap<Vec<String>, Script>;

pub(super) fn load(place: &Path, source: bool) -> Result<Index> {
	let mut file = tempfile::tempfile()?;
	let mut command = Command::new("lune");
	command
		.arg("run")
		.arg(contract::script("review.luau")?)
		.arg(place)
		.stdin(Stdio::null())
		.stdout(file.try_clone()?);
	if source {
		command.arg("--include-source");
	}
	let code = run(&mut [command], false)?;
	if code != 0 {
		return Err("No se pudo leer el lugar para la comparación de scripts.".into());
	}
	file.rewind()?;
	let mut scripts = Index::new();
	for entry in serde_json::Deserializer::from_reader(BufReader::new(file)).into_iter::<Script>() {
		let mut script = entry.map_err(|_| "El lugar contiene scripts que no se pueden comparar.")?;
		let path = std::mem::take(&mut script.path);
		if scripts.contains_key(&path) {
			script.ambiguous = true;
		}
		scripts.insert(path, script);
	}
	Ok(scripts)
}

pub(super) struct Mounts {
	nodes: BTreeMap<Vec<String>, Option<(String, Vec<PathBuf>)>>,
	uses: BTreeMap<PathBuf, usize>,
}

impl Mounts {
	pub(super) fn new(tree: &Node) -> Self {
		let mut nodes = BTreeMap::new();
		let mut uses = BTreeMap::new();
		tree.visit(&mut |node, path| {
			let files: Vec<_> = node
				.file_paths
				.iter()
				.filter(|p| luau::source_file(p))
				.cloned()
				.collect();
			for file in &files {
				*uses.entry(file.clone()).or_default() += 1;
			}
			nodes
				.entry(path.to_vec())
				.and_modify(|v| *v = None)
				.or_insert_with(|| Some((node.class_name.clone(), files)));
		});
		Self { nodes, uses }
	}

	pub(super) fn resolve(&self, path: &[String], classes: &[String], source: &Path) -> Option<PathBuf> {
		if path.len() != classes.len() {
			return None;
		}
		for (i, class) in classes.iter().enumerate() {
			let (local, files) = self.nodes.get(&path[..=i])?.as_ref()?;
			if local != class {
				return None;
			}
			if i + 1 == path.len() {
				let [file] = files.as_slice() else { return None };
				if self.uses.get(file) != Some(&1) {
					return None;
				}
				let file = file.strip_prefix(".").unwrap_or(file);
				if file.starts_with(source.strip_prefix(".").unwrap_or(source)) && safe_file(file) {
					return Some(file.to_owned());
				}
			}
		}
		None
	}
}

// Reject control characters in patch paths, special files, links and dot paths.
// In particular, a place name must never become a path on the host filesystem.
pub(super) fn safe_file(file: &Path) -> bool {
	let mut cursor = PathBuf::new();
	for part in file.components() {
		let Component::Normal(name) = part else { return false };
		if name
			.to_str()
			.is_none_or(|s| s.chars().any(char::is_control) || s.eq_ignore_ascii_case(".git"))
		{
			return false;
		}
		cursor.push(name);
		if cursor.is_symlink() {
			return false;
		}
	}
	fs::metadata(&cursor).is_ok_and(|m| m.is_file())
}
