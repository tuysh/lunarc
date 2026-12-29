//! Configure the built-in Roblox Studio MCP server and connect over stdio.

mod assets;
pub mod audit;
pub mod client;
pub mod open;
pub mod paths;
mod plugin;
mod probe;
pub mod profile;
pub mod scene;
pub mod transport;

use std::env;
use std::io::{self, Write};
use std::path::Path;

use profile::Profile;
use serde_json::json;

use crate::manifest::{self, ProjectDir as Project};
use crate::prompt::Interaction;
use crate::{Result, selection, sha256};

pub use profile::Options;

#[derive(Debug, usage_rs::Args)]
pub struct Studio {
	#[usage(subcommand)]
	command: StudioAction,
}

#[derive(Debug, usage_rs::Subcommands)]
enum StudioAction {
	/// Abre un lugar ya empaquetado en una instalación local de Studio.
	Open(open::Open),
	/// Localiza el plugin de Rojo e instálalo solo en la carpeta que elijas.
	Plugin(plugin::Plugin),
}

impl Studio {
	pub fn execute(self) -> Result<u8> {
		match self.command {
			StudioAction::Open(open) => open.run(),
			StudioAction::Plugin(plugin) => plugin.run(),
		}
	}
}

#[derive(Debug, usage_rs::Args)]
pub struct Mcp {
	#[usage(subcommand)]
	command: Action,
}

#[derive(Debug, usage_rs::Subcommands)]
enum Action {
	/// Elige o cambia la conexión con Studio.
	Setup(Configure),
	/// Comprueba la configuración y los ejecutables locales sin iniciar Studio.
	Status(Status),
	/// Revisa y, con --apply, actualiza las rutas de un cliente creado por Lunarc.
	Repair(audit::Repair),
	/// Inicia una conexión y enumera herramientas sin ejecutarlas.
	Test(probe::Test),
	/// Enumera ventanas, nombres e identificadores de Studio.
	Studios(assets::Connection),
	/// Revisa un modelo o autoriza una única subida permanente con --apply.
	Upload(assets::Upload),
	/// Consulta una operación de subida sin enviar otro archivo.
	Operation(assets::Operation),
	/// Imprime la entrada de configuración para un cliente MCP.
	Config(Client),
	/// Inicia el transporte MCP por entrada y salida estándar.
	Run(Project),
}

#[derive(Debug, usage_rs::Args)]
struct Configure {
	#[usage(flatten)]
	project: Project,
	#[usage(flatten)]
	options: Options,
	#[usage(flatten)]
	skills: crate::skills::Options,
	#[usage(flatten)]
	interaction: Interaction,
}

#[derive(Debug, usage_rs::Args)]
struct Client {
	#[usage(flatten)]
	project: Project,
	/// Formato de configuración local.
	#[usage(
		long,
		choices("json", "codex", "claude", "vscode", "cursor", "zed"),
		default = "json"
	)]
	format: String,
}

#[derive(Debug, usage_rs::Args)]
struct Status {
	#[usage(flatten)]
	project: Project,
	/// Imprime el resultado para herramientas de desarrollo.
	#[usage(long)]
	json: bool,
	/// Falla también si hay rutas desactualizadas o no se pudo revisar un cliente.
	#[usage(long)]
	check_clients: bool,
}

impl Mcp {
	pub fn execute(self) -> Result<u8> {
		match self.command {
			Action::Setup(setup) => {
				let root = setup.project.root()?;
				let interactive = setup.interaction.enabled();
				let studio = setup.options.choose(interactive, true)?;
				let skills = setup.skills.choose(&root, interactive, studio.client.as_deref())?;
				studio.offer_agent(interactive)?.apply(&root)?;
				skills.apply(false)?;
			}
			Action::Status(options) => return status(&options.project.root()?, &options),
			Action::Repair(repair) => repair.run()?,
			Action::Test(test) => return test.run(),
			Action::Studios(connection) => return connection.studios(),
			Action::Upload(upload) => return upload.run(),
			Action::Operation(operation) => return operation.run(),
			Action::Config(client) => {
				let root = client.project.root()?;
				write!(io::stdout(), "{}", client::config(&root, &client.format)?)?;
			}
			Action::Run(project) => return transport::exec(Profile::load(&project.root()?)?.command()?),
		}
		Ok(0)
	}
}

fn status(root: &Path, options: &Status) -> Result<u8> {
	let profile = Profile::load(root)?;
	let enabled = !matches!(profile, Profile::None);
	let path = profile::location(root)?;
	let (ready, detail) = if enabled {
		match profile.command() {
			Ok(command) => (
				true,
				format!(
					"Ejecutable disponible: {}. Prueba la conexión con lunarc mcp test.",
					command.get_program().to_string_lossy()
				),
			),
			Err(err) => (false, err.to_string()),
		}
	} else {
		(
			false,
			"Sin MCP de Studio. Para activarlo usa lunarc mcp setup.".to_owned(),
		)
	};
	let clients = audit::inspect(root, enabled)?;
	let issues = clients.iter().any(audit::Entry::issue);
	if options.json {
		writeln!(
			io::stdout(),
			"{}",
			json!({
				"provider": profile.name(), "enabled": enabled, "ready": ready, "message": detail,
				"clients": clients,
			})
		)?;
	} else {
		writeln!(io::stdout(), "MCP · {}\n{detail}", profile.name())?;
		if path.exists() {
			writeln!(io::stdout(), "Configuración local · {}", path.display())?;
		}
		for client in clients {
			writeln!(io::stdout(), "{}", client.message())?;
		}
	}
	Ok(u8::from((enabled && !ready) || (options.check_clients && issues)))
}

#[derive(Debug, usage_rs::Args)]
pub struct Tunnel {
	#[usage(flatten)]
	project: Project,
	/// Un mapa concreto. Por defecto reenvía todos.
	#[usage(long, complete = crate::shell::places)]
	place: Option<String>,
	/// Mismo puerto temporal que se indicó a dev o serve.
	#[usage(long, requires = "--place")]
	port: Option<u16>,
	#[usage(flatten)]
	target: Target,
}

#[derive(Debug, usage_rs::Args)]
pub struct Target {
	/// Alias SSH o usuario@equipo para esta sesión, incluso sin MCP.
	#[usage(long)]
	host: Option<String>,
	/// Puerto SSH para el equipo indicado con --host.
	#[usage(long, requires = "--host")]
	ssh_port: Option<u16>,
}

impl Target {
	pub const fn is_explicit(&self) -> bool {
		self.host.is_some()
	}

	pub fn profile(self, root: &Path) -> Result<Profile> {
		match self.host {
			Some(host) => Profile::ssh_target(host, self.ssh_port),
			None => Profile::load(root),
		}
	}
}

impl Tunnel {
	pub fn execute(self) -> Result<u8> {
		let root = self.project.root()?;
		env::set_current_dir(&root)?;
		let profile = self.target.profile(&root)?;
		let config = manifest::Config::load()?;
		let mut args = Vec::from_iter(self.place);
		if let Some(port) = self.port {
			args.push(port.to_string());
		}
		let (places, port) = selection(&config, &args, true)?;
		if places.is_empty() {
			return Err("No hay mapas en [rojo].".into());
		}
		let ports: Vec<_> = places.iter().map(|p| port.unwrap_or(p.port)).collect();
		let command = profile.tunnel(&ports)?;
		for (place, local) in places.iter().zip(ports) {
			if crate::rojo::identify(&config, place, local)?.is_none() {
				return Err(format!(
					"No hay Rojo en 127.0.0.1:{local}. Inicia lunarc dev {} {local}.",
					place.alias
				)
				.into());
			}
			writeln!(
				io::stderr(),
				"Rojo · {} · puerto remoto 127.0.0.1:{local} → Linux 127.0.0.1:{local}",
				place.alias
			)?;
		}
		transport::exec(command)
	}
}
