//! Start the same, locally installed servers from GUI and terminal editors.
//! Keep stdout exclusively for JSON-RPC, including during first-map setup.

use std::env;
use std::process::Command;

use crate::manifest::{Config, Language, ProjectDir};
use crate::{INTERRUPTED, Inputs, Result, analyze, compiler_path, run, sourcemap};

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
		let mut inputs = Inputs::default();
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
				inputs.lsp(&config, &path)?
			}
		};
		if self.stdio {
			command.arg("--stdio");
		}
		command.env_remove("ROBLOX_API_KEY");
		if config.project.language == Language::Typescript {
			// Keep temporary compiler inputs alive until the editor disconnects.
			ctrlc::set_handler(|| INTERRUPTED.store(true, std::sync::atomic::Ordering::Relaxed))?;
			return run(&mut [command], true);
		}
		#[cfg(unix)]
		{
			use std::os::unix::process::CommandExt as _;
			// The editor owns this PID and its pipes for the entire lifetime of the server.
			let error = command.exec();
			Err(format!("No se pudo iniciar Luau LSP. Comprueba lunarc setup --verify. {error}").into())
		}
		#[cfg(not(unix))]
		{
			Ok(u8::from(!command.status()?.success()))
		}
	}
}
