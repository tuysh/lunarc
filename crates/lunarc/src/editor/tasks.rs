//! Shared argv catalog. Place aliases have passed `manifest::check_alias`.
//! Keep file names and arbitrary Studio text out of shell commands.

use serde_json::{Value, json};

use crate::manifest::Language;

pub struct Task<'a> {
	pub key: String,
	pub label: String,
	pub args: Vec<&'a str>,
}

pub fn catalog<'a>(language: Language, aliases: &[(&'a str, bool)]) -> Vec<Task<'a>> {
	let mut tasks = Vec::new();
	let mut add = |key: &str, label: &str, place: Option<&str>, args| {
		let (key, label) = place.map_or_else(
			|| (key.to_owned(), label.to_owned()),
			|p| (format!("{key} {p}"), format!("{label} · {p}")),
		);
		tasks.push(Task {
			key,
			label: format!("Lunarc · {label}"),
			args,
		});
	};
	add("check", "Comprobar", None, vec!["check"]);
	add("doctor", "Diagnóstico", None, vec!["doctor"]);
	add("test", "Pruebas", None, vec!["test"]);
	add("watch", "Pruebas al guardar", None, vec!["test", "--watch"]);
	if language == Language::Typescript {
		add(
			"watch-dev",
			"Pruebas al guardar con dev activo",
			None,
			vec!["test", "--watch", "--no-compile"],
		);
	}
	if !aliases.is_empty() {
		add("build", "Empaquetar", None, vec!["build"]);
		add("verify", "Verificar juego", None, vec!["verify"]);
		add("trace", "Localizar línea de Studio", None, vec!["trace"]);
		add("why", "Localizar archivo activo", None, vec!["why"]);
		if language == Language::Luau {
			add("analyze", "Analizar tipos de Roblox", None, vec!["analyze"]);
		}
	}
	for &(alias, inline) in aliases {
		let place = Some(alias);
		add(
			"logs",
			"Seguir trazas de Studio",
			place,
			vec!["logs", "--follow", "--frames-only", "--place", alias],
		);
		add(
			"dev",
			"Desarrollar",
			place,
			vec!["dev", alias, "--build", "--sourcemap"],
		);
		if language == Language::Luau && inline {
			add(
				"safe",
				"Sincronización protegida",
				place,
				vec!["dev", alias, "--build", "--sourcemap", "--safe-sync"],
			);
		}
		add(
			"map",
			"Mapa del editor",
			place,
			vec!["sourcemap", "--place", alias, "--write"],
		);
		if language == Language::Luau {
			add(
				"map-watch",
				"Mantener mapa al guardar",
				place,
				vec!["sourcemap", "--place", alias, "--write", "--watch"],
			);
		}
	}
	tasks
}

pub fn server_args(language: Language, places: usize) -> Vec<&'static str> {
	let mut args = vec!["lsp", "--stdio"];
	if language == Language::Luau && places == 1 {
		args.push("--init-map");
	}
	args
}

pub fn luau_settings(has_places: bool) -> Value {
	json!({
		"platform": { "type": "roblox" },
		"sourcemap": { "enabled": has_places, "autogenerate": false, "sourcemapFile": crate::sourcemap::OUTPUT },
		"types": { "robloxSecurityLevel": "None" }
	})
}
