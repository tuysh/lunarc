//! Emit a small stdio client entry. The host and launcher preferences stay private.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde_json::json;
use tempfile::NamedTempFile;

use super::profile::{Profile, Setup};
use crate::Result;

pub(super) fn file_name(format: &str) -> &'static str {
	match format {
		"codex" => ".codex/config.toml",
		"vscode" => ".vscode/mcp.json",
		"cursor" => ".cursor/mcp.json",
		_ => ".mcp.json",
	}
}

pub fn launcher() -> io::Result<PathBuf> {
	env::var_os("LUNARC_LAUNCHER").map_or_else(env::current_exe, |s| Ok(PathBuf::from(s)))
}

pub fn config(root: &Path, format: &str) -> Result<String> {
	render(root, format, &launcher()?)
}

pub(super) fn render(root: &Path, format: &str, command: &Path) -> Result<String> {
	let args = [
		"mcp",
		"run",
		root.to_str().ok_or("La ruta del proyecto debe ser UTF-8.")?,
	];
	entry("roblox-studio", format, command, &args)
}

pub fn entry(name: &str, format: &str, command: &Path, args: &impl serde::Serialize) -> Result<String> {
	let mut server = json!({ "command": command, "args": args });
	if format == "codex" {
		return Ok(toml::to_string(&json!({ "mcp_servers": { (name): server } }))?);
	}
	let value = if format == "vscode" {
		server["type"] = json!("stdio");
		json!({ "servers": { (name): server } })
	} else {
		json!({ "mcpServers": { (name): server } })
	};
	Ok(serde_json::to_string_pretty(&value)? + "\n")
}

fn write(root: &Path, format: &str) -> Result<()> {
	let path = root.join(file_name(format));
	let parent = path.parent().ok_or("Falta la carpeta del cliente MCP.")?;
	if parent.is_symlink() {
		return Err(format!("La carpeta {} es un enlace simbólico.", parent.display()).into());
	}
	let text = config(root, format)?;
	fs::create_dir_all(parent)?;
	let mut file = NamedTempFile::new_in(parent)?;
	file.write_all(text.as_bytes())?;
	match file.persist_noclobber(&path) {
		Ok(_) => writeln!(
			io::stdout(),
			"Configuración local creada en {}. Contiene rutas de este equipo.",
			path.display()
		)?,
		Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {
			writeln!(
				io::stderr(),
				"Se conserva {}. Integra la salida de lunarc mcp config --format {format} si hace falta.",
				path.display()
			)?;
		}
		Err(e) => return Err(e.into()),
	}
	Ok(())
}

impl Setup {
	pub fn client_file(&self) -> Option<&'static str> {
		self.client.as_deref().map(file_name)
	}

	pub fn apply(&self, project: &Path) -> Result<()> {
		let root = project.canonicalize()?;
		if matches!(self.profile, Profile::None) {
			// Never inherit an old SSH destination when reusing a project path.
			if !super::profile::location(&root).is_ok_and(|path| path.exists()) {
				return Ok(());
			}
			self.profile.save(&root)?;
			writeln!(
				io::stdout(),
				"MCP desactivado. Puedes quitar la entrada roblox-studio de tu cliente."
			)?;
			return Ok(());
		}
		if let Some(client) = &self.client {
			write(&root, client)?;
		}
		self.profile.save(&root)?;
		writeln!(
			io::stdout(),
			"MCP · {} · preferencias guardadas en este equipo",
			self.profile.name()
		)?;
		if self.client.is_none() {
			writeln!(
				io::stdout(),
				"Genera la entrada del cliente con lunarc mcp config --format codex, vscode, cursor o claude."
			)?;
		}
		if matches!(self.profile, Profile::Remote { .. }) {
			writeln!(
				io::stdout(),
				"Comprueba el acceso por SSH con clave. Usa lunarc dev --tunnel para conectar Rojo."
			)?;
		}
		writeln!(
			io::stdout(),
			"En Studio activa Assistant → Manage MCP Servers → Enable Studio as MCP server. Prueba la conexión con lunarc mcp test."
		)?;
		Ok(())
	}
}
