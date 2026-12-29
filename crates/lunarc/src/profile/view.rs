//! Plain terminal output, compact agent facts and a standalone HTML report.
//! Labels have already passed the ASCII allowlist for Luau and HTML.
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use super::compare::{Change, Report, Series};
use crate::{Result, stage};

fn decimal(value: impl Into<i64>) -> String {
	let value = value.into();
	let n = value.unsigned_abs();
	let sign = if value < 0 { "-" } else { "" };
	format!("{sign}{},{:03}", n / 1000, n % 1000)
}

fn signed(n: i64) -> String {
	if n > 0 { format!("+{}", decimal(n)) } else { decimal(n) }
}

fn metric(name: &str, c: Change, unit: &str) -> String {
	format!(
		"{name} · {} → {} {unit} ({} {unit})",
		decimal(c.base.median),
		decimal(c.candidate.median),
		signed(c.delta)
	)
}

const fn status(r: &Report) -> &'static str {
	if !r.ok {
		"Fuera de presupuesto"
	} else if r.limits.max_regression_us.is_some() || r.limits.max_p95_us.is_some() || r.limits.max_physics_us.is_some()
	{
		"Dentro de presupuesto"
	} else {
		"Comparación informativa"
	}
}

fn gates(r: &Report) -> Vec<(&'static str, String, bool)> {
	let mut out = vec![(
		"Mínimo de vueltas",
		r.limits.min_runs.to_string(),
		!r.failures.contains(&"minRuns"),
	)];
	for (label, limit, flag) in [
		("Aumento máximo del p95", r.limits.max_regression_us, "maxRegressionMs"),
		("p95 principal máximo", r.limits.max_p95_us, "maxP95Ms"),
		("p95 de física máximo", r.limits.max_physics_us, "maxPhysicsMs"),
	] {
		if let Some(value) = limit {
			out.push((label, format!("{} ms", decimal(value)), !r.failures.contains(&flag)));
		}
	}
	out
}

pub(super) fn summary(r: &Report) -> (String, Vec<String>) {
	let sample = &r.samples;
	let source = if r.example { "EJEMPLO · " } else { "" };
	let head = format!(
		"{source}{} · {} · {} y {} vueltas de {} muestras",
		status(r),
		r.metric,
		sample.base.runs.len(),
		sample.candidate.runs.len(),
		sample.conditions.frames
	);
	let mut lines = vec![metric("p95", r.main_p95_us, "ms")];
	for (label, value, ok) in gates(r) {
		if !ok {
			lines.push(format!("Se incumple · {label} · {value}"));
		}
	}
	if sample.base.runs.len().min(sample.candidate.runs.len()) < 3 {
		lines.push("Pocas vueltas. Repite al menos tres por revisión.".to_owned());
	}
	let range = r.main_p95_us;
	lines.push(format!(
		"Intervalos de p95 · {}–{} y {}–{} ms",
		decimal(range.base.min),
		decimal(range.base.max),
		decimal(range.candidate.min),
		decimal(range.candidate.max)
	));
	lines.push(metric("p50", r.main_p50_us, "ms"));
	lines.push(metric("Física p95", r.physics_p95_us, "ms"));
	lines.push(metric("Memoria final", r.memory_end_milli_mb, "MB"));
	if !r.example {
		lines.push("Medianas por vuelta. Usa MicroProfiler para investigar la causa.".to_owned());
	}
	(head, lines)
}

fn group(out: &mut String, s: &Series, caption: &str, span: u32, class: &str, peak: u32) -> Result<()> {
	let name = &s.build;
	let value = decimal(span);
	let width = 100.0 * f64::from(span) / f64::from(peak.max(1));
	writeln!(
		out,
		r#"<div class="row {class}"><div class="labels"><span>{caption} · <b>{name}</b></span><b>{value} ms</b></div><div class="track"><i style="width:{width:.2}%"></i></div></div>"#
	)?;
	Ok(())
}

fn runs(out: &mut String, s: &Series, label: &str) -> Result<()> {
	for (i, t) in s.runs.iter().enumerate() {
		let [a, b] = t.memory_milli_mb;
		writeln!(
			out,
			r#"<tr><th scope="row">{label} · {}</th><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>"#,
			i + 1,
			decimal(t.main_us.p50),
			decimal(t.main_us.p95),
			decimal(t.main_us.peak),
			decimal(t.physics_us.p95),
			decimal(a),
			decimal(b)
		)?;
	}
	Ok(())
}

fn document(r: &Report) -> Result<String> {
	let s = &r.samples;
	let c = &s.conditions;
	let series = r.main_p95_us;
	let peak = series.base.median.max(series.candidate.median);
	let mut bars = String::new();
	group(&mut bars, &s.base, "Base", series.base.median, "base", peak)?;
	group(
		&mut bars,
		&s.candidate,
		"Candidata",
		series.candidate.median,
		"candidate",
		peak,
	)?;
	let mut metrics = String::new();
	for (name, value, suffix) in [
		("Tiempo típico · p50", r.main_p50_us, "ms"),
		("Física · p95", r.physics_p95_us, "ms"),
		("Memoria final", r.memory_end_milli_mb, "MB"),
	] {
		writeln!(
			metrics,
			"<section><h3>{name}</h3><strong>{} <small>{suffix}</small></strong><p>{} → {} {suffix}</p></section>",
			signed(value.delta),
			decimal(value.base.median),
			decimal(value.candidate.median)
		)?;
	}
	let mut rows = String::new();
	runs(&mut rows, &s.base, "Base")?;
	runs(&mut rows, &s.candidate, "Candidata")?;
	let mut limits = String::new();
	for (k, v, ok) in gates(r) {
		let (label, class) = if ok { ("Cumple", "good") } else { ("Falla", "bad") };
		writeln!(
			limits,
			r#"<li><span>{k}</span><b>{v}</b><strong class="{class}">{label}</strong></li>"#
		)?;
	}
	let context = if c.side == "server" {
		"Servidor".to_owned()
	} else {
		format!("Cliente · {} × {} px", c.width, c.height)
	};
	let description = if c.side == "server" {
		"Tiempo de actualización de las tareas del servidor"
	} else {
		"Tiempo para procesar un fotograma en el cliente"
	};
	let note = if s.base.runs.len().min(s.candidate.runs.len()) < 3 {
		"Pocas vueltas. Repite al menos tres por revisión."
	} else {
		"Las vueltas seguidas en una sesión pueden compartir caché."
	};
	Ok(format!(
		include_str!("report.html"),
		css = include_str!("screen.css"),
		scene = c.scene,
		setup = c.setup,
		engine = c.engine,
		context = context,
		frames = c.frames,
		warmup = c.warmup,
		players = if c.players == 1 {
			"1 jugador".to_owned()
		} else {
			format!("{} jugadores", c.players)
		},
		mode = if r.example {
			"Ejemplo simulado"
		} else {
			"Medidas del registro"
		},
		metric = r.metric,
		description = description,
		status = status(r),
		state = if r.ok { "good" } else { "bad" },
		delta = signed(series.delta),
		bars = bars,
		metrics = metrics,
		base_min = decimal(series.base.min),
		base_max = decimal(series.base.max),
		candidate_min = decimal(series.candidate.min),
		candidate_max = decimal(series.candidate.max),
		note = note,
		limits = limits,
		rows = rows,
	))
}

pub(super) fn save(path: &Path, report: &Report) -> Result<()> {
	let output = std::path::absolute(path)?;
	if output.ancestors().any(Path::is_symlink) || output.try_exists()? {
		return Err("Elige una carpeta nueva sin enlaces para el informe.".into());
	}
	let stage = tempfile::Builder::new()
		.prefix(".lunarc-profile-")
		.tempdir_in(output.parent().ok_or("Falta la carpeta de destino.")?)?;
	fs::write(stage.path().join("Comparar.html"), document(report)?)?;
	let mut bytes = serde_json::to_vec_pretty(report)?;
	bytes.push(b'\n');
	fs::write(stage.path().join("profile.json"), bytes)?;
	stage::finish(stage, &output)
}
