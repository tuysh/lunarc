//! Treat file sharing as a hint. Studio checks the actual file during the POST.

use serde::Serialize;
use serde_json::{Value, json};

use super::super::probe::{Report, Session};
use super::wire;
use crate::Result;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
	Allowed,
	Denied,
	Unknown,
}

impl Scope {
	pub const fn label(self) -> &'static str {
		match self {
			Self::Allowed => "permitido",
			Self::Denied => "denegado",
			Self::Unknown => "sin confirmar",
		}
	}
}

fn flag(value: &Value) -> Scope {
	match value {
		Value::Bool(true) => Scope::Allowed,
		Value::Bool(false) => Scope::Denied,
		Value::String(text) => match text.to_ascii_lowercase().as_str() {
			"allowed" | "enabled" | "granted" => Scope::Allowed,
			"denied" | "disabled" | "blocked" => Scope::Denied,
			_ => Scope::Unknown,
		},
		Value::Object(_) => combine(
			["allowed", "enabled", "granted", "status"]
				.iter()
				.map(|key| flag(&value[key])),
		),
		_ => Scope::Unknown,
	}
}

fn combine(values: impl Iterator<Item = Scope>) -> Scope {
	let mut state = Scope::Unknown;
	for scope in values {
		match scope {
			Scope::Denied => return Scope::Denied,
			Scope::Allowed => state = Scope::Allowed,
			Scope::Unknown => (),
		}
	}
	state
}

fn lookup(value: &Value, scope: &str) -> Scope {
	let Some(list) = value.as_array() else {
		return flag(&value[scope]);
	};
	if list.iter().all(Value::is_string) {
		return if list.iter().any(|item| item == scope || item == "asset:*") {
			Scope::Allowed
		} else {
			Scope::Denied
		};
	}
	combine(
		list.iter()
			.filter(|item| item["scope"] == scope || item["name"] == scope)
			.map(flag),
	)
}

fn section(value: &Value, scope: &str) -> Scope {
	if value["open_cloud_enabled"] == false
		|| value["openCloudEnabled"] == false
		|| value["allowed"] == false
		|| value["enabled"] == false
	{
		return Scope::Denied;
	}
	for key in ["disabled_scopes", "denied_scopes", "deniedScopes", "disabledScopes"] {
		if lookup(&value[key], scope) == Scope::Allowed {
			return Scope::Denied;
		}
	}
	let keys = [
		"scopes",
		"open_cloud_scopes",
		"openCloudScopes",
		"allowed_scopes",
		"allowedScopes",
		"allowed_open_cloud_scopes",
		"allowedOpenCloudScopes",
		"granted_scopes",
		"grantedScopes",
		"enabled_scopes",
		"enabledScopes",
	];
	combine(
		keys.iter()
			.map(|key| lookup(&value[key], scope))
			.chain([lookup(value, scope), flag(&value["asset:*"])]),
	)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Directories {
	Empty,
	Listed,
	Unknown,
}

impl Directories {
	pub const fn message(&self) -> &'static str {
		match self {
			Self::Empty => {
				"upload_directories está vacío. No confirma ni descarta el acceso. Comprueba la ruta exacta en Local file access."
			}
			Self::Listed => {
				"Studio ha enumerado carpetas. Comprueba la ruta exacta y las subcarpetas en Local file access."
			}
			Self::Unknown => "Studio no detalló las carpetas. Comprueba la ruta en Local file access.",
		}
	}
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Permissions {
	pub read: Scope,
	pub write: Scope,
	pub upload_directories: Directories,
}

impl Permissions {
	pub fn query(session: &mut Session, report: &Report, id: &str) -> Result<Self> {
		report.require("get_permissions")?;
		let value = wire::call(session, "get_permissions", &json!({ "studio_id": id }))?;
		if !value.is_object() {
			return Err("Studio no devolvió permisos en un formato reconocido.".into());
		}
		Ok(Self::parse(&value))
	}

	fn parse(data: &Value) -> Self {
		let entries = [
			data,
			&data["permissions"],
			&data["open_cloud"],
			&data["openCloud"],
			&data["permissions"]["open_cloud"],
			&data["permissions"]["openCloud"],
		];
		let scope = |name| combine(entries.iter().map(|value| section(value, name)));
		let directories = entries.iter().find_map(|value| {
			value["upload_directories"]
				.as_array()
				.or_else(|| value["uploadDirectories"].as_array())
		});
		let upload_directories = match directories {
			Some(dirs) if dirs.is_empty() => Directories::Empty,
			Some(_) => Directories::Listed,
			None => Directories::Unknown,
		};
		Self {
			read: scope("asset:read"),
			write: scope("asset:write"),
			upload_directories,
		}
	}

	pub fn denied(&self) -> bool {
		self.read == Scope::Denied || self.write == Scope::Denied
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn empty_folders_are_independent_of_scopes() {
		let grants =
			json!({"permissions": {"allowed_scopes": ["asset:read", "asset:write"], "upload_directories": []}});
		let result = Permissions::parse(&grants);
		assert_eq!(result.read, Scope::Allowed);
		assert_eq!(result.write, Scope::Allowed);
		assert!(matches!(result.upload_directories, Directories::Empty));
		let unknown = Permissions::parse(&json!({"upload_directories": []}));
		assert_eq!(unknown.write, Scope::Unknown);
		assert!(!unknown.denied());
	}

	#[test]
	fn explicit_scope_denials_win() {
		for example in [
			json!({"scopes": {"asset:write": false}}),
			json!({"scopes": [{"name":"asset:write","enabled":false}]}),
			json!({"open_cloud_scopes": ["asset:read"]}),
			json!({"allowed_scopes": [], "upload_directories":["folder"]}),
			json!({"permissions": {"asset:read":"disabled"}}),
			json!({"permissions": {"openCloud": {"enabled":false}}}),
			json!({"allowed_open_cloud_scopes": ["asset:read"]}),
			json!({"permissions": {"denied_scopes": ["asset:read"]}, "scopes":["asset:*"]}),
		] {
			assert!(Permissions::parse(&example).denied(), "{example}");
		}
	}
}
