//! Only return data from the scene protocol. MCP gateways can wrap the
//! script result in logs and unrelated fields that must stay out of agents.
use serde_json::{Value, json};

use super::INVALID;
use crate::{Result, scene};

fn label(v: &Value) -> bool {
	v.as_str().is_some_and(scene::label)
}

fn numeric(v: &Value, length: usize) -> bool {
	v.as_array()
		.is_some_and(|numbers| numbers.len() == length && numbers.iter().all(Value::is_number))
}

fn items(data: &mut Value, request: &Value) -> Result<()> {
	// HttpService encodes a Luau table with no keys as {} in some builds.
	if data["items"].as_object().is_some_and(serde_json::Map::is_empty) {
		data["items"] = json!([]);
	}
	let limit = request["limit"].as_u64().ok_or(INVALID)?;
	let offset = request["offset"].as_u64().ok_or(INVALID)?;
	let count = data["count"].as_u64().filter(|n| *n <= 100_000).ok_or(INVALID)?;
	let rows = data["items"].as_array_mut().ok_or(INVALID)?;
	if rows.len() as u64 != count.saturating_sub(offset).min(limit) {
		return Err(INVALID.into());
	}
	for row in rows {
		if !label(&row["path"])
			|| !label(&row["class"])
			|| row.get("support").is_some_and(|val| !val.is_boolean())
			|| ["group", "pairedWith"]
				.iter()
				.any(|key| row.get(*key).is_some_and(|v| !label(v)))
			|| row.get("parts").is_some_and(|n| !n.is_u64())
			|| ["center", "size"]
				.iter()
				.any(|k| row.get(*k).is_some_and(|v| !numeric(v, 3)))
		{
			return Err(INVALID.into());
		}
		row.as_object_mut().ok_or(INVALID)?.retain(|k, _| {
			matches!(
				k.as_str(),
				"path" | "class" | "parts" | "center" | "size" | "support" | "group" | "pairedWith"
			)
		});
	}
	data.as_object_mut()
		.ok_or(INVALID)?
		.retain(|key, _| matches!(key.as_str(), "action" | "ok" | "count" | "items"));
	Ok(())
}

fn destination(request: &Value, key: &str) -> Result<String> {
	let source = request[key].as_str().ok_or(INVALID)?;
	Ok(request["copy"].as_str().map_or_else(
		|| source.to_owned(),
		|name| {
			let prefix = source.rfind('/').map_or("", |i| &source[..=i]);
			format!(
				"{prefix}{}",
				name.replace('~', "~0").replace('/', "~1").replace('#', "~2")
			)
		},
	))
}

fn contacts(data: &Value, request: &Value) -> Result<()> {
	let lost = data["reason"] == "lostContacts";
	let Some(total) = data.get("contactCount") else {
		if lost
			|| data.get("lostCount").is_some()
			|| data.get("lostContacts").is_some()
			|| (data["ok"] == true && request["keepContacts"] == true)
		{
			return Err(INVALID.into());
		}
		return Ok(());
	};
	let total = total.as_u64().ok_or(INVALID)?;
	if total > 30_000 || request.get("copy").is_some() || (!lost && data["ok"] != true) {
		return Err(INVALID.into());
	}
	let Some(missing) = data.get("lostCount") else {
		if lost || data.get("lostContacts").is_some() {
			return Err(INVALID.into());
		}
		return Ok(());
	};
	let missing = missing.as_u64().ok_or(INVALID)?;
	let names = data["lostContacts"].as_array().ok_or(INVALID)?;
	if !(1..=total).contains(&missing)
		|| u64::try_from(names.len())? != missing.min(5)
		|| !names.iter().all(label)
		|| lost != (request["keepContacts"] == true)
		|| lost == (data["ok"] == true)
		|| data.get("blockers").is_some()
	{
		return Err(INVALID.into());
	}
	Ok(())
}

fn placement(data: &mut Value, request: &Value, commit: bool) -> Result<()> {
	contacts(data, request)?;
	if data["object"] != request["object"]
		|| data["destination"] != destination(request, "object")?
		|| data.get("with") != request.get("with")
		|| data.get("withDestination").is_some() != request.get("with").is_some()
		|| (request.get("with").is_some() && data["withDestination"] != destination(request, "with")?)
		|| !label(&data["destination"])
		|| data["parts"].as_u64().is_none_or(|n| !(1..=512).contains(&n))
		|| data["attempts"].as_u64().is_none_or(|n| !(1..=289).contains(&n))
		|| !data["approximate"].is_boolean()
		|| ["before", "after", "size", "forward"]
			.iter()
			.any(|k| !numeric(&data[*k], 3))
		|| ["pivot", "previousPivot", "delta"]
			.iter()
			.any(|k| !numeric(&data[*k], 12))
		|| data.get("clipped").is_some_and(|v| !v.is_boolean())
		|| data
			.get("blockers")
			.is_some_and(|v| v.as_array().is_none_or(|a| a.len() > 5 || !a.iter().all(label)))
		|| (request["draw"] != true && data.get("boxes").is_some())
	{
		return Err(INVALID.into());
	}
	if data["ok"] == true
		&& (!data["editable"].is_boolean()
			|| data["applied"] != commit
			|| data.get("reason").is_some()
			|| data.get("blockers").is_some()
			|| (commit && data["history"] != "committed")
			|| (!commit && data.get("history").is_some())
			|| (data["editable"] == false
				&& (commit || data["warning"] != "noRevision" || data.get("revision").is_some()))
			|| (data["editable"] == true && data.get("warning").is_some()))
	{
		return Err(INVALID.into());
	}
	data.as_object_mut().ok_or(INVALID)?.retain(|k, _| {
		matches!(
			k.as_str(),
			"ok" | "applied"
				| "action"
				| "object"
				| "destination"
				| "forward"
				| "with"
				| "withDestination"
				| "after"
				| "before"
				| "size"
				| "parts"
				| "attempts"
				| "approximate"
				| "previousPivot"
				| "pivot"
				| "delta"
				| "clipped"
				| "boxes"
				| "blockers"
				| "contactCount"
				| "lostCount"
				| "lostContacts"
				| "reason"
				| "revision"
				| "editable"
				| "warning"
				| "history"
		)
	});
	Ok(())
}

pub(super) fn validated(mut data: Value, request: &Value, commit: bool) -> Result<Value> {
	if data["result"]["protocol"] == "LunarcScene1" {
		data = data["result"].take();
	}
	if let Some(encoded) = data.as_str() {
		data = serde_json::from_str(encoded).map_err(|_| INVALID)?;
	}
	if data["protocol"] != "LunarcScene1" || data["action"] != request["action"] || !data["ok"].is_boolean() {
		return Err(INVALID.into());
	}
	if data["ok"] == false {
		let reason = data["reason"].as_str().ok_or(INVALID)?;
		if reason.is_empty()
			|| reason.len() > 32
			|| !reason.bytes().all(|b| b.is_ascii_alphabetic())
			|| data["applied"] != false
			|| ["history", "revision", "editable", "warning"]
				.iter()
				.any(|k| data.get(*k).is_some())
		{
			return Err(INVALID.into());
		}
		if reason == "linkedZone" && label(&data["group"]) && label(&data["pairedWith"]) {
			return Ok(
				json!({"action":"place","ok":false,"reason":reason,"applied":false,"group":data["group"],"pairedWith":data["pairedWith"]}),
			);
		}
		if !matches!(reason, "collision" | "outside" | "lostContacts") {
			return Ok(json!({"ok":false,"action":request["action"],"reason":reason,"applied":false}));
		}
	}
	match data["action"].as_str() {
		Some("list") if data["ok"] == true && !commit => items(&mut data, request)?,
		Some("place") => placement(&mut data, request, commit)?,
		_ => return Err(INVALID.into()),
	}
	Ok(data)
}
