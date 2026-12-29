//! Portable, opt-in editor files. Never merge or replace user settings.

mod lsp;
mod neovim;
mod status;
mod tasks;
mod vscode;
mod zed;

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

pub use lsp::Lsp;
use serde_json::Value;
use tempfile::NamedTempFile;
use usage_rs::spec::ValueEnum as _;

use crate::manifest::{Config, Language, Layout, ProjectDir};
use crate::{Result, prompt};

#[derive(Clone, Copy, Debug, usage_rs::ValueEnum)]
pub enum Kind {
	Vscode,
	Zed,
	#[usage(alias = "nvim")]
	Neovim,
}

#[derive(Debug, usage_rs::Args)]
pub struct Options {
	/// Genera tareas y ajustes solo para este proyecto.
	#[usage(long, value_enum, conflicts = "--no-editor")]
	editor: Option<Kind>,
	/// Omite la configuración del editor en el asistente.
	#[usage(long)]
	no_editor: bool,
}

impl Options {
	pub fn choose(self, interactive: bool) -> Result<Option<Kind>> {
		if !interactive || self.no_editor || self.editor.is_some() {
			return Ok(self.editor);
		}
		loop {
			let answer = prompt::optional("¿Preparar un editor para este juego? vscode, zed, neovim o no")?;
			match answer.to_lowercase().as_str() {
				"no" | "n" => return Ok(None),
				name => {
					if let Some(kind) = Kind::from_choice(name) {
						return Ok(Some(kind));
					}
					writeln!(io::stderr(), "  Escribe vscode, zed, neovim o no.")?;
				}
			}
		}
	}
}

#[derive(Debug, usage_rs::Args)]
pub struct Editor {
	/// Imprime un objeto JSON con todos los archivos propuestos sin escribirlos.
	#[usage(long, global)]
	print: bool,
	#[usage(subcommand)]
	action: Action,
}

#[derive(Debug, usage_rs::Subcommands)]
enum Action {
	/// Prepara tareas, ajustes y recomendaciones en .vscode/.
	Vscode(ProjectDir),
	/// Prepara tareas y ajustes en .zed/.
	Zed(ProjectDir),
	/// Prepara .nvim.lua para Neovim 0.11 o posterior.
	#[usage(alias = "nvim")]
	Neovim(ProjectDir),
	/// Compara los archivos, las herramientas y el mapa de Rojo sin iniciar el editor.
	Status(status::Status),
}

impl Editor {
	pub fn run(&self) -> Result<u8> {
		let (kind, project) = match &self.action {
			Action::Vscode(project) => (Kind::Vscode, project),
			Action::Zed(project) => (Kind::Zed, project),
			Action::Neovim(project) => (Kind::Neovim, project),
			Action::Status(status) => {
				if self.print {
					return Err("Usa lunarc editor status --json para obtener el diagnóstico.".into());
				}
				return status.run();
			}
		};
		env::set_current_dir(project.root()?)?;
		let config = Config::load()?;
		kind.configure(Path::new("."), config.project.language, &aliases(&config), self.print)?;
		Ok(0)
	}
}

pub fn aliases(config: &Config) -> Vec<(&str, bool)> {
	config
		.places
		.iter()
		.map(|place| {
			let inline = matches!(place.layout, Layout::Paths(_)) && config.project.source() != Path::new(".");
			(place.alias.as_str(), inline)
		})
		.collect()
}

type Files = BTreeMap<&'static str, Value>;

fn render(content: &Value) -> Result<Vec<u8>> {
	if let Value::String(script) = content {
		return Ok(script.as_bytes().to_vec());
	}
	let mut bytes = serde_json::to_vec_pretty(content)?;
	bytes.push(b'\n');
	Ok(bytes)
}

impl Kind {
	const fn name(self) -> &'static str {
		match self {
			Self::Vscode => "vscode",
			Self::Zed => "zed",
			Self::Neovim => "neovim",
		}
	}

	pub fn files(self, language: Language, aliases: &[(&str, bool)]) -> Files {
		let tasks = tasks::catalog(language, aliases);
		match self {
			Self::Vscode => vscode::files(language, !aliases.is_empty(), &tasks),
			Self::Zed => zed::files(language, aliases.len(), &tasks),
			Self::Neovim => neovim::files(language, aliases.len(), &tasks),
		}
	}

	pub fn check_dir(self, root: &Path) -> Result<()> {
		let name = match self {
			Self::Vscode => ".vscode",
			Self::Zed => ".zed",
			Self::Neovim => return Ok(()),
		};
		let path = root.join(name);
		if path.is_symlink() || (path.try_exists()? && !path.is_dir()) {
			return Err(format!(
				"Se necesita una carpeta normal en {name}. Usa lunarc editor {} --print.",
				self.name()
			)
			.into());
		}
		Ok(())
	}

	pub fn configure(self, root: &Path, language: Language, aliases: &[(&str, bool)], print: bool) -> Result<()> {
		let files = self.files(language, aliases);
		if print {
			writeln!(io::stdout(), "{}", serde_json::to_string_pretty(&files)?)?;
			return Ok(());
		}
		self.check_dir(root)?;
		for (name, content) in files {
			let path = root.join(name);
			let dir = path.parent().ok_or("Falta el directorio del editor.")?;
			fs::create_dir_all(dir)?;
			let mut tmp = NamedTempFile::new_in(dir)?;
			tmp.write_all(&render(&content)?)?;
			match tmp.persist_noclobber(&path) {
				Ok(_) => writeln!(io::stdout(), "Creado {}", path.display())?,
				Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {
					writeln!(
						io::stderr(),
						"Se conserva {}. Para ver la propuesta usa lunarc editor {} --print.",
						path.display(),
						self.name()
					)?;
				}
				Err(e) => return Err(e.into()),
			}
		}
		let hint = match self {
			Self::Vscode => "En VS Code, ejecuta «Tareas: Ejecutar tarea» y busca Lunarc.",
			Self::Zed => match language {
				Language::Luau => "Instala la extensión Luau de Zed. Revisa .zed y busca Lunarc en «task: spawn».",
				Language::Typescript => {
					"Revisa .zed y busca Lunarc en «task: spawn». El servidor adicional usa la extensión opcional editors/zed de Sloptor."
				}
			},
			Self::Neovim => {
				"En Neovim 0.11 o posterior, revisa .nvim.lua antes de ejecutar :source .nvim.lua y abre :Lunarc en un archivo del juego."
			}
		};
		writeln!(io::stdout(), "{hint} El comando lunarc debe estar en el PATH.")?;
		if language == Language::Luau && aliases.len() > 1 {
			writeln!(
				io::stdout(),
				"Elige un lugar con la tarea de mapa o con lunarc sourcemap --place MAPA --write."
			)?;
		}
		Ok(())
	}
}
