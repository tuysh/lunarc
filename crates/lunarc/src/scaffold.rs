//! Generate a playable TypeScript or Luau game without touching an existing project's files.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::json;

use crate::Result;
use crate::manifest::{FILE, FIRST_PORT, Language};
use crate::prompt::{self, Interaction};

#[derive(Debug, usage_rs::Args)]
pub struct New {
	/// Directorio nuevo o vacío. Por defecto se deriva del nombre.
	#[usage(arg, value_name = "CARPETA", value_hint = usage_rs::ValueHint::DirPath)]
	folder: Option<PathBuf>,
	/// Nombre visible en Studio.
	#[usage(long, short = 'n', value_name = "NOMBRE")]
	name: Option<String>,
	/// Un juego, dos mapas con módulos compartidos o una misión de saltos.
	#[usage(long, choices("game", "multiplace", "tutorial"))]
	template: Option<String>,
	/// Lenguaje de las fuentes. Luau no necesita Node.js ni npm.
	#[usage(long, value_enum)]
	language: Option<Language>,
	/// Genera tareas y ajustes para el editor elegido.
	#[usage(long, value_enum)]
	editor: Option<crate::editor::Kind>,
	/// Primer puerto de Rojo. Los mapas siguientes usan puertos consecutivos.
	#[usage(long)]
	port: Option<u16>,
	/// Perfil de compilación de TypeScript. Por defecto se usa balanced.
	#[usage(long, choices("balanced", "low-memory", "performance"))]
	profile: Option<String>,
	/// Instala dependencias con npm sin ejecutar scripts de instalación.
	#[usage(long, conflicts = "--no-install")]
	install: bool,
	/// Omite la instalación, incluso en el asistente.
	#[usage(long)]
	no_install: bool,
	/// Muestra el TOML y los archivos previstos sin crear nada ni ejecutar npm.
	#[usage(long)]
	dry_run: bool,
	#[usage(flatten)]
	studio: crate::studio::Options,
	#[usage(flatten)]
	skills: crate::skills::Options,
	#[usage(flatten)]
	interaction: Interaction,
}

fn slug(name: &str) -> String {
	let mut result = String::new();
	for c in name.chars().flat_map(char::to_lowercase) {
		let c = match c {
			'á' | 'à' | 'ä' => 'a',
			'é' | 'è' | 'ë' => 'e',
			'í' | 'ì' | 'ï' => 'i',
			'ó' | 'ò' | 'ö' => 'o',
			'ú' | 'ù' | 'ü' => 'u',
			'ñ' => 'n',
			c if c.is_ascii_alphanumeric() => c,
			_ if result.is_empty() || result.ends_with('-') => continue,
			_ => '-',
		};
		result.push(c);
	}
	result.truncate(100);
	let result = result.trim_end_matches('-');
	match result {
		"" | "node-modules" | "favicon-ico" => "mi-juego".to_owned(),
		_ => result.to_owned(),
	}
}

fn target_name(folder: Option<&Path>) -> Option<String> {
	let path = folder?;
	let full = path.canonicalize().unwrap_or_else(|_| path.to_owned());
	full.file_name()?.to_str().map(str::to_owned)
}

pub fn project_name(name: Option<String>, default: Option<String>, interactive: bool) -> Result<String> {
	let name = match name {
		Some(name) => name,
		None if interactive => prompt::ask("Nombre del proyecto", default.as_deref())?,
		None => default.ok_or("Indica una carpeta o --name NOMBRE. Usa --interactive para abrir el asistente.")?,
	};
	let name = name.trim();
	if name.is_empty() || name.chars().any(char::is_control) || name.chars().count() > 100 {
		return Err("Usa un nombre de entre 1 y 100 caracteres sin saltos de línea.".into());
	}
	Ok(name.to_owned())
}

pub fn language(choice: Option<Language>, interactive: bool, default: Language) -> Result<Language> {
	if let Some(language) = choice {
		return Ok(language);
	}
	if !interactive {
		return Ok(default);
	}
	let mut options = [
		("typescript", "TypeScript con Sloptor y npm"),
		("luau", "Luau directo con Rojo y Lune"),
	];
	if default == Language::Luau {
		options.reverse();
	}
	Ok(match prompt::select("¿En qué lenguaje vas a programar?", &options)? {
		"luau" => Language::Luau,
		_ => Language::Typescript,
	})
}

impl New {
	fn welcome(&self) -> Result<()> {
		if self.interaction.enabled() {
			writeln!(io::stderr(), "\nLunarc · Crear un proyecto de Roblox\n")?;
			if self.dry_run {
				writeln!(
					io::stderr(),
					"  Vista previa · No se crearán archivos ni se ejecutará npm."
				)?;
			}
		}
		Ok(())
	}

	pub fn create(self) -> Result<u8> {
		let interactive = self.interaction.enabled();
		self.welcome()?;
		let name = project_name(self.name, target_name(self.folder.as_deref()), interactive)?;
		let package = slug(&name);
		let folder = match self.folder {
			Some(path) => path,
			None if interactive => PathBuf::from(prompt::ask("Carpeta", Some(&package))?),
			None => PathBuf::from(&package),
		};
		check_folder(&folder)?;
		let template = choose_template(self.template.as_deref(), interactive)?;
		let multiple = template == "multiplace";
		let tutorial = template == "tutorial";
		let default = if std::env::var_os("LUNARC_LUAU_ONLY").is_some() {
			Language::Luau
		} else {
			Language::Typescript
		};
		let language = language(self.language, interactive, default)?;
		if language == Language::Luau && (self.install || self.profile.is_some()) {
			return Err("--install y --profile solo se usan con TypeScript. Luau trabaja directamente con src.".into());
		}
		let places: &[&str] = if multiple { &["lobby", "game"] } else { &["main"] };
		let port = self.port.unwrap_or(FIRST_PORT);
		if port == 0 || (multiple && port == u16::MAX) {
			return Err("Elige un puerto entre 1 y 65535 y reserva uno más para el segundo mapa.".into());
		}
		let studio = self.studio.choose(interactive, false)?;
		let install = language == Language::Typescript
			&& (self.install
				|| (!self.dry_run
					&& interactive
					&& !self.no_install
					&& prompt::confirm("¿Instalar las dependencias con npm?", true)?));

		let skills = self.skills.choose(&folder, interactive, studio.client.as_deref())?;
		let studio = studio.offer_agent(interactive)?;
		let mut manifest = manifest(
			&name,
			language,
			self.profile.as_deref().unwrap_or("balanced"),
			places,
			port,
		)?;
		if tutorial {
			manifest.push_str(include_str!("../templates/tutorial/contract.toml.template"));
		}

		let target = Target {
			root: &folder,
			preview: self.dry_run,
		};
		if self.dry_run {
			writeln!(
				io::stderr(),
				"Vista previa · {} · MCP · {}",
				folder.display(),
				studio.profile.name()
			)?;
		}
		write(&target, FILE, &manifest)?;
		write(&target, ".gitignore", include_str!("../templates/gitignore"))?;
		sources(&target, &name, &package, places, language, tutorial)?;
		let mut guide = readme(&name, places, port, language);
		if tutorial {
			guide.push_str(include_str!("../templates/tutorial/mission.md.template"));
			if language == Language::Luau {
				guide.push_str(include_str!("../templates/tutorial/safe-sync.md.template"));
			}
		}
		write(&target, "README.md", &guide)?;
		let aliases: Vec<_> = places.iter().map(|&alias| (alias, true)).collect();
		if self.dry_run {
			preview_extras(studio.client_file(), self.editor, language, &aliases, install)?;
			skills.apply(true)?;
			write!(io::stdout(), "{manifest}")?;
			return Ok(0);
		}
		writeln!(io::stdout(), "\nCreado {name} en {}", folder.canonicalize()?.display())?;
		studio.apply(&folder)?;
		skills.apply(false)?;
		if let Some(editor) = self.editor {
			editor.configure(&folder, language, &aliases, false)?;
		}
		if install {
			install_dependencies(&folder)?;
		}
		next_steps(
			language,
			install,
			tutorial,
			places,
			port,
			matches!(studio.profile, crate::studio::profile::Profile::Remote { .. }),
		)?;
		Ok(0)
	}
}

fn choose_template(template: Option<&str>, interactive: bool) -> Result<&str> {
	Ok(match template {
		Some(template) => template,
		None if interactive => prompt::select(
			"¿Qué quieres crear?",
			&[
				("game", "Un juego"),
				("multiplace", "Lobby y juego con código compartido"),
				("tutorial", "Mi primera misión · Salta entre tres islas"),
			],
		)?,
		None => "game",
	})
}

fn next_steps(
	language: Language,
	install: bool,
	tutorial: bool,
	places: &[&str],
	port: u16,
	remote: bool,
) -> Result<()> {
	writeln!(io::stdout(), "Desde la carpeta del proyecto")?;
	if !install && language == Language::Typescript {
		writeln!(io::stdout(), "  npm install --ignore-scripts")?;
	}
	let tunnel = if remote { " --tunnel" } else { "" };
	writeln!(
		io::stdout(),
		"  lunarc check\n  lunarc test\n  lunarc dev --build{tunnel}"
	)?;
	let reuse = if language == Language::Typescript {
		" --no-compile"
	} else {
		""
	};
	writeln!(io::stdout(), "  En otra terminal · lunarc test --watch{reuse}")?;
	if tutorial {
		writeln!(
			io::stdout(),
			"  Misión · Abre dist/main.rbxlx y pulsa Play. Salta al puente naranja y a la meta violeta."
		)?;
	}
	for (i, alias) in places.iter().enumerate() {
		writeln!(io::stdout(), "  Rojo · {alias} → 127.0.0.1:{}", usize::from(port) + i)?;
	}
	Ok(())
}

fn check_folder(folder: &Path) -> Result<()> {
	if folder.as_os_str().is_empty() || folder.is_symlink() {
		return Err("Se requiere una carpeta de destino sin enlaces simbólicos.".into());
	}
	if folder.try_exists()? {
		if !folder.is_dir() {
			return Err(format!("{} no es una carpeta.", folder.display()).into());
		}
		for entry in fs::read_dir(folder)? {
			let entry = entry?;
			if entry.file_name() != ".git" {
				return Err(format!(
					"{} no está vacía. Usa lunarc init para importar un proyecto existente.",
					folder.display()
				)
				.into());
			}
		}
	}
	Ok(())
}

struct Target<'a> {
	root: &'a Path,
	preview: bool,
}

fn preview_extras(
	client: Option<&str>,
	editor: Option<crate::editor::Kind>,
	language: Language,
	aliases: &[(&str, bool)],
	install: bool,
) -> Result<()> {
	if let Some(client) = client {
		preview(client)?;
	}
	if let Some(editor) = editor {
		for (name, _) in editor.files(language, aliases) {
			preview(name)?;
		}
	}
	if install {
		writeln!(io::stderr(), "  Paso previsto · npm install --ignore-scripts")?;
	}
	Ok(())
}

fn preview(name: &str) -> Result<()> {
	writeln!(io::stderr(), "  Archivo · {name}")?;
	Ok(())
}

fn write(target: &Target<'_>, name: &str, text: &str) -> Result<()> {
	if target.preview {
		return preview(name);
	}
	let path = target.root.join(name);
	if let Some(parent) = path.parent() {
		fs::create_dir_all(parent)?;
	}
	File::create_new(&path)
		.and_then(|mut file| file.write_all(text.as_bytes()))
		.map_err(|err| format!("No se pudo crear {}: {err}", path.display()))?;
	Ok(())
}

fn manifest(name: &str, language: Language, profile: &str, places: &[&str], port: u16) -> Result<String> {
	let mut rojo = toml::Table::new();
	rojo.insert("parallel".to_owned(), true.into());
	for (i, &place) in places.iter().enumerate() {
		let (prefix, node) = if places.len() == 1 {
			(String::new(), "Main")
		} else {
			(format!("{place}/"), if place == "lobby" { "Lobby" } else { "Game" })
		};
		let mut paths = toml::Table::new();
		paths.insert("ReplicatedStorage.Shared".into(), "shared".into());
		paths.insert(format!("ServerScriptService.{node}"), format!("{prefix}server").into());
		paths.insert(
			format!("StarterPlayer.StarterPlayerScripts.{node}"),
			format!("{prefix}client").into(),
		);
		let mut map = toml::Table::new();
		map.insert("output".into(), format!("dist/{place}.rbxlx").into());
		map.insert("port".into(), (i64::from(port) + i64::try_from(i)?).into());
		map.insert("paths".into(), paths.into());
		rojo.insert(place.into(), map.into());
	}
	let mut root = toml::Table::new();
	let mut project = toml::toml! { name = name };
	if language == Language::Luau {
		project.insert("language".into(), "luau".into());
		project.insert("source".into(), "src".into());
	}
	root.insert("project".into(), project.into());
	if language == Language::Typescript {
		root.insert("compiler".into(), toml::toml! { profile = profile }.into());
	}
	root.insert("rojo".into(), rojo.into());
	Ok(toml::to_string_pretty(&root)?)
}

fn package_json(name: &str) -> Result<String> {
	let package = json!({
		"name": name, "private": true, "version": "0.1.0",
		"scripts": {
			"build": "lunarc build", "check": "lunarc check",
			"dev": "lunarc dev", "watch": "lunarc watch", "test": "lunarc test",
			"verify": "lunarc verify"
		},
		"devDependencies": {
			"@rbxts/compiler-types": "3.0.0-types.0", "@rbxts/types": "1.0.966",
			"roblox-ts": "3.0.0", "typescript": "5.5.4"
		}
	});
	Ok(serde_json::to_string_pretty(&package)? + "\n")
}

fn sources(
	folder: &Target<'_>,
	name: &str,
	package: &str,
	places: &[&str],
	language: Language,
	tutorial: bool,
) -> Result<()> {
	let literal = serde_json::to_string(name)?;
	let modules = if language == Language::Luau { "src" } else { "out" };
	if language == Language::Typescript {
		write(folder, "package.json", &package_json(package)?)?;
		write(
			folder,
			"tsconfig.json",
			include_str!("../templates/tsconfig.json.template"),
		)?;
	}
	if tutorial {
		mission(folder, language, &literal)?;
		write(
			folder,
			"tests/route.test.luau",
			&include_str!("../templates/tutorial/route.test.luau.template").replace("__MODULES__", modules),
		)?;
		write(
			folder,
			"tests/replay.test.luau",
			&include_str!("../templates/tutorial/replay.test.luau.template").replace("__MODULES__", modules),
		)?;
		write(
			folder,
			"tests/support/timeline.luau",
			include_str!("../templates/tutorial/timeline.luau.template"),
		)?;
		write(
			folder,
			"tests/traces/ronda.json",
			include_str!("../templates/tutorial/ronda.json.template"),
		)?;
	} else {
		match language {
			Language::Typescript => write(
				folder,
				"src/shared/config.ts",
				&format!("export const projectName = {literal};\n"),
			)?,
			Language::Luau => write(
				folder,
				"src/shared/config.luau",
				&format!("--!strict\nreturn {{ projectName = {literal} }}\n"),
			)?,
		}
		for alias in places {
			starter(folder, alias, places.len() > 1, language)?;
		}
	}
	write(
		folder,
		"tests/config.test.luau",
		&include_str!("../templates/config.test.luau.template").replace("__MODULES__", modules),
	)?;
	Ok(())
}

fn mission(folder: &Target<'_>, language: Language, literal: &str) -> Result<()> {
	let (ext, config, server, client) = match language {
		Language::Luau => (
			"luau",
			include_str!("../templates/tutorial/config.luau.template"),
			include_str!("../templates/tutorial/main.server.luau.template"),
			include_str!("../templates/tutorial/main.client.luau.template"),
		),
		Language::Typescript => (
			"ts",
			include_str!("../templates/tutorial/config.ts.template"),
			include_str!("../templates/tutorial/main.server.ts.template"),
			include_str!("../templates/tutorial/main.client.ts.template"),
		),
	};
	write(
		folder,
		&format!("src/shared/config.{ext}"),
		&config.replace("__NAME__", literal),
	)?;
	write(folder, &format!("src/server/main.server.{ext}"), server)?;
	write(folder, &format!("src/client/main.client.{ext}"), client)
}

fn starter(folder: &Target<'_>, alias: &str, multiple: bool, language: Language) -> Result<()> {
	let prefix = if multiple { format!("{alias}/") } else { String::new() };
	let shared = if multiple { "../../shared" } else { "../shared" };
	let (extension, server, client) = match language {
		Language::Typescript => (
			"ts",
			include_str!("../templates/main.server.ts.template"),
			include_str!("../templates/main.client.ts.template"),
		),
		Language::Luau => (
			"luau",
			include_str!("../templates/main.server.luau.template"),
			include_str!("../templates/main.client.luau.template"),
		),
	};
	for (kind, template) in [("server", server), ("client", client)] {
		write(
			folder,
			&format!("src/{prefix}{kind}/main.{kind}.{extension}"),
			&template.replace("__PLACE__", alias).replace("__SHARED__", shared),
		)?;
	}
	Ok(())
}

fn readme(name: &str, places: &[&str], port: u16, language: Language) -> String {
	let (install, edit) = match language {
		Language::Typescript => (
			"npm install --ignore-scripts\n",
			"Cambia `src/shared/config.ts` y vuelve a probar. Guarda los cambios en `src`, porque la compilación regenera `out`.",
		),
		Language::Luau => (
			"",
			"Cambia `src/shared/config.luau` y vuelve a probar. Rojo sincroniza las fuentes directamente.",
		),
	};
	let maps = places
		.iter()
		.enumerate()
		.map(|(index, alias)| format!("| `{alias}` | `dist/{alias}.rbxlx` | {} |", usize::from(port) + index))
		.collect::<Vec<_>>()
		.join("\n");
	format!(
		"# {name}\n\nCon [Lunarc](https://github.com/tuysh/lunarc) en el PATH, ejecuta estos comandos en Linux.\n\n```bash\n{install}lunarc check\nlunarc test\nlunarc dev --build\n```\n\nAbre el archivo generado en Studio y conecta el plugin de Rojo a `127.0.0.1`. Revisa los cambios antes de sincronizar.\n\n| Lugar | Archivo | Puerto |\n| --- | --- | --- |\n{maps}\n\nPulsa Play y revisa la salida del cliente y del servidor. {edit} Detén la sesión con Ctrl+C.\n"
	)
}

fn install_dependencies(folder: &Path) -> Result<()> {
	let status = Command::new("npm")
		.current_dir(folder)
		.args(["install", "--ignore-scripts", "--no-fund", "--no-audit"])
		.status();
	if !status.is_ok_and(|v| v.success()) {
		return Err(
			"El proyecto está creado. Revisa npm y ejecuta npm install --ignore-scripts desde la carpeta del proyecto."
				.into(),
		);
	}
	Ok(())
}
