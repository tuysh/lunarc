//! Emit a small stdio client entry. The host and launcher preferences stay private.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};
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

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Servers {
	#[default]
	Studio,
	Local,
	Both,
}

impl Servers {
	pub(super) const fn studio_only(&self) -> bool {
		matches!(self, Self::Studio)
	}

	pub(super) fn hint(&self, format: &str) -> String {
		match self {
			Self::Local => format!("lunarc agent --config {format}"),
			Self::Studio => format!("lunarc mcp config --format {format}"),
			Self::Both => format!("lunarc agent --config {format} y lunarc mcp config --format {format}"),
		}
	}
}

pub fn config(root: &Path, format: &str) -> Result<String> {
	render(root, format, &launcher()?, &Servers::Studio)
}

pub(super) fn render(root: &Path, format: &str, command: &Path, mode: &Servers) -> Result<String> {
	let path = root.to_str().ok_or("La ruta del proyecto debe ser UTF-8.")?;
	let mut servers = json!({});
	if !matches!(mode, Servers::Local) {
		servers["roblox-studio"] = server(format, command, &["mcp", "run", path]);
	}
	if !mode.studio_only() {
		servers["lunarc"] = server(format, command, &["agent", path]);
	}
	encode(format, &servers)
}

pub fn entry(name: &str, format: &str, command: &Path, args: &impl Serialize) -> Result<String> {
	encode(format, &json!({ (name): server(format, command, args) }))
}

fn server(format: &str, command: &Path, args: &impl Serialize) -> Value {
	let mut value = json!({ "command": command, "args": args });
	if format == "vscode" {
		value["type"] = json!("stdio");
	}
	value
}

fn encode(format: &str, servers: &Value) -> Result<String> {
	if format == "codex" {
		return Ok(toml::to_string(&json!({ "mcp_servers": servers }))?);
	}
	let section = match format {
		"vscode" => "servers",
		"zed" => "context_servers",
		_ => "mcpServers",
	};
	Ok(serde_json::to_string_pretty(&json!({ (section): servers }))? + "\n")
}

fn write(root: &Path, format: &str, mode: &Servers) -> Result<()> {
	let path = root.join(file_name(format));
	let parent = path.parent().ok_or("Falta la carpeta del cliente MCP.")?;
	if parent.is_symlink() {
		return Err(format!("La carpeta {} es un enlace simbólico.", parent.display()).into());
	}
	let text = render(root, format, &launcher()?, mode)?;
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
				"Se conserva {}. Integra la salida de {} si hace falta.",
				path.display(),
				mode.hint(format)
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
		if let Some(client) = &self.client {
			let servers = match (&self.profile, self.with_agent) {
				(Profile::None, true) => Servers::Local,
				(_, true) => Servers::Both,
				(_, false) => Servers::Studio,
			};
			write(&root, client, &servers)?;
			if self.with_agent {
				writeln!(
					io::stdout(),
					"MCP de Lunarc · solo lectura · revisa el catálogo con lunarc agent --list."
				)?;
			}
		}
		if matches!(self.profile, Profile::None) {
			// Never inherit an old SSH destination when reusing a project path.
			if !super::profile::location(&root).is_ok_and(|path| path.exists()) {
				return Ok(());
			}
			self.profile.save(&root)?;
			writeln!(
				io::stdout(),
				"MCP de Studio desactivado. Puedes quitar la entrada roblox-studio de tu cliente."
			)?;
			return Ok(());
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
