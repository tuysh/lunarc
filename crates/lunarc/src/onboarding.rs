//! Entry points that work before a manifest exists.

use std::env;
use std::io::{self, Write};
use std::path::PathBuf;

use crate::prompt::Interaction;
use crate::{Result, manifest, scaffold};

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
	/// Importa el TypeScript y los proyectos de Rojo de una carpeta existente.
	Init(Import),
}

#[derive(Debug, usage_rs::Args)]
struct Import {
	/// Carpeta del proyecto existente.
	#[usage(arg, value_name = "PROYECTO", default = ".")]
	project: PathBuf,
	/// Nombre visible en Studio.
	#[usage(long, short = 'n', value_name = "NOMBRE")]
	name: Option<String>,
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
		manifest::init(&name)?;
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
	}
}
