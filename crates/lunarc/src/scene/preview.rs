//! Project oriented part boxes onto X/Z. SVG has no scripts or external URLs.
use std::fmt::Write as _;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

use crate::Result;

const INVALID: &str = "No se recibieron medidas para el plano.";
type Point = (f64, f64);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Plan {
	destination: String,
	with_destination: Option<String>,
	before: [f64; 3],
	after: [f64; 3],
	forward: [f64; 3],
	segment: Option<[[f64; 3]; 2]>,
	#[serde(default)]
	placements: Vec<Site>,
	failed_index: Option<usize>,
	parts: u32,
	attempts: u32,
	ok: bool,
	#[serde(default)]
	clipped: bool,
	#[serde(default)]
	blockers: Vec<String>,
	#[serde(default)]
	lost_contacts: Vec<String>,
	boxes: Vec<Shape>,
}

#[derive(Deserialize)]
struct Site {
	after: [f64; 3],
	forward: [f64; 3],
}

#[derive(Deserialize)]
struct Shape {
	kind: String,
	frame: [f64; 12],
	size: [f64; 3],
}

fn hull(points: &[Point]) -> Vec<Point> {
	let mut result = Vec::new();
	for reverse in [false, true] {
		let start = result.len();
		for i in 0..points.len() {
			let point = points[if reverse { points.len() - 1 - i } else { i }];
			while result.len() >= start + 2 {
				let a: Point = result[result.len() - 2];
				let b: Point = result[result.len() - 1];
				if (b.0 - a.0).mul_add(point.1 - a.1, -(b.1 - a.1) * (point.0 - a.0)) > 0.0 {
					break;
				}
				result.pop();
			}
			result.push(point);
		}
		result.pop();
	}
	result
}

impl Shape {
	fn polygon(&self) -> Vec<Point> {
		let f = self.frame;
		let mut points = Vec::new();
		for corner in 0..8 {
			let sign = |axis: usize| if corner & (1 << axis) == 0 { -0.5 } else { 0.5 };
			let x = self.size[0] * sign(0);
			let y = self.size[1] * sign(1);
			let z = self.size[2] * sign(2);
			points.push((
				f[5].mul_add(z, f[4].mul_add(y, f[3].mul_add(x, f[0]))),
				f[11].mul_add(z, f[10].mul_add(y, f[9].mul_add(x, f[2]))),
			));
		}
		points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
		hull(&points)
	}
}

struct View {
	ox: f64,
	oy: f64,
	scale: f64,
	unit: f64,
}

impl View {
	fn fit(plan: &Plan) -> Result<Self> {
		let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
		for (x, y) in plan
			.boxes
			.iter()
			.filter(|s| matches!(s.kind.as_str(), "before" | "after" | "blocked" | "reference"))
			.flat_map(Shape::polygon)
			.chain(plan.segment.into_iter().flatten().map(|p| (p[0], p[2])))
		{
			x0 = x0.min(x);
			x1 = x1.max(x);
			y0 = y0.min(y);
			y1 = y1.max(y);
		}
		if !x0.is_finite() || x1 < x0 {
			return Err(INVALID.into());
		}
		let scale = (565.0 / (x1 - x0).max(2.0)).min(430.0 / (y1 - y0).max(2.0));
		let unit = (46.0 / scale).log2().ceil().exp2();
		Ok(Self {
			ox: x0.midpoint(x1).mul_add(-scale, 372.0),
			oy: y0.midpoint(y1).mul_add(-scale, 375.5),
			scale,
			unit,
		})
	}

	fn render(&self, plan: &Plan, ink: &str) -> Result<(String, String)> {
		let mut base = String::new();
		let mut shapes = String::new();
		for kind in ["base", "context", "reference", "before", "after", "blocked"] {
			let (fill, stroke, opacity) = match kind {
				"before" => ("url(#stripe)", "#385bd5", 1.0),
				"after" => (ink, "#103947", 0.84),
				"base" => ("#dcece2", "#80a79f", 1.0),
				"reference" => ("#a3c1c3", "#45676b", 0.95),
				"blocked" => ("#ffbc60", "#9b4d18", 1.0),
				_ => ("#d6d8ca", "#8a988e", 1.0),
			};
			for shape in plan.boxes.iter().filter(|s| s.kind == kind) {
				let mut points = String::new();
				for (x, y) in shape.polygon() {
					write!(
						points,
						"{:.2},{:.2} ",
						x.mul_add(self.scale, self.ox),
						y.mul_add(self.scale, self.oy)
					)?;
				}
				let out = if kind == "base" { &mut base } else { &mut shapes };
				writeln!(
					out,
					r#"<polygon points="{points}" fill="{fill}" fill-opacity="{opacity}" stroke="{stroke}" stroke-width="1.5"/>"#
				)?;
			}
		}
		for obstacle in plan.boxes.iter().filter(|shape| shape.kind == "blocked").take(5) {
			let cx = obstacle.frame[0].mul_add(self.scale, self.ox);
			let cy = obstacle.frame[2].mul_add(self.scale, self.oy);
			writeln!(
				shapes,
				r##"<circle cx="{cx:.2}" cy="{cy:.2}" r="14" fill="none" stroke="white" stroke-width="6"/><circle cx="{cx:.2}" cy="{cy:.2}" r="14" fill="none" stroke="#bd5900" stroke-width="3.5"/>"##
			)?;
		}
		let point = |p: [f64; 3]| (p[0].mul_add(self.scale, self.ox), p[2].mul_add(self.scale, self.oy));
		if let Some([from, to]) = plan.segment {
			let (ax, ay) = point(from);
			let (bx, by) = point(to);
			writeln!(
				shapes,
				r##"<path d="M{ax:.2} {ay:.2} L{bx:.2} {by:.2}" fill="none" stroke="#355477" stroke-width="2" stroke-dasharray="5 6"/>"##
			)?;
			for (name, (x, y)) in [("A", (ax, ay)), ("B", (bx, by))] {
				writeln!(
					shapes,
					r##"<g transform="translate({x:.2} {y:.2})"><circle r="13" fill="#355477" stroke="white" stroke-width="2"/><text y="5" fill="white" text-anchor="middle" font-size="14" font-weight="700">{name}</text></g>"##
				)?;
			}
		}
		let single = [Site {
			after: plan.after,
			forward: plan.forward,
		}];
		let sites = if plan.placements.is_empty() {
			&single[..]
		} else {
			&plan.placements
		};
		for (i, site) in sites.iter().enumerate() {
			let (vx, vz) = (site.forward[0], site.forward[2]);
			let (x, y) = point(site.after);
			if plan.failed_index == Some(i + 1) {
				writeln!(
					shapes,
					r##"<g transform="translate({x:.2} {y:.2})"><circle r="16" fill="#982e34" stroke="white" stroke-width="3"/><text y="6" fill="white" text-anchor="middle" font-size="16" font-weight="700">{}</text></g>"##,
					i + 1
				)?;
				continue;
			}
			if vx.hypot(vz) > 0.001 {
				let angle = vz.atan2(vx).to_degrees();
				let offset = if sites.len() == 1 && !plan.blockers.is_empty() {
					25
				} else {
					0
				};
				let scale = match sites.len() {
					1 => 1.0,
					2..=6 => 0.8,
					_ => 0.55,
				};
				writeln!(
					shapes,
					r##"<g transform="translate({x:.2} {y:.2}) rotate({angle:.2}) translate({offset} 0) scale({scale})"><path fill="#102b35" stroke="white" stroke-width="2" stroke-linejoin="round" d="M0 -3 H28 V-10 L45 0 L28 10 V3 H0 Z"/><circle r="5" fill="white" stroke="#102b35" stroke-width="2"/></g>"##
				)?;
			}
		}
		Ok((base, shapes))
	}
}

fn label(value: &str, n: usize) -> String {
	let mut text = value.chars().take(n).collect::<String>();
	if text != value {
		text.push('…');
	}
	quick_xml::escape::escape(&text).into_owned()
}

fn description(plan: &Plan) -> (&'static str, &'static str, &'static str, String) {
	match (plan.lost_contacts.first(), plan.ok, plan.blockers.first()) {
		(Some(first), _, _) => (
			"#a55200",
			if plan.ok {
				"Revisa los apoyos"
			} else {
				"Cambio bloqueado"
			},
			"Se pierde contacto con",
			label(first, 24),
		),
		(None, true, _) => (
			"#007260",
			if plan.placements.is_empty() {
				"Cabe en la posición"
			} else {
				"Caben todas las copias"
			},
			"Sin cruces entre cajas.",
			"Revisa el frente y la escala.".into(),
		),
		(None, false, Some(first)) => (
			"#bb403e",
			"Hay un obstáculo",
			"Primer cruce detectado",
			label(first, 24),
		),
		(None, false, None) => (
			"#bb403e",
			"Fuera de la base",
			"El objeto sobresale.",
			"Prueba una base mayor.".into(),
		),
	}
}

pub(super) fn save(path: &Path, data: &Value) -> Result<()> {
	if data.get("boxes").is_none() {
		return Err(super::reason(data["reason"].as_str().unwrap_or("")).into());
	}
	let plan: Plan = serde_json::from_value(data.clone())?;
	let (ink, status, note, detail) = description(&plan);
	let view = View::fit(&plan)?;
	let (base, shapes) = view.render(&plan, ink)?;
	let mut coordinates = String::new();
	let (first, last, start, finish, name, attempts) = if let [a, .., b] = &plan.placements[..] {
		let n = plan.placements.len();
		let root = plan.destination.strip_suffix(" 1").unwrap_or(&plan.destination);
		(
			"Primera",
			"Última",
			a.after,
			b.after,
			format!("{} × {n}", label(root, 21)),
			format!("{n} posiciones"),
		)
	} else {
		(
			"Antes",
			"Después",
			plan.before,
			plan.after,
			label(&plan.destination, 25),
			super::count(plan.attempts, "intento"),
		)
	};
	for (y, point) in [(89, start), (126, finish)] {
		for (x, value) in [151, 221, 291].into_iter().zip(point) {
			let text = if value.abs() >= 1000.0 {
				format!("{value:.0}")
			} else {
				format!("{value:.2}")
			};
			write!(
				coordinates,
				r#"<text x="{x}" y="{y}" text-anchor="end" font-size="14">{text}</text>"#
			)?;
		}
	}
	let step = view.scale * view.unit;
	let doc = format!(
		include_str!("preview.svg"),
		name = name,
		first = first,
		last = last,
		peer = plan
			.with_destination
			.as_deref()
			.map_or_else(String::new, |name| format!("   /   + {}", label(name, 26))),
		ink = ink,
		status = status,
		legend = if plan.lost_contacts.is_empty() {
			"Obstáculos"
		} else {
			"Contactos perdidos"
		},
		parts = super::count(plan.parts, "pieza"),
		attempts = attempts,
		note = plan
			.failed_index
			.map_or_else(|| note.to_owned(), |i| format!("Revisa la posición {i}.")),
		note2 = if plan.clipped && plan.failed_index.is_none() {
			"Vista parcial del entorno."
		} else {
			&detail
		},
		shapes = shapes,
		base = base,
		coordinates = coordinates,
		ox = view.ox,
		oy = view.oy,
		step = step,
		unit = view.unit,
		end = 37.0 + step,
		label = 51.0 + step
	);
	super::save(path, doc.as_bytes(), "svg")
}
