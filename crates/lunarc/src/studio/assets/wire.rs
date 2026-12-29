//! Decode only the data needed by the Studio tools. Never print raw tool replies.

use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use super::super::probe::{Report, Session};
use crate::Result;

const SHARING: &str = "Studio no puede leer el archivo. Comprueba la ruta absoluta en esa ventana, MCP Permissions → Local file access y Save. Si está en una subcarpeta, prueba Add files con ese archivo.";
const DENIED: &str =
	"Studio denegó el acceso. Revisa la experiencia publicada, su propietario y los permisos en MCP Permissions.";

pub fn failure(message: &str) -> &'static str {
	let text = message.to_ascii_lowercase();
	if text.contains("shared with the assistant") || text.contains("not a file or inside a directory") {
		SHARING
	} else if text.contains("permission") || text.contains("forbidden") || text.contains("denied") {
		DENIED
	} else {
		"Studio no pudo completar la solicitud. Comprueba el lugar, sus permisos y el registro de Studio."
	}
}

fn data(reply: &Value) -> Result<Value> {
	if reply["isError"] == true {
		return Err(failure(&reply.to_string()).into());
	}
	if let Some(value) = reply.get("structuredContent").filter(|item| !item.is_null()) {
		return Ok(value.clone());
	}
	let blocks = reply["content"]
		.as_array()
		.ok_or("Studio respondió sin contenido MCP.")?;
	let mut text = blocks
		.iter()
		.filter(|item| item["type"] == "text")
		.filter_map(|item| item["text"].as_str());
	let value = text
		.next()
		.ok_or("Studio respondió sin texto ni datos estructurados.")?;
	if text.next().is_some() {
		return Err("La respuesta MCP contiene varios resultados. Comprueba la herramienta en tu cliente.".into());
	}
	serde_json::from_str(value).map_err(|_| failure(value).into())
}

pub fn call(session: &mut Session, name: &str, args: &Value) -> Result<Value> {
	let value = payload(session, name, args)?;
	reject_error(&value)?;
	Ok(value)
}

// Scene queries have their own typed negative results (e.g. obstacles).
pub fn payload(session: &mut Session, name: &str, args: &Value) -> Result<Value> {
	let mut value = data(&session.call(name, args)?)?;
	if let Some(result) = value.get_mut("result")
		&& result.is_string()
	{
		*result =
			serde_json::from_str(result.as_str().unwrap_or_default()).map_err(|_| failure(&result.to_string()))?;
	}
	if let Some(result) = value.get("result")
		&& value.as_object().is_some_and(|object| object.len() == 1)
	{
		value = result.clone();
	}
	Ok(value)
}

pub fn reject_error(value: &Value) -> Result<()> {
	let code = ["statusCode", "status_code", "status"]
		.iter()
		.find_map(|key| value[key].as_u64());
	if matches!(code, Some(401 | 403)) {
		if failure(&value.to_string()) == SHARING {
			return Err(SHARING.into());
		}
		return Err(DENIED.into());
	}
	if !value["error"].is_null()
		|| value["errors"].as_array().is_some_and(|errors| !errors.is_empty())
		|| value["success"] == false
		|| value["ok"] == false
		|| code.is_some_and(|code| code >= 400)
	{
		return Err(failure(&value.to_string()).into());
	}
	Ok(())
}

pub fn identifier(value: &Value) -> Option<String> {
	match value {
		Value::Number(n) if n.is_u64() => Some(n.to_string()),
		Value::String(id)
			if !id.is_empty()
				&& id.len() <= 180
				&& id.chars().all(|ch| ch.is_ascii_alphanumeric() || "-_.:{}".contains(ch)) =>
		{
			Some(id.clone())
		}
		_ => None,
	}
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Studio {
	pub id: String,
	pub name: String,
	pub place_id: Option<String>,
	pub owner: Option<String>,
}

fn parse_studios(value: &Value) -> Result<Vec<Studio>> {
	let list = value
		.as_array()
		.or_else(|| value["studios"].as_array())
		.or_else(|| value["instances"].as_array())
		.ok_or("Studio devolvió una lista de ventanas desconocida. Revisa list_roblox_studios.")?;
	let mut studios: Vec<Studio> = Vec::with_capacity(list.len());
	for entry in list {
		let id = ["studio_id", "id", "studioId"]
			.iter()
			.find_map(|key| identifier(&entry[key]))
			.ok_or("Falta el identificador de una ventana de Studio.")?;
		if studios.iter().any(|studio| studio.id == id) {
			return Err("Se repite un identificador de Studio. Vuelve a abrir la ventana correcta.".into());
		}
		let name = ["name", "place_name", "placeName"]
			.iter()
			.find_map(|key| entry[key].as_str())
			.unwrap_or("Sin nombre")
			.chars()
			.filter(|c| !c.is_control())
			.take(180)
			.collect();
		let place_id = identifier(&entry["place_id"]).or_else(|| identifier(&entry["placeId"]));
		let owner = owner(entry);
		studios.push(Studio {
			id,
			name,
			place_id,
			owner,
		});
	}
	Ok(studios)
}

fn owner(entry: &Value) -> Option<String> {
	for source in [&entry["creator"], &entry["owner"]] {
		for (field, kind) in [("groupId", "group"), ("userId", "user")] {
			if let Some(id) = identifier(&source[field]) {
				return Some(format!("{kind}:{id}"));
			}
		}
	}
	let kind = entry["creatorType"]
		.as_str()
		.or_else(|| entry["creator_type"].as_str())?
		.to_ascii_lowercase();
	let id = identifier(&entry["creatorId"]).or_else(|| identifier(&entry["creator_id"]))?;
	matches!(kind.as_str(), "user" | "group").then(|| format!("{kind}:{id}"))
}

pub fn studios(session: &mut Session, report: &Report) -> Result<Vec<Studio>> {
	report.require("list_roblox_studios")?;
	// Studio can register just after the stdio gateway starts. Only repeat the read.
	for delay in [0, 250, 500, 1000] {
		if delay > 0 {
			std::thread::sleep(Duration::from_millis(delay));
		}
		let list = parse_studios(&call(session, "list_roblox_studios", &json!({}))?)?;
		if !list.is_empty() {
			return Ok(list);
		}
	}
	Err("No hay ventanas de Studio conectadas. Abre la experiencia y activa el servidor MCP.".into())
}

pub fn select(session: &mut Session, report: &Report, wanted: Option<&str>) -> Result<Studio> {
	let mut list = studios(session, report)?;
	match wanted {
		Some(id) => list
			.into_iter()
			.find(|s| s.id == id)
			.ok_or_else(|| "La ventana indicada ya no está disponible. Revisa lunarc mcp studios.".into()),
		None if list.len() == 1 => list.pop().ok_or_else(|| "Falta la ventana de Studio.".into()),
		None => Err("Hay varias ventanas de Studio. Ejecuta lunarc mcp studios e indica --studio-id ID.".into()),
	}
}
