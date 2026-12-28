//! Use a separate Roblox `DataModel` for the static analysis of each place.

use std::collections::BTreeSet;
use std::env;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::manifest::{Config, Language, ProjectDir};
use crate::{INTERRUPTED, Result, luau, run, sourcemap};

#[derive(Debug, usage_rs::Args)]
pub struct Analyze {
	#[usage(flatten)]
	project: ProjectDir,
	/// Comprueba solo los scripts montados en este lugar.
	#[usage(long, value_name = "MAPA", complete = crate::shell::places)]
	place: Option<String>,
}

impl Analyze {
	pub fn run(&self) -> Result<u8> {
		env::set_current_dir(self.project.root()?)?;
		ctrlc::set_handler(|| INTERRUPTED.store(true, std::sync::atomic::Ordering::Relaxed))?;
		let config = Config::load()?;
		analyze(&config, self.place.as_ref(), |_, command| run(&mut [command], false))
	}
}

pub fn analyze(
	config: &Config,
	alias: Option<&String>,
	mut execute: impl FnMut(&str, Command) -> Result<u8>,
) -> Result<u8> {
	if config.project.language != Language::Luau {
		return Err("analyze requiere fuentes de Luau. Para TypeScript usa lunarc check.".into());
	}
	let definitions = env::var_os("LUNARC_LUAU_TYPES")
		.map(PathBuf::from)
		.filter(|p| p.is_file())
		.ok_or("Faltan las definiciones de Roblox. Ejecuta lunarc setup o configura LUNARC_LUAU_TYPES.")?;
	let places = sourcemap::places(config, alias)?;
	let sources: BTreeSet<_> = luau::scripts(config.project.source())?
		.into_iter()
		.map(|p| p.strip_prefix(".").map_or_else(|_| p.clone(), Path::to_path_buf))
		.collect();
	let mut failed = false;
	for place in places {
		let tree = sourcemap::read(config, place)?;
		let mut files = BTreeSet::new();
		tree.visit(&mut |node, _| {
			for path in &node.file_paths {
				if sources.contains(path) {
					files.insert(Path::new(".").join(path));
				}
			}
		});
		if files.is_empty() {
			return Err(format!(
				"{} no monta scripts de project.source. Revisa las rutas de Rojo.",
				place.alias
			)
			.into());
		}
		writeln!(io::stderr(), "Luau LSP · {} · {} archivos", place.alias, files.len())?;
		let mut map = tempfile::Builder::new()
			.prefix(".lunarc-analyze-")
			.suffix(".json")
			.tempfile_in(".")?;
		serde_json::to_writer(&mut map, &tree)?;
		let files: Vec<_> = files.into_iter().collect();
		for batch in files.chunks(256) {
			let mut command = Command::new("luau-lsp");
			command
				.args(["analyze", "--platform", "roblox", "--sourcemap"])
				.arg(map.path())
				.arg("--definitions")
				.arg(format!("@roblox={}", definitions.display()))
				.args(batch);
			match execute(&place.alias, command)? {
				0 => {}
				130 => return Ok(130),
				_ => failed = true,
			}
		}
	}
	Ok(u8::from(failed))
}
