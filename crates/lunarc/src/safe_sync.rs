//! Serve immutable Luau revisions. Rojo observes a stable project file which
//! is replaced atomically only after all maps of the new revision pass.

mod trial;
mod types;

use std::env;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use tempfile::{Builder, NamedTempFile, TempDir};

use crate::edits::{Links, Listener};
use crate::inputs::{RojoTask, project_at, rojo_command};
use crate::manifest::{self, Config, Language, Layout, Place};
use crate::{INTERRUPTED, Result, contract, luau, runner};

#[derive(Debug, Default, usage_rs::Args)]
pub struct Options {
	/// En Luau con rutas en el TOML, entrega a Rojo solo revisiones que pasan sintaxis, empaquetado y contratos.
	#[usage(long)]
	pub safe_sync: bool,
	/// Con --safe-sync, comprueba los tipos de Roblox en cada mapa antes de sincronizar.
	#[usage(long, requires = "--safe-sync")]
	pub with_types: bool,
	/// Con --safe-sync, ejecuta tests/ antes de sincronizar. Usa solo proyectos de confianza.
	#[usage(long, requires = "--safe-sync")]
	pub with_tests: bool,
}

type Review = (TempDir, Result<u8>);

pub struct Guard<'a> {
	config: &'a Config,
	places: &'a [&'a Place],
	source: PathBuf,
	tests: Option<PathBuf>,
	types: Option<types::Settings>,
	trial: Option<trial::Pending>,
	sourcemap: bool,
	edits: Listener,
	changed: Option<Instant>,
	revision: u64,
	// Retain the preceding revision while Rojo consumes a project-file change.
	previous: Option<TempDir>,
	current: Option<TempDir>,
	root: TempDir,
}

fn copy_tree(source: &Path, target: &Path, mounted: bool) -> Result<()> {
	if !source.is_dir() || source.canonicalize()? != source {
		return Err(format!("Comprueba la carpeta sin enlaces: {}", source.display()).into());
	}
	let mut pending = vec![(source.to_owned(), target.to_owned())];
	while let Some((dir, dest)) = pending.pop() {
		fs::create_dir(&dest)?;
		for entry in fs::read_dir(dir)? {
			if INTERRUPTED.load(Ordering::Relaxed) {
				return Err("Copia interrumpida.".into());
			}
			let entry = entry?;
			let name = entry.file_name();
			if matches!(
				name.to_str(),
				Some(".git" | ".lunarc" | ".lune" | ".rotor" | "node_modules")
			) {
				continue;
			}
			let path = entry.path();
			let kind = entry.file_type()?;
			if kind.is_dir() {
				pending.push((path, dest.join(name)));
			} else if kind.is_file() {
				// Nested project files can mount absolute paths outside this revision.
				let lower = name.to_string_lossy().to_ascii_lowercase();
				if mounted && (lower.ends_with(".project.json") || lower.ends_with(".project.jsonc")) {
					return Err(format!("--safe-sync no admite proyectos de Rojo anidados: {}", path.display()).into());
				}
				fs::copy(&path, dest.join(name))?;
			} else {
				return Err(format!(
					"--safe-sync no admite enlaces ni archivos especiales: {}",
					path.display()
				)
				.into());
			}
		}
	}
	Ok(())
}

fn watch(source: &Path, tests: Option<&Path>, types: Option<&types::Settings>) -> Result<Listener> {
	let roots: Vec<_> = std::iter::once(source).chain(tests).map(Path::to_owned).collect();
	let files = types.map(types::Settings::watch).transpose()?.unwrap_or_default();
	Listener::open(&roots, files, Links::Skip)
}

fn checked(command: Command, place: &Place) -> Result<u8> {
	let workspace = command.get_current_dir().map(Path::to_path_buf);
	let mut result = runner::execute(command, None, true)?;
	if result.code != 0 && result.code != 130 {
		// Luau LSP reports absolute paths in the disposable workspace.
		// Make those paths useful to terminal hyperlinks and editor matchers.
		if let Some(dir) = workspace {
			result.output = result
				.output
				.replace(&*dir.to_string_lossy(), &env::current_dir()?.to_string_lossy());
		}
		writeln!(io::stderr(), "Revisión de {} · {}", place.alias, result.output.trim())?;
	}
	Ok(result.code)
}

fn project(dir: &Path, index: usize) -> PathBuf {
	dir.join(format!("map-{index}.project.json"))
}

fn place_file(dir: &Path, index: usize, place: &Place) -> Result<PathBuf> {
	Ok(dir
		.join(format!("place-{index}"))
		.with_extension(place.output.extension().ok_or("Falta la extensión del lugar.")?))
}

impl<'a> Guard<'a> {
	pub fn new(config: &'a Config, places: &'a [&'a Place], sourcemap: bool, options: &Options) -> Result<Self> {
		if config.project.language != Language::Luau || places.iter().any(|p| !matches!(p.layout, Layout::Paths(_))) {
			return Err("Usa --safe-sync con Luau y rutas [rojo.MAPA.paths] en lunarc.toml.".into());
		}
		let cwd = env::current_dir()?;
		let source = cwd.join(config.project.source());
		if source == cwd || source.canonicalize()? != source {
			return Err("--safe-sync necesita una subcarpeta de fuentes sin enlaces, por ejemplo src.".into());
		}
		let mut builder = Builder::new();
		builder.prefix("lunarc-sync-");
		#[cfg(unix)]
		{
			use std::os::unix::fs::PermissionsExt as _;
			builder.permissions(fs::Permissions::from_mode(0o700));
		}
		let root = builder.tempdir()?;
		if root.path().canonicalize()?.starts_with(&source) {
			return Err("Usa TMPDIR fuera de las fuentes para --safe-sync.".into());
		}
		let tests = options.with_tests.then(|| cwd.join("tests"));
		if let Some(dir) = &tests {
			if !dir.is_dir() || dir.is_symlink() || source.starts_with(dir) {
				return Err("--with-tests requiere una carpeta tests/ sin enlaces y separada de las fuentes.".into());
			}
			if root.path().canonicalize()?.starts_with(dir) {
				return Err("Usa TMPDIR fuera de tests/ para --with-tests.".into());
			}
		}
		let types = options
			.with_types
			.then(|| types::Settings::new(config.project.source()));
		let edits = watch(&source, tests.as_deref(), types.as_ref())?;
		Ok(Self {
			sourcemap,
			tests,
			types,
			trial: None,
			config,
			places,
			source,
			edits,
			changed: None,
			revision: 0,
			previous: None,
			current: None,
			root,
		})
	}

	pub fn start(&mut self, ports: &[u16], build: bool, commands: &mut Vec<Command>) -> Result<u8> {
		let candidate = loop {
			if INTERRUPTED.load(Ordering::Relaxed) {
				return Ok(130);
			}
			if let Some((candidate, result)) = self.next()? {
				let code = result?;
				if code != 0 {
					return Ok(code);
				}
				break candidate;
			}
			std::thread::sleep(Duration::from_millis(40));
		};
		if build {
			let destinations: Vec<_> = self
				.places
				.iter()
				.map(|place| manifest::destination(&place.output, "rojo.output"))
				.collect::<Result<_>>()?;
			if destinations.iter().any(|dest| dest.starts_with(&self.source)) {
				return Err("Con --safe-sync, guarda los lugares fuera de las fuentes.".into());
			}
			if let Some(tests) = &self.tests
				&& destinations.iter().any(|dest| dest.starts_with(tests))
			{
				return Err("Con --with-tests, guarda los lugares fuera de tests/.".into());
			}
			for (index, (place, dest)) in self.places.iter().zip(destinations).enumerate() {
				let dir = dest.parent().ok_or("Falta la carpeta del lugar.")?;
				fs::create_dir_all(dir)?;
				let file = NamedTempFile::new_in(dir)?;
				fs::copy(place_file(candidate.path(), index, place)?, file.path())?;
				file.persist(&dest)?;
			}
		}
		self.publish(candidate)?;
		for (index, &port) in ports.iter().enumerate() {
			commands.push(rojo_command(&project(self.root.path(), index), RojoTask::Serve(port)));
		}
		Ok(0)
	}

	fn validate(&self, dir: &Path) -> Result<u8> {
		let workspace = dir.join("workspace");
		let original = self.config.project.source();
		let source = workspace.join(original);
		fs::create_dir_all(source.parent().ok_or("Falta la carpeta de fuentes.")?)?;
		copy_tree(&self.source, &source, true)?;
		let code = luau::snapshot(&source, self.config.project.source())?;
		if code != 0 {
			return Ok(code);
		}
		let analyzer = self
			.types
			.as_ref()
			.map(|settings| settings.prepare(&workspace, original))
			.transpose()?;
		let inspector = contract::script("inspect.luau")?;
		for (index, place) in self.places.iter().enumerate() {
			let file = project(dir, index);
			let output = place_file(dir, index, place)?;
			let data = project_at(self.config, place, &source)?;
			fs::write(&file, serde_json::to_vec(&data)?)?;
			let code = checked(rojo_command(&file, RojoTask::Build(&output)), place)?;
			if code != 0 {
				return Ok(code);
			}
			if let Some(types) = &analyzer {
				let tree = crate::sourcemap::snapshot(&file, place, &source, original)?;
				let code = types.check(&place.alias, &tree, |command| checked(command, place))?;
				if code != 0 {
					return Ok(code);
				}
			}
			let mut inspect = Command::new("lune");
			inspect.arg("run").arg(&inspector).arg(&output).arg("--summary");
			let code = checked(inspect, place)?;
			if code != 0 {
				return Ok(code);
			}
			if self.config.contract.applies(&place.alias) {
				let (command, _rules) = self.config.contract.command(&place.alias, &output, false)?;
				let code = checked(command, place)?;
				if code != 0 {
					return Ok(code);
				}
			}
		}
		Ok(0)
	}

	fn publish(&mut self, candidate: TempDir) -> Result<()> {
		if self.sourcemap {
			let [place] = self.places else {
				return Err("Selecciona un solo mapa para --sourcemap.".into());
			};
			crate::sourcemap::write_snapshot(
				&project(candidate.path(), 0),
				place,
				&candidate.path().join("workspace").join(self.config.project.source()),
				self.config.project.source(),
			)?;
		}
		for (index, place) in self.places.iter().enumerate() {
			fs::remove_file(place_file(candidate.path(), index, place)?)?;
		}
		for index in 0..self.places.len() {
			fs::rename(project(candidate.path(), index), project(self.root.path(), index))?;
		}
		self.previous = self.current.replace(candidate);
		self.revision += 1;
		writeln!(
			io::stderr(),
			"Sincronización protegida · revisión {} validada",
			self.revision
		)?;
		Ok(())
	}

	fn pending(&mut self) -> Result<bool> {
		if !self.edits.pending()? {
			return Ok(false);
		}
		if self.edits.reload() {
			self.edits = watch(&self.source, self.tests.as_deref(), self.types.as_ref())?;
		}
		self.changed = Some(Instant::now());
		Ok(true)
	}

	// A newer save must supersede pending validation even at startup. Wait for
	// the first complete revision before writing dist, opening SSH or starting Rojo.
	fn next(&mut self) -> Result<Option<Review>> {
		if self.pending()? {
			self.trial = None;
			return Ok(None);
		}
		if let Some(trial) = self.trial.take() {
			if !trial.finished() {
				self.trial = Some(trial);
				return Ok(None);
			}
			let review = trial.finish();
			return Ok((!self.pending()?).then_some(review));
		}
		match self.changed {
			Some(at) if at.elapsed() < Duration::from_millis(140) => return Ok(None),
			None if self.revision > 0 => return Ok(None),
			_ => self.changed = None,
		}
		let candidate = tempfile::tempdir_in(self.root.path())?;
		let result = self.validate(candidate.path());
		if self.pending()? || INTERRUPTED.load(Ordering::Relaxed) {
			return Ok(None);
		}
		if let Some(dir) = &self.tests
			&& matches!(result, Ok(0))
		{
			let batch = trial::Batch::prepare(candidate.path(), self.config.project.source(), dir);
			if !self.pending()? && !INTERRUPTED.load(Ordering::Relaxed) {
				match batch {
					Ok(batch) => self.trial = Some(batch.start(candidate)?),
					Err(err) => return Ok(Some((candidate, Err(err)))),
				}
			}
			return Ok(None);
		}
		Ok(Some((candidate, result)))
	}

	pub fn update(&mut self) -> Result<()> {
		let Some((candidate, result)) = self.next()? else {
			return Ok(());
		};
		match result {
			Ok(0) => return self.publish(candidate),
			Ok(_) => {}
			Err(err) => writeln!(io::stderr(), "Revisión descartada · {err}")?,
		}
		writeln!(
			io::stderr(),
			"Rojo conserva la revisión {}. Corrige el error y guarda de nuevo.",
			self.revision
		)?;
		Ok(())
	}
}
