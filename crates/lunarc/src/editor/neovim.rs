use serde_json::{Value, json};

use super::{Files, tasks};
use crate::manifest::Language;

pub fn files(language: Language, places: usize, catalog: &[tasks::Task<'_>]) -> Files {
	let entries: Vec<_> = catalog
		.iter()
		.map(|task| json!({"key":task.key,"label":task.label,"args":task.args}))
		.collect();
	let settings = match language {
		Language::Luau => json!({"luau-lsp": tasks::luau_settings(places != 0)}),
		Language::Typescript => json!({}),
	};
	let mut cmd = vec!["lunarc"];
	cmd.extend(tasks::server_args(language, places));
	// The only variable text in the payload is a manifest-validated place alias.
	let script = include_str!("../../templates/neovim.lua.template")
		.replace(
			"@TASKS@",
			&entries.iter().map(Value::to_string).collect::<Vec<_>>().join(",\n  "),
		)
		.replace("@CMD@", &json!(cmd).to_string())
		.replace("@SETTINGS@", &settings.to_string());
	Files::from([(".nvim.lua", Value::String(script))])
}
