//! Preview and import existing Rojo projects without modifying their source files.

use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::manifest::{self, Config, FILE, FIRST_PORT, Language, Layout};
use crate::prompt::Interaction;
use crate::{Result, scaffold, studio};

#[derive(Debug, usage_rs::Args)]
pub struct Import {
	/// Carpeta del proyecto existente.
	#[usage(arg, value_name = "PROYECTO", default = ".", value_hint = usage_rs::ValueHint::DirPath)]
	project: PathBuf,
	/// Nombre visible en Studio.
	#[usage(long, short = 'n', value_name = "NOMBRE")]
	name: Option<String>,
	/// Lenguaje de las fuentes. La edición ligera propone Luau si no hay tsconfig.json.
	#[usage(long, value_enum)]
	language: Option<Language>,
	/// Imprime el TOML propuesto sin crear archivos ni guardar preferencias de Studio.
	#[usage(long)]
	dry_run: bool,
	#[usage(flatten)]
	studio: studio::Options,
	#[usage(flatten)]
	skills: crate::skills::Options,
	#[usage(flatten)]
	editor: crate::editor::Options,
	#[usage(flatten)]
	interaction: Interaction,
}

impl Import {
	pub fn import(self) -> Result<u8> {
		env::set_current_dir(&self.project).map_err(|e| format!("{}: {e}", self.project.display()))?;
		if Path::new(FILE).is_symlink() || Path::new(FILE).try_exists()? {
			return Err("Ya hay un lunarc.toml en esta carpeta. Consulta lunarc list.".into());
		}
		let name = scaffold::project_name(self.name, Some(manifest::folder_name()?), self.interaction.enabled())?;
		let language = scaffold::language(
			self.language,
			self.interaction.enabled(),
			if env::var_os("LUNARC_LUAU_ONLY").is_some() && !Path::new("tsconfig.json").is_file() {
				Language::Luau
			} else {
				Language::Typescript
			},
		)?;
		let interactive = self.interaction.enabled() && !self.dry_run;
		let studio = self.studio.choose(interactive, false)?;
		let text = plan(&name, language)?;
		let config = Config::parse(&text)?;
		let root = env::current_dir()?;
		let skills = self.skills.choose(&root, interactive, studio.client.as_deref())?;
		let studio = studio.offer_agent(interactive)?;
		let editor = self.editor.choose(interactive)?;
		let aliases = crate::editor::aliases(&config);
		if self.dry_run
			|| config
				.places
				.iter()
				.any(|place| matches!(place.layout, Layout::Paths(_)))
		{
			warnings(&config)?;
		}
		if self.dry_run {
			scaffold::preview_extras(studio.client_file(), editor, language, &aliases, false)?;
			skills.apply(true)?;
			write!(io::stdout(), "{text}")?;
			return Ok(0);
		}
		if let Some(editor) = editor {
			editor.check_dir(&root)?;
		}
		let mut manifest = tempfile::NamedTempFile::new_in(".")?;
		manifest.write_all(text.as_bytes())?;
		manifest
			.persist_noclobber(FILE)
			.map_err(|e| format!("No se pudo crear {FILE}: {e}"))?;
		studio.apply(&root)?;
		skills.apply(false)?;
		if let Some(editor) = editor {
			editor.configure(&root, language, &aliases, false)?;
		}
		writeln!(
			io::stdout(),
			"Creado {}",
			env::current_dir()?.join(manifest::FILE).display()
		)?;
		Ok(0)
	}
}

// Preserve the server/client split in both languages when a project uses the conventional layout.
fn initial_paths(language: Language) -> toml::Table {
	let mut paths = toml::Table::new();
	for (folder, target) in [
		("server", "ServerScriptService.Main"),
		("shared", "ReplicatedStorage.Shared"),
		("client", "StarterPlayer.StarterPlayerScripts.Main"),
	] {
		let path = Path::new("src").join(folder);
		if path.is_dir() && !path.is_symlink() {
			paths.insert(target.into(), folder.into());
		}
	}
	if paths.is_empty() {
		let target = match language {
			Language::Luau => "ServerStorage.Source",
			Language::Typescript => "ReplicatedStorage.TS",
		};
		paths.insert(target.into(), ".".into());
	}
	paths
}

/// Import the existing files by reference. Their TypeScript options stay authoritative.
fn plan(name: &str, language: Language) -> Result<String> {
	let mut names = BTreeMap::new();
	for entry in fs::read_dir(".")? {
		let path = entry?.path();
		if let Some(file) = path.file_name().and_then(|s| s.to_str())
			&& let Some(alias) = file
				.strip_suffix(".project.json")
				.or_else(|| file.strip_suffix(".project.jsonc"))
			&& !alias.starts_with('.')
			&& path.is_file()
		{
			manifest::check_alias(alias)?;
			if let Some(other) = names.insert(alias.to_owned(), file.to_owned()) {
				return Err(
					format!("{file} y {other} comparten el mapa {alias}. Indica sus rutas en lunarc.toml.").into(),
				);
			}
		}
	}
	if names.len() > 1 && language == Language::Typescript {
		names.remove("default");
	}
	let mut project = toml::Table::new();
	project.insert("name".into(), name.into());
	let mut compiler = toml::Table::new();
	if language == Language::Luau {
		project.insert("language".into(), "luau".into());
		let source = if !names.is_empty() && !Path::new("src").is_dir() {
			"."
		} else {
			"src"
		};
		project.insert("source".into(), source.into());
	} else {
		compiler.insert("profile".into(), "balanced".into());
		if !Path::new("tsconfig.json").is_file() {
			project.insert("source".into(), "src".into());
			project.insert("output".into(), "out".into());
			compiler.insert("incremental".into(), true.into());
		}
	}
	let mut rojo = toml::Table::new();
	rojo.insert("parallel".into(), true.into());
	let reserved: HashSet<_> = names.keys().map(|alias| format!("{alias}.rbxlx")).collect();
	if names.is_empty() {
		let mut main = toml::Table::new();
		main.insert("paths".into(), initial_paths(language).into());
		main.insert("output".into(), output("main", &reserved)?.into());
		rojo.insert("main".into(), main.into());
	}
	for (i, (alias, file)) in names.into_iter().enumerate() {
		if alias == "parallel" {
			return Err("El nombre parallel está reservado en [rojo]".into());
		}
		let mut map = toml::Table::new();
		map.insert("project".into(), file.into());
		map.insert("output".into(), output(&alias, &reserved)?.into());
		let port = FIRST_PORT.checked_add(u16::try_from(i)?).ok_or("Demasiados mapas")?;
		map.insert("port".into(), i64::from(port).into());
		rojo.insert(alias, map.into());
	}
	let mut root = toml::Table::new();
	root.insert("project".into(), project.into());
	if !compiler.is_empty() {
		root.insert("compiler".into(), compiler.into());
	}
	root.insert("rojo".into(), rojo.into());
	Ok(toml::to_string_pretty(&root)?)
}

// An imported place may be the only copy of a user's Studio work. Never
// choose an occupied output, including another map's future default path.
fn output(alias: &str, reserved: &HashSet<String>) -> Result<String> {
	let mut candidate = format!("{alias}.rbxlx");
	for i in 1_u32.. {
		let path = Path::new(&candidate);
		if (i == 1 || !reserved.contains(&candidate)) && !path.is_symlink() && !path.try_exists()? {
			if i > 1 {
				writeln!(
					io::stderr(),
					"Se conserva {alias}.rbxlx. La compilación usará {candidate}."
				)?;
			}
			return Ok(candidate);
		}
		candidate = format!("{alias}.lunarc-{i}.rbxlx");
	}
	Err("No hay un nombre de salida libre.".into())
}

// Only infer direct path coverage. Rojo sync rules, generated output and
// instance names are resolved later by the real sourcemap in 'lunarc why'.
fn declared(node: &serde_json::Value, roots: &mut Vec<PathBuf>) {
	if let Some(fields) = node.as_object() {
		for (key, value) in fields {
			if key == "$path" {
				if let Some(path) = value.as_str().or_else(|| value["optional"].as_str())
					&& let Ok(full) = Path::new(path).canonicalize()
				{
					roots.push(full);
				}
			} else if !key.starts_with('$') {
				declared(value, roots);
			}
		}
	}
}

fn warnings(config: &Config) -> Result<()> {
	let mut roots = Vec::new();
	let source = config.project.source();
	let mut known = source.is_dir() && !source.is_symlink();
	for place in &config.places {
		writeln!(
			io::stderr(),
			"Rojo · {} · 127.0.0.1:{} → {}",
			place.alias,
			place.port,
			place.output.display()
		)?;
		match &place.layout {
			Layout::Paths(paths) => {
				if paths.contains_key("ReplicatedStorage.TS") {
					writeln!(
						io::stderr(),
						"Revisa ReplicatedStorage.TS antes de sincronizar. Se montará toda la salida de TypeScript."
					)?;
				}
				for local in paths.values() {
					if let Ok(path) = source.join(local).canonicalize() {
						roots.push(path);
					}
				}
			}
			Layout::File(file) => {
				let project = crate::rojo::read_project(file);
				if let Some(node) = project.as_ref().ok().and_then(|value| value.get("tree")) {
					declared(node, &mut roots);
				} else {
					writeln!(io::stderr(), "Revisa el árbol de {} con Rojo.", file.display())?;
					known = false;
				}
				if config.project.language == Language::Typescript {
					known = false;
				}
			}
		}
	}
	if !known {
		writeln!(
			io::stderr(),
			"Comprueba los montajes después de importar con lunarc why ARCHIVO."
		)?;
		return Ok(());
	}
	let mut missing = Vec::new();
	for entry in fs::read_dir(source)? {
		let entry = entry?;
		let path = entry.path();
		let kind = entry.file_type()?;
		let script = matches!(
			path.extension().and_then(|s| s.to_str()),
			Some("ts" | "tsx" | "lua" | "luau")
		);
		if kind.is_symlink()
			|| (!kind.is_dir() && !script)
			|| matches!(
				entry.file_name().to_str(),
				Some(".git" | ".lunarc" | ".rotor" | "node_modules" | "tests")
			) {
			continue;
		}
		let full = path.canonicalize()?;
		if !roots
			.iter()
			.any(|root| full.starts_with(root) || root.starts_with(&full))
		{
			missing.push(path);
		}
	}
	missing.sort();
	for path in missing {
		writeln!(io::stderr(), "Sin ruta de Rojo detectada · {}", path.display())?;
	}
	Ok(())
}
