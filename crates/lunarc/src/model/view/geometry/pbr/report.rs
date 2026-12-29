//! Only ordinal piece IDs and canonical Lunarc zone IDs leave the decoder.
//! Rebuild all prose from validated measurements even for an imported JSON.
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::Result;

const INVALID: &str = "Revisa el informe de materiales. Vuelve a medir el GLB de origen.";
const FOCUS: &str = "Elige una pieza del GLB por orden (P1, P2…) o por su código de entrega, por ejemplo Z001_0004.";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Distribution {
	pub(super) p05: f64,
	pub(super) p50: f64,
	pub(super) p95: f64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Readings {
	pub(super) visible: u32,
	pub(super) partial: u32,
	pub(super) green: Option<f64>,
	pub(super) blue: Option<f64>,
	pub(super) luminance: Distribution,
	pub(super) roughness: Distribution,
	pub(super) metalness: Distribution,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)]
pub(super) struct Metrics {
	pub(super) samples: u32,
	pub(super) base_map: bool,
	pub(super) packed_map: bool,
	pub(super) normal_map: bool,
	pub(super) vertex_color: bool,
	pub(super) roughness_factor: f64,
	pub(super) metallic_factor: f64,
	pub(super) alpha: String,
	pub(super) emission: bool,
	pub(super) extra: bool,
	pub(super) readings: Option<Readings>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Piece {
	pub(super) index: u32,
	pub(super) key: Option<String>,
	pub(super) surfaces: Vec<Metrics>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Inventory {
	pub(super) part_count: u32,
	pub(super) surface_count: u32,
	pub(super) focus: Option<u32>,
	pub(super) pieces: Vec<Piece>,
}

pub(super) fn identifier(name: &str) -> Option<&str> {
	let key = name.split_whitespace().next()?;
	let (zone, id) = key.strip_prefix('Z')?.split_once('_')?;
	(zone.len() == 3
		&& id.len() == 4
		&& zone.bytes().chain(id.bytes()).all(|b| b.is_ascii_digit())
		&& zone != "000"
		&& id != "0000")
		.then_some(key)
}

pub(super) fn resolve<'a>(pieces: impl Iterator<Item = (u32, Option<&'a str>)>, focus: &str) -> Result<u32> {
	let mut matches = pieces.filter(|(i, k)| focus == format!("P{i}") || *k == Some(focus));
	let (index, _) = matches.next().ok_or(FOCUS)?;
	if matches.next().is_some() {
		return Err("Código de entrega repetido. Usa el índice de la pieza P1, P2…".into());
	}
	Ok(index)
}

const fn unit(n: f64) -> bool {
	n >= 0.0 && n <= 1.0
}

impl Distribution {
	fn valid(&self) -> bool {
		unit(self.p05) && self.p05 <= self.p50 && self.p50 <= self.p95 && unit(self.p95)
	}
	fn line(&self, name: &str) -> String {
		format!("{name} · {} / {} / {}.", self.p05, self.p50, self.p95)
	}
}

impl Metrics {
	fn validate(&self, budget: u32) -> Result<()> {
		if !unit(self.roughness_factor)
			|| !unit(self.metallic_factor)
			|| !matches!(self.alpha.as_str(), "MASK" | "OPAQUE" | "BLEND")
			|| (self.samples != 0 && self.samples != budget)
		{
			return Err(INVALID.into());
		}
		let Some(m) = &self.readings else {
			return if self.alpha == "OPAQUE" && self.samples != 0 {
				Err(INVALID.into())
			} else {
				Ok(())
			};
		};
		if !(1..=self.samples).contains(&m.visible)
			|| m.partial > m.visible
			|| (m.partial > 0 && self.alpha != "BLEND")
			|| (self.alpha == "OPAQUE" && m.visible != self.samples)
			|| !m.luminance.valid()
			|| !m.roughness.valid()
			|| !m.metalness.valid()
		{
			return Err(INVALID.into());
		}
		for (raw, scale, values) in [
			(m.green, self.roughness_factor, &m.roughness),
			(m.blue, self.metallic_factor, &m.metalness),
		] {
			if raw.is_some() != self.packed_map
				|| !unit(raw.unwrap_or(1.0))
				|| values.p95 > scale + 0.001
				|| raw.unwrap_or(1.0).mul_add(scale, -values.p50).abs() > 0.0016
				|| (!self.packed_map && (values.p05 - values.p95).abs() > 0.0001)
			{
				return Err(INVALID.into());
			}
		}
		Ok(())
	}

	fn lines(&self, id: &str, focus: bool, rows: &mut Vec<String>) -> Result<()> {
		let Some(m) = &self.readings else {
			let problem = if self.samples == 0 {
				"Sin triángulos con área."
			} else {
				"Sin muestras visibles tras aplicar alfa. Revisa la máscara y las UV."
			};
			rows.push(format!("{id} · {problem}"));
			return Ok(());
		};
		let mut info = format!(
			"{id} · Y {} · Rugosidad {} · Metal {}.",
			m.luminance.p50, m.roughness.p50, m.metalness.p50
		);
		if self.extra {
			info.push_str(" Material con extensiones sin medir.");
		}
		if self.emission {
			info.push_str(" Revisa la emisión por separado.");
		}
		if self.vertex_color {
			info.push_str(" Incluye color de vértice.");
		}
		if self.alpha != "OPAQUE" {
			write!(info, " Alfa {}.", self.alpha)?;
		}
		rows.push(info);
		if focus {
			rows.push(m.luminance.line("Y del albedo lineal"));
			rows.push(m.roughness.line("Rugosidad"));
			rows.push(m.metalness.line("Metalicidad"));
			let rough = self.roughness_factor;
			let metal = self.metallic_factor;
			if let (Some(g), Some(b)) = (m.green, m.blue) {
				rows.push(format!("Mapa combinado · Mediana verde {g} × {rough} para rugosidad y azul {b} × {metal} para metal. No vuelvas a aplicar los factores al PNG ya separado."));
			} else {
				rows.push(format!(
					"Factores sin mapa combinado · Rugosidad {rough} · Metal {metal}."
				));
			}
			let yes = |on| if on { "sí" } else { "no" };
			rows.push(format!(
				"Mapa de color {} · Normales {} · Muestras con cobertura {}/{} · Semitransparentes {}.",
				yes(self.base_map),
				yes(self.normal_map),
				m.visible,
				self.samples,
				m.partial
			));
			rows.push("Si el brillo cambia con el ángulo, compara los mapas con SurfaceAppearance. Conserva los reflejos intencionales.".into());
		}
		Ok(())
	}
}

impl Inventory {
	fn validate(&self) -> Result<()> {
		if !(1..=2048).contains(&self.surface_count)
			|| !(1..=self.surface_count).contains(&self.part_count)
			|| self.pieces.len()
				!= if self.focus.is_some() {
					1
				} else {
					self.part_count as usize
				}
			|| self.focus.is_some_and(|id| id == 0 || id > self.part_count)
		{
			return Err(INVALID.into());
		}
		let mut count = 0;
		for (i, part) in self.pieces.iter().enumerate() {
			if part.index != self.focus.unwrap_or(u32::try_from(i + 1)?)
				|| part.surfaces.is_empty()
				|| part.key.as_deref().is_some_and(|k| identifier(k) != Some(k))
			{
				return Err(INVALID.into());
			}
			count += part.surfaces.len();
			for m in &part.surfaces {
				m.validate(super::budget(self.surface_count))?;
			}
		}
		if count > self.surface_count as usize || (self.focus.is_none() && count != self.surface_count as usize) {
			return Err(INVALID.into());
		}
		Ok(())
	}

	pub(super) fn describe(&self, focus: Option<&str>) -> Result<(String, Vec<String>)> {
		self.validate()?;
		let focus = match focus {
			Some(id) => Some(resolve(self.pieces.iter().map(|p| (p.index, p.key.as_deref())), id)?),
			None => self.focus,
		};
		let heading = focus.map_or_else(
			|| {
				format!(
					"GLB · {} piezas y {} superficies. Medianas por área antes de iluminar. Usa --focus P1 para ver percentiles.",
					self.part_count, self.surface_count
				)
			},
			|id| format!("GLB · P{id} · Estimación por área. Percentiles 5 / 50 / 95 antes de iluminar."),
		);
		let mut rows = Vec::new();
		let mut highlights = None;
		let mut gloss = None;
		for part in &self.pieces {
			if focus.is_some_and(|wanted| wanted != part.index) {
				continue;
			}
			let mut name = format!("P{}", part.index);
			if let Some(key) = &part.key {
				write!(name, " · {key}")?;
			}
			for (i, m) in part.surfaces.iter().enumerate() {
				let id = if part.surfaces.len() > 1 {
					format!("{name} · S{}", i + 1)
				} else {
					name.clone()
				};
				m.lines(&id, focus.is_some(), &mut rows)?;
				if let Some(data) = &m.readings {
					let y = data.luminance.p95;
					let rough = data.roughness.p50;
					if highlights.is_none_or(|(_, v)| v < y) {
						highlights = Some((part.index, y));
					}
					if gloss.is_none_or(|(_, v)| v > rough) {
						gloss = Some((part.index, rough));
					}
				}
			}
		}
		if focus.is_none()
			&& self.surface_count > 1
			&& let (Some((bright, y)), Some((smooth, r))) = (highlights, gloss)
		{
			rows.insert(0,format!("Mayor Y del albedo en p95 · P{bright} ({y}). Menor rugosidad mediana · P{smooth} ({r}). Comprueba la intención en Studio."));
		}
		Ok((heading, rows))
	}
}
