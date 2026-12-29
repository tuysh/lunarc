//! Locate Studio Output frames against the current Rojo tree without compiling or running the project.

mod frames;
pub mod logs;
#[cfg(feature = "typescript-traces")]
mod typescript;

use std::collections::HashMap;
use std::env;
use std::fmt;
use std::io::{self, BufRead, IsTerminal as _, Write as _};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::manifest::{Config, Language, ProjectDir};
use crate::{Result, sourcemap};

#[derive(Debug, usage_rs::Args)]
pub struct Trace {
	/// Línea de Output o traza entre comillas. Si se omite se lee la entrada estándar.
	#[usage(arg, value_name = "TRAZA")]
	text: Option<String>,
	/// Traduce el texto seleccionado recibido en `LUNARC_EDITOR_SELECTION`.
	#[usage(long)]
	from_editor: bool,
	/// Carpeta con lunarc.toml. Se busca desde la carpeta actual si se omite.
	#[usage(long, value_name = "PROYECTO", value_hint = usage_rs::ValueHint::DirPath)]
	project: Option<PathBuf>,
	/// Limita la consulta a un solo mapa.
	#[usage(long, value_name = "MAPA", complete = crate::shell::places)]
	place: Option<String>,
	/// Devuelve las ubicaciones y los motivos de las líneas sin traducir en JSON.
	#[usage(long)]
	json: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Frame {
	row: usize,
	instance: String,
	line: u32,
	column: Option<u32>,
	from_player: bool,
	matches: Vec<Match>,
}

#[derive(Clone, Serialize)]
struct Location {
	file: PathBuf,
	line: u32,
	column: Option<u32>,
}

impl fmt::Display for Location {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}:{}", self.file.display(), self.line)?;
		if let Some(col) = self.column {
			write!(f, ":{col}")?;
		}
		Ok(())
	}
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum Reason {
	MissingLine,
	#[cfg(feature = "typescript-traces")]
	MissingMap,
	#[cfg(feature = "typescript-traces")]
	InvalidMap,
	#[cfg(feature = "typescript-traces")]
	MissingSource,
	#[cfg(feature = "typescript-traces")]
	Stale,
	#[cfg(feature = "typescript-traces")]
	Unmapped,
	#[cfg(not(feature = "typescript-traces"))]
	Light,
}

impl Reason {
	const fn message(self) -> &'static str {
		match self {
			Self::MissingLine => "Esa línea no existe en la copia local.",
			#[cfg(feature = "typescript-traces")]
			Self::MissingMap => "Sin mapa V3. Activa sourceMap y vuelve a compilar.",
			#[cfg(feature = "typescript-traces")]
			Self::InvalidMap => "Mapa de fuentes inválido.",
			#[cfg(feature = "typescript-traces")]
			Self::MissingSource => "No se encontró una fuente TypeScript local.",
			#[cfg(feature = "typescript-traces")]
			Self::Stale => "La fuente cambió desde la compilación.",
			#[cfg(feature = "typescript-traces")]
			Self::Unmapped => "Sin traducción para esta posición.",
			#[cfg(not(feature = "typescript-traces"))]
			Self::Light => "Para traducir a TypeScript ejecuta setup sin --luau-only desde el repositorio completo.",
		}
	}
}

#[derive(Serialize)]
struct Match {
	place: String,
	path: Vec<String>,
	generated: Location,
	source: Option<Location>,
	reason: Option<Reason>,
}

fn local_file(root: &Path, file: &Path) -> Option<PathBuf> {
	let real = file.canonicalize().ok()?;
	let local = real.strip_prefix(root).ok()?;
	real.is_file().then(|| local.to_owned())
}

#[derive(Default)]
struct Resolver {
	lines: HashMap<PathBuf, usize>,
	#[cfg(feature = "typescript-traces")]
	maps: typescript::Maps,
}

impl Resolver {
	fn lookup(
		&mut self,
		root: &Path,
		generated: &Location,
		language: Language,
	) -> std::result::Result<Location, Reason> {
		let lines = self
			.lines
			.entry(generated.file.clone())
			.or_insert_with(|| std::fs::read_to_string(&generated.file).map_or(0, |source| source.lines().count()));
		if generated.line as usize > *lines {
			return Err(Reason::MissingLine);
		}
		if language == Language::Luau {
			return Ok(generated.clone());
		}
		#[cfg(feature = "typescript-traces")]
		{
			self.maps.original(root, generated)
		}
		#[cfg(not(feature = "typescript-traces"))]
		{
			let _ = root;
			Err(Reason::Light)
		}
	}
}

fn locate<'a>(config: &Config, frames: impl IntoIterator<Item = &'a mut Frame>, alias: Option<&String>) -> Result<()> {
	let mut frames: Vec<_> = frames.into_iter().collect();
	if frames.is_empty() {
		return Ok(());
	}
	let root = env::current_dir()?;
	let mut requested: HashMap<String, Vec<usize>> = HashMap::new();
	for (i, frame) in frames.iter().enumerate() {
		requested.entry(frame.instance.clone()).or_default().push(i);
	}
	let mut resolver = Resolver::default();
	for place in sourcemap::places(config, alias)? {
		let tree = sourcemap::read(config, place)?;
		tree.visit(&mut |node, path| {
			if !matches!(node.class_name.as_str(), "Script" | "LocalScript" | "ModuleScript") {
				return;
			}
			// Different trees can have the same dotted display name. Keep every match.
			let dotted = requested.get(&path.join("."));
			let slashed = if path.len() > 1 {
				requested.get(&path.join("/"))
			} else {
				None
			};
			for &i in dotted.into_iter().chain(slashed).flatten() {
				let frame = &mut *frames[i];
				for file in &node.file_paths {
					if !matches!(file.extension().and_then(|s| s.to_str()), Some("lua" | "luau")) {
						continue;
					}
					let Some(local) = local_file(&root, file) else { continue };
					let generated = Location {
						file: local,
						line: frame.line,
						column: frame.column,
					};
					let (source, reason) = match resolver.lookup(&root, &generated, config.project.language) {
						Ok(position) => (Some(position), None),
						Err(reason) => (None, Some(reason)),
					};
					frame.matches.push(Match {
						place: place.alias.clone(),
						path: path.to_vec(),
						generated,
						source,
						reason,
					});
				}
			}
		});
	}
	Ok(())
}

fn read_frames(input: impl BufRead) -> io::Result<Vec<Frame>> {
	let mut frames = Vec::new();
	for (row, line) in input.lines().enumerate() {
		if let Some(frame) = frames::parse(row + 1, &line?) {
			frames.push(frame);
		}
	}
	Ok(frames)
}

impl Trace {
	pub fn run(self) -> Result<u8> {
		let mut frames = match (self.text, self.from_editor) {
			(Some(_), true) => return Err("Elige una traza entre comillas o --from-editor.".into()),
			(None, true) => {
				let text =
					env::var("LUNARC_EDITOR_SELECTION").map_err(|_| "Selecciona una traza de Studio en el editor.")?;
				read_frames(text.as_bytes())?
			}
			(Some(text), false) => read_frames(text.as_bytes())?,
			(None, false) if io::stdin().is_terminal() => {
				return Err("Pega una línea entre comillas o usa lunarc trace < salida.txt.".into());
			}
			(None, false) => read_frames(io::stdin().lock())?,
		};
		if frames.is_empty() {
			return Err("No hay líneas de Studio. Prueba lunarc trace 'ServerScriptService.Main.main:5'.".into());
		}
		let dir = match self.project {
			Some(path) => path,
			None => ProjectDir::default().root()?,
		};
		env::set_current_dir(dir)?;
		let config = Config::load()?;
		locate(&config, &mut frames, self.place.as_ref())?;
		let ok = frames.iter().all(|f| !f.matches.is_empty());
		let mut out = io::stdout().lock();
		if self.json {
			writeln!(out, "{}", serde_json::json!({"ok":ok, "frames":frames}))?;
		} else {
			for frame in frames {
				writeln!(out, "{}:{}", frame.instance, frame.line)?;
				if frame.matches.is_empty() {
					writeln!(
						out,
						"  Sin coincidencias locales. Revisa el mapa y la versión del juego."
					)?;
				}
				for item in frame.matches {
					let location = item.source.as_ref().unwrap_or(&item.generated);
					write!(out, "  {} · {location}", item.place)?;
					if let Some(reason) = item.reason {
						write!(out, " · {}", reason.message())?;
					}
					writeln!(out)?;
				}
			}
		}
		Ok(u8::from(!ok))
	}
}
