//! Target a single zone or piece without copying the rest of a Blender inventory.

use std::collections::BTreeSet;

use serde_json::Value;

use super::{Digest, INVALID, flag, key, number, target};
use crate::Result;

/// Keep the actionable property without copying free-form messages or asset IDs.
/// Older verification reports do not include a channel.
pub(super) fn texture_hint(code: &str, channel: &Value) -> Result<&'static str> {
	if channel.is_null() {
		return Ok("");
	}
	match (code, channel.as_str()) {
		("MAP_TEXTURE", Some("color")) => Ok(" · ColorMap o TextureID"),
		("MAP_TEXTURE", Some("normal")) => Ok(" · NormalMap"),
		("MAP_TEXTURE", Some("roughness")) => Ok(" · RoughnessMap"),
		("MAP_TEXTURE", Some("metalness")) => Ok(" · MetalnessMap"),
		("MAP_TEXTURE", Some("emissive")) => Ok(" · EmissiveMaskContent"),
		("MAP_ALPHA", Some("alpha")) => Ok(" · ColorMap y AlphaMode.Transparency"),
		_ => Err(INVALID.into()),
	}
}

pub(super) fn verification(data: &Value, digest: &mut Digest, shown: u64) -> Result<()> {
	let files = number(&data["files"])?;
	let verified = number(&data["verifiedFiles"])?;
	if verified > files || files == 0 || (digest.ok && verified != files) {
		return Err(INVALID.into());
	}
	digest.push(format!("archivos={verified}/{files}"));
	let visual = &data["visualCheck"];
	let visual_failures = if visual.is_null() {
		0
	} else {
		if verified != files {
			return Err(INVALID.into());
		}
		visual_summary(visual, digest)?
	};
	let shown = shown.checked_sub(visual_failures).ok_or(INVALID)?;
	let check = &data["comparison"];
	if check.is_null() {
		if files - verified != shown || digest.ok != (shown == 0 && visual_failures == 0) {
			return Err(INVALID.into());
		}
		return Ok(());
	}
	let matched = number(&check["checked"])?;
	let expected = number(&check["expected"])?;
	let missing = number(&check["missing"])?;
	let failures = number(&check["failures"])?;
	let omitted = number(&check["omitted"])?;
	if verified != files
		|| matched.checked_add(missing) != Some(expected)
		|| expected == 0
		|| digest.ok != (failures == 0 && visual_failures == 0)
		|| missing > failures
		|| failures.checked_sub(omitted) != Some(shown)
	{
		return Err(INVALID.into());
	}
	digest.push(format!(
		"montaje={matched}/{expected} ausentes={missing} diferencias={failures}"
	));
	if !check["textureChecks"].is_null() {
		let checked = number(&check["textureChecks"])?;
		let problems = number(&check["textureFailures"])?;
		if problems > failures || problems > checked {
			return Err(INVALID.into());
		}
		digest.push(format!("canales revisados={checked} diferencias de textura={problems}"));
	}
	for (group, label) in [("meshes", "mallas"), ("markers", "marcadores")] {
		let transform = &check["transforms"][group];
		if !transform.is_null() {
			let factor = transform["scale"]
				.as_f64()
				.filter(|n| *n > 0.0 && *n <= f64::from(f32::MAX))
				.ok_or(INVALID)?;
			let offset = vector(&transform["offset"])?;
			digest.push(format!("{label} escala={factor:.5} desplazamiento={offset} studs"));
		}
	}
	digest.total = digest.total.checked_add(usize::try_from(omitted)?).ok_or(INVALID)?;
	Ok(())
}

pub(super) fn verified_piece(data: &Value, id: &str) -> Result<Digest> {
	// A focused view must never turn a failed delivery into a passing check.
	let ok = flag(&data["ok"])?;
	super::model(data, ok)?;
	let check = &data["visualCheck"];
	let row = if check["meshes"].is_array() {
		batch(&check["meshes"])?.iter().find(|row| row["mesh"] == id)
	} else {
		(check["mesh"] == id).then_some(check)
	}
	.ok_or("Elige el ID de una pieza verificada con límites de comparación visual.")?;
	let failures = number(&row["failures"])?;
	let mut digest = Digest::new(
		"model",
		ok,
		format!("verify-map · estado global · {id} incidencias visuales={failures}"),
	);
	measured(row, &mut digest)?;
	for issue in data["issues"]
		.as_array()
		.ok_or(INVALID)?
		.iter()
		.filter(|issue| issue["mesh"] == id)
	{
		digest.push(format!("{} · {}", key(&issue["code"])?, key(&issue["view"])?));
	}
	Ok(digest)
}

fn visual_summary(visual: &Value, digest: &mut Digest) -> Result<u64> {
	if visual["meshes"].is_null() {
		return measured(visual, digest);
	}
	let meshes = batch(&visual["meshes"])?;
	if !visual["results"].is_null() || !visual["mesh"].is_null() {
		return Err(INVALID.into());
	}
	let mut seen = BTreeSet::new();
	let mut failed = vec![];
	for item in meshes {
		let id = key(&item["mesh"])?;
		if !seen.insert(id) {
			return Err(INVALID.into());
		}
		if number(&item["failures"])? > 0 {
			failed.push(id);
		}
	}
	digest.push(format!(
		"comparadas={} · con incidencias={}",
		meshes.len(),
		failed.len()
	));
	if !failed.is_empty() {
		digest.push(format!("revisar={}", failed.join(", ")));
	}
	digest.push(format!(
		"piezas={}",
		meshes
			.iter()
			.map(|item| key(&item["mesh"]))
			.collect::<Result<Vec<_>>>()?
			.join(", ")
	));
	let mut total = 0;
	for item in meshes {
		total += measured(item, digest)?;
	}
	if total != number(&visual["failures"])? {
		return Err(INVALID.into());
	}
	Ok(total)
}

fn batch(value: &Value) -> Result<&[Value]> {
	let rows = value
		.as_array()
		.filter(|rows| (2..=8).contains(&rows.len()))
		.ok_or(INVALID)?;
	Ok(rows)
}

fn measured(visual: &Value, digest: &mut Digest) -> Result<u64> {
	let failures = number(&visual["failures"])?;
	let results = visual["results"].as_array().filter(|r| r.len() <= 3).ok_or(INVALID)?;
	if failures > 6 || (results.is_empty() && failures == 0) {
		return Err(INVALID.into());
	}
	if !visual["mesh"].is_null() {
		digest.push(format!("comparación={}", key(&visual["mesh"])?));
	}
	for row in results {
		let percent = |value: &Value| value.as_f64().filter(|x| (0.0..=100.0).contains(x)).ok_or(INVALID);
		let metric = row["metric"]
			.as_str()
			.filter(|m| matches!(*m, "color" | "opacidad" | "detalle"))
			.ok_or(INVALID)?;
		let view = key(&row["view"])?;
		digest.push(format!(
			"máx. {metric}={:.3}% ({view}) límite={:.3}%",
			percent(&row["percent"])?,
			percent(&row["limitPercent"])?
		));
	}
	Ok(failures)
}

fn frame(value: &Value) -> Result<i64> {
	value
		.as_i64()
		.filter(|v| (-1_048_574..=1_048_574).contains(v))
		.ok_or_else(|| INVALID.into())
}

pub(super) fn catalog(data: &Value) -> Result<Digest> {
	let entries = data["scenes"].as_array().ok_or(INVALID)?;
	if entries.is_empty()
		|| !flag(&data["ok"])?
		|| data["schemaVersion"] != 1
		|| entries.iter().filter(|s| s["active"] == true).count() != 1
	{
		return Err(INVALID.into());
	}
	let mut digest = Digest::new("model", true, format!("map-scenes · escenas={}", entries.len()));
	for scene in entries {
		let active = if flag(&scene["active"])? { " · activa" } else { "" };
		let start = frame(&scene["start"])?;
		let end = frame(&scene["end"])?;
		if start > end {
			return Err(INVALID.into());
		}
		let markers = scene["markers"].as_array().ok_or(INVALID)?;
		digest.push(format!(
			"{}{active} · fotograma={} · intervalo={start}–{end} · objetos={} · marcas={}",
			target(&scene["name"])?,
			frame(&scene["frame"])?,
			number(&scene["objects"])?,
			markers.len()
		));
		for marker in markers {
			digest.push(format!("  {} · {}", frame(&marker["frame"])?, target(&marker["name"])?));
		}
	}
	Ok(digest)
}

pub(super) fn selection(data: &Value, digest: &mut Digest) -> Result<()> {
	if data.get("scene").is_none() {
		return Ok(());
	}
	let omitted = number(&data["omittedObjects"])?;
	let total = number(&data["sourceObjects"])?;
	let hidden = number(&data["hiddenObjects"])?;
	if hidden > omitted || omitted > total || number(&data["meshCount"])? > total - omitted {
		return Err(INVALID.into());
	}
	let mode = if flag(&data["staticSnapshot"])? {
		" · copia estática"
	} else {
		""
	};
	digest.push(format!(
		"escena={} · fotograma={}{mode} · omitidos={omitted}/{total} · ocultos={hidden}",
		target(&data["scene"])?,
		frame(&data["frame"])?
	));
	Ok(())
}

fn comparisons(data: &Value, digest: &mut Digest, focus: Option<&str>) -> Result<()> {
	if data["visualComparisons"].is_null() {
		return Ok(());
	}
	let rows = batch(&data["visualComparisons"])?;
	if !data["visualFocus"].is_null() || !data["visual"].is_null() {
		return Err(INVALID.into());
	}
	let mut seen = BTreeSet::new();
	let mut names = vec![];
	for row in rows {
		let id = key(&row["id"])?;
		let matches = data["zones"]
			.as_array()
			.ok_or(INVALID)?
			.iter()
			.filter_map(|z| z["meshes"].as_array())
			.flatten()
			.filter(|m| m["id"] == id);
		if !seen.insert(id) || !row["name"].is_string() || matches.filter(|m| m["name"] == row["name"]).count() != 1 {
			return Err(INVALID.into());
		}
		let views = &row["views"];
		if views.is_null() {
			if data["ok"] == true && data["dryRun"] != true {
				return Err(INVALID.into());
			}
		} else {
			let angles = views.as_array().filter(|v| v.len() == 3).ok_or(INVALID)?;
			if data["dryRun"] == true
				|| angles
					.iter()
					.zip(["iso", "reverse", "top"])
					.any(|(v, angle)| v["view"] != angle)
			{
				return Err(INVALID.into());
			}
		}
		if let Some(selected) = focus {
			if selected == id {
				digest.push(format!("comparación={id}"));
				frame_summary(views, digest)?;
			}
		} else {
			names.push(id);
		}
	}
	if focus.is_none() {
		let state = if data["dryRun"] == true || data["ok"] != true {
			"selección"
		} else {
			"3 vistas por pieza"
		};
		digest.push(format!("{state}={} · --focus ID", names.join(", ")));
	}
	Ok(())
}

pub(super) fn appearance(data: &Value, digest: &mut Digest) -> Result<()> {
	comparisons(data, digest, None)?;
	if !data["visualFocus"].is_null() {
		digest.push(format!(
			"comparación={} · {}",
			key(&data["visualFocus"]["id"])?,
			target(&data["visualFocus"]["name"])?
		));
	}
	let appearance = &data["appearance"];
	if appearance.is_object() {
		let plan = number(&appearance["requiresBake"])?;
		let actual = number(&appearance["baked"])?;
		if actual > plan {
			return Err(INVALID.into());
		}
		if plan > 0 {
			digest.push(format!("horneadas={actual}/{plan}"));
		}
		if let Some(channels) = appearance["textureChannels"].as_u64().filter(|n| *n > 0) {
			digest.push(format!("canales de textura={channels}"));
		}
	}
	frame_summary(&data["visual"], digest)
}

fn frame_summary(views: &Value, digest: &mut Digest) -> Result<()> {
	if let Some(frames) = views.as_array() {
		for frame in frames {
			let view = key(&frame["view"])?;
			if number(&frame["pixels"])? == 0 {
				digest.push(format!("{view} · sin píxeles visibles"));
				continue;
			}
			let percent = |key: &str| {
				frame[key]
					.as_f64()
					.filter(|x| (0.0..=1.0).contains(x))
					.map(|x| x * 100.0)
					.ok_or(INVALID)
			};
			let mut line = format!(
				"{view} · diferencia color={:.2}% opacidad={:.2}%",
				percent("color")?,
				percent("opacity")?
			);
			if !frame["detail"].is_null() {
				use std::fmt::Write as _;
				let peak = frame["detail"]["error"]
					.as_f64()
					.filter(|x| (0.0..=1.0).contains(x))
					.ok_or(INVALID)?;
				write!(line, " detalle={:.2}%", peak * 100.0)?;
			}
			digest.push(line);
		}
	}
	Ok(())
}

fn vector(data: &Value) -> Result<String> {
	let values = data.as_array().filter(|v| v.len() == 3).ok_or(INVALID)?;
	let mut parts = Vec::new();
	for value in values {
		let n = value
			.as_f64()
			.filter(|n| n.abs() <= f64::from(f32::MAX))
			.ok_or(INVALID)?;
		let n = if n.abs() < 0.0005 { 0.0 } else { n };
		let raw = format!("{n:.3}");
		parts.push(raw.trim_end_matches('0').trim_end_matches('.').to_owned());
	}
	Ok(format!("({})", parts.join(",")))
}

fn zone_summary(zone: &Value, digest: &mut Digest) -> Result<()> {
	let meshes = zone["meshes"].as_array().ok_or(INVALID)?;
	let markers = zone["markers"].as_array().ok_or(INVALID)?;
	if number(&zone["meshCount"])? != meshes.len() as u64 {
		return Err(INVALID.into());
	}
	digest.push(format!(
		"mallas={} triángulos={} marcadores={}",
		meshes.len(),
		number(&zone["triangles"])?,
		markers.len()
	));
	if !meshes.is_empty() {
		digest.push(format!(
			"tamaño={} studs · {}",
			vector(&zone["studs"]["size"])?,
			target(&zone["file"])?
		));
	}
	for mesh in meshes {
		digest.push(format!(
			"{} · {} · {} triángulos",
			key(&mesh["id"])?,
			target(&mesh["name"])?,
			number(&mesh["triangles"])?
		));
	}
	for marker in markers {
		digest.push(format!("{} · {}", key(&marker["class"])?, target(&marker["name"])?));
	}
	Ok(())
}

fn piece_summary(piece: &Value, digest: &mut Digest) -> Result<()> {
	let name = target(&piece["name"])?;
	if piece["id"].is_string() {
		digest.push(format!(
			"{} · {name} · {} triángulos",
			key(&piece["id"])?,
			number(&piece["triangles"])?
		));
	} else {
		digest.push(format!("{} · {name}", key(&piece["class"])?));
	}
	digest.push(format!("centro={} studs", vector(&piece["center"])?));
	digest.push(format!("tamaño={} studs", vector(&piece["size"])?));
	if !piece["pivot"].is_null() {
		digest.push(format!("pivote={} studs", vector(&piece["pivot"])?));
	}
	if let Some(textures) = piece["textureChannels"].as_array().filter(|items| !items.is_empty()) {
		let names = textures.iter().map(key).collect::<Result<Vec<_>>>()?;
		digest.push(format!("texturas={}", names.join(", ")));
	}
	Ok(())
}

pub(in crate::context) fn focus(data: &Value, id: &str) -> Result<Digest> {
	if data["action"] != "map" || data["schemaVersion"] != 1 || id.is_empty() {
		return Err("Usa --focus con un identificador de zona, malla o marcador de map.json.".into());
	}
	let mut result = None;
	for zone in data["zones"].as_array().ok_or(INVALID)? {
		let zid = key(&zone["id"])?;
		let mut entries = zone["meshes"]
			.as_array()
			.ok_or(INVALID)?
			.iter()
			.filter(|m| m["id"] == id)
			.chain(
				zone["markers"]
					.as_array()
					.ok_or(INVALID)?
					.iter()
					.filter(|m| m["name"] == id),
			);
		let entry = entries.next();
		if zid != id && entry.is_none() {
			continue;
		}
		if result.is_some() || entries.next().is_some() || (zid == id && entry.is_some()) {
			return Err("El identificador no es único en map.json.".into());
		}
		let mut digest = Digest::new("model", flag(&data["ok"])?, format!("map · {zid}"));
		digest.push(target(&zone["name"])?);
		selection(data, &mut digest)?;
		if let Some(piece) = entry {
			piece_summary(piece, &mut digest)?;
			comparisons(data, &mut digest, Some(id))?;
			if data["visualFocus"]["id"] == id {
				frame_summary(&data["visual"], &mut digest)?;
			}
		} else {
			zone_summary(zone, &mut digest)?;
		}
		result = Some(digest);
	}
	result.ok_or_else(|| "No se encontró ese identificador en map.json. Revisa la versión del mapa.".into())
}
