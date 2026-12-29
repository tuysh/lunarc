use serde_json::{Value, json};

use super::{Files, tasks};
use crate::manifest::Language;

fn task(task: &tasks::Task<'_>) -> Value {
	let mut args = task.args.clone();
	let mut env = json!({"NO_COLOR":"1"});
	// Zed substitutes variables before starting a shell. A path or a selected
	// stack trace can contain quotes, newlines, or even a command substitution.
	match args[0] {
		"why" => {
			args.extend(["--from-editor", "--no-compile"]);
			env["LUNARC_EDITOR_FILE"] = json!("$ZED_FILE");
		}
		"trace" => {
			args.push("--from-editor");
			env["LUNARC_EDITOR_SELECTION"] = json!("$ZED_SELECTED_TEXT");
		}
		_ => {}
	}
	json!({
		"label": task.label, "command": "lunarc", "args": args,
		"cwd": "$ZED_WORKTREE_ROOT", "env": env, "allow_concurrent_runs": false
	})
}

pub fn files(language: Language, places: usize, catalog: &[tasks::Task<'_>]) -> Files {
	let args = tasks::server_args(language, places);
	let settings = match language {
		// The Luau extension constructs its own command and prepends "lsp".
		// Configure it too, so it doesn't fetch a second copy of tools or types.
		Language::Luau => json!({
			// Git ignores .lunarc/. Include only the map in Zed's file index.
			"file_scan_inclusions": [crate::sourcemap::OUTPUT],
			"lsp": { "luau-lsp": {
				"binary": { "path": "lunarc", "arguments": args },
				"settings": {
					"ext": {
						"binary": { "path": "lunarc", "args": &args[1..] },
						"fflags": { "sync": false, "enable_by_default": true },
						"roblox": {
							"enabled": true, "security_level": "none",
							"download_api_documentation": false, "download_definitions": false
						}
					},
					"luau-lsp": tasks::luau_settings(places != 0)
				}
			}}
		}),
		Language::Typescript => json!({
			"lsp": { "sloptor": {
				"binary": { "path": "lunarc", "arguments": args },
				"initialization_options": { "typeErrors": false }
			}}
		}),
	};
	let entries: Vec<_> = catalog.iter().map(task).collect();
	Files::from([
		(".zed/settings.json", settings),
		(".zed/tasks.json", Value::Array(entries)),
	])
}
