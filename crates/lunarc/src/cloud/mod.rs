//! Opt-in Open Cloud actions. Planning uses only local files and tools.

pub mod assets;
mod http;
pub mod local;
pub mod publish;

use std::time::{Duration, Instant};

use http::{Api, Failure};
use serde_json::{Value, json};

use crate::Result;

pub fn creator(value: &str) -> Result<Value> {
	let message = "Usa --owner user:ID o --owner group:ID con el ID numérico del propietario del juego.";
	let (kind, id) = value.split_once(':').ok_or(message)?;
	if !id.bytes().all(|b| b.is_ascii_digit()) || id.starts_with('0') || id.parse::<u64>().is_err() {
		return Err(message.into());
	}
	match kind {
		"user" => Ok(json!({ "userId": id })),
		"group" => Ok(json!({ "groupId": id })),
		_ => Err(message.into()),
	}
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

fn decimal(value: &str) -> Option<String> {
	(!value.starts_with('0') && value.bytes().all(|c| c.is_ascii_digit()) && value.parse::<u64>().is_ok())
		.then(|| value.to_owned())
}

fn identifier(value: &Value) -> Option<String> {
	value
		.as_str()
		.and_then(decimal)
		.or_else(|| value.as_u64().filter(|n| *n != 0).map(|n| n.to_string()))
}

struct Asset {
	id: String,
	revision: Option<String>,
	published: Option<bool>,
	kind: Option<String>,
	owner: Option<String>,
}

type Outcome = std::result::Result<Option<Asset>, Failure>;

impl Asset {
	fn owner(data: &Value) -> std::result::Result<Option<String>, Failure> {
		let Some(owner) = data["creationContext"].get("creator") else {
			return Ok(None);
		};
		let (kind, raw) = match (owner.get("userId"), owner.get("groupId")) {
			(Some(id), None) => ("user", id),
			(None, Some(id)) => ("group", id),
			_ => return Err(Failure::InvalidReceipt),
		};
		let id = identifier(raw).ok_or(Failure::InvalidReceipt)?;
		Ok(Some(format!("{kind}:{id}")))
	}

	fn parse(value: &Value) -> Outcome {
		if !value["error"].is_null() {
			return Err(
				if value["done"] == true && value["error"].is_object() && value["response"].is_null() {
					Failure::OperationFailed
				} else {
					Failure::InvalidReceipt
				},
			);
		}
		let data = &value["response"];
		if value.get("done").is_none() || value["done"] == false {
			return if data.is_null() {
				Ok(None)
			} else {
				Err(Failure::InvalidReceipt)
			};
		}
		if value["done"] != true || !data.is_object() {
			return Err(Failure::InvalidReceipt);
		}
		let path = data
			.get("path")
			.map(|s| {
				s.as_str()
					.and_then(|s| s.strip_prefix("assets/"))
					.and_then(decimal)
					.ok_or(Failure::InvalidReceipt)
			})
			.transpose()?;
		let id = data
			.get("assetId")
			.map(|v| identifier(v).ok_or(Failure::InvalidReceipt))
			.transpose()?;
		if path.is_some() && id.is_some() && path != id {
			return Err(Failure::Mismatch);
		}
		let revision = data
			.get("revisionId")
			.map(|v| identifier(v).ok_or(Failure::InvalidReceipt))
			.transpose()?;
		let published = data
			.get("isPublished")
			.map(|v| v.as_bool().ok_or(Failure::InvalidReceipt))
			.transpose()?;
		let kind = data
			.get("assetType")
			.map(|v| v.as_str().ok_or(Failure::InvalidReceipt))
			.transpose()?
			.map(str::to_owned);
		Ok(Some(Self {
			id: id.or(path).ok_or(Failure::InvalidReceipt)?,
			revision,
			published,
			kind,
			owner: Self::owner(data)?,
		}))
	}
}

// Keep a known operation ID even when a later GET fails. Retrying that GET
// should never require the caller to issue another write.
struct Receipt {
	operation: Option<String>,
	outcome: Outcome,
}

impl Receipt {
	fn decode(reply: std::result::Result<Value, Failure>, expected: Option<&str>) -> Self {
		let mut operation = expected.map(str::to_owned);
		let outcome = reply.and_then(|value| {
			let path = value["path"]
				.as_str()
				.and_then(|s| s.strip_prefix("operations/"))
				.filter(|id| operation_id(id).is_ok_and(|s| s == *id))
				.ok_or(Failure::InvalidReceipt)?;
			if expected.is_some_and(|id| id != path) {
				return Err(Failure::Mismatch);
			}
			operation = Some(path.to_owned());
			Asset::parse(&value)
		});
		Self { operation, outcome }
	}

	fn query(api: &Api, id: &str, timeout: u64) -> Self {
		Self::decode(api.query(id, timeout), Some(id))
	}

	fn wait(mut self, api: &Api, seconds: u64) -> Self {
		let deadline = Instant::now() + Duration::from_secs(seconds);
		let mut interval = Duration::from_millis(500);
		while let (Some(id), Ok(None)) = (&self.operation, &self.outcome) {
			if deadline.saturating_duration_since(Instant::now()) <= interval {
				break;
			}
			std::thread::sleep(interval);
			let left = deadline.saturating_duration_since(Instant::now());
			if left.is_zero() {
				break;
			}
			self = Self::query(api, id, left.as_secs().max(1));
			interval = (interval * 2).min(Duration::from_secs(5));
		}
		self
	}
}

#[cfg(test)]
mod tests {
	use serde_json::json;

	use super::{Failure, Receipt};

	#[test]
	fn reject_conflicting_or_unrelated_cloud_receipts() {
		let id = "op-A";
		for reply in [
			json!({}),
			json!({"path":"operations/../other"}),
			json!({"path":"operations/op-B"}),
			json!({"path":"operations/op-A","done":true}),
			json!({"path":"operations/op-A","done":true,"response":{"path":"assets/3","assetId":"4"}}),
			json!({"path":"operations/op-A","done":true,"response":{"path":"assets/0003"}}),
			json!({"path":"operations/op-A","done":false,"response":{"path":"assets/3"}}),
			json!({"path":"operations/op-A","done":true,"error":{"code":42}}),
		] {
			let result = Receipt::decode(Ok(reply), Some(id));
			assert!(result.outcome.is_err());
			assert_eq!(result.operation.as_deref(), Some(id));
		}
		assert!(matches!(
			Receipt::decode(Err(Failure::Transport), Some(id)).outcome,
			Err(Failure::Transport)
		));
	}
}
