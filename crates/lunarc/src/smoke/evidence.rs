//! Verify just the protocol markers. Do not interpret arbitrary console text,
//! save messages, or combine runs to fill gaps in a transcript.

use std::io::{self, IsTerminal as _, Read, Seek as _, SeekFrom};
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{Check, Trial};
use crate::Result;
use crate::manifest::Config;
use crate::trace::logs;

const WINDOW: u64 = 8 * 1024 * 1024;
const START: &str = "LunarcSmoke1/";

fn read(source: impl Read) -> Result<Vec<u8>> {
	let mut data = Vec::new();
	source.take(WINDOW + 1).read_to_end(&mut data)?;
	if data.len() as u64 > WINDOW {
		return Err("Usa un registro de Studio o una entrada estándar de hasta 8 MiB.".into());
	}
	Ok(data)
}

fn snapshot(path: &Path) -> Result<Vec<u8>> {
	if path.ancestors().any(Path::is_symlink) {
		return Err("El registro o una de sus carpetas es un enlace.".into());
	}
	let mut file = logs::open_file(path)?;
	let len = file.metadata()?.len();
	let start = len.saturating_sub(WINDOW);
	file.seek(SeekFrom::Start(start))?;
	let mut data = read(file.take(len - start))?;
	if data.len() as u64 != len - start {
		return Err("El registro cambió. Repite la comprobación.".into());
	}
	if start != 0 {
		let end = data.iter().position(|&b| b == b'\n').map_or(data.len(), |n| n + 1);
		data.drain(..end);
	}
	Ok(data)
}

#[derive(Default)]
enum State<'a> {
	#[default]
	Waiting,
	Started,
	Ready,
	Result(&'a str, &'a str),
	Timeout,
	Conflict,
	Invalid,
}

fn outcome(value: &str) -> bool {
	matches!(value, "ok" | "error" | "missing" | "ambiguous")
}

impl<'a> State<'a> {
	fn step(&self, value: &'a str) -> Self {
		match (self, value) {
			(Self::Waiting, "start") => Self::Started,
			(Self::Started, "ready") => Self::Ready,
			(Self::Started | Self::Ready, "timeout") => Self::Timeout,
			(Self::Started | Self::Ready, "conflict") => Self::Conflict,
			(Self::Ready, value)
				if let Some((server, client)) = value.strip_prefix("result/").and_then(|s| s.split_once('/'))
					&& outcome(server)
					&& outcome(client) =>
			{
				Self::Result(server, client)
			}
			_ => Self::Invalid,
		}
	}

	const fn pending(&self) -> bool {
		matches!(self, Self::Waiting | Self::Started | Self::Ready)
	}

	fn report(&self, trial: &Trial) -> Value {
		let (state, hint) = match self {
			Self::Waiting => (
				"incomplete",
				"Falta el inicio del servidor. Abre la copia correcta en Play y elige su registro.",
			),
			Self::Started => (
				"incomplete",
				"El servidor inició. Falta el cliente de Play. Con Run no se conecta un jugador.",
			),
			Self::Ready => (
				"incomplete",
				"El cliente conectó. Falta confirmar la vuelta del mensaje y ambas comprobaciones.",
			),
			Self::Timeout => (
				"timeout",
				"Se agotó el tiempo de la prueba en Studio. Revisa Output en ambos lados.",
			),
			Self::Conflict => (
				"conflict",
				"No se pudo aislar un jugador y un canal. Prepara otra copia y usa Play Solo.",
			),
			Self::Invalid => (
				"invalid",
				"Se mezclaron sesiones, faltan pasos o el registro está dañado. Prepara otra copia.",
			),
			Self::Result("ok", "ok") => (
				"passed",
				"El registro confirma el intercambio de Play y las comprobaciones solicitadas.",
			),
			Self::Result(_, _) => (
				"failed",
				"Falló una comprobación de Play. Revisa la ruta o las trazas del lado indicado.",
			),
		};
		let mut data = json!({"kind":"smoke","ok":state=="passed","state":state,"hint":hint,
			"seconds":trial.settings.seconds,"serverPath":!trial.settings.server.is_empty(),
			"clientPath":!trial.settings.client.is_empty(),"roundTrip":matches!(self,Self::Result(..))});
		if let Self::Result(server, client) = self {
			data["server"] = json!(server);
			data["client"] = json!(client);
		}
		data
	}
}

fn parse<'a>(id: &str, bytes: &'a [u8]) -> State<'a> {
	let mut session = None;
	let mut state = State::Waiting;
	let prefix = format!("{START}{id}/");
	for raw in bytes.split_inclusive(|b| *b == b'\n') {
		let Some(row) = raw.strip_suffix(b"\n").and_then(|s| std::str::from_utf8(s).ok()) else {
			continue;
		};
		let payload = row.split_once("[FLog::Output]").map_or(row, |(_, text)| text).trim();
		let payload = payload.strip_prefix("[Server]").unwrap_or(payload).trim_start();
		let Some(marker) = payload.strip_prefix(&prefix) else {
			continue;
		};
		let Some((token, step)) = marker.split_once('/') else {
			return State::Invalid;
		};
		if token.len() != 32
			|| !token.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
			|| *session.get_or_insert(token) != token
		{
			return State::Invalid;
		}
		state = state.step(step);
		if matches!(state, State::Invalid) {
			break;
		}
	}
	state
}

pub(super) fn review(trial: &Trial, log: &Path) -> Result<Value> {
	Ok(parse(&trial.id, &snapshot(log)?).report(trial))
}

impl Check {
	pub(super) fn check(&self, cwd: &Path, config: &Config) -> Result<(u8, Value)> {
		let trial = Trial::load(config, &self.folder)?;
		let file = self.file.as_deref();
		let stdin = file == Some(Path::new("-"));
		if self.wait > 180 || stdin && self.wait != 0 {
			return Err("Usa --wait de 0 a 180 segundos solo con archivos de registro.".into());
		}
		if stdin && io::stdin().is_terminal() {
			return Err("Usa una tubería o indica un registro en --file.".into());
		}
		let deadline = Instant::now() + Duration::from_secs(self.wait);
		let mut selected = file.map(|p| cwd.join(p));
		let data = loop {
			if selected.is_none() {
				selected = logs::latest(self.launcher)?;
			}
			let bytes = match selected.as_deref() {
				_ if stdin => read(io::stdin().lock())?,
				Some(path) if self.wait > 0 && !path.is_symlink() && !path.try_exists()? => Vec::new(),
				Some(path) => snapshot(path)?,
				None => Vec::new(),
			};
			let state = parse(&trial.id, &bytes);
			if !state.pending() || Instant::now() >= deadline {
				break state.report(&trial);
			}
			std::thread::sleep(
				deadline
					.saturating_duration_since(Instant::now())
					.min(Duration::from_millis(400)),
			);
			if file.is_none() && matches!(state, State::Waiting) {
				selected = None;
			}
		};
		if self.wait != 0 || stdin {
			let current = Trial::load(&Config::load()?, &self.folder)?;
			if current.id != trial.id || current.copy_sha256 != trial.copy_sha256 {
				return Err("La copia cambió durante la espera.".into());
			}
		}
		Ok((u8::from(data["ok"] != true), data))
	}
}
