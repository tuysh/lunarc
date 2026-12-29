//! Compare only the generated settings. Never load a Lua file as code,
//! print its contents or pass client-defined command names to a process.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use super::{Kind, read_local};
use crate::manifest::Config;
use crate::studio::audit::parse_jsonc;

const LIMIT: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
	Current,
	Compatible,
	Custom,
	Missing,
	Invalid,
	Unreadable,
}

impl State {
	pub const fn label(self) -> &'static str {
		match self {
			Self::Current => "coincide",
			Self::Compatible => "conserva los ajustes de Lunarc",
			Self::Custom => "personalizado, revisa las diferencias",
			Self::Missing => "falta",
			Self::Invalid => "JSON no válido",
			Self::Unreadable => "enlace, archivo especial, ilegible o mayor de 1 MiB",
		}
	}
}

pub type Profile = BTreeMap<&'static str, State>;

// Arrays such as command arguments are ordered. Only compare task lists by
// label and permit extra entries in the two sets of recommended resources.
fn contains(actual: &Value, expected: &Value, key: &str) -> bool {
	match (actual, expected) {
		(Value::Object(a), Value::Object(e)) => e
			.iter()
			.all(|(name, value)| a.get(name).is_some_and(|other| contains(other, value, name))),
		(Value::Array(a), Value::Array(e)) if matches!(key, "file_scan_inclusions" | "recommendations") => {
			e.iter().all(|entry| a.contains(entry))
		}
		(Value::Array(a), Value::Array(e)) if key == "tasks" => {
			let mut tasks = BTreeMap::new();
			for entry in a {
				if let Some(label) = entry["label"].as_str()
					&& tasks.insert(label, entry).is_some()
				{
					return false;
				}
			}
			e.iter().all(|entry| {
				entry["label"]
					.as_str()
					.and_then(|label| tasks.get(label))
					.is_some_and(|task| contains(task, entry, ""))
			})
		}
		_ => actual == expected,
	}
}

fn state(name: &str, expected: &Value) -> State {
	let bytes = match read_local(Path::new(name), LIMIT) {
		Ok(Some(bytes)) => bytes,
		Ok(None) => return State::Missing,
		Err(()) => return State::Unreadable,
	};
	if let Value::String(lua) = expected {
		return if lua.as_bytes() == bytes {
			State::Current
		} else {
			State::Custom
		};
	}
	let Some(actual) = std::str::from_utf8(&bytes).ok().and_then(parse_jsonc) else {
		return State::Invalid;
	};
	if actual == *expected {
		State::Current
	} else if contains(&actual, expected, "tasks") {
		State::Compatible
	} else {
		State::Custom
	}
}

pub fn inspect(kind: Kind, config: &Config) -> Profile {
	kind.files(config.project.language, &super::super::aliases(config))
		.into_iter()
		.map(|(name, proposed)| (name, state(name, &proposed)))
		.collect()
}
