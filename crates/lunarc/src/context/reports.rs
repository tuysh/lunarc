//! Extract diagnostic facts only. Logs, absolute file names, messages, game IDs, MCP
//! requests and credentials never need to cross the boundary into a prompt.

use serde_json::Value;

use super::{Digest, label};
use crate::Result;

mod cloud;
mod logs;
mod map;
mod motion;

fn interface(data: &Value, focus: Option<&str>) -> Result<Digest> {
	let (heading, rows) = crate::ui::describe(data, focus)?;
	let mut digest = Digest::new("ui", flag(&data["ok"])?, heading);
	for row in rows {
		digest.push(row);
	}
	Ok(digest)
}

pub(super) fn focus(data: &Value, id: &str) -> Result<Digest> {
	if data["action"] == "verify-map" {
		map::verified_piece(data, id)
	} else if data["action"] == "motion" {
		motion::summarize(data, Some(id))
	} else if data["kind"] == "lighting" {
		let (heading, rows) = crate::lighting::describe_focus(data, Some(id))?;
		let mut digest = Digest::new("lighting", true, heading);
		for row in rows {
			digest.push(row);
		}
		Ok(digest)
	} else if data["kind"] == "ui" {
		interface(data, Some(id))
	} else {
		map::focus(data, id)
	}
}

const INVALID: &str = "Informe incompleto o contradictorio. Consulta el JSON original de Lunarc.";

fn number(value: &Value) -> Result<u64> {
	value.as_u64().ok_or_else(|| INVALID.into())
}

fn flag(value: &Value) -> Result<bool> {
	value.as_bool().ok_or_else(|| INVALID.into())
}

fn key(value: &Value) -> Result<&str> {
	value
		.as_str()
		.filter(|s| {
			!s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
		})
		.ok_or_else(|| INVALID.into())
}

fn target(value: &Value) -> Result<String> {
	let name = value.as_str().ok_or(INVALID)?;
	if name.starts_with(['/', '\\', '~'])
		|| name.contains(":\\")
		|| name.contains(":/")
		|| name.split(['/', '\\']).any(|part| part == "..")
	{
		return Ok("[ruta externa]".into());
	}
	Ok(label(name))
}

pub(super) fn summarize(data: &Value) -> Result<Digest> {
	let ok = data["ok"]
		.as_bool()
		.ok_or("Usa un informe JSON de Lunarc con estado ok.")?;
	if data["action"] == "verify-map" {
		model(data, ok)
	} else if data["action"] == "motion" {
		motion::summarize(data, None)
	} else if data["kind"] == "ui" {
		interface(data, None)
	} else if data["kind"] == "profile" || data["kind"] == "lighting" {
		let (kind, (heading, rows)) = if data["kind"] == "profile" {
			("profile", crate::profile::describe(data)?)
		} else {
			("lighting", crate::lighting::describe(data)?)
		};
		let mut digest = Digest::new(kind, ok, heading);
		for row in rows {
			digest.push(row);
		}
		Ok(digest)
	} else if data["kind"] == "smoke" {
		smoke(data, ok)
	} else if data["kind"] == "logs" {
		logs::summarize(data, ok)
	} else if data["kind"] == "publish" {
		cloud::publish(data, ok)
	} else if data["kind"] == "assets" {
		cloud::assets(data, ok)
	} else if let Some(checks) = data["checks"].as_array() {
		doctor(data, ok, checks)
	} else if let Some(tests) = data["tests"].as_array() {
		tests_report(data, ok, tests)
	} else if let Some(steps) = data["steps"].as_array() {
		verify(data, ok, steps)
	} else if data["summary"]["rules"].is_number() && data["issues"].is_array() {
		let summary = &data["summary"];
		let rules = number(&summary["rules"])?;
		let violations = number(&summary["violations"])?;
		if ok && violations > 0 {
			return Err(INVALID.into());
		}
		let mut digest = Digest::new("contract", ok, format!("reglas={rules} fallos={violations}"));
		contract(&mut digest, data)?;
		Ok(digest)
	} else if data["summary"]["scripts"].is_number() {
		inspect(data, ok)
	} else if data["action"] == "map-scenes" {
		map::catalog(data)
	} else if data["action"].is_string() && data["issues"].is_array() {
		model(data, ok)
	} else if data["uploadAttempted"].is_boolean() {
		upload(data, ok)
	} else {
		Err(
			"Usa --json con doctor, test, smoke, ui check, verify, contract, inspect, model check, logs, assets, publish o mcp upload."
				.into(),
		)
	}
}

fn smoke(data: &Value, ok: bool) -> Result<Digest> {
	let state = data["state"].as_str().ok_or(INVALID)?;
	if flag(&data["passed"])? != (state == "passed") {
		return Err(INVALID.into());
	}
	let result = match state {
		"prepared" if ok && data["roundTrip"] == false => "Copia preparada. Falta ejecutar Play.".to_owned(),
		"incomplete" | "conflict" | "timeout" | "invalid" | "superseded" if !ok && data["roundTrip"] != true => {
			let Some(
				phase @ ("awaitingServer" | "awaitingClient" | "awaitingResult" | "partialLine" | "superseded"
				| "cursorLost" | "interrupted" | "invalid"),
			) = data["phase"].as_str()
			else {
				return Err(INVALID.into());
			};
			format!("{state} · {phase} · sin intercambio confirmado")
		}
		"passed" | "failed"
			if data["roundTrip"] == true && data["phase"] == "complete" && ok == (state == "passed") =>
		{
			let Some(server @ ("ok" | "missing" | "error" | "ambiguous")) = data["server"].as_str() else {
				return Err(INVALID.into());
			};
			let Some(client @ ("ok" | "missing" | "error" | "ambiguous")) = data["client"].as_str() else {
				return Err(INVALID.into());
			};
			if ok != (server == "ok" && client == "ok") {
				return Err(INVALID.into());
			}
			format!(
				"{state} · servidor={server} cliente={client} · rutas servidor={} cliente={}",
				flag(&data["serverPath"])?,
				flag(&data["clientPath"])?
			)
		}
		_ => return Err(INVALID.into()),
	};
	Ok(Digest::new("smoke", ok, result))
}

fn doctor(data: &Value, ok: bool, checks: &[Value]) -> Result<Digest> {
	let errors = number(&data["errors"])?;
	let warnings = number(&data["warnings"])?;
	let mut report = Digest::new(
		"doctor",
		ok,
		format!("controles={} errores={errors} avisos={warnings}", checks.len()),
	);
	for (status, expected) in [("error", errors), ("warning", warnings)] {
		let mut count = 0;
		for check in checks.iter().filter(|c| c["status"] == status) {
			report.push(format!("{status} · {}", target(&check["id"])?));
			count += 1;
		}
		if count != expected {
			return Err(INVALID.into());
		}
	}
	if (ok && errors > 0)
		|| checks
			.iter()
			.any(|c| !matches!(c["status"].as_str(), Some("ok" | "error" | "warning")))
	{
		return Err(INVALID.into());
	}
	Ok(report)
}

fn tests_report(data: &Value, ok: bool, tests: &[Value]) -> Result<Digest> {
	if tests.is_empty() && !ok && data["compiler"].is_object() {
		let code = number(&data["compiler"]["code"])?;
		return Ok(Digest::new(
			"test",
			false,
			format!("compilación fallida · código={code}"),
		));
	}
	let passed = number(&data["passed"])?;
	let failed = number(&data["failed"])?;
	let early = flag(&data["stoppedEarly"])?;
	if passed.checked_add(failed) != Some(tests.len() as u64) || ok != (failed == 0) || (early && ok) {
		return Err(INVALID.into());
	}
	let stop = if early { " · parada anticipada" } else { "" };
	let mut digest = Digest::new("test", ok, format!("correctas={passed} fallos={failed}{stop}"));
	for test in tests {
		let code = number(&test["result"]["code"])?;
		if flag(&test["ok"])? != (code == 0) {
			return Err(INVALID.into());
		}
		if code != 0 {
			let file = target(&test["file"])?;
			let trial = number(&test["iteration"])?;
			let seed = if test["seed"].is_null() {
				String::new()
			} else {
				format!(" seed={}", number(&test["seed"])?)
			};
			digest.push(format!("código={code}{seed} intento={trial} · {file}"));
		}
	}
	if digest.total as u64 != failed {
		return Err(INVALID.into());
	}
	Ok(digest)
}

fn verify(data: &Value, ok: bool, steps: &[Value]) -> Result<Digest> {
	let code = number(&data["code"])?;
	let skip = flag(&data["skipTests"])?;
	if ok != (code == 0) || (ok && (!data["error"].is_null() || steps.is_empty())) {
		return Err(INVALID.into());
	}
	let tests = steps.iter().filter(|s| s["kind"] == "test").count();
	let builds = steps.iter().filter(|s| s["kind"] == "build").count();
	let run = if skip { "omitidas".into() } else { tests.to_string() };
	let summary = format!("código={code} pasos={} pruebas={run} builds={builds}", steps.len());
	let mut digest = Digest::new("verify", ok, summary);
	for step in steps {
		let status = number(&step["code"])?;
		if status != 0 {
			if ok {
				return Err(INVALID.into());
			}
			let phase = key(&step["kind"])?;
			digest.push(format!("{phase} código={status} · {}", target(&step["target"])?));
			if phase == "contract" && step["issues"].is_array() {
				contract(&mut digest, step)?;
			}
		}
	}
	if !data["error"].is_null() {
		digest.push("Error de ejecución · revisa error en el original".into());
	}
	for step in steps
		.iter()
		.filter(|s| s["kind"] == "inspect" && s["summary"].is_object())
	{
		let scripts = number(&step["summary"]["scripts"])?;
		let errors = number(&step["summary"]["syntaxErrors"])?;
		let size = number(&step["summary"]["sourceBytes"])?;
		digest.push(format!(
			"{} · scripts={scripts} sintaxis={errors} bytes={size}",
			target(&step["target"])?
		));
	}
	Ok(digest)
}

fn contract(digest: &mut Digest, data: &Value) -> Result<()> {
	let issues = data["issues"].as_array().ok_or(INVALID)?;
	for issue in issues {
		let kind = key(&issue["kind"])?;
		let mut path = String::new();
		if let Some(parts) = issue["path"].as_array() {
			for part in parts {
				if path.len() >= 76 {
					break;
				}
				path.push('/');
				path.push_str(&label(part.as_str().ok_or(INVALID)?));
			}
		}
		digest.push(format!("{kind} {}", label(&path)));
	}
	let total = number(&data["summary"]["violations"])?;
	let unseen = total.checked_sub(issues.len() as u64).ok_or(INVALID)?;
	digest.total = digest.total.checked_add(usize::try_from(unseen)?).ok_or(INVALID)?;
	Ok(())
}

fn inspect(data: &Value, ok: bool) -> Result<Digest> {
	let summary = &data["summary"];
	let count = number(&summary["scripts"])?;
	let errors = number(&summary["syntaxErrors"])?;
	let bytes = number(&summary["sourceBytes"])?;
	if ok && errors > 0 {
		return Err(INVALID.into());
	}
	let mut digest = Digest::new("inspect", ok, format!("scripts={count} errores={errors} bytes={bytes}"));
	if let Some(scripts) = data["scripts"].as_array() {
		for script in scripts.iter().filter(|s| s["syntaxOk"] == false) {
			let path = script["path"].as_array().ok_or(INVALID)?;
			let name = path.last().and_then(Value::as_str).ok_or(INVALID)?;
			digest.push(format!("sintaxis · {}", label(name)));
		}
	}
	if let Some(n) = summary["duplicateBytes"].as_u64().filter(|n| *n > 0) {
		digest.push(format!("bytes duplicados={n}"));
	}
	Ok(digest)
}

fn model(data: &Value, ok: bool) -> Result<Digest> {
	let action = key(&data["action"])?;
	if !matches!(
		action,
		"check" | "export" | "new" | "preview" | "view" | "map" | "verify-map"
	) {
		return Err(INVALID.into());
	}
	let meshes = number(&data["meshCount"])?;
	let triangles = number(&data["triangles"])?;
	let issues = data["issues"].as_array().ok_or(INVALID)?;
	let mut total = issues.len() as u64;
	if action == "verify-map" && data["comparison"].is_object() {
		total = total
			.checked_add(number(&data["comparison"]["omitted"])?)
			.ok_or(INVALID)?;
	}
	let summary = format!("{action} · mallas={meshes} triángulos={triangles} incidencias={total}");
	let mut digest = Digest::new("model", ok, summary);
	if action == "verify-map" {
		map::verification(data, &mut digest, issues.len() as u64)?;
	}
	let before_issues = digest.total;
	for severity in ["error", "warning"] {
		for issue in issues.iter().filter(|i| i["severity"] == severity) {
			if ok && severity == "error" {
				return Err(INVALID.into());
			}
			let code = key(&issue["code"])?;
			let object = if issue["object"].is_string() {
				format!(" · {}", target(&issue["object"])?)
			} else {
				String::new()
			};
			let hint = if action == "verify-map" {
				map::texture_hint(code, &issue["channel"])?
			} else {
				""
			};
			digest.push(format!("{severity} {code}{object}{hint}"));
		}
	}
	if digest.total - before_issues != issues.len() {
		return Err(INVALID.into());
	}
	if action == "map" {
		let zones = data["zones"].as_array().ok_or(INVALID)?;
		let collisions = number(&data["collisions"])?;
		let spawns = number(&data["spawns"])?;
		let stage = if flag(&data["dryRun"])? {
			"vista previa"
		} else if ok {
			"exportado"
		} else {
			"sin exportar"
		};
		digest.push(format!(
			"{stage} · zonas={} colisiones={collisions} apariciones={spawns}",
			zones.len()
		));
		map::selection(data, &mut digest)?;
		map::appearance(data, &mut digest)?;
	}
	if let Some(parts) = data["meshes"].as_array()
		&& let Some(part) = parts.iter().max_by_key(|p| p["triangles"].as_u64())
	{
		let name = target(&part["name"])?;
		let count = number(&part["triangles"])?;
		digest.push(format!("mayor={count} · {name}"));
	}
	Ok(digest)
}

fn upload(data: &Value, ok: bool) -> Result<Digest> {
	let attempted = flag(&data["uploadAttempted"])?;
	let summary = match (data["mode"].as_str(), attempted, ok) {
		(Some("preview"), false, true) => "revisión local · sin envío",
		(Some("check"), false, _) => "permisos · sin envío",
		(Some("upload"), true, true) if data["receipt"]["done"] == true => "envío confirmado · no repetir",
		(Some("upload"), true, true) => "operación pendiente · no repetir",
		(_, true, false) => "envío sin confirmar · no repetir",
		(_, false, false) => "error · sin envío",
		_ => return Err(INVALID.into()),
	};
	let mut digest = Digest::new("mcp upload", ok, summary.into());
	let permissions = &data["permissions"];
	if permissions.is_object() {
		let read = key(&permissions["read"])?;
		let write = key(&permissions["write"])?;
		let dirs = key(&permissions["uploadDirectories"])?;
		digest.push(format!("read={read} write={write} upload_directories={dirs}"));
		if dirs == "empty" {
			digest.push("Lista vacía · acceso sin confirmar".into());
		}
	}
	Ok(digest)
}
