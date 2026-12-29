use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::input::{Capture, Control, Rect, State};
use crate::Result;

const INVALID: &str = "La revisión de interfaz no coincide con sus capturas. Genera otro ui.json.";
const EPSILON: f64 = 0.5;

// Rectangles in the probe use x, y, width, height, relative to the full display.
// A positive distance is outside the allowed edge, in left/top/right/bottom order.
fn overflow([x, y, w, h]: Rect, [left, top, width, height]: Rect) -> Rect {
	[left - x, top - y, x + w - left - width, y + h - top - height].map(|n| if n > EPSILON { n } else { 0.0 })
}

fn intersection([x, y, w, h]: Rect, [other_x, other_y, width, height]: Rect) -> Rect {
	let left = x.max(other_x);
	let right = (x + w).min(other_x + width);
	let top = y.max(other_y);
	let bottom = (y + h).min(other_y + height);
	[left, top, (right - left).max(0.0), (bottom - top).max(0.0)]
}

fn add_edges(issues: &mut Vec<Value>, base: &Value, code: &str, reason: &str, amount: Rect) {
	let mut sides = Vec::new();
	for (name, n) in ["izquierda", "arriba", "derecha", "abajo"].into_iter().zip(amount) {
		if n > 0.0 {
			sides.push(format!("{name} {n:.1} px"));
		}
	}
	if !sides.is_empty() {
		let mut item = base.clone();
		item["code"] = json!(code);
		item["edges"] = json!(amount);
		item["message"] = json!(format!("{reason} · {}", sides.join(", ")));
		issues.push(item);
	}
}

fn inspect(view: &Capture, index: usize, n: usize, c: &Control, min_button: u16, issues: &mut Vec<Value>) {
	let mut item = json!({"screen":index+1,"control":format!("C{}",n+1)});
	let add = |issues: &mut Vec<Value>, code: &str, note: &str| {
		let mut issue = item.clone();
		issue["code"] = json!(code);
		issue["message"] = json!(note);
		issues.push(issue);
	};
	match c.state {
		State::Missing => return add(issues, "missing", "No se encontró la ruta en PlayerGui."),
		State::Hidden => return add(issues, "hidden", "El control o uno de sus contenedores está oculto."),
		State::Ambiguous => return add(issues, "ambiguous", "Hay más de un hijo con el mismo nombre."),
		State::Rotated => return add(issues, "rotated", "Hay una rotación. Revisa la forma en Studio."),
		State::Unsupported => {
			return add(
				issues,
				"unsupported",
				"La ruta debe identificar un GuiObject en un ScreenGui.",
			);
		}
		State::Visible => {}
	}
	let (Some(bounds), Some(clip)) = (c.bounds, c.clip) else {
		return;
	};
	let [_, _, w, h] = bounds;
	if w <= 0.0 || h <= 0.0 {
		add(issues, "empty", "El control tiene anchura o altura cero.");
	}
	if c.text_fits == Some(false) {
		add(issues, "text", "TextFits es falso. Comprueba el ajuste del texto.");
	}
	if c.button == Some(false) {
		add(issues, "disabled", "El botón tiene Active o Interactable desactivado.");
	}
	let min = f64::from(min_button);
	if c.button.is_some() && w.min(h) + EPSILON < min {
		add(
			issues,
			"size",
			&format!("Botón de {w:.1} × {h:.1} px. Mínimo elegido de {min_button} px por lado."),
		);
	}
	add_edges(
		issues,
		&item,
		"unsafe",
		"Fuera de la zona segura de Roblox",
		overflow(bounds, view.safe),
	);
	let (code, reason) = if c.scroll == Some(true) {
		(
			"scroll",
			"Recorte en la vista actual de una lista. Comprueba el desplazamiento",
		)
	} else {
		("clip", "Recorte por el contenedor o la pantalla")
	};
	add_edges(issues, &item, code, reason, overflow(bounds, clip));
	if c.button != Some(true) {
		return;
	}
	for (j, other) in view.controls[..n].iter().enumerate() {
		if let (Some(true), Some(b), Some(cut)) = (other.button, other.bounds, other.clip) {
			let [_, _, width, height] = intersection(intersection(bounds, clip), intersection(b, cut));
			if width > EPSILON && height > EPSILON {
				let peer = format!("C{}", j + 1);
				item["other"] = json!(peer);
				item["code"] = json!("overlap");
				item["message"] = json!(format!(
					"Coincide con {peer} en {width:.1} × {height:.1} px. Comprueba ambos botones."
				));
				issues.push(item.clone());
			}
		}
	}
}

pub(super) fn analyze(mut views: Vec<Capture>, required: usize, min_button: u16) -> Result<Value> {
	if !(1..=super::LIMIT).contains(&views.len()) || !(1..=super::LIMIT).contains(&required) || min_button > 512 {
		return Err("Usa entre una y seis capturas, --min-screens de 1 a 6 y --min-button de 0 a 512.".into());
	}
	for view in &mut views {
		view.validate()?;
	}
	let mut names = BTreeSet::new();
	let mut sizes = BTreeSet::new();
	let mut issues = Vec::new();
	let mut indices = BTreeSet::new();
	let run = &views[0].sweep;
	let required = required.max(run.as_ref().map_or(1, |s| s.total));
	let first = &views[0].controls;
	for (i, view) in views.iter().enumerate() {
		match (run, &view.sweep) {
			(None, None) => {}
			(Some(a), Some(b)) if a.id == b.id && a.total == b.total && indices.insert(b.index) => {}
			_ => return Err("Separa las consultas individuales y las líneas de cada recorrido de dispositivos. Comprueba que no haya posiciones repetidas.".into()),
		}
		if view.example != views[0].example {
			return Err("Separa las medidas de ejemplo de las de Studio.".into());
		}
		if !names.insert(&view.label) {
			return Err("Hay una pantalla repetida. Usa --label con un nombre distinto por captura o selecciona solo la sesión que te interesa.".into());
		}
		if view.controls.len() != first.len() || view.controls.iter().zip(first).any(|(a, b)| a.path != b.path) {
			return Err("Usa los mismos controles en el mismo orden en todas las capturas.".into());
		}
		sizes.insert(view.screen);
		for (n, c) in view.controls.iter().enumerate() {
			inspect(view, i, n, c, min_button, &mut issues);
		}
	}
	if sizes.len() < required {
		// Lead with coverage so an agent with a small budget can tell
		// whether it has enough measurements to diagnose a regression.
		issues.insert(
			0,
			json!({"code":"coverage","message":format!("Faltan tamaños distintos. Se midieron {} de {required}.",sizes.len())}),
		);
	}
	let summary = json!({"screens":views.len(),"sizes":sizes.len(),"controls":first.len(),"issues":issues.len()});
	Ok(
		json!({"kind":"ui","schemaVersion":1,"ok":issues.is_empty(),"example":views[0].example,
		"state":if issues.is_empty() {"clear"} else {"review"},
		"minScreens":required,"minButton":min_button,"summary":summary,
		"views":views,"issues":issues}),
	)
}

// JSON tools may rewrite 0.0 as 0. Compare the geometric field numerically.
fn same_issues(expected: &Value, received: &Value) -> bool {
	let (Some(a), Some(b)) = (expected.as_array(), received.as_array()) else {
		return false;
	};
	a.len() == b.len()
		&& a.iter().zip(b).all(|(actual, item)| {
			if actual == item {
				return true;
			}
			let Some(edges) = item.get("edges") else { return false };
			let Ok(parsed) = serde_json::from_value::<Rect>(edges.clone()) else {
				return false;
			};
			let mut normalized = item.clone();
			normalized["edges"] = json!(parsed);
			actual == &normalized
		})
}

// Only describe measurements checked again here. Never pass through arbitrary
// issue strings from a report into a terminal or a language model.
pub(super) fn describe(data: &Value, focus: Option<&str>) -> Result<(String, Vec<String>)> {
	if data["kind"] != "ui"
		|| data["schemaVersion"] != 1
		|| data["views"].as_array().is_none_or(|v| v.len() > super::LIMIT)
	{
		return Err(INVALID.into());
	}
	let views: Vec<Capture> = serde_json::from_value(data["views"].clone()).map_err(|_| INVALID)?;
	let required = serde_json::from_value(data["minScreens"].clone()).map_err(|_| INVALID)?;
	let min = serde_json::from_value(data["minButton"].clone()).map_err(|_| INVALID)?;
	let report = analyze(views, required, min)?;
	if report["ok"] != data["ok"]
		|| report["minScreens"] != data["minScreens"]
		|| report["state"] != data["state"]
		|| report["example"] != data["example"]
		|| report["summary"] != data["summary"]
		|| !same_issues(&report["issues"], &data["issues"])
	{
		return Err(INVALID.into());
	}
	let summary = &report["summary"];
	let source = if report["example"] == true { "UI simulada" } else { "UI" };
	let heading = format!(
		"{source} · {} · {} · {} · {}",
		crate::cli::count(summary["screens"].as_u64().ok_or(INVALID)?, "pantalla", "pantallas"),
		crate::cli::count(summary["sizes"].as_u64().ok_or(INVALID)?, "tamaño", "tamaños"),
		crate::cli::count(summary["controls"].as_u64().ok_or(INVALID)?, "control", "controles"),
		crate::cli::count(summary["issues"].as_u64().ok_or(INVALID)?, "aviso", "avisos"),
	);
	let views = report["views"].as_array().ok_or(INVALID)?;
	let controls = views[0]["controls"].as_array().ok_or(INVALID)?;
	let issues = report["issues"].as_array().ok_or(INVALID)?;
	let mut rows = Vec::new();
	// Context keeps whole rows up to its byte budget. Report a concrete
	// problem before the optional path and the per-screen measurements.
	for issue in issues {
		let Some(screen) = issue["screen"].as_u64() else {
			rows.push(issue["message"].as_str().ok_or(INVALID)?.to_owned());
			continue;
		};
		if focus.is_some_and(|id| issue["control"] != id && issue["other"] != id) {
			continue;
		}
		let view = &views[usize::try_from(screen)? - 1];
		rows.push(format!(
			"{} · {} · {}",
			view["label"].as_str().ok_or(INVALID)?,
			issue["control"].as_str().ok_or(INVALID)?,
			issue["message"].as_str().ok_or(INVALID)?
		));
	}
	if let Some(id) = focus {
		let n = (0..controls.len())
			.find(|i| format!("C{}", i + 1) == id)
			.ok_or("Control desconocido. Usa C1, C2 o el ID de la revisión.")?;
		rows.push(format!("{id} · {}", controls[n]["path"].as_str().ok_or(INVALID)?));
		for (i, screen) in views.iter().enumerate() {
			let c = &screen["controls"][n];
			let size = if let Some(rect) = c["bounds"].as_array() {
				format!(
					"{:.1} × {:.1} px",
					rect[2].as_f64().ok_or(INVALID)?,
					rect[3].as_f64().ok_or(INVALID)?
				)
			} else {
				c["state"].as_str().ok_or(INVALID)?.to_owned()
			};
			let count = issues
				.iter()
				.filter(|v| v["screen"] == i + 1 && (v["control"] == id || v["other"] == id))
				.count();
			rows.push(format!(
				"{} · {size} · {}",
				screen["label"].as_str().ok_or(INVALID)?,
				crate::cli::count(count as u64, "aviso", "avisos")
			));
		}
	}
	Ok((heading, rows))
}
