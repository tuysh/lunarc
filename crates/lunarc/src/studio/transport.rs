//! Use each launcher's own stdio gateway. Never interpolate project data into a shell.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::paths;
use super::profile::{Profile, System, Vinegar};
use crate::Result;

pub fn executable(path: &Path) -> bool {
	#[cfg(unix)]
	{
		use std::os::unix::fs::PermissionsExt as _;
		path.metadata()
			.is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
	}
	#[cfg(not(unix))]
	path.is_file()
}

pub fn find(name: &str) -> Option<PathBuf> {
	let path = Path::new(name);
	if path.components().count() > 1 {
		return executable(path).then(|| path.to_owned());
	}
	env::split_paths(&env::var_os("PATH")?)
		.filter(|dir| dir.is_absolute())
		.map(|dir| dir.join(name))
		.find(|path| executable(path))
}

fn program(name: &str) -> Result<Command> {
	let path = find(name).ok_or_else(|| format!("Falta {name} en PATH."))?;
	Ok(Command::new(path))
}

fn tuxblox(gateway: Option<&Path>) -> Result<Command> {
	let path = if let Some(path) = gateway {
		path.to_owned()
	} else {
		paths::tuxblox()?.into_iter()
			.map(|(_, dir)| dir.join("studio-mcp"))
			.find(|path| executable(path))
			.ok_or("No se encontró studio-mcp. Copia la ruta en TuxBlox → Settings → Advanced → Copy MCP Gateway Location y usa lunarc mcp setup --mcp tuxblox --gateway RUTA.")?
	};
	if !executable(&path) {
		return Err(format!("No se puede ejecutar {}. Copia la ruta en TuxBlox → Settings → Advanced → Copy MCP Gateway Location y usa lunarc mcp setup --mcp tuxblox --gateway RUTA.", path.display()).into());
	}
	Ok(Command::new(path))
}

fn studio_mcp(data: &Path) -> Option<PathBuf> {
	let deployment = data.join("deployment/StudioMCP.exe");
	if deployment.is_file() {
		return Some(deployment);
	}
	// Older Vinegar installations can keep several version-* directories.
	fs::read_dir(data.join("versions"))
		.ok()?
		.flatten()
		.filter(|entry| entry.file_name().to_string_lossy().starts_with("version-"))
		.map(|entry| entry.path().join("StudioMCP.exe"))
		.filter(|file| file.is_file())
		.max_by_key(|file| (file.metadata().and_then(|m| m.modified()).ok(), file.clone()))
}

fn vinegar(installation: Vinegar) -> Result<Command> {
	for (is_flatpak, dir) in paths::vinegar()? {
		if matches!(
			(installation, is_flatpak),
			(Vinegar::Native, true) | (Vinegar::Flatpak, false)
		) {
			continue;
		}
		let Some(exe) = studio_mcp(&dir) else { continue };
		let launcher = if is_flatpak { "flatpak" } else { "vinegar" };
		let Some(binary) = find(launcher) else {
			if matches!(installation, Vinegar::Auto) {
				continue;
			}
			return Err(format!("Falta {launcher} en PATH.").into());
		};
		let mut command = Command::new(binary);
		if is_flatpak {
			command.args(["run", paths::VINEGAR]);
		}
		// Vinegar's exec command loads the configured Wine and prefix, including inside Flatpak.
		command.arg("exec").arg(exe);
		return Ok(command);
	}
	Err(
		"No se encontró Vinegar con StudioMCP.exe. Actualiza Vinegar, abre Studio una vez y activa su servidor MCP."
			.into(),
	)
}

fn ssh(port: Option<u16>) -> Result<Command> {
	let mut command = program("ssh")?;
	command.args([
		"-T",
		"-o",
		"BatchMode=yes",
		"-o",
		"ConnectTimeout=10",
		"-o",
		"ForwardAgent=no",
		"-o",
		"ForwardX11=no",
		"-o",
		"ControlMaster=no",
		"-o",
		"ControlPath=none",
		"-o",
		"ForkAfterAuthentication=no",
	]);
	if let Some(port) = port {
		command.arg("-p").arg(port.to_string());
	}
	Ok(command)
}

fn remote(host: &str, system: System, port: Option<u16>) -> Result<Command> {
	// ssh gives this last, fixed string to the remote shell. Only the destination
	// and a numeric port are user-configurable, both separate local operands.
	let gateway = match system {
		System::Windows => r#"cmd.exe /d /c call "%LOCALAPPDATA%\Roblox\mcp.bat""#,
		System::Macos => "/Applications/RobloxStudio.app/Contents/MacOS/StudioMCP",
		System::Vinegar => "vinegar exec StudioMCP.exe",
		System::Tuxblox => r#""$HOME/.tuxblox/studio-mcp""#,
	};
	let mut command = ssh(port)?;
	command.args(["-o", "ClearAllForwardings=yes", "--", host, gateway]);
	Ok(command)
}

impl Profile {
	pub fn command(&self) -> Result<Command> {
		match self {
			Self::None => Err("MCP desactivado. Configúralo con lunarc mcp setup.".into()),
			Self::Vinegar { installation } => vinegar(*installation),
			Self::Tuxblox { gateway } => tuxblox(gateway.as_deref()),
			Self::Remote { host, system, port } => remote(host, *system, *port),
		}
	}

	pub fn tunnel(&self, ports: &[u16]) -> Result<Command> {
		let Self::Remote { host, port, .. } = self else {
			return Err(
				"Usa lunarc tunnel --host EQUIPO o configura lunarc mcp setup --mcp remote --host EQUIPO.".into(),
			);
		};
		let mut command = ssh(*port)?;
		command.args([
			"-n",
			"-N",
			"-o",
			"ExitOnForwardFailure=yes",
			"-o",
			"ServerAliveInterval=30",
		]);
		// Rojo validates the port from the Host header, including through SSH.
		for port in ports {
			command.arg("-R").arg(format!("127.0.0.1:{port}:127.0.0.1:{port}"));
		}
		command.args(["--", host]);
		Ok(command)
	}
}

/// Replace the launcher so stdin, stdout, signals and exit status reach the real program.
pub fn exec(mut command: Command) -> Result<u8> {
	#[cfg(unix)]
	{
		use std::os::unix::process::CommandExt as _;
		let err = command.exec();
		Err(format!("No se pudo iniciar {}: {err}", command.get_program().to_string_lossy()).into())
	}
	#[cfg(not(unix))]
	Ok(command.status()?.code().and_then(|c| u8::try_from(c).ok()).unwrap_or(1))
}
