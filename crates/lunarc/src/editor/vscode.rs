use serde_json::{Value, json};

use super::{Files, tasks::Task};
use crate::manifest::Language;

fn diagnostics(language: Language) -> Value {
	let pattern = match language {
		Language::Luau => json!({
			"regexp": r"^(.+):(\d+):(\d+) · (LuauSyntax) · (.+)$",
			"file": 1, "line": 2, "column": 3, "code": 4, "message": 5
		}),
		Language::Typescript => json!([
			{ "regexp": r"^\s*(error|warning)\[([^\]]+)\]: (.+)$", "severity": 1, "code": 2, "message": 3 },
			{ "regexp": r"^\s*╭▸ (.+):(\d+):(\d+)\s*$", "file": 1, "line": 2, "column": 3 }
		]),
	};
	json!({ "owner": "lunarc", "source": "Lunarc", "fileLocation": "autoDetect", "pattern": pattern })
}

fn analysis_diagnostics() -> Value {
	// Type errors carry the Rojo instance path. Lint warnings use a source path only.
	json!([
		{
			"owner": "lunarc-types", "source": "Luau LSP", "fileLocation": "autoDetect",
			"pattern": {
				"regexp": r"^(.+?)(?: \[game/.*\])?\((\d+),(\d+)\): (TypeError|SyntaxError): (.+)$",
				"file": 1, "line": 2, "column": 3, "code": 4, "message": 5
			}
		},
		{
			"owner": "lunarc-lint", "source": "Luau LSP", "severity": "warning", "fileLocation": "autoDetect",
			"pattern": {
				"regexp": r"^(.+?)(?: \[game/.*\])?\((\d+),(\d+)\): ((?!TypeError|SyntaxError)\w+): (.+)$",
				"file": 1, "line": 2, "column": 3, "code": 4, "message": 5
			}
		}
	])
}

pub fn files(language: Language, has_places: bool, catalog: &[Task<'_>]) -> Files {
	let mut inputs = Vec::new();
	let mut tasks = Vec::new();
	for task in catalog {
		let mut args = task.args.clone();
		let problems = match args[0] {
			"check" | "build" | "verify" | "dev" => diagnostics(language),
			"analyze" => analysis_diagnostics(),
			"trace" => {
				inputs.push(json!({
					"type": "promptString", "id": "lunarcTrace",
					"description": "Pega la ruta y la línea de Output, por ejemplo ServerScriptService.Main.main:5"
				}));
				args.extend(["--", "${input:lunarcTrace}"]);
				json!([])
			}
			"why" => {
				args.extend(["${file}", "--no-compile"]);
				json!([])
			}
			_ => json!([]),
		};
		let mut entry = json!({
			"label": task.label, "type": "process", "command": "lunarc", "args": args,
			"options": { "cwd": "${workspaceFolder}", "env": { "NO_COLOR": "1" } },
			"presentation": { "panel": "dedicated", "clear": true },
			"problemMatcher": problems
		});
		if matches!(task.key.as_str(), "test" | "build") {
			entry["group"] = json!({ "kind": task.key, "isDefault": true });
		}
		tasks.push(entry);
	}
	let mut settings = json!({
		"luau-lsp.sourcemap.enabled": has_places,
		"luau-lsp.sourcemap.autogenerate": false,
		"luau-lsp.sourcemap.sourcemapFile": crate::sourcemap::OUTPUT,
		"luau-lsp.types.robloxSecurityLevel": "None"
	});
	if language == Language::Typescript {
		settings["typescript.tsdk"] = json!("node_modules/typescript/lib");
	}
	Files::from([
		(
			".vscode/tasks.json",
			json!({"version": "2.0.0", "tasks": tasks, "inputs": inputs}),
		),
		(".vscode/settings.json", settings),
		(
			".vscode/extensions.json",
			json!({"recommendations": ["JohnnyMorganz.luau-lsp", "evaera.vscode-rojo"]}),
		),
	])
}
