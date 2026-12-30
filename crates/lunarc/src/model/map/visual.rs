//! Opt-in limits for the three rendered reference pairs stored in map.json.
//! These are Blender measurements, independent of the saved Studio copy.

use std::io::Write;

use serde::Deserialize;
use serde_json::{Value, json};

use super::bundle::Bundle;
use crate::Result;

const VIEWS: [&str; 3] = ["iso", "reverse", "top"];
const WIDTH: u32 = 640;
const WINDOW: u32 = 48;

#[derive(Deserialize)]
pub(super) struct Focus {
	pub(super) id: String,
}

#[derive(Deserialize)]
pub(super) struct Comparison {
	pub(super) id: String,
	pub(super) name: String,
	pub(super) views: [Frame; 3],
}

#[derive(Deserialize)]
struct Detail {
	x: u32,
	y: u32,
	size: u32,
	error: f64,
}

#[derive(Deserialize)]
pub(super) struct Frame {
	view: String,
	pixels: u32,
	color: Option<f64>,
	opacity: Option<f64>,
	detail: Option<Detail>,
}

pub(super) fn valid(frames: &[Frame; 3]) -> bool {
	frames.iter().zip(VIEWS).all(|(f, view)| {
		let bounded = |v| (0.0..=1.0).contains(&v);
		f.view == view
			&& f.pixels <= WIDTH * WIDTH
			&& if f.pixels == 0 {
				f.color.is_none() && f.opacity.is_none() && f.detail.is_none()
			} else {
				f.color.is_some_and(bounded)
					&& f.opacity.is_some_and(bounded)
					&& f.detail.as_ref().is_none_or(|spot| {
						spot.size == WINDOW
							&& spot.x <= WIDTH - WINDOW
							&& spot.y <= WIDTH - WINDOW
							&& bounded(spot.error)
					})
			}
	})
}

pub(super) fn measurements(visual: &Value, out: &mut impl Write) -> Result<()> {
	let frames: [Frame; 3] = serde_json::from_value(visual.clone())?;
	if !valid(&frames) {
		return Err(super::INVALID.into());
	}
	for f in frames {
		let (Some(color), Some(opacity)) = (f.color, f.opacity) else {
			writeln!(out, "  {} · sin píxeles visibles", f.view)?;
			continue;
		};
		write!(
			out,
			"  {} · color {:.4} % · opacidad {:.4} %",
			f.view,
			color * 100.0,
			opacity * 100.0
		)?;
		if let Some(spot) = f.detail {
			write!(out, " · detalle {:.4} %", spot.error * 100.0)?;
		}
		writeln!(out)?;
	}
	Ok(())
}

#[derive(Debug, usage_rs::Args)]
pub(super) struct Limits {
	/// Máxima diferencia media de color por vista de --compare, de 0 a 100 %.
	#[usage(long = "max-color-error", value_name = "PORCENTAJE")]
	color: Option<f64>,
	/// Máxima diferencia media de opacidad por vista de --compare, de 0 a 100 %.
	#[usage(long = "max-opacity-error", value_name = "PORCENTAJE")]
	opacity: Option<f64>,
	/// Límite del mayor cambio en un cuadrado de 48 × 48 píxeles, de 0 a 100 %.
	#[usage(long = "max-detail-error", value_name = "PORCENTAJE")]
	detail: Option<f64>,
}

type Measurement = (Option<f64>, &'static str, &'static str, fn(&Frame) -> Option<f64>);

impl Limits {
	pub(super) fn check(&self, bundle: &Bundle, report: &mut Value) -> Result<()> {
		let limits: [Measurement; 3] = [
			(self.color, "color", "MAP_COLOR_ERROR", |f| f.color),
			(self.opacity, "opacidad", "MAP_OPACITY_ERROR", |f| f.opacity),
			(self.detail, "detalle", "MAP_DETAIL_ERROR", |f| {
				f.detail.as_ref().map(|spot| spot.error)
			}),
		];
		if limits.iter().all(|(n, ..)| n.is_none()) {
			return Ok(());
		}
		if limits
			.iter()
			.any(|(n, ..)| n.is_some_and(|v| !(0.0..=100.0).contains(&v)))
		{
			return Err("Indica un porcentaje entre 0 y 100 para cada límite visual. Usa 2 para un 2 %.".into());
		}
		let mut issues = vec![];
		report["visualCheck"] = if let Some(pieces) = &bundle.visual_comparisons {
			let mut meshes = Vec::with_capacity(pieces.len());
			for piece in pieces {
				meshes.push(measure(&piece.views, limits, Some(&piece.id), &mut issues)?);
			}
			json!({"failures":issues.len(), "meshes":meshes})
		} else {
			let frames = bundle.visual.as_ref().ok_or(
				"Falta la comparación visual. Genera la entrega con --compare, --compare-mesh o --compare-each.",
			)?;
			let mut result = measure(frames, limits, None, &mut issues)?;
			result["mesh"] = json!(bundle.visual_focus.as_ref().map(|f| &f.id));
			result
		};
		if !issues.is_empty() {
			report["ok"] = json!(false);
		}
		report["issues"]
			.as_array_mut()
			.ok_or("Informe de mapa inválido.")?
			.extend(issues);
		Ok(())
	}
}

// Retain the worst angle of each requested metric separately for each mesh.
// The original whole-map and one-mesh reports keep their schema 1 shape.
fn measure(
	frames: &[Frame; 3],
	limits: [Measurement; 3],
	mesh: Option<&str>,
	issues: &mut Vec<Value>,
) -> Result<Value> {
	let mut results = vec![];
	let before = issues.len();
	for frame in frames.iter().filter(|f| f.pixels == 0) {
		issues.push(json!({
			"severity":"error","code":"MAP_EMPTY_VIEW","object":frame.view,
			"message":"Vista sin píxeles visibles. Comprueba el encuadre y la opacidad antes de validar los límites."
		}));
	}
	for (limit, name, code, measure) in limits {
		let Some(limit) = limit else { continue };
		let mut peak: Option<(&str, f64)> = None;
		for frame in frames.iter().filter(|f| f.pixels > 0) {
			let value = measure(frame)
				.ok_or("Falta la medida de detalle. Repite --compare con una versión actual de Lunarc.")?;
			if peak.is_none_or(|(_, v)| v < value) {
				peak = Some((&frame.view, value));
			}
		}
		if let Some((view, value)) = peak {
			let percent = value * 100.0;
			results.push(json!({"metric":name, "view":view, "percent":percent, "limitPercent":limit}));
			if value > limit / 100.0 {
				issues.push(json!({
					"severity":"error","code":code,"object":view,
					"message":format!("Se superó el límite de {name}. Abre Comparar.html y revisa esta vista.")
				}));
			}
		}
	}
	if let Some(id) = mesh {
		for issue in &mut issues[before..] {
			let view = issue["object"].as_str().ok_or(super::INVALID)?.to_owned();
			issue["object"] = json!(format!("{id} · {view}"));
			issue["view"] = json!(view);
			issue["mesh"] = json!(id);
		}
	}
	Ok(json!({"mesh":mesh,"failures":issues.len()-before,"results":results}))
}

pub(super) fn summary(visual: &Value, out: &mut impl Write) -> Result<()> {
	if let Some(meshes) = visual["meshes"].as_array() {
		for piece in meshes {
			summary_one(piece, out)?;
		}
		Ok(())
	} else {
		summary_one(visual, out)
	}
}

fn summary_one(visual: &Value, out: &mut impl Write) -> Result<()> {
	let Some(items) = visual["results"].as_array() else {
		return Ok(());
	};
	let scope = visual["mesh"].as_str().unwrap_or("selección completa");
	writeln!(
		out,
		"Comparación en Blender · {scope} · {} incidencias",
		visual["failures"]
	)?;
	for item in items {
		writeln!(
			out,
			"Máximo de {} · {} · {:.4} % · límite {} %",
			item["metric"].as_str().unwrap_or_default(),
			item["view"].as_str().unwrap_or_default(),
			item["percent"].as_f64().unwrap_or_default(),
			item["limitPercent"]
		)?;
	}
	Ok(())
}
