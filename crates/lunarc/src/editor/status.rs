//! Inspect local editor inputs. Never execute editor configuration, compile
//! the game, regenerate the active map or open a Studio connection.

mod files;
mod map;

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{self, Read as _, Write as _};
use std::path::Path;

use files::{Profile, State};
use serde::Serialize;

use super::Kind;
use crate::manifest::{Config, Language, ProjectDir};
use crate::studio::transport::find;
use crate::{Result, analyze, cloud, compiler_path, sourcemap};

#[derive(Debug, usage_rs::Args)]
pub struct Status {
	#[usage(flatten)]
	project: ProjectDir,
	/// Comprueba un perfil concreto, incluso si todavía no existe.
	#[usage(long, value_enum)]
	editor: Option<Kind>,
	/// Lugar que debería estar activo en el editor.
	#[usage(long, value_name = "MAPA", complete = crate::shell::places)]
	place: Option<String>,
	/// Devuelve estados de los archivos y próximos pasos sin incluir los ajustes.
	#[usage(long)]
	json: bool,
}

// Inspect each parent first so even a dangling symlink is distinct from
// a missing file. The actual read reopens all components with O_NOFOLLOW.
fn read_local(path: &Path, limit: u64) -> std::result::Result<Option<Vec<u8>>, ()> {
	if path.ancestors().skip(1).any(Path::is_symlink) {
		return Err(());
	}
	match path.symlink_metadata() {
		Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
		Ok(m) if m.is_file() && m.len() == 0 => Ok(Some(Vec::new())),
		Ok(m) if m.is_file() => cloud::local::read(path, limit).map(Some).map_err(|_| ()),
		_ => Err(()),
	}
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Tools {
	rojo: bool,
	server: &'static str,
	server_found: bool,
	#[serde(skip_serializing_if = "Option::is_none")]
	roblox_types: Option<bool>,
	#[serde(skip_serializing_if = "Option::is_none")]
	rbxts_packages: Option<bool>,
}

fn roblox_types() -> Result<bool> {
	let file = fs::File::open(analyze::definitions()?)?;
	let mut text = String::new();
	file.take(16 * 1024 * 1024).read_to_string(&mut text)?;
	Ok(text.lines().any(|line| line.trim().starts_with("declare game:")))
}

impl Tools {
	fn inspect(language: Language) -> Self {
		let luau = language == Language::Luau;
		let path = if luau { "luau-lsp".into() } else { compiler_path() };
		let rojo = env::var("LUNARC_ROJO").unwrap_or_else(|_| "rojo".into());
		Self {
			rojo: find(&rojo).is_some(),
			server: if luau { "luau-lsp" } else { "sloptor" },
			server_found: path.to_str().and_then(find).is_some(),
			roblox_types: luau.then(|| roblox_types().unwrap_or(false)),
			rbxts_packages: (!luau).then(|| {
				env::current_dir().is_ok_and(|dir| dir.ancestors().any(|p| p.join("node_modules/@rbxts").is_dir()))
			}),
		}
	}

	fn ready(&self) -> bool {
		self.rojo && self.server_found && self.roblox_types != Some(false) && self.rbxts_packages != Some(false)
	}
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report<'a> {
	schema_version: u8,
	kind: &'static str,
	ok: bool,
	profiles: BTreeMap<&'static str, Profile>,
	tools: Tools,
	sourcemap: map::Map<'a>,
	next: Vec<String>,
}

impl Report<'_> {
	fn print(&self) -> Result<()> {
		let mut out = io::stdout().lock();
		let state = if self.ok { "Listo" } else { "Revisar" };
		writeln!(out, "{state} · Archivos del proyecto en disco")?;
		for files in self.profiles.values() {
			for (file, status) in files {
				writeln!(out, "  {file} · {}", status.label())?;
			}
		}
		let found = |present| if present { "disponible" } else { "falta" };
		writeln!(out, "  {} · {}", self.tools.server, found(self.tools.server_found))?;
		writeln!(out, "  Rojo · {}", found(self.tools.rojo))?;
		if let Some(types) = self.tools.roblox_types {
			writeln!(
				out,
				"  Tipos de Roblox · {}",
				if types {
					"declaración de game encontrada"
				} else {
					"revisar definiciones"
				}
			)?;
		}
		if let Some(packages) = self.tools.rbxts_packages {
			writeln!(out, "  node_modules/@rbxts · {}", found(packages))?;
		}
		let map = &self.sourcemap;
		writeln!(out, "  {} · {}", sourcemap::OUTPUT, map.state.label())?;
		if let Some(active) = map.active_place {
			writeln!(out, "  Lugar guardado · {active}")?;
		}
		if let Some(selected) = map.selected_place {
			writeln!(out, "  Lugar comprobado · {selected}")?;
		}
		if let (Some(saved), Some(current)) = (map.saved_scripts, map.expected_scripts) {
			writeln!(out, "  Scripts · {saved} en el mapa · {current} en Rojo")?;
		}
		for command in &self.next {
			writeln!(out, "  → {command}")?;
		}
		Ok(())
	}
}

impl Status {
	fn inspect<'a>(&self, config: &'a Config) -> Result<Report<'a>> {
		let selected = match (self.place.as_ref(), config.places.as_slice()) {
			(Some(name), _) => Some(sourcemap::single(config, Some(name))?),
			(None, [one]) => Some(one),
			_ => None,
		};
		let tools = Tools::inspect(config.project.language);
		let sourcemap = map::Map::inspect(config, selected);
		let mut profiles = BTreeMap::new();
		let mut next = Vec::new();
		if !tools.ready() {
			next.push("lunarc doctor".into());
		}
		let kinds = [Kind::Vscode, Kind::Zed, Kind::Neovim];
		let requested = self.editor.as_ref().map_or(&kinds[..], std::slice::from_ref);
		let mut ready = false;
		for &kind in requested {
			let files = files::inspect(kind, config);
			let absent = files.values().all(|s| *s == State::Missing);
			if self.editor.is_none() && absent {
				continue;
			}
			if files.values().all(|s| matches!(s, State::Current | State::Compatible)) {
				ready = true;
			} else {
				let preview = if absent { "" } else { " --print" };
				next.push(format!("lunarc editor {}{preview}", kind.name()));
			}
			profiles.insert(kind.name(), files);
		}
		if profiles.is_empty() {
			next.push("lunarc help editor".into());
		}
		if let Some(command) = sourcemap.suggestion()
			&& !next.contains(&command)
		{
			next.push(command);
		}
		Ok(Report {
			schema_version: 1,
			kind: "editor",
			ok: ready && tools.ready() && sourcemap.ok(),
			tools,
			profiles,
			sourcemap,
			next,
		})
	}

	pub fn run(&self) -> Result<u8> {
		env::set_current_dir(self.project.root()?)?;
		let config = Config::load()?;
		let report = self.inspect(&config)?;
		if self.json {
			writeln!(io::stdout(), "{}", serde_json::to_string(&report)?)?;
		} else {
			report.print()?;
		}
		Ok(u8::from(!report.ok))
	}
}
