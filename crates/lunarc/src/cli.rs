//! Typed arguments for the launcher, including commands that work before a manifest exists.

use std::env;
use std::io::{self, Write};
use std::path::PathBuf;

use crate::prompt::Interaction;
use crate::{Result, manifest, scaffold, studio};

#[derive(Debug, usage_rs::Cli)]
#[usage(bin = "lunarc", unknown_flags = "error")]
struct Cli {
	#[usage(subcommand)]
	command: Action,
}

#[derive(Debug, usage_rs::Subcommands)]
enum Action {
	/// Crea un proyecto nuevo de Roblox.
	New(scaffold::New),
	/// Importa el código y los proyectos de Rojo de una carpeta existente.
	Init(Import),
	/// Prepara tareas y ajustes del editor sin reemplazar archivos existentes.
	Editor(crate::editor::Editor),
	/// Configura la conexión con Roblox Studio.
	Mcp(studio::Mcp),
	/// Reenvía los puertos de Rojo al equipo de Studio por SSH.
	Tunnel(studio::Tunnel),
	/// Compila al guardar y sirve uno o todos los mapas con Rojo.
	Dev(crate::live::Dev),
	/// Sirve uno o todos los mapas en Rojo sin iniciar el compilador.
	Serve(crate::live::Session),
	/// Revisa el entorno, el proyecto, sus herramientas y los puertos de Rojo.
	Doctor(crate::doctor::Doctor),
	/// Ejecuta las pruebas locales de tests/ con Lune. Usa solo proyectos de confianza.
	Test(crate::runner::Tests),
	/// Genera el árbol de instancias de Rojo para Luau Language Server.
	Sourcemap(crate::sourcemap::Sourcemap),
	/// Comprueba tipos y avisos de Luau con las definiciones de Roblox por mapa.
	Analyze(crate::analyze::Analyze),
	/// Localiza un archivo en los lugares de Rojo o busca los archivos de una instancia.
	Why(crate::why::Why),
}

#[derive(Debug, usage_rs::Args)]
struct Import {
	/// Carpeta del proyecto existente.
	#[usage(arg, value_name = "PROYECTO", default = ".")]
	project: PathBuf,
	/// Nombre visible en Studio.
	#[usage(long, short = 'n', value_name = "NOMBRE")]
	name: Option<String>,
	/// Lenguaje de las fuentes. Por defecto se usa TypeScript.
	#[usage(long, value_enum)]
	language: Option<manifest::Language>,
	#[usage(flatten)]
	studio: studio::Options,
	#[usage(flatten)]
	interaction: Interaction,
}

impl Import {
	fn import(self) -> Result<u8> {
		env::set_current_dir(&self.project).map_err(|e| format!("{}: {e}", self.project.display()))?;
		if std::path::Path::new(manifest::FILE).try_exists()? {
			return Err("Ya hay un lunarc.toml en esta carpeta. Consulta lunarc list.".into());
		}
		let name = scaffold::project_name(self.name, Some(manifest::folder_name()?), self.interaction.enabled())?;
		let language = scaffold::language(
			self.language,
			self.interaction.enabled(),
			manifest::Language::Typescript,
		)?;
		let studio = self.studio.choose(self.interaction.enabled(), false)?;
		manifest::init(&name, language)?;
		studio.apply(&env::current_dir()?)?;
		writeln!(
			io::stdout(),
			"Creado {}",
			env::current_dir()?.join(manifest::FILE).display()
		)?;
		Ok(0)
	}
}

pub fn execute() -> Result<u8> {
	match Cli::parse().command {
		Action::New(new) => new.create(),
		Action::Init(import) => import.import(),
		Action::Editor(editor) => editor.run(),
		Action::Mcp(mcp) => mcp.execute(),
		Action::Tunnel(tunnel) => tunnel.execute(),
		Action::Dev(dev) => dev.execute(),
		Action::Serve(session) => session.serve(),
		Action::Doctor(doctor) => doctor.run(),
		Action::Test(tests) => tests.run(),
		Action::Sourcemap(map) => map.run(),
		Action::Analyze(analysis) => analysis.run(),
		Action::Why(why) => why.run(),
	}
}
