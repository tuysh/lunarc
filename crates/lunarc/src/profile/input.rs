//! Read only marked measurements. Reassemble interleaved chunks and bind
//! every frame to one immutable set of conditions before doing statistics.
use std::collections::BTreeMap;
use std::io::{self, IsTerminal as _, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::compare::{Samples, Series, Trial};
use crate::{Result, trace::logs};

pub(super) const BLOCK: usize = 24;
pub(super) const MAX_RUNS: usize = 30;
pub(super) const MAX_US: u32 = 60_000_000;
pub(super) const MAX_MEMORY: u32 = 1_000_000_000;
const MAX_BYTES: u64 = 32 * 1024 * 1024;
const BAD: &str = "Medición LunarcPerf1 inválida, incompleta o de otra versión. Copia todas sus líneas sin editarlas.";
const MIXED: &str = "Las pruebas tienen condiciones distintas. Revisa contexto, recorrido, equipo, motor, resolución, jugadores, muestras y calentamiento.";

pub(super) fn tag(s: &str) -> bool {
	(1..=48).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Conditions {
	pub(super) side: String,
	pub(super) scene: String,
	pub(super) setup: String,
	pub(super) engine: String,
	pub(super) frames: usize,
	pub(super) warmup: usize,
	pub(super) width: u16,
	pub(super) height: u16,
	pub(super) players: u16,
}

impl Conditions {
	pub(super) fn valid(&self) -> bool {
		let screen = match self.side.as_str() {
			"client" => (1..=32768).contains(&self.width) && (1..=32768).contains(&self.height),
			"server" => self.width == 0 && self.height == 0,
			_ => false,
		};
		screen
			&& tag(&self.scene)
			&& tag(&self.setup)
			&& tag(&self.engine)
			&& self.players <= 1000
			&& (60..=3600).contains(&self.frames)
			&& self.warmup <= 1800
	}
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Chunk {
	conditions: Conditions,
	run: String,
	offset: usize,
	build: String,
	memory: [u32; 2],
	us: Vec<u32>,
}

fn guid(s: &str) -> bool {
	s.len() == 36
		&& s.bytes().enumerate().all(|(i, b)| {
			if matches!(i, 8 | 13 | 18 | 23) {
				b == b'-'
			} else {
				b.is_ascii_hexdigit()
			}
		})
}

impl Chunk {
	fn valid(&self) -> bool {
		self.conditions.valid()
			&& guid(&self.run)
			&& tag(&self.build)
			&& self.offset.is_multiple_of(BLOCK)
			&& self.offset < self.conditions.frames
			&& self.us.len() == (self.conditions.frames - self.offset).min(BLOCK) * 2
			&& self.us.iter().all(|&n| n <= MAX_US)
			&& self.memory.iter().all(|&n| n <= MAX_MEMORY)
	}
}

struct Assembly {
	side: usize,
	memory: [u32; 2],
	chunks: BTreeMap<usize, Vec<u32>>,
}

#[derive(Default)]
struct Session {
	builds: [String; 2],
	conditions: Option<Conditions>,
	by_id: BTreeMap<String, usize>,
	runs: Vec<Assembly>,
}

impl Session {
	fn add(&mut self, c: Chunk, side: usize) -> Result<()> {
		let build = &mut self.builds[side];
		if build.is_empty() {
			build.clone_from(&c.build);
		}
		if *build != c.build {
			return Err("Hay varias revisiones en un registro. Selecciona dos con --base y --candidate.".into());
		}
		if self.conditions.get_or_insert_with(|| c.conditions.clone()) != &c.conditions {
			return Err(MIXED.into());
		}
		let index = *self.by_id.entry(c.run.to_ascii_lowercase()).or_insert(self.runs.len());
		if index == self.runs.len() {
			if self.runs.iter().filter(|r| r.side == side).count() >= MAX_RUNS {
				return Err("Usa como máximo 30 vueltas de cada revisión.".into());
			}
			self.runs.push(Assembly {
				side,
				memory: c.memory,
				chunks: BTreeMap::new(),
			});
		}
		let run = &mut self.runs[index];
		if run.side != side || run.memory != c.memory || run.chunks.insert(c.offset, c.us).is_some() {
			return Err("Vuelta repetida o inconsistente. No mezcles dos copias de la misma captura.".into());
		}
		Ok(())
	}

	fn parse(&mut self, data: &[u8], side: Option<usize>) -> Result<()> {
		for raw in data.split(|b| *b == b'\n') {
			let text = String::from_utf8_lossy(raw);
			let start = text
				.split_once("[FLog::Output]")
				.map_or_else(|| text.as_ref(), |(_, body)| body)
				.trim();
			let (prefix, line) = [("[Client]", "client"), ("[Server]", "server")]
				.into_iter()
				.find_map(|(head, name)| start.strip_prefix(head).map(|body| (Some(name), body.trim_start())))
				.unwrap_or((None, start));
			if !line.starts_with("LunarcPerf") {
				continue;
			}
			if line.len() > 2048 || matches!(text, std::borrow::Cow::Owned(_)) {
				return Err(BAD.into());
			}
			let json = line.strip_prefix("LunarcPerf1 ").ok_or(BAD)?;
			let c: Chunk = serde_json::from_str(json).map_err(|_| BAD)?;
			if !c.valid() || prefix.is_some_and(|s| s != c.conditions.side) {
				return Err(BAD.into());
			}
			let Some(group) = side.or_else(|| self.builds.iter().position(|s| *s == c.build)) else {
				continue;
			};
			self.add(c, group)?;
		}
		Ok(())
	}

	fn finish(self) -> Result<Samples> {
		let conditions = self
			.conditions
			.ok_or("Faltan líneas LunarcPerf1 de las dos revisiones.")?;
		let mut series = self.builds.map(|build| Series {
			build,
			runs: Vec::new(),
		});
		for input in self.runs {
			if input.chunks.len() != conditions.frames.div_ceil(BLOCK) {
				return Err(BAD.into());
			}
			let us: Vec<u32> = input.chunks.into_values().flatten().collect();
			let trial = Trial::measure(&us, input.memory)?;
			series[input.side].runs.push(trial);
		}
		if series.iter().any(|s| s.runs.is_empty()) {
			return Err("Faltan vueltas de una revisión. Comprueba los archivos y sus etiquetas.".into());
		}
		let [base, candidate] = series;
		if base.build == candidate.build {
			return Err("Usa etiquetas --build distintas para cada revisión.".into());
		}
		Ok(Samples {
			conditions,
			base,
			candidate,
		})
	}
}

pub(super) fn read(files: &[PathBuf], labels: Option<[String; 2]>) -> Result<Samples> {
	let mut session = Session::default();
	let combined = labels.is_some();
	if let Some(names) = labels {
		if names[0] == names[1] || !names.iter().all(|name| tag(name)) || files.len() != 1 {
			return Err("Selecciona dos etiquetas distintas con --base y --candidate y un registro común.".into());
		}
		session.builds = names;
	} else if files.len() != 2 {
		return Err(
			"Indica dos registros o uno solo con --base y --candidate. También puedes probar --example.".into(),
		);
	}
	let mut left = MAX_BYTES;
	for (index, path) in files.iter().enumerate() {
		let mut buf = Vec::new();
		if path == Path::new("-") {
			if !combined || io::stdin().is_terminal() {
				return Err("Para usar -, pasa un registro por una tubería con --base y --candidate.".into());
			}
			io::stdin().lock().take(left + 1).read_to_end(&mut buf)?;
		} else {
			if path.ancestors().any(Path::is_symlink) {
				return Err("Selecciona registros sin enlaces simbólicos.".into());
			}
			logs::open_file(path)?.take(left + 1).read_to_end(&mut buf)?;
		}
		left = left
			.checked_sub(u64::try_from(buf.len())?)
			.ok_or("Usa registros de hasta 32 MiB en total.")?;
		session.parse(&buf, (!combined).then_some(index))?;
	}
	session.finish()
}
