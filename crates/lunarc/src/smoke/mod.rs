//! Opt-in Play Solo probes. Only Studio runs the game. The local checker
//! requires a complete server transcript for one particular instrumented build.

mod evidence;
mod prepare;
mod xml;

use std::env;
use std::io::{self, Write as _};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::cloud::local;
use crate::manifest::{self, Config};
use crate::studio::open::Launcher;
use crate::{Result, sha256, sourcemap};

const LIMIT: u64 = 100 * 1024 * 1024;
const OBSERVER: &str = include_str!("observer.luau");
const SCHEMA: &str = "lunarc-smoke-1";

#[derive(Debug, usage_rs::Args)]
pub struct Smoke {
	#[usage(subcommand)]
	command: Action,
}

#[derive(Debug, usage_rs::Subcommands)]
enum Action {
	/// Crea una copia instrumentada de un lugar ya empaquetado, sin publicarla.
	Prepare(Prepare),
	/// Exige pruebas del servidor y del cliente del mismo Play. Sin ejecutar el juego.
	Check(Check),
}

#[derive(Debug, usage_rs::Args)]
struct Prepare {
	/// Carpeta nueva desde la raíz del proyecto. Conserva el original.
	#[usage(long, short = 'o', value_name = "CARPETA", value_hint = usage_rs::ValueHint::DirPath)]
	out: PathBuf,
	/// Mapa de Rojo ya empaquetado. Obligatorio si hay varios.
	#[usage(long, value_name = "MAPA", complete = crate::shell::places)]
	place: Option<String>,
	/// Ruta única esperada en el servidor, por ejemplo Workspace/Faro/Linterna.
	#[usage(long, value_name = "RUTA")]
	expect_server: Option<String>,
	/// Ruta única esperada en el cliente, por ejemplo PlayerGui/HUD/Contador.
	#[usage(long, value_name = "RUTA")]
	expect_client: Option<String>,
	/// Segundos de observación tras conectar el cliente, de 1 a 30.
	#[usage(long, default = "5")]
	seconds: u8,
	/// Abre la copia en Studio local. Inicia Play desde Studio o su MCP.
	#[usage(long)]
	open: bool,
	/// Lanzador local. Si se omite usa el perfil de Studio.
	#[usage(long, value_enum, requires = "--open")]
	launcher: Option<Launcher>,
	/// Imprime el resultado en JSON.
	#[usage(long)]
	json: bool,
}

#[derive(Debug, usage_rs::Args)]
struct Check {
	/// Carpeta generada por smoke prepare, desde la raíz del proyecto.
	#[usage(arg, value_name = "CARPETA", value_hint = usage_rs::ValueHint::DirPath)]
	folder: PathBuf,
	/// Registro de Studio o - para entrada estándar. Por defecto se busca el más reciente.
	#[usage(long, value_name = "REGISTRO", value_hint = usage_rs::ValueHint::FilePath)]
	file: Option<PathBuf>,
	/// Limita la detección de registros a este lanzador.
	#[usage(long, value_enum, conflicts = "--file")]
	launcher: Option<Launcher>,
	/// Espera hasta 180 segundos a que el registro contenga el resultado.
	#[usage(long, default = "0")]
	wait: u64,
	/// Exige una sesión posterior a la que devolvió este nextCursor.
	#[usage(long, value_name = "CURSOR")]
	cursor: Option<String>,
	/// Imprime el resultado en JSON.
	#[usage(long)]
	json: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Settings {
	schema: String,
	nonce: String,
	place: String,
	source_sha256: String,
	seconds: u8,
	server: String,
	client: String,
	xml: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Trial {
	id: String,
	settings: Settings,
	copy_sha256: String,
}

impl Settings {
	fn key(&self) -> Result<String> {
		// Bind the paths and the instrumentation version, not just the place bytes.
		Ok(sha256(&serde_json::to_vec(&(self, OBSERVER, include_str!("instrument.luau")))?)?[..32].to_owned())
	}

	const fn name(&self) -> &'static str {
		if self.xml { "Play.rbxlx" } else { "Play.rbxl" }
	}
}

impl Trial {
	fn load(config: &Config, folder: &Path) -> Result<Self> {
		let bytes = local::read(&folder.join("smoke.json"), 16 * 1024)
			.map_err(|_| "Falta smoke.json. Indica la carpeta relativa que creó lunarc smoke prepare.")?;
		let trial: Self = serde_json::from_slice(&bytes).map_err(|_| "El informe de preparación no es válido.")?;
		let settings = &trial.settings;
		if settings.schema != SCHEMA || trial.id != settings.key()? {
			return Err("Cambió la prueba de arranque o su versión. Prepara otra copia.".into());
		}
		let place = sourcemap::single(config, Some(&settings.place))?;
		if sha256(&local::read(&place.output, LIMIT)?)? != settings.source_sha256 {
			return Err("El lugar empaquetado ha cambiado. Prepara otra copia con lunarc smoke prepare.".into());
		}
		if sha256(&local::read(&folder.join(settings.name()), LIMIT)?)? != trial.copy_sha256 {
			return Err("Cambió la copia de Play. Prepara otra prueba sin editar los archivos.".into());
		}
		Ok(trial)
	}
}

/// An agent may review a specific trial, never pick a different receipt or place.
pub struct Binding {
	pub folder: PathBuf,
	pub place: String,
	id: String,
	copy_sha256: String,
}

impl Binding {
	pub fn bind(config: &Config, folder: PathBuf) -> Result<Self> {
		if folder
			.components()
			.any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
		{
			return Err("Indica --smoke con la carpeta relativa desde la raíz del proyecto.".into());
		}
		let trial = Trial::load(config, &folder)?;
		if trial.settings.place.len() > 128 {
			return Err("El alias de la prueba supera el límite del catálogo de mapas del MCP.".into());
		}
		Ok(Self {
			folder,
			place: trial.settings.place,
			id: trial.id,
			copy_sha256: trial.copy_sha256,
		})
	}

	pub fn review(&self, config: &Config, log: &Path, cursor: Option<&str>) -> Result<Value> {
		let trial = Trial::load(config, &self.folder)?;
		if trial.id != self.id || trial.copy_sha256 != self.copy_sha256 {
			return Err("Se sustituyó la prueba autorizada.".into());
		}
		evidence::review(&trial, log, cursor)
	}
}

impl Smoke {
	pub fn run(self) -> Result<u8> {
		let json = match &self.command {
			Action::Prepare(args) => args.json,
			Action::Check(args) => args.json,
		};
		match self.execute() {
			Ok((status, data)) => {
				if json {
					writeln!(io::stdout(), "{data}")?;
				} else {
					if let Some(file) = data["file"].as_str() {
						writeln!(io::stdout(), "Copia de Play · {}", file.escape_debug())?;
					}
					if let (Some(server), Some(client)) = (data["server"].as_str(), data["client"].as_str()) {
						writeln!(io::stdout(), "Servidor · {server} · Cliente · {client}")?;
					}
					writeln!(io::stdout(), "{}", data["hint"].as_str().unwrap_or_default())?;
				}
				Ok(status)
			}
			Err(err) if json => {
				let data = json!({"kind":"smoke","state":"invalid","phase":"invalid","ok":false,"passed":false,"error":err.to_string()});
				writeln!(io::stdout(), "{data}")?;
				Ok(2)
			}
			Err(err) => Err(err),
		}
	}

	fn execute(self) -> Result<(u8, Value)> {
		let root = manifest::discover()?.ok_or("Falta lunarc.toml. Ejecuta smoke desde un proyecto.")?;
		let cwd = env::current_dir()?;
		env::set_current_dir(&root)?;
		let config = Config::load()?;
		match self.command {
			Action::Prepare(args) => args.prepare(&root, &config).map(|data| (0, data)),
			Action::Check(args) => args.check(&cwd, &config),
		}
	}
}
