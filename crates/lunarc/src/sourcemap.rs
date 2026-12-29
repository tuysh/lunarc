//! Read Rojo's actual instance tree for editor integration and project diagnostics.

use std::env;
use std::fs;
use std::io::{self, BufRead, BufReader, Read as _, Seek as _, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::manifest::{Config, Language, Layout, Place, ProjectDir};
use crate::{INTERRUPTED, Inputs, Processes, Result, compiler_path, run, selection};

pub const OUTPUT: &str = ".lunarc/sourcemap.json";

#[derive(Debug, usage_rs::Args)]
pub struct Sourcemap {
	#[usage(flatten)]
	project: ProjectDir,
	/// Mapa para el editor. Si hay varios, elige uno.
	#[usage(long, value_name = "MAPA", complete = crate::shell::places)]
	place: Option<String>,
	/// Actualiza el mapa cuando cambie el árbol de Rojo.
	#[usage(long, short = 'w')]
	watch: bool,
	/// Actualiza .lunarc/sourcemap.json en vez de imprimir JSON.
	#[usage(long)]
	write: bool,
	/// Lee la salida existente de TypeScript, por ejemplo con dev activo.
	#[usage(long)]
	no_compile: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
	pub name: String,
	pub class_name: String,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub file_paths: Vec<PathBuf>,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub children: Vec<Self>,
	#[serde(flatten)]
	extra: serde_json::Map<String, serde_json::Value>,
}

impl Node {
	// Rojo's relative paths are relative to its project file. Ask for absolute
	// paths first so nested .project.json files work from the game root too.
	fn remap(&mut self, root: &Path, prefix: &Path) {
		for path in &mut self.file_paths {
			if let Ok(relative) = path.strip_prefix(root) {
				*path = prefix.join(relative);
			}
		}
		for child in &mut self.children {
			child.remap(root, prefix);
		}
	}

	pub fn visit(&self, callback: &mut impl FnMut(&Self, &[String])) {
		fn visit_node(node: &Node, path: &mut Vec<String>, callback: &mut impl FnMut(&Node, &[String])) {
			callback(node, path);
			for child in &node.children {
				path.push(child.name.clone());
				visit_node(child, path, callback);
				path.pop();
			}
		}
		visit_node(self, &mut Vec::new(), callback);
	}
}

pub fn prepare(config: &Config, skip: bool) -> Result<u8> {
	if skip || config.project.language == Language::Luau {
		return Ok(0);
	}
	let mut inputs = Inputs::default();
	let mut compiler = inputs.compiler(config, &compiler_path())?;
	// Keep stdout exclusively for the requested machine-readable data.
	compiler.stdout(io::stderr());
	run(&mut [compiler], false)
}

pub fn places<'a>(config: &'a Config, alias: Option<&String>) -> Result<Vec<&'a Place>> {
	let (places, _) = selection(config, alias.map_or(&[], std::slice::from_ref), false)?;
	if places.is_empty() {
		return Err("Faltan mapas en [rojo]. Consulta lunarc list.".into());
	}
	Ok(places)
}

pub fn single<'a>(config: &'a Config, alias: Option<&String>) -> Result<&'a Place> {
	let places = places(config, alias)?;
	if let [place] = places.as_slice() {
		return Ok(place);
	}
	let names = places.iter().map(|p| p.alias.as_str()).collect::<Vec<_>>().join(", ");
	Err(format!("Selecciona un lugar con --place MAPA. Opciones: {names}.").into())
}

fn command(file: &Path) -> Command {
	let mut command = Command::new(env::var_os("LUNARC_ROJO").unwrap_or_else(|| "rojo".into()));
	command
		.arg("sourcemap")
		.arg(file)
		.args(["--absolute", "--include-non-scripts"]);
	command
}

fn parse(bytes: &[u8], place: &Place, snapshot: Option<(&Path, &Path)>) -> Result<Node> {
	let mut node: Node =
		serde_json::from_slice(bytes).map_err(|e| format!("Sourcemap de {} inválido: {e}", place.alias))?;
	if matches!(place.layout, Layout::Paths(_)) {
		// The temporary .project.json only exists while the generator is alive.
		node.file_paths = vec![PathBuf::from("lunarc.toml")];
	}
	if let Some((source, original)) = snapshot {
		node.remap(source, original);
	}
	node.remap(&env::current_dir()?, Path::new(""));
	Ok(node)
}

pub fn read(config: &Config, place: &Place) -> Result<Node> {
	let mut inputs = Inputs::default();
	let file = inputs.rojo(config, place)?;
	read_file(&file, place, None)
}

// Status only needs the tree. Bound both the time spent waiting and the
// bytes deserialized, and keep Rojo's project-specific errors out of JSON.
pub fn inspect(config: &Config, place: &Place, limit: u64) -> Result<Node> {
	let mut inputs = Inputs::default();
	let mut cmd = command(&inputs.rojo(config, place)?);
	let mut output = tempfile::tempfile()?;
	cmd.stdin(Stdio::null())
		.stderr(Stdio::null())
		.stdout(output.try_clone()?);
	if crate::runner::review(cmd, Duration::from_secs(15))? != 0 || output.metadata()?.len() > limit {
		return Err("No se pudo obtener el mapa para el diagnóstico del editor.".into());
	}
	let mut bytes = Vec::new();
	output.rewind()?;
	output.take(limit).read_to_end(&mut bytes)?;
	parse(&bytes, place, None)
}

fn read_file(file: &Path, place: &Place, snapshot: Option<(&Path, &Path)>) -> Result<Node> {
	let output = command(file).stderr(Stdio::inherit()).output()?;
	if !output.status.success() {
		return Err(format!("Rojo no pudo leer {}. Comprueba las rutas del mapa.", place.alias).into());
	}
	parse(&output.stdout, place, snapshot)
}

pub fn snapshot(file: &Path, place: &Place, source: &Path, original: &Path) -> Result<Node> {
	read_file(file, place, Some((source, original)))
}

pub fn write_snapshot(file: &Path, place: &Place, source: &Path, original: &Path) -> Result<()> {
	let node = snapshot(file, place, source, original)?;
	emit(&node, true)
}

fn pending_map(node: &Node) -> Result<NamedTempFile> {
	let dir = Path::new(".lunarc");
	let output = Path::new(OUTPUT);
	if dir.is_symlink() || output.is_symlink() {
		return Err(format!("Se rechazó un enlace simbólico en {OUTPUT}.").into());
	}
	fs::create_dir_all(dir)?;
	let mut tmp = NamedTempFile::new_in(dir)?;
	serde_json::to_writer(&mut tmp, node)?;
	Ok(tmp)
}

/// Two editors can start together. Never replace a map selected by the user
/// or the last valid snapshot from a running safe-sync session.
pub fn init_missing(config: &Config, place: &Place) -> Result<()> {
	let path = Path::new(OUTPUT);
	if Path::new(".lunarc").is_symlink() || path.is_symlink() || (path.try_exists()? && !path.is_file()) {
		return Err(format!("Se necesita un archivo normal en {OUTPUT}.").into());
	}
	if path.is_file() {
		return Ok(());
	}
	let node = read(config, place)?;
	match pending_map(&node)?.persist_noclobber(path) {
		Ok(_) => Ok(()),
		Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists && !path.is_symlink() && path.is_file() => Ok(()),
		Err(e) => Err(e.into()),
	}
}

fn emit(node: &Node, write: bool) -> Result<()> {
	if !write {
		let mut out = io::stdout().lock();
		serde_json::to_writer(&mut out, node)?;
		writeln!(out)?;
		return Ok(());
	}
	pending_map(node)?.persist(OUTPUT)?;
	writeln!(io::stderr(), "Rojo · {} → {OUTPUT}", node.name)?;
	Ok(())
}

impl Sourcemap {
	pub fn run(&self) -> Result<u8> {
		env::set_current_dir(self.project.root()?)?;
		ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::Relaxed))?;
		let config = Config::load()?;
		let place = single(&config, self.place.as_ref())?;
		let status = prepare(&config, self.no_compile)?;
		if status != 0 {
			return Ok(status);
		}
		if !self.watch {
			emit(&read(&config, place)?, self.write)?;
			return Ok(0);
		}
		let mut inputs = Inputs::default();
		let mut guard = Processes::default();
		let watch = Watch::start(&config, place, &mut inputs, &mut guard)?;
		loop {
			watch.update(self.write)?;
			if let Some(code) = guard.poll(true)? {
				return Ok(code);
			}
			std::thread::sleep(Duration::from_millis(50));
		}
	}
}

/// Keep the Rojo watcher itself in the session so that no helper survives Ctrl+C.
pub struct Watch<'a> {
	place: &'a Place,
	lines: mpsc::Receiver<io::Result<String>>,
}

impl<'a> Watch<'a> {
	pub fn start(config: &Config, place: &'a Place, inputs: &mut Inputs, children: &mut Processes) -> Result<Self> {
		let file = inputs.rojo(config, place)?;
		let child = children.start(command(&file).arg("--watch").stdout(Stdio::piped()))?;
		let stdout = child.stdout.take().ok_or("Falta la salida de Rojo.")?;
		let (tx, lines) = mpsc::sync_channel(1);
		std::thread::spawn(move || {
			for line in BufReader::new(stdout).lines() {
				if tx.send(line).is_err() {
					break;
				}
			}
		});
		Ok(Self { place, lines })
	}

	pub fn update(&self, write: bool) -> Result<()> {
		if let Ok(line) = self.lines.try_recv() {
			emit(&parse(line?.as_bytes(), self.place, None)?, write)?;
		}
		Ok(())
	}
}
