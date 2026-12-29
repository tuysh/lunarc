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
	let workspace = Workspace::new(&env::current_dir()?, config.project.source())?;
	let mut failed = false;
	for place in sourcemap::places(config, alias)? {
		let tree = sourcemap::read(config, place)?;
		match workspace.check(&place.alias, &tree, |command| execute(&place.alias, command))? {
			0 => {}
			130 => return Ok(130),
			_ => failed = true,
		}
	}
	Ok(u8::from(failed))
}

// Keep the same relative paths and type definitions for a local project and
// for a private copy checked by dev. Only the child process changes directory.
pub struct Workspace {
	root: PathBuf,
	definitions: PathBuf,
	sources: BTreeSet<PathBuf>,
}

pub fn definitions() -> Result<PathBuf> {
	Ok(env::var_os("LUNARC_LUAU_TYPES")
		.map(PathBuf::from)
		.filter(|p| p.is_file())
		.ok_or("Faltan las definiciones de Roblox. Ejecuta lunarc setup o configura LUNARC_LUAU_TYPES.")?
		.canonicalize()?)
}

impl Workspace {
	pub fn new(dir: &Path, source: &Path) -> Result<Self> {
		let root = dir.canonicalize()?;
		let definitions = definitions()?;
		let files = luau::scripts(&root.join(source))?;
		let sources = files
			.iter()
			.map(|p| p.strip_prefix(&root).map(Path::to_path_buf))
			.collect::<std::result::Result<_, _>>()?;
		Ok(Self {
			root,
			definitions,
			sources,
		})
	}

	pub fn check(
		&self,
		alias: &str,
		tree: &sourcemap::Node,
		mut execute: impl FnMut(Command) -> Result<u8>,
	) -> Result<u8> {
		let mut failed = false;
		let mut files = BTreeSet::new();
		tree.visit(&mut |node, _| {
			for path in &node.file_paths {
				if self.sources.contains(path) {
					files.insert(Path::new(".").join(path));
				}
			}
		});
		if files.is_empty() {
			return Err(format!("{alias} no monta scripts de project.source. Revisa las rutas de Rojo.").into());
		}
		let count = crate::cli::count(files.len() as u64, "archivo", "archivos");
		writeln!(io::stderr(), "Luau LSP · {alias} · {count}")?;
		let mut map = tempfile::Builder::new()
			.prefix(".lunarc-analyze-")
			.suffix(".json")
			.tempfile_in(&self.root)?;
		serde_json::to_writer(&mut map, tree)?;
		let files: Vec<_> = files.into_iter().collect();
		for batch in files.chunks(256) {
			let mut command = Command::new("luau-lsp");
			command
				.current_dir(&self.root)
				.args(["analyze", "--platform", "roblox", "--sourcemap"])
				.arg(map.path())
				.arg("--definitions")
				.arg(format!("@roblox={}", self.definitions.display()))
				.args(batch);
			match execute(command)? {
				0 => {}
				130 => return Ok(130),
				_ => failed = true,
			}
		}
		Ok(u8::from(failed))
	}
}
