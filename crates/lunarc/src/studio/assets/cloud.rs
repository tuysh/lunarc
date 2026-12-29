//! A single Model POST and a separate read-only operation lookup. No generic HTTP proxy.

use serde::Serialize;
use serde_json::{Value, json};

use super::super::probe::{Report, Session};
use super::file::Model;
use super::wire;
use crate::Result;

const SCHEMA: &str = "No se reconoce el esquema de archivos de open_cloud_invoke. Consulta la skill rbx-open-cloud-usage en tu cliente. No se envió el modelo.";
const RECEIPT: &str =
	"No se pudo confirmar el resultado. Comprueba el recurso en Creator Dashboard antes de considerar otra subida.";

fn shape<'a>(schema: &'a Value, mut value: &'a Value) -> Result<&'a Value> {
	for _ in 0..5 {
		if let Some(reference) = value["$ref"].as_str().and_then(|s| s.strip_prefix("#/")) {
			value = schema.pointer(&format!("/{reference}")).ok_or(SCHEMA)?;
		} else if let Some(options) = value["anyOf"].as_array().or_else(|| value["oneOf"].as_array()) {
			let mut kinds = options.iter().filter(|kind| kind["type"] != "null");
			value = kinds.next().ok_or(SCHEMA)?;
			if kinds.next().is_some() {
				return Err(SCHEMA.into());
			}
		} else {
			return Ok(value);
		}
	}
	Err(SCHEMA.into())
}

fn required(schema: &Value, args: &Value) -> Result<()> {
	if let Some(keys) = schema["required"].as_array() {
		for key in keys {
			if args.get(key.as_str().ok_or(SCHEMA)?).is_none() {
				return Err(SCHEMA.into());
			}
		}
	}
	Ok(())
}

fn descriptor(schema: &Value, path: &str, mime: &str, field: bool) -> Result<Value> {
	let keys = schema["properties"].as_object().ok_or(SCHEMA)?;
	let pick = |names: &[&'static str]| names.iter().copied().find(|name| keys.contains_key(*name));
	let key = pick(&["path", "file_path", "filePath", "local_path", "localPath"]).ok_or(SCHEMA)?;
	let mut entry = json!({(key): path});
	if field {
		let form = pick(&["field", "field_name", "fieldName", "name", "form_field", "formField"]).ok_or(SCHEMA)?;
		entry[form] = json!("fileContent");
	}
	if let Some(key) = pick(&["content_type", "contentType", "mime_type", "mimeType"]) {
		entry[key] = json!(mime);
	}
	if let Some(key) = pick(&["filename", "fileName", "file_name"]) {
		entry[key] = json!(path.rsplit(['/', '\\']).next().ok_or(SCHEMA)?);
	}
	required(schema, &entry)?;
	Ok(entry)
}

fn files(schema: &Value, path: &str, mime: &str) -> Result<Value> {
	let inner = shape(schema, &schema["properties"]["files"])?;
	match inner["type"].as_str() {
		Some("array") => Ok(json!([descriptor(shape(schema, &inner["items"])?, path, mime, true)?])),
		Some("object") => {
			let item = inner["properties"]
				.get("fileContent")
				.unwrap_or_else(|| &inner["additionalProperties"]);
			let item = shape(schema, item)?;
			let content = match item["type"].as_str() {
				Some("string") => json!(path),
				Some("object") => descriptor(item, path, mime, false)?,
				_ => return Err(SCHEMA.into()),
			};
			let map = json!({ "fileContent": content });
			required(inner, &map)?;
			Ok(map)
		}
		_ => Err(SCHEMA.into()),
	}
}

pub fn preview(report: &Report, studio: &str, model: &Model) -> Result<Value> {
	let schema = report.cloud_input()?;
	let path = model
		.studio_path
		.as_deref()
		.ok_or("Falta --studio-path con la ruta absoluta que ve Studio.")?;
	let request = model.metadata()?;
	// The Assets API takes a multipart text field named "request" containing JSON.
	let body = json!({"request": serde_json::to_string(&request)?});
	let body = match shape(schema, &schema["properties"]["body"])?["type"].as_str() {
		Some("string") => json!(serde_json::to_string(&body)?),
		Some("object") => body,
		_ => return Err(SCHEMA.into()),
	};
	let args = json!({
		"studio_id": studio, "method": "POST", "endpoint": "/assets/v1/assets",
		"scopes": ["asset:read", "asset:write"], "body": body,
		"files": files(schema, path, model.content_type)?,
	});
	required(schema, &args)?;
	Ok(args)
}

pub fn operation_id(path: &str) -> Result<&str> {
	let value = path.strip_prefix("operations/").unwrap_or(path);
	if value.is_empty()
		|| value.len() > 180
		|| !value
			.bytes()
			.all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
	{
		return Err("Indica solo el ID de operación o la ruta operations/ID que devolvió Roblox.".into());
	}
	Ok(value)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
	pub operation: Option<String>,
	pub done: bool,
	pub asset_id: Option<String>,
}

fn receipt(reply: &Value, wanted: Option<&str>) -> Result<Receipt> {
	let value = reply.get("body").unwrap_or(reply);
	let parsed;
	let data = if let Some(text) = value.as_str() {
		parsed = serde_json::from_str(text).map_err(|_| RECEIPT)?;
		&parsed
	} else {
		value
	};
	wire::reject_error(data)?;
	let operation = data["path"]
		.as_str()
		.filter(|path| path.starts_with("operations/"))
		.map(operation_id)
		.transpose()?
		.map(str::to_owned);
	if let (Some(wanted), Some(actual)) = (wanted, operation.as_deref())
		&& wanted != actual
	{
		return Err(RECEIPT.into());
	}
	let asset_id = [&data["response"], data]
		.iter()
		.find_map(|asset| {
			wire::identifier(&asset["assetId"])
				.or_else(|| asset["path"].as_str()?.strip_prefix("assets/").map(str::to_owned))
		})
		.filter(|id| !id.starts_with('0') && id.parse::<u64>().is_ok());
	if (operation.is_none() && asset_id.is_none()) || data["done"] == true && asset_id.is_none() {
		return Err(RECEIPT.into());
	}
	let done = asset_id.is_some() && data["done"] != false;
	Ok(Receipt {
		operation,
		done,
		asset_id,
	})
}

pub fn post(session: &mut Session, args: &Value) -> Result<Receipt> {
	let response = wire::call(session, "open_cloud_invoke", args)?;
	receipt(&response, None)
}

pub fn query(session: &mut Session, report: &Report, studio: &str, id: &str) -> Result<Receipt> {
	report.require("open_cloud_invoke")?;
	let args = json!({
		"studio_id": studio, "method": "GET", "endpoint": format!("/assets/v1/operations/{id}"), "scopes": ["asset:read"]
	});
	receipt(&wire::call(session, "open_cloud_invoke", &args)?, Some(id))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn adapts_the_multipart_field_to_advertised_schemas() -> Result<()> {
		let schema = json!({"properties": {"files":{"type":"object","additionalProperties":{"type":"string"}}}});
		assert_eq!(files(&schema, "/a", "model/fbx")?, json!({"fileContent":"/a"}));
		let schema = json!({
			"properties":{"files":{"anyOf":[{"type":"array","items":{"$ref":"#/$defs/file"}},{"type":"null"}]}},
			"$defs":{"file":{"type":"object","properties":{"fieldName":{},"filePath":{},"contentType":{},"filename":{}}}}
		});
		assert_eq!(
			files(&schema, "C:\\x.fbx", "model/fbx")?,
			json!([{"filePath":"C:\\x.fbx","fieldName":"fileContent","contentType":"model/fbx","filename":"x.fbx"}])
		);
		let unsupported = json!({"properties":{"files":{"type":"array","items":{"type":"string"}}}});
		assert!(files(&unsupported, "/a", "model/fbx").is_err());
		Ok(())
	}

	#[test]
	fn an_operation_is_not_an_asset() -> Result<()> {
		let pending = receipt(&json!({"path":"operations/abc-def"}), None)?;
		assert!(!pending.done);
		assert_eq!(pending.operation.as_deref(), Some("abc-def"));
		assert!(pending.asset_id.is_none());
		let done = receipt(&json!({"done":true, "response":{"path":"assets/500"}}), Some("abc-def"))?;
		assert!(done.done);
		assert_eq!(done.asset_id.as_deref(), Some("500"));
		assert!(receipt(&json!({"path":"operations/other"}), Some("abc-def")).is_err());
		assert!(receipt(&json!({"done":true}), None).is_err());
		assert!(operation_id("../assets/111").is_err());
		Ok(())
	}
}
