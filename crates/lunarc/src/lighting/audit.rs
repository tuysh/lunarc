//! A static place or a Studio observation is evidence, not an exposure verdict.
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{INVALID, complete};
use crate::{Result, cloud, runner};

pub(super) const SAMPLE: &str = include_str!("sample.luau");

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Sky {
	hour: Option<f64>,
	exposure: f64,
	brightness: f64,
	specular: f64,
	diffuse: f64,
	shadows: bool,
	realistic: Option<bool>,
	haze: Option<f64>,
	glare: Option<f64>,
	sun_y: Option<f64>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Effects {
	bloom: u32,
	min_threshold: Option<f64>,
	max_intensity: Option<f64>,
	rays: u32,
	corrections: u32,
	positive_brightness: u32,
	positive_contrast: u32,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Materials {
	parts: u32,
	plastic: u32,
	white_plastic: u32,
	reflective: u32,
	neon: u32,
	variants: u32,
	lights: u32,
	pbr: u32,
	roughness: u32,
	metalness: u32,
	unknown_roughness: u32,
	unknown_metalness: u32,
	emission: u32,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Sample {
	studio: bool,
	selected: bool,
	sky: Option<Sky>,
	lighting: Effects,
	camera: Option<Effects>,
	materials: Materials,
}

impl Sample {
	fn validate(&self) -> Result<()> {
		if !self.studio && (self.selected || self.camera.is_some()) {
			return Err(INVALID.into());
		}
		if let Some(sky) = &self.sky
			&& (!(-5.0..=5.0).contains(&sky.exposure)
				|| sky.hour.is_some_and(|t| !(0.0..=24.0).contains(&t))
				|| sky.haze.is_some() != sky.glare.is_some()
				|| sky.sun_y.is_some_and(|y| !self.studio || y.abs() > 1.0)
				|| [
					Some(sky.brightness),
					Some(sky.specular),
					Some(sky.diffuse),
					sky.haze,
					sky.glare,
				]
				.into_iter()
				.flatten()
				.any(|v| !(0.0..=1_000_000.0).contains(&v)))
		{
			return Err(INVALID.into());
		}
		for effects in std::iter::once(&self.lighting).chain(self.camera.iter()) {
			if effects.bloom > 100_000
				|| effects.rays > 100_000
				|| effects.corrections > 100_000
				|| effects.positive_brightness > effects.corrections
				|| effects.positive_contrast > effects.corrections
				|| [effects.max_intensity, effects.min_threshold]
					.iter()
					.any(|v| v.is_some() != (effects.bloom > 0) || v.is_some_and(|f| !(0.0..=1_000_000.0).contains(&f)))
			{
				return Err(INVALID.into());
			}
		}
		let m = &self.materials;
		if m.parts > 100_000
			|| m.lights > 100_000
			|| m.white_plastic > m.plastic
			|| [m.plastic, m.pbr, m.reflective, m.variants, m.neon]
				.iter()
				.any(|&n| n > m.parts)
			|| m.plastic + m.pbr > m.parts
			|| m.emission > m.pbr
			|| m.roughness.saturating_add(m.unknown_roughness) > m.pbr
			|| m.metalness.saturating_add(m.unknown_metalness) > m.pbr
		{
			return Err(INVALID.into());
		}
		Ok(())
	}
}

impl Sky {
	fn lines(&self, rows: &mut Vec<String>) {
		let clock = self.hour.map_or_else(
			|| "hora sin medir".into(),
			|v| {
				let mins = (v * 60.0).round();
				format!("{:02.0}:{:02.0}", (mins / 60.0).floor() % 24.0, mins % 60.0)
			},
		);
		rows.push(format!(
			"{clock} · Exposición {} EV · Brightness {} · Entorno difuso {} y especular {}.",
			self.exposure, self.brightness, self.diffuse, self.specular
		));
		if !self.shadows {
			rows.push("Sin sombras globales. OutdoorAmbient se ignora.".into());
		}
		if let (Some(haze), Some(glare)) = (self.haze, self.glare)
			&& haze > 0.0
			&& glare > 0.0
		{
			rows.push(format!(
				"Atmosphere · Glare {glare} con Haze {haze}. Compara el velo al mirar hacia el sol."
			));
		}
		if self.sun_y.is_some_and(|y| y <= 0.0) {
			rows.push("El sol está en el horizonte o por debajo. Repite a mediodía.".into());
		}
	}
}

impl Materials {
	fn lines(&self, rows: &mut Vec<String>) {
		rows.push(format!(
			"Piezas analizadas {} · Plástico sin textura detectada {} ({} con RGB ≥ 240) · Reflectance > 0 en {}.",
			self.parts, self.plastic, self.white_plastic, self.reflective
		));
		if self.pbr > 0 {
			rows.push(format!(
				"Mallas con SurfaceAppearance {} · Mapas de rugosidad {} y metal {} · Fuentes desconocidas {} y {}.",
				self.pbr, self.roughness, self.metalness, self.unknown_roughness, self.unknown_metalness
			));
			rows.push("Revisa los píxeles de las máscaras. Un enlace no garantiza carga ni rugosidad real.".into());
		}
		if self.emission + self.lights + self.neon > 0 {
			rows.push(format!(
				"Luces locales {} · Piezas Neon {} · Máscaras emisivas con intensidad {}. Conserva los acentos intencionales.",
				self.lights, self.neon, self.emission
			));
		}
	}
}

impl Effects {
	fn lines(&self, source: &str, rows: &mut Vec<String>) {
		if let (Some(t), Some(i)) = (self.min_threshold, self.max_intensity) {
			rows.push(format!(
				"{source} · {} Bloom con intensidad y tamaño positivos. Umbral mínimo {t}, intensidad máxima {i}.",
				self.bloom
			));
		}
		if self.rays > 0 {
			rows.push(format!("{source} · {} SunRays con intensidad positiva.", self.rays));
		}
		if self.corrections > 0 {
			rows.push(format!(
				"{source} · Correcciones activas {} · Brillo positivo en {} y contraste positivo en {}.",
				self.corrections, self.positive_brightness, self.positive_contrast
			));
		}
	}
}

pub(super) fn describe(value: Value) -> Result<(String, Vec<String>)> {
	let sample: Sample = serde_json::from_value(value)?;
	sample.validate()?;
	let origin = if sample.studio { "Studio" } else { "Lugar guardado" };
	let scope = if sample.selected { "selección" } else { "Workspace" };
	let mut rows = Vec::new();
	if let Some(sky) = sample.sky {
		sky.lines(&mut rows);
	} else {
		rows.push("El archivo no contiene Lighting. Consulta la escena en Studio.".into());
	}
	sample.lighting.lines("Lighting", &mut rows);
	if let Some(camera) = &sample.camera {
		camera.lines("Cámara", &mut rows);
	} else {
		rows.push("Cámara sin medir. Repite la consulta desde el cliente de Play.".into());
	}
	let bloom = sample.lighting.bloom + sample.camera.as_ref().map_or(0, |v| v.bloom);
	if bloom > 1 {
		rows.push("Los Bloom se combinan. Aísla el conjunto antes de ajustar cada efecto.".into());
	}
	if sample.lighting.positive_brightness > 0
		|| sample.lighting.positive_contrast > 0
		|| sample
			.camera
			.as_ref()
			.is_some_and(|v| v.positive_brightness + v.positive_contrast > 0)
	{
		rows.push(
			"Compara el blanco sin la corrección de color que sube el brillo o el contraste. Restaura su estado."
				.into(),
		);
	}
	sample.materials.lines(&mut rows);
	if sample.materials.reflective > 0 || sample.materials.white_plastic > 0 {
		rows.push(
			"Compara una pieza al sol y a ras de la superficie antes de cambiar el material o la luz global.".into(),
		);
	}
	Ok((
		format!("{origin} · {scope}. Revisa el detalle con capturas al sol, en sombra y en interior."),
		rows,
	))
}

pub(super) fn report(bytes: &[u8], studio: bool) -> Result<Value> {
	let sample: Sample = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
	if sample.studio != studio {
		return Err(INVALID.into());
	}
	sample.validate()?;
	Ok(complete("audit", serde_json::to_value(sample)?))
}

pub(super) fn place(path: &Path) -> Result<Value> {
	if !matches!(path.extension().and_then(|s| s.to_str()), Some("rbxlx" | "rbxl")) {
		return Err("Elige una copia .rbxlx o .rbxl.".into());
	}
	let source = cloud::local::read_bound(&std::path::absolute(path)?, 128 * 1024 * 1024)?;
	let stage = tempfile::TempDir::new()?;
	fs::write(stage.path().join("original"), source)?;
	let code = format!("{SAMPLE}\n{}", include_str!("local.luau"));
	runner::snapshot(stage.path(), &code)?;
	report(&fs::read(stage.path().join("sample.json"))?, false)
}
