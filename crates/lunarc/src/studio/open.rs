//! Open one packaged place with a local launcher. No remote commands or MCP calls.

use std::env;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::json;

use super::profile::{Profile, Vinegar};
use super::{paths, transport};
use crate::manifest::{Config, Place, ProjectDir};
use crate::{Result, sourcemap};

#[derive(Clone, Copy, Debug, usage_rs::ValueEnum)]
pub enum Launcher {
	Vinegar,
	VinegarFlatpak,
	Tuxblox,
	TuxbloxFlatpak,
}

#[derive(Debug, usage_rs::Args)]
pub struct Open {
	#[usage(flatten)]
	project: ProjectDir,
	/// Lugar que se abrirá en Studio. Elige uno si hay varios.
	#[usage(long, value_name = "MAPA", complete = crate::shell::places)]
	place: Option<String>,
	/// Aplicación local. Si se omite, se usa el proveedor local del perfil MCP.
	#[usage(long, value_enum)]
	launcher: Option<Launcher>,
	/// Muestra la ruta y el comando sin arrancar Studio.
	#[usage(long)]
	dry_run: bool,
	/// Imprime el plan en JSON.
	#[usage(long, requires = "--dry-run")]
	json: bool,
}

impl Open {
	pub fn run(self) -> Result<u8> {
		let root = self.project.root()?;
		env::set_current_dir(&root)?;
		let config = Config::load()?;
		let place = sourcemap::single(&config, self.place.as_ref())?;
		let file = root.join(&place.output);
		if !self.dry_run && !file.is_file() {
			return Err(format!("Falta {}. Ejecuta lunarc build {}.", file.display(), place.alias).into());
		}
		let launch = plan(&root, place, self.launcher, self.dry_run)?;
		if !self.dry_run {
			writeln!(
				io::stderr(),
				"Studio · {} · Rojo 127.0.0.1:{}",
				file.display(),
				place.port
			)?;
			return transport::exec(launch);
		}
		if self.json {
			let args: Vec<_> = launch.get_args().map(|arg| arg.to_string_lossy()).collect();
			let data = json!({
				"place": place.alias, "file": file, "exists": file.is_file(), "port": place.port,
				"command": launch.get_program().to_string_lossy(), "args": args,
			});
			writeln!(io::stdout(), "{data}")?;
		} else {
			writeln!(
				io::stdout(),
				"Studio · {} · Rojo 127.0.0.1:{}\n{launch:?}",
				file.display(),
				place.port
			)?;
			if !file.is_file() {
				writeln!(io::stdout(), "Genera el archivo con lunarc build {}.", place.alias)?;
			}
		}
		Ok(0)
	}
}

fn provider(root: &Path) -> Result<(Launcher, Option<PathBuf>)> {
	match Profile::load(root)? {
		Profile::None => Err("Elige --launcher vinegar, vinegar-flatpak, tuxblox o tuxblox-flatpak. No se requiere MCP.".into()),
		Profile::Remote { .. } => Err("El perfil es remoto. Abre una copia del lugar en el equipo con Studio y usa lunarc dev --tunnel. Para abrirlo aquí, indica --launcher.".into()),
		Profile::Vinegar { installation } => {
			let flatpak = match installation {
				Vinegar::Native => false,
				Vinegar::Flatpak => true,
				Vinegar::Auto => paths::vinegar()?.into_iter().find(|(flat, dir)| {
					let app = if *flat { "flatpak" } else { "vinegar" };
					dir.is_dir() && transport::find(app).is_some()
				}).is_some_and(|(flat, _)| flat),
			};
			Ok((if flatpak { Launcher::VinegarFlatpak } else { Launcher::Vinegar }, None))
		}
		Profile::Tuxblox { gateway } => {
			let installations = paths::tuxblox()?;
			let selected = installations.iter().find(|(_, dir)| {
				let candidate = dir.join("studio-mcp");
				gateway.as_ref().map_or_else(|| transport::executable(&candidate), |path| path == &candidate)
			});
			match selected {
				Some((true, _)) => Ok((Launcher::TuxbloxFlatpak, None)),
				Some((false, dir)) => Ok((Launcher::Tuxblox, Some(dir.join("TuxBloxLauncher")))),
				None if gateway.is_some() => Err("El gateway personalizado no identifica un lanzador. Usa --launcher tuxblox y TUXBLOX_ROOT.".into()),
				None => Ok((Launcher::Tuxblox, None)),
			}
		}
	}
}

fn tuxblox() -> Result<PathBuf> {
	let candidates = paths::tuxblox()?;
	let mut files = candidates
		.into_iter()
		.filter(|(flat, _)| !flat)
		.map(|(_, dir)| dir.join("TuxBloxLauncher"));
	let first = files.next().ok_or("Falta la ubicación de TuxBlox.")?;
	if transport::executable(&first) {
		return Ok(first);
	}
	Ok(files.find(|file| transport::executable(file)).unwrap_or(first))
}

pub fn plan(root: &Path, place: &Place, choice: Option<Launcher>, preview: bool) -> Result<Command> {
	plan_file(root, &root.join(&place.output), choice, preview)
}

pub fn plan_file(root: &Path, file: &Path, choice: Option<Launcher>, preview: bool) -> Result<Command> {
	let (launcher, preferred) = choice.map_or_else(|| provider(root), |launcher| Ok((launcher, None)))?;
	let program = match launcher {
		Launcher::Vinegar => PathBuf::from("vinegar"),
		Launcher::Tuxblox => preferred.map_or_else(tuxblox, Ok)?,
		Launcher::VinegarFlatpak | Launcher::TuxbloxFlatpak => PathBuf::from("flatpak"),
	};
	let program = program.to_str().ok_or("Ruta de lanzador no válida.")?;
	let executable = transport::find(program);
	if !preview && executable.is_none() {
		return Err(format!("Falta {program}. Comprueba la instalación o cambia --launcher.").into());
	}
	let mut command = Command::new(executable.unwrap_or_else(|| program.into()));
	match launcher {
		Launcher::Vinegar => {
			let path = file.to_str().ok_or("La ruta del lugar debe ser UTF-8.")?;
			command.arg("run").arg(format!("Z:{}", path.replace('/', "\\")));
		}
		Launcher::Tuxblox => {
			command.arg("--open-file").arg(file);
		}
		Launcher::VinegarFlatpak => {
			// Convert the portal's temporary path to Wine's Z: drive inside the sandbox.
			// The script is constant. The filename is a separate operand, never shell code.
			command
				.args([
					"run",
					"--file-forwarding",
					"--command=bash",
					paths::VINEGAR,
					"-c",
					r#"exec vinegar run "Z:${1//\//\\}""#,
					"lunarc",
					"@@",
				])
				.arg(file)
				.arg("@@");
		}
		Launcher::TuxbloxFlatpak => {
			command
				.args(["run", "--file-forwarding", paths::TUXBLOX, "--open-file", "@@"])
				.arg(file)
				.arg("@@");
		}
	}
	Ok(command)
}

/// Closing the terminal session must not shut down a Studio window with unsaved work.
pub fn start(command: &mut Command) -> Result<()> {
	#[cfg(unix)]
	{
		use std::os::unix::process::CommandExt as _;
		command.process_group(0);
	}
	let mut child = command
		.stdin(Stdio::null())
		.stdout(Stdio::null())
		.stderr(Stdio::null())
		.spawn()?;
	std::thread::spawn(move || match child.wait() {
		Ok(status) if status.success() => {}
		Ok(status) => {
			let _ = writeln!(
				io::stderr(),
				"El lanzador de Studio terminó con {status}. Rojo sigue activo."
			);
		}
		Err(e) => {
			let _ = writeln!(io::stderr(), "Error del lanzador de Studio: {e}");
		}
	});
	Ok(())
}
