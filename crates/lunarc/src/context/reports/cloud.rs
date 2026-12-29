//! A digest is for triage, never for approving a write. Preserve the phase and
//! the next safe action without disclosing targets, names, keys or receipts.

use serde_json::Value;

use super::{Digest, INVALID, flag, number};
use crate::Result;

fn total(values: impl IntoIterator<Item = u64>) -> Result<u64> {
	values
		.into_iter()
		.try_fold(0_u64, u64::checked_add)
		.ok_or_else(|| INVALID.into())
}

fn http(digest: &mut Digest, failure: &Value) {
	if let Some(n @ 100..=599) = failure["status"].as_u64() {
		digest.push(format!("HTTP {n}"));
	}
}

pub(super) fn publish(data: &Value, ok: bool) -> Result<Digest> {
	let sent = flag(&data["uploadAttempted"])?;
	let operation = data["operation"].as_str().is_some_and(|v| !v.is_empty());
	let state = data["state"].as_str().ok_or(INVALID)?;
	match state {
		"invalid" if !ok && !sent => {
			return Ok(Digest::new(
				"publish",
				false,
				"invalid · revisa la configuración".into(),
			));
		}
		"planned" if ok && !sent && !operation => {}
		"pending" if ok && operation => {}
		"saved" | "published" if ok && operation && data["revisionId"].is_string() => {}
		"unavailable" | "failed" | "unconfirmed" | "mismatch" if !ok => {}
		_ => return Err(INVALID.into()),
	}
	let mode = match data["target"]["mode"].as_str() {
		Some("save") if state != "published" => "guardar",
		Some("publish") if state != "saved" => "publicar",
		_ => return Err(INVALID.into()),
	};
	let note = if state == "planned" {
		"solo revisión"
	} else if state == "pending" || !ok && operation {
		"consultar operación sin reenviar"
	} else if !ok && sent {
		"sin confirmar · no repetir"
	} else if ok {
		"revisión confirmada"
	} else {
		"revisar el diagnóstico"
	};
	let mut digest = Digest::new("publish", ok, format!("{state} · {mode} · {note}"));
	if let Some(shared) = data["sharedWith"].as_array().filter(|v| !v.is_empty()) {
		digest.push(format!("Lugar compartido · otros entornos={}", shared.len()));
	}
	if let Some(classes) = data["studioOnly"].as_object() {
		let count = total(classes.values().map(number).collect::<Result<Vec<_>>>()?)?;
		if count > 0 {
			digest.push(format!("Solo Studio · instancias={count} · revisar cambios"));
		}
	}
	if !data["file"].is_null() {
		let bytes = number(&data["file"]["bytes"])?;
		let rules = number(&data["rules"])?;
		digest.push(format!("bytes={bytes} reglas={rules}"));
	}
	http(&mut digest, &data["failure"]);
	Ok(digest)
}

pub(super) fn assets(data: &Value, ok: bool) -> Result<Digest> {
	let sent = flag(&data["uploadAttempted"])?;
	let state = data["state"].as_str().ok_or(INVALID)?;
	let action = match state {
		"planned" if !sent => "solo revisión",
		"current" | "synced" if ok && data["module"]["current"] == true => "módulo al día",
		"resolved" if ok && !sent => "inventario corregido",
		"queried" if ok && !sent && data["pendingOnly"] == true => "sin operaciones pendientes",
		"pending" if ok => "consultar operaciones",
		"invalid" if !ok && !sent => "revisar el plan",
		"blocked" | "unconfirmed" | "interrupted" if !ok => "revisar recibos · no repetir",
		"rejected" if !ok => "revisar el rechazo",
		_ => return Err(INVALID.into()),
	};
	let mut digest = Digest::new("assets", ok, format!("{state} · {action}"));
	if let Some(counts) = data.get("summary") {
		let files = number(&counts["files"])?;
		let unique = number(&counts["unique"])?;
		let cached = number(&counts["cached"])?;
		let uploads = number(&counts["uploads"])?;
		let pending = number(&counts["pending"])?;
		let blocked = number(&counts["blocked"])?;
		if unique > files
			|| total([cached, uploads, pending, blocked])? != unique
			|| (state == "current" && cached != unique)
			|| (ok && blocked > 0)
		{
			return Err(INVALID.into());
		}
		digest.push(format!(
			"Plan · archivos={files} únicos={unique} subidas={uploads} en_caché={cached}"
		));
		if pending + blocked > 0 {
			digest.push(format!("Plan · pendientes={pending} sin_confirmar={blocked}"));
		}
	} else if data["pendingOnly"] == true && !sent {
		let operations = data["items"].as_array().ok_or(INVALID)?.len();
		digest.push(format!("Solo consultas · operaciones={operations}"));
	} else if !(matches!(state, "invalid" | "resolved") || state == "planned" && data["resolution"].is_object()) {
		return Err(INVALID.into());
	}
	if let Some(results) = data["results"].as_array().filter(|r| !r.is_empty()) {
		let count = |name: &str| results.iter().filter(|r| r["state"] == name).count();
		digest.push(format!(
			"Resultado · listos={} pendientes={}",
			count("ready"),
			count("pending")
		));
		if let Some(last) = results.last() {
			http(&mut digest, &last["failure"]);
		}
	}
	Ok(digest)
}
