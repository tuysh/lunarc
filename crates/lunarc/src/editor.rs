//! Portable, opt-in editor files. Never read, merge or replace user settings.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use serde_json::{Value, json};
use tempfile::NamedTempFile;

use crate::Result;
use crate::manifest::{Config, Language, Layout, ProjectDir};

mod lsp;
pub use lsp::Lsp;

#[derive(Clone, Copy, Debug, usage_rs::ValueEnum)]
pub enum Kind {
	Vscode,
}

#[derive(Debug, usage_rs::Args)]
pub struct Editor {
	/// Editor para el que se generan los archivos.
	#[usage(arg, value_enum)]
	kind: Kind,
	#[usage(flatten)]
	project: ProjectDir,
	/// Imprime un objeto JSON con todos los archivos propuestos sin escribirlos.
	#[usage(long)]
	print: bool,
}

impl Editor {
	pub fn run(&self) -> Result<u8> {
		env::set_current_dir(self.project.root()?)?;
		let config = Config::load()?;
		let aliases: Vec<_> = config
			.places
			.iter()
			.map(|place| {
				let inline = matches!(place.layout, Layout::Paths(_)) && config.project.source() != Path::new(".");
				(place.alias.as_str(), inline)
			})
			.collect();
		self.kind
			.configure(Path::new("."), config.project.language, &aliases, self.print)?;
		Ok(0)
	}
}

impl Kind {
	pub fn files(self, language: Language, aliases: &[(&str, bool)]) -> [(&'static str, Value); 3] {
		match self {
			Self::Vscode => vscode(language, aliases),
		}
	}

	pub fn configure(self, root: &Path, language: Language, aliases: &[(&str, bool)], print: bool) -> Result<()> {
		let files = self.files(language, aliases);
		if print {
			let files = std::collections::BTreeMap::from(files);
			writeln!(io::stdout(), "{}", serde_json::to_string_pretty(&files)?)?;
			return Ok(());
		}
		let dir = root.join(".vscode");
		if dir.is_symlink() {
			return Err("La carpeta .vscode es un enlace simbólico. Usa lunarc editor vscode --print.".into());
		}
		fs::create_dir_all(&dir)?;
		for (name, content) in files {
			let path = root.join(name);
			let mut tmp = NamedTempFile::new_in(&dir)?;
			serde_json::to_writer_pretty(&mut tmp, &content)?;
			writeln!(tmp)?;
			match tmp.persist_noclobber(&path) {
				Ok(_) => writeln!(io::stdout(), "Creado {}", path.display())?,
				Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {
					writeln!(
						io::stderr(),
						"Se conserva {}. Para ver la propuesta usa lunarc editor vscode --print.",
						path.display()
					)?;
				}
				Err(e) => return Err(e.into()),
			}
		}
		writeln!(
			io::stdout(),
			"En VS Code, ejecuta «Tareas: Ejecutar tarea» y busca Lunarc. El comando lunarc debe estar en el PATH."
		)?;
		Ok(())
	}
}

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

fn task(label: &str, args: &[&str], problems: &Value) -> Value {
	json!({
		"label": format!("Lunarc · {label}"), "type": "process", "command": "lunarc", "args": args,
		"options": { "cwd": "${workspaceFolder}", "env": { "NO_COLOR": "1" } },
		"presentation": { "panel": "dedicated", "clear": true },
		"problemMatcher": problems
	})
}

fn vscode(language: Language, aliases: &[(&str, bool)]) -> [(&'static str, Value); 3] {
	let syntax = diagnostics(language);
	let mut inputs = Vec::new();
	let mut tasks = vec![
		task("Comprobar", &["check"], &syntax),
		task("Diagnóstico", &["doctor"], &json!([])),
	];
	let mut tests = task("Pruebas", &["test"], &json!([]));
	tests["group"] = json!({ "kind": "test", "isDefault": true });
	tasks.push(tests);
	tasks.push(task("Pruebas al guardar", &["test", "--watch"], &json!([])));
	if language == Language::Typescript {
		tasks.push(task(
			"Pruebas al guardar con dev activo",
			&["test", "--watch", "--no-compile"],
			&json!([]),
		));
	}
	if !aliases.is_empty() {
		let mut build = task("Empaquetar", &["build"], &syntax);
		build["group"] = json!({ "kind": "build", "isDefault": true });
		tasks.push(build);
		tasks.push(task("Verificar juego", &["verify"], &syntax));
		inputs.push(json!({
			"type": "promptString",
			"id": "lunarcTrace",
			"description": "Pega la ruta y la línea de Output, por ejemplo ServerScriptService.Main.main:5"
		}));
		tasks.push(task(
			"Localizar línea de Studio",
			&["trace", "--", "${input:lunarcTrace}"],
			&json!([]),
		));
		tasks.push(task(
			"Localizar archivo activo",
			&["why", "${file}", "--no-compile"],
			&json!([]),
		));
		if language == Language::Luau {
			tasks.push(task("Analizar tipos de Roblox", &["analyze"], &analysis_diagnostics()));
		}
	}
	for &(alias, inline) in aliases {
		tasks.push(task(
			&format!("Seguir trazas de Studio · {alias}"),
			&["logs", "--follow", "--frames-only", "--place", alias],
			&json!([]),
		));
		tasks.push(task(
			&format!("Desarrollar · {alias}"),
			&["dev", alias, "--build", "--sourcemap"],
			&syntax,
		));
		if language == Language::Luau && inline {
			tasks.push(task(
				&format!("Sincronización protegida · {alias}"),
				&["dev", alias, "--build", "--sourcemap", "--safe-sync"],
				&syntax,
			));
		}
		tasks.push(task(
			&format!("Mapa del editor · {alias}"),
			&["sourcemap", "--place", alias, "--write"],
			&json!([]),
		));
	}
	let mut settings = json!({
		"luau-lsp.sourcemap.enabled": !aliases.is_empty(),
		"luau-lsp.sourcemap.autogenerate": false,
		"luau-lsp.sourcemap.sourcemapFile": crate::sourcemap::OUTPUT,
		"luau-lsp.types.robloxSecurityLevel": "None"
	});
	if language == Language::Typescript {
		settings["typescript.tsdk"] = json!("node_modules/typescript/lib");
	}
	[
		(
			".vscode/tasks.json",
			json!({"version": "2.0.0", "tasks": tasks, "inputs": inputs}),
		),
		(".vscode/settings.json", settings),
		(
			".vscode/extensions.json",
			json!({"recommendations": ["JohnnyMorganz.luau-lsp", "evaera.vscode-rojo"]}),
		),
	]
}
