//! Reduce a local Blender report to counts, selected names and measured errors.
//! Never include executable paths, arbitrary diagnostics, source or output.
use std::fmt::Write as _;

use serde_json::Value;

use super::{Digest, INVALID, flag, key, number, target};
use crate::Result;

fn positive(v: &Value) -> Result<f64> {
	v.as_f64()
		.filter(|n| n.is_finite() && (0.0..=1e12).contains(n))
		.ok_or_else(|| INVALID.into())
}

fn frames(data: &Value) -> Result<(u32, u32)> {
	let start = u32::try_from(number(&data["start"])?)?;
	let end = u32::try_from(number(&data["end"])?)?;
	if end <= start || end > 1_048_574 || end - start > 7200 {
		return Err(INVALID.into());
	}
	Ok((start, end))
}

fn catalog(data: &Value, fps: f64) -> Result<Digest> {
	let rigs = data["armatures"].as_array().ok_or(INVALID)?;
	let clips = data["clips"].as_array().ok_or(INVALID)?;
	let mut d = Digest::new(
		"motion",
		true,
		format!(
			"{} · {fps} fps · rigs={} acciones={}",
			target(&data["scene"])?,
			rigs.len(),
			clips.len()
		),
	);
	for rig in rigs {
		let v = if flag(&rig["visible"])? { "visible" } else { "oculto" };
		d.push(format!(
			"rig {} · {v} · huesos={} NLA={}",
			target(&rig["name"])?,
			number(&rig["bones"])?,
			number(&rig["nla"])?
		));
	}
	for clip in clips {
		let bounds = |name: &str| clip[name].as_f64().filter(|v| v.abs() <= 1_048_574.).ok_or(INVALID);
		let (a, b) = (bounds("start")?, bounds("end")?);
		if a > b {
			return Err(INVALID.into());
		}
		d.push(format!(
			"acción {} · {a}–{b} · huesos={} ranuras={}",
			target(&clip["name"])?,
			number(&clip["bones"])?,
			number(&clip["slots"])?
		));
	}
	Ok(d)
}

fn error(row: &Value, count: usize, start: u32, end: u32, by_joint: bool) -> Result<String> {
	let mut display = Vec::new();
	for (value, unit, field) in [("mm", "mm", "Mm"), ("degrees", "°", "Degrees")] {
		let at = positive(&row[format!("frame{field}")])?;
		if at < f64::from(start) || at > f64::from(end) || (at * 2.).fract() != 0. {
			return Err(INVALID.into());
		}
		let mut text = format!("{} {unit} f{at}", positive(&row[value])?);
		if !by_joint {
			let id = number(&row[format!("joint{field}")])?;
			if id > count as u64 {
				return Err(INVALID.into());
			}
			if id != 0 {
				write!(text, " J{id}")?;
			}
		}
		display.push(text);
	}
	Ok(display.join(" · "))
}

fn joint(d: &mut Digest, id: &str, joints: &[Value], start: u32, end: u32) -> Result<()> {
	let index = id
		.strip_prefix('J')
		.and_then(|s| s.parse::<usize>().ok())
		.filter(|n| *n > 0 && format!("J{n}") == id)
		.ok_or(INVALID)?;
	let item = joints.get(index - 1).ok_or(INVALID)?;
	let name = target(&item["name"])?;
	let parent = if item["parent"].is_null() {
		"raíz".to_string()
	} else {
		format!("padre={}", target(&item["parent"])?)
	};
	d.push(format!("{id} · {name} · {parent}"));
	if let Some(e) = item.get("error") {
		d.push(format!(
			"máximos incluidos medios fotogramas · {}",
			error(e, joints.len(), start, end, true)?
		));
	}
	Ok(())
}

pub(super) fn summarize(data: &Value, focus: Option<&str>) -> Result<Digest> {
	let ok = flag(&data["ok"])?;
	let fps = positive(&data["fps"])?;
	if data["schemaVersion"] != 1 || fps == 0. {
		return Err(INVALID.into());
	}
	let mode = match key(&data["mode"])? {
		"list" if focus.is_none() && ok => return catalog(data, fps),
		"timeline" => "línea de tiempo",
		"action" => "acción",
		_ => return Err(INVALID.into()),
	};
	let (start, end) = frames(data)?;
	let format = match key(&data["format"])? {
		"glb" => "GLB",
		"fbx" => "FBX",
		_ => return Err(INVALID.into()),
	};
	let duration = positive(&data["duration"])?;
	let rig = &data["rig"];
	let joints = rig["joints"].as_array().ok_or(INVALID)?;
	let count = number(&rig["bones"])?;
	let issues = data["issues"].as_array().ok_or(INVALID)?;
	if joints.is_empty()
		|| count != joints.len() as u64
		|| count > 1024
		|| (duration - f64::from(end - start) / fps).abs() > 0.001
		|| (ok && (!data["reimport"].is_object() || !data["sample"].is_object()))
		|| (!ok && issues.is_empty())
	{
		return Err(INVALID.into());
	}
	let scope = if flag(&data["dryRun"])? {
		"temporal"
	} else if ok {
		"exportado"
	} else {
		"sin entrega"
	};
	let mut d = Digest::new(
		"motion",
		ok,
		format!(
			"{mode} {} · {format} {scope} · {start}–{end} · {duration} s · {fps} fps",
			target(&data["clip"])?
		),
	);
	if let Some(id) = focus {
		joint(&mut d, id, joints, start, end)?;
	}
	d.push(format!(
		"rig {} · huesos={count} mallas={} influencias={} incidencias={}",
		target(&rig["name"])?,
		number(&rig["meshes"])?,
		number(&rig["maxWeights"])?,
		issues.len()
	));
	for issue in issues {
		let code = key(&issue["code"])?;
		if !code.starts_with("MOTION_") {
			return Err(INVALID.into());
		}
		let severity = match key(&issue["severity"])? {
			"error" if !ok => "error",
			"warning" => "aviso",
			_ => return Err(INVALID.into()),
		};
		d.push(format!("{severity} {code}"));
	}
	if let Some(sample) = data.get("sample") {
		d.push(format!(
			"{} muestras · cierre={} mm / {}° · {} horizontal={} mm",
			number(&sample["count"])?,
			positive(&sample["closure"]["mm"])?,
			positive(&sample["closure"]["degrees"])?,
			target(&sample["anchor"])?,
			positive(&sample["path"]["horizontalMm"])?
		));
	}
	if let Some(r) = data.get("reimport") {
		for (label, field) in [("fotogramas", "frames"), ("entre claves", "between")] {
			d.push(format!(
				"{label} · {}",
				error(&r[field], joints.len(), start, end, false)?
			));
		}
		if !r["surfaceMm"].is_null() {
			d.push(format!(
				"superficie={} mm · poses={}",
				positive(&r["surfaceMm"])?,
				number(&r["surfaceSamples"])?
			));
		}
	}
	Ok(d)
}
