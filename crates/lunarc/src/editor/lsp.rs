//! Start the same, locally installed servers from GUI and terminal editors.
//! Keep stdout exclusively for JSON-RPC, including during first-map setup.

use std::env;
use std::io::{self, Write};
use std::process::Command;

use crate::manifest::{Config, Language, ProjectDir};
use crate::{Result, analyze, compiler_path, sourcemap};

#[derive(Debug, usage_rs::Args)]
pub struct Lsp {
	#[usage(flatten)]
	project: ProjectDir,
	/// Aceptado por compatibilidad. La entrada y salida estándar son el único transporte.
	#[usage(long)]
	stdio: bool,
	/// Crea el mapa si falta en un proyecto Luau con un único lugar. Conserva cualquier mapa existente.
	#[usage(long)]
	init_map: bool,
}

impl Lsp {
	pub fn run(&self) -> Result<u8> {
		env::set_current_dir(self.project.root()?)?;
		let config = Config::load()?;
		let mut command = match config.project.language {
			Language::Luau => {
				let definitions = analyze::definitions()?;
				if self.init_map
					&& let [place] = config.places.as_slice()
				{
					sourcemap::init_missing(&config, place)?;
				}
				let mut server = Command::new("luau-lsp");
				server
					.args(["lsp", "--definitions"])
					.arg(format!("@roblox={}", definitions.display()));
				server
			}
			Language::Typescript => {
				let path = compiler_path();
				if path.is_absolute() && !path.is_file() {
					return Err("Falta Sloptor. Para TypeScript instala la edición completa con lunarc setup.".into());
				}
				let mut server = Command::new(path);
				server.arg("lsp");
				server
			}
		};
		if self.stdio {
			command.arg("--stdio");
		}
		command.env_remove("ROBLOX_API_KEY");
		#[cfg(unix)]
		{
			use std::os::unix::process::CommandExt as _;
			// The editor owns this PID and its pipes for the entire lifetime of the server.
			let error = command.exec();
			writeln!(
				io::stderr(),
				"No se pudo iniciar el servidor. Comprueba lunarc setup --verify."
			)?;
			Err(error.into())
		}
		#[cfg(not(unix))]
		{
			Ok(u8::from(!command.status()?.success()))
		}
	}
}
