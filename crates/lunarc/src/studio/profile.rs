//! Keep machine-specific Studio settings out of the checkout, including untrusted clones.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::Result;
use crate::prompt;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, usage_rs::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Vinegar {
	#[default]
	Auto,
	Native,
	Flatpak,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, usage_rs::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum System {
	#[default]
	Windows,
	Macos,
	Vinegar,
	Tuxblox,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(tag = "provider", rename_all = "lowercase", deny_unknown_fields)]
pub enum Profile {
	#[default]
	None,
	Vinegar {
		#[serde(default)]
		installation: Vinegar,
	},
	Tuxblox {
		gateway: Option<PathBuf>,
	},
	Remote {
		host: String,
		#[serde(default)]
		system: System,
		port: Option<u16>,
	},
}

#[derive(Debug, Default, usage_rs::Args)]
pub struct Options {
	/// Conexión con el MCP de Studio. No se inicia durante la creación.
	#[usage(long, choices("none", "vinegar", "tuxblox", "remote"))]
	mcp: Option<String>,
	/// Instalación de Vinegar. Por defecto se detecta automáticamente.
	#[usage(long, value_enum)]
	vinegar: Option<Vinegar>,
	/// Ruta absoluta copiada de `TuxBlox`, Settings → Advanced → Copy MCP Gateway Location.
	#[usage(long)]
	gateway: Option<PathBuf>,
	/// Alias SSH o usuario@equipo. Configura las claves en OpenSSH.
	#[usage(long, alias = "ssh-host")]
	host: Option<String>,
	/// Puerto SSH del equipo remoto.
	#[usage(long)]
	ssh_port: Option<u16>,
	/// Sistema del equipo con Studio (Windows por defecto).
	#[usage(long, value_enum)]
	remote_os: Option<System>,
	/// Crea la configuración de este cliente en el proyecto si el archivo no existe.
	#[usage(long, choices("codex", "claude", "vscode", "cursor"))]
	client: Option<String>,
	/// Añade el MCP local de Lunarc de solo lectura a --client, con o sin Studio.
	#[usage(long)]
	with_agent: bool,
}

pub struct Setup {
	pub profile: Profile,
	pub client: Option<String>,
	pub with_agent: bool,
}

const CLIENTS: [(&str, &str); 4] = [
	("codex", "Codex · .codex/config.toml"),
	("claude", "Claude Code · .mcp.json"),
	("vscode", "VS Code · .vscode/mcp.json"),
	("cursor", "Cursor · .cursor/mcp.json"),
];

impl Setup {
	/// Keep this question last so piped answers for skills never grant MCP access.
	pub fn offer_agent(mut self, interactive: bool) -> Result<Self> {
		if interactive && !self.with_agent && (self.client.is_some() || matches!(self.profile, Profile::None)) {
			let target = self
				.client
				.as_ref()
				.map_or(String::new(), |name| format!(" para {name}"));
			self.with_agent = prompt::optional_confirm(&format!(
				"¿Añadir el MCP local de Lunarc{target}? Permite consultar el proyecto y revisar planes sin publicar"
			))?;
			if self.with_agent && self.client.is_none() {
				self.client = Some(prompt::select("¿Para qué cliente de IA?", &CLIENTS)?.to_owned());
			}
		}
		Ok(self)
	}
}

impl Options {
	fn select_provider(&self) -> Result<&'static str> {
		// Constructing the commands checks the local installation only. Keep the
		// explicit opt-in and the same default even if all providers are present.
		let vinegar = Profile::Vinegar {
			installation: self.vinegar.unwrap_or_default(),
		};
		let tuxblox = Profile::Tuxblox {
			gateway: self.gateway.clone(),
		};
		let vinegar = if vinegar.command().is_ok() {
			"Vinegar · lanzador y StudioMCP.exe detectados"
		} else {
			"Vinegar, nativo o Flatpak · sin detectar"
		};
		let tuxblox = if tuxblox.command().is_ok() {
			"TuxBlox · studio-mcp detectado"
		} else {
			"TuxBlox · sin detectar"
		};
		let remote = if super::transport::find("ssh").is_some() {
			"En otro equipo por SSH · cliente local detectado"
		} else {
			"En otro equipo por SSH · falta el cliente local"
		};
		writeln!(
			io::stderr(),
			"\n  MCP permite que un cliente de IA lea y modifique el lugar abierto."
		)?;
		prompt::select(
			"¿Quieres usar el MCP de Roblox Studio?",
			&[
				("none", "Sin conexión con Studio"),
				("vinegar", vinegar),
				("tuxblox", tuxblox),
				("remote", remote),
			],
		)
	}

	pub fn choose(self, interactive: bool, standalone: bool) -> Result<Setup> {
		let method = match self.mcp.as_deref() {
			Some(method) => method,
			None if interactive => self.select_provider()?,
			None if standalone => return Err("Indica --mcp none, vinegar, tuxblox o remote.".into()),
			None => "none",
		};
		if method != "remote" && (self.host.is_some() || self.ssh_port.is_some() || self.remote_os.is_some()) {
			return Err("--host, --ssh-port y --remote-os requieren --mcp remote.".into());
		}
		if method != "vinegar" && self.vinegar.is_some() {
			return Err("--vinegar requiere --mcp vinegar.".into());
		}
		if method != "tuxblox" && self.gateway.is_some() {
			return Err("--gateway requiere --mcp tuxblox.".into());
		}
		let profile = match method {
			"none" if self.client.is_some() && !self.with_agent => {
				return Err("Elige una conexión MCP o --with-agent antes de indicar --client.".into());
			}
			"none" => Profile::None,
			"vinegar" => Profile::Vinegar {
				installation: self.vinegar.unwrap_or_default(),
			},
			"tuxblox" => Profile::Tuxblox { gateway: self.gateway },
			"remote" => remote(self.host, self.remote_os, self.ssh_port, interactive)?,
			_ => return Err("Conexión MCP desconocida.".into()),
		};
		profile.validate()?;
		let client = if self.with_agent && self.client.is_none() {
			if !interactive {
				return Err("Indica --client codex, claude, vscode o cursor para usar --with-agent.".into());
			}
			Some(prompt::select("¿Para qué cliente de IA?", &CLIENTS)?.to_owned())
		} else if interactive && self.client.is_none() && !matches!(profile, Profile::None) {
			let mut clients = vec![("manual", "Solo mostrar los pasos")];
			clients.extend(CLIENTS);
			let selected = prompt::select("¿Crear un archivo para tu cliente MCP?", &clients)?;
			(selected != "manual").then(|| selected.to_owned())
		} else {
			self.client
		};
		Ok(Setup {
			profile,
			client,
			with_agent: self.with_agent,
		})
	}
}

fn remote(host: Option<String>, os: Option<System>, port: Option<u16>, interactive: bool) -> Result<Profile> {
	let host = match host {
		Some(host) => host,
		None if interactive => prompt::ask("Destino SSH (usuario@equipo o alias)", None)?,
		None => return Err("Especifica --host usuario@equipo o un alias de ~/.ssh/config.".into()),
	};
	let system = match os {
		Some(os) => os,
		None if interactive => match prompt::select(
			"¿Dónde se ejecuta Studio?",
			&[
				("windows", "Windows"),
				("macos", "macOS"),
				("vinegar", "Linux con Vinegar nativo"),
				("tuxblox", "Linux con TuxBlox"),
			],
		)? {
			"macos" => System::Macos,
			"vinegar" => System::Vinegar,
			"tuxblox" => System::Tuxblox,
			_ => System::Windows,
		},
		None => System::Windows,
	};
	Ok(Profile::Remote { host, system, port })
}

pub fn home() -> Result<PathBuf> {
	env::var_os("HOME")
		.map(PathBuf::from)
		.filter(|p| p.is_absolute())
		.ok_or_else(|| "Falta una ruta absoluta en HOME.".into())
}

pub fn xdg(variable: &str, fallback: &str) -> Result<PathBuf> {
	env::var_os(variable)
		.map(PathBuf::from)
		.filter(|p| p.is_absolute())
		.map_or_else(|| Ok(home()?.join(fallback)), Ok)
}

// A canonical path gives symlinked worktrees one profile without exposing the
// project path or the SSH destination in a filename.
pub fn location(root: &Path) -> Result<PathBuf> {
	let id = super::sha256(root.canonicalize()?.as_os_str().as_encoded_bytes())?;
	Ok(xdg("XDG_CONFIG_HOME", ".config")?
		.join("lunarc/studio")
		.join(format!("{id}.toml")))
}

fn valid_ssh_part(part: &str) -> bool {
	!part.is_empty()
		&& !part.starts_with('-')
		&& part.chars().all(|ch| ch.is_ascii_alphanumeric() || "._-".contains(ch))
}

fn valid_host(host: &str) -> bool {
	let (user, name) = host
		.split_once('@')
		.map_or((None, host), |(user, host)| (Some(user), host));
	user.is_none_or(valid_ssh_part) && (valid_ssh_part(name) || name.parse::<std::net::Ipv6Addr>().is_ok())
}

impl Profile {
	pub fn ssh_target(host: String, port: Option<u16>) -> Result<Self> {
		let profile = Self::Remote {
			host,
			port,
			system: System::default(),
		};
		profile.validate()?;
		Ok(profile)
	}

	pub const fn name(&self) -> &'static str {
		match self {
			Self::None => "none",
			Self::Tuxblox { .. } => "tuxblox",
			Self::Vinegar { .. } => "vinegar",
			Self::Remote { .. } => "remote",
		}
	}

	fn validate(&self) -> Result<()> {
		match self {
			Self::Remote { host, port, .. } => {
				if !valid_host(host) {
					return Err(
						"Destino SSH inválido. Usa usuario@equipo o un alias, sin opciones ni contraseña.".into(),
					);
				}
				if *port == Some(0) {
					return Err("El puerto SSH debe estar entre 1 y 65535.".into());
				}
			}
			Self::Tuxblox { gateway: Some(path) } if !path.is_absolute() => {
				return Err("--gateway debe indicar la ruta absoluta del ejecutable studio-mcp.".into());
			}
			_ => {}
		}
		Ok(())
	}

	pub fn load(root: &Path) -> Result<Self> {
		let path = location(root)?;
		let text = match fs::read_to_string(&path) {
			Ok(text) => text,
			Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Self::None),
			Err(err) => return Err(format!("{}: {err}", path.display()).into()),
		};
		let profile: Self = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
		profile.validate()?;
		Ok(profile)
	}

	pub fn save(&self, root: &Path) -> Result<()> {
		self.validate()?;
		let path = location(root)?;
		let dir = path.parent().ok_or("No se pudo resolver la configuración de Studio.")?;
		fs::create_dir_all(dir)?;
		let mut file = NamedTempFile::new_in(dir)?;
		file.write_all(toml::to_string(self)?.as_bytes())?;
		file.persist(path)?;
		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use super::valid_host;

	#[test]
	fn ssh_destination_is_a_single_operand() {
		for name in ["estudio", "dev@pc.local", "pc-1", "user_1@192.168.1.2", "dev@::1"] {
			assert!(valid_host(name), "{name}");
		}
		for bad in [
			"",
			"-oProxyCommand=test",
			"alias -t",
			"a@b@c",
			"x;whoami",
			"x:22",
			"x@y\n",
			"@pc",
			"u@-p",
			"u:p@host",
		] {
			assert!(!valid_host(bad), "{bad}");
		}
	}
}
