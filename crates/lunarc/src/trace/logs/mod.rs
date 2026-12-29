//! Bounded Studio log snapshots and a line-oriented follower for humans and agents.

mod output;
mod source;
mod stream;
pub use source::open_file;

pub fn latest(filter: Option<Launcher>) -> Result<Option<PathBuf>> {
	Ok(source::discover(filter)?.into_iter().next().map(|item| item.path))
}

use std::env;
use std::io::{self, IsTerminal as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use output::{Level, plain};

use crate::manifest::{self, Config};
use crate::studio::open::Launcher;
use crate::{INTERRUPTED, Result, sourcemap};

#[derive(Debug, usage_rs::Args)]
#[expect(
	clippy::struct_excessive_bools,
	reason = "These are independent command-line switches."
)]
pub struct Logs {
	/// Lee este registro en lugar del más reciente. Usa - para la entrada estándar.
	#[usage(long, value_name = "ARCHIVO", value_hint = usage_rs::ValueHint::FilePath)]
	file: Option<PathBuf>,
	/// Limita la búsqueda local a una instalación concreta.
	#[usage(long, value_enum)]
	launcher: Option<Launcher>,
	/// Enumera registros de Studio sin leer su contenido.
	#[usage(long)]
	list: bool,
	/// Carpeta del juego para traducir trazas. Se busca desde la carpeta actual.
	#[usage(long, value_name = "PROYECTO", value_hint = usage_rs::ValueHint::DirPath)]
	project: Option<PathBuf>,
	/// Busca coincidencias solo en este mapa de Rojo.
	#[usage(long, value_name = "MAPA", complete = crate::shell::places)]
	place: Option<String>,
	/// Omite el proyecto y Rojo.
	#[usage(long)]
	no_map: bool,
	/// Nivel mínimo. Incluye la pila de cada aviso o error reconocido.
	#[usage(long, value_enum)]
	level: Option<Level>,
	/// Entrega solo líneas con una ubicación de script.
	#[usage(long)]
	frames_only: bool,
	/// Incluye texto de Output. Puede contener datos privados.
	#[usage(long)]
	messages: bool,
	/// Lee las últimas N líneas físicas de archivo (200 por defecto, máximo 10000).
	#[usage(long, value_name = "N")]
	tail: Option<usize>,
	/// Limita eventos. En una consulta conserva los últimos. En vivo sale al recibir N.
	#[usage(long, value_name = "N")]
	limit: Option<usize>,
	/// Sigue el archivo elegido hasta Ctrl+C. Con --tail 0 solo muestra líneas nuevas.
	#[usage(long, short = 'f')]
	follow: bool,
	/// Con --follow, vuelve a la terminal tras este tiempo aunque no haya actividad.
	#[usage(long, value_name = "SEGUNDOS", requires = "--follow")]
	timeout: Option<u64>,
	/// Imprime un informe JSON único de la consulta o la lista.
	#[usage(long)]
	json: bool,
	/// Emite un objeto JSON por evento sin búfer. Compatible con --follow.
	#[usage(long)]
	jsonl: bool,
}

impl Logs {
	fn validate(&self) -> Result<()> {
		if self.file.is_some() && self.launcher.is_some() {
			return Err("Elige --file o --launcher.".into());
		}
		if self.list
			&& (self.file.is_some()
				|| self.project.is_some()
				|| self.place.is_some()
				|| self.level.is_some()
				|| self.messages
				|| self.no_map
				|| self.frames_only
				|| self.follow
				|| self.tail.is_some()
				|| self.limit.is_some()
				|| self.jsonl)
		{
			return Err("Usa --list únicamente con --json o --launcher.".into());
		}
		if self.no_map && (self.project.is_some() || self.place.is_some()) {
			return Err("--no-map no admite --project ni --place.".into());
		}
		if self.json && (self.follow || self.jsonl) {
			return Err("Para recibir eventos en directo usa --jsonl en lugar de --json.".into());
		}
		if self.file.as_deref() == Some(Path::new("-")) && (self.tail.is_some() || self.follow) {
			return Err("Con --file - se leen las líneas de la tubería. Omite --follow y --tail.".into());
		}
		if self.tail.is_some_and(|n| n > 10_000 || n == 0 && !self.follow) {
			return Err("Usa --tail entre 1 y 10000, o 0 con --follow.".into());
		}
		if self.limit.is_some_and(|n| !(1..=10_000).contains(&n)) {
			return Err("Usa --limit entre 1 y 10000.".into());
		}
		if self.timeout.is_some_and(|n| !(1..=86_400).contains(&n)) {
			return Err("Usa --timeout entre 1 y 86400 segundos.".into());
		}
		Ok(())
	}

	fn list(&self) -> Result<u8> {
		let files = source::discover(self.launcher)?;
		let mut out = io::stdout().lock();
		if self.json {
			writeln!(out, "{}", serde_json::json!({"ok":true,"files":files}))?;
		} else if files.is_empty() {
			writeln!(out, "Sin registros de Studio. Puedes indicar --file RUTA.")?;
		} else {
			for file in files {
				writeln!(
					out,
					"{} · {} B · {}",
					file.launcher,
					file.bytes,
					plain(&file.path.to_string_lossy())
				)?;
			}
		}
		Ok(0)
	}

	fn project(&self) -> Result<Option<Config>> {
		if self.no_map {
			return Ok(None);
		}
		let root = match &self.project {
			Some(dir) => dir.clone(),
			None => match manifest::discover()? {
				Some(dir) => dir,
				None if self.place.is_none() => return Ok(None),
				None => return Err("Para elegir --place, indica el juego con --project.".into()),
			},
		};
		env::set_current_dir(root)?;
		let config = Config::load()?;
		sourcemap::places(&config, self.place.as_ref())?;
		Ok(Some(config))
	}

	fn file(&self, path: PathBuf, origin: &'static str) -> Result<u8> {
		let mut cursor = source::Cursor::open(path, self.tail.unwrap_or(200))?;
		let mut stream = stream::Stream::new(self, self.project()?, origin);
		stream.trimmed = cursor.offset > 0;
		stream.skip_partial(cursor.partial());
		let mut buf = vec![0; 64 * 1024];
		let started = Instant::now();
		let expired = || {
			self.timeout
				.is_some_and(|s| started.elapsed() >= Duration::from_secs(s))
				|| INTERRUPTED.load(Ordering::Relaxed)
		};
		if self.follow {
			ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::Relaxed))?;
		}
		loop {
			let mut pending = cursor.remaining()?;
			while pending > 0 && !expired() {
				let len = usize::try_from(pending.min(buf.len() as u64))?;
				let n = cursor.read(&mut buf[..len])?;
				if n == 0 {
					break;
				}
				pending -= n as u64;
				if stream.push(&buf[..n])? {
					return Ok(0);
				}
			}
			if !self.follow {
				return stream.finish();
			}
			if expired() {
				return Ok(if INTERRUPTED.load(Ordering::Relaxed) { 130 } else { 0 });
			}
			std::thread::sleep(Duration::from_millis(150));
			if cursor.refresh()? {
				stream.reset();
			}
		}
	}

	pub fn run(self) -> Result<u8> {
		self.validate()?;
		if self.list {
			return self.list();
		}
		if let Some(path) = &self.file {
			if path == Path::new("-") {
				if io::stdin().is_terminal() {
					return Err("Pasa un registro por la entrada estándar o usa --file ARCHIVO.".into());
				}
				return stream::Stream::new(&self, self.project()?, "stdin").pipe();
			}
			// Resolve relative input before entering the project for source mapping.
			return self.file(std::path::absolute(path)?, "file");
		}
		let source = source::discover(self.launcher)?
			.into_iter()
			.next()
			.ok_or("Sin registros de Studio. Abre Studio o indica --file RUTA. Para una tubería usa --file -.")?;
		self.file(source.path, source.launcher)
	}
}
