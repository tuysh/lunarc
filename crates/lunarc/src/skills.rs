//! Optional, inspectable Agent Skills. Only project-local Markdown is installed.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use tempfile::NamedTempFile;

use crate::manifest::ProjectDir;
use crate::{Result, prompt};

#[derive(Serialize)]
struct Skill {
	name: &'static str,
	#[serde(skip)]
	text: &'static str,
	description: &'static str,
}

const CATALOG: &[Skill] = &[
	Skill {
		name: "lunarc-dev",
		text: include_str!("../templates/skills/lunarc-dev/SKILL.md"),
		description: "Luau, TypeScript, Rojo, depuración y pruebas locales",
	},
	Skill {
		name: "lunarc-studio",
		text: include_str!("../templates/skills/lunarc-studio/SKILL.md"),
		description: "Conexión MCP, permisos de Studio y subidas con Open Cloud",
	},
	Skill {
		name: "lunarc-modeling",
		text: include_str!("../templates/skills/lunarc-modeling/SKILL.md"),
		description: "Modelado en Blender, mallas y exportación FBX o GLB",
	},
];

fn find(name: &str) -> Result<&'static Skill> {
	CATALOG
		.iter()
		.find(|item| item.name == name)
		.ok_or_else(|| "Skill desconocida. Consulta lunarc skills list.".into())
}

#[derive(Debug, usage_rs::Args)]
pub struct Skills {
	#[usage(subcommand)]
	command: Action,
}

#[derive(Debug, usage_rs::Subcommands)]
enum Action {
	/// Enumera las guías incluidas en Lunarc.
	List(List),
	/// Lee una guía completa sin instalarla.
	Show(Show),
	/// Revisa las copias instaladas en este proyecto.
	Status(Selection),
	/// Crea solo las guías que faltan, sin sobrescribir cambios.
	Install(Install),
}

#[derive(Debug, usage_rs::Args)]
struct List {
	#[usage(long)]
	json: bool,
}

#[derive(Debug, usage_rs::Args)]
struct Show {
	/// Nombre de la guía incluida en Lunarc.
	#[usage(arg, choices("lunarc-dev", "lunarc-studio", "lunarc-modeling"))]
	name: String,
}

#[derive(Debug, usage_rs::Args)]
struct Selection {
	#[usage(flatten)]
	project: ProjectDir,
	/// Cliente de destino en el proyecto.
	#[usage(long, choices("codex", "claude", "vscode", "cursor"), default = "codex")]
	client: String,
	/// Solo una de las guías del catálogo.
	#[usage(long, choices("lunarc-dev", "lunarc-studio", "lunarc-modeling"))]
	only: Option<String>,
	#[usage(long)]
	json: bool,
}

#[derive(Debug, usage_rs::Args)]
struct Install {
	#[usage(flatten)]
	selection: Selection,
	/// Revisa los archivos previstos sin escribir nada.
	#[usage(long)]
	dry_run: bool,
}

impl Skills {
	pub fn run(self) -> Result<u8> {
		match self.command {
			Action::List(list) if list.json => writeln!(io::stdout(), "{}", serde_json::to_string(CATALOG)?)?,
			Action::List(_) => {
				for skill in CATALOG {
					writeln!(io::stdout(), "{} · {}", skill.name, skill.description)?;
				}
			}
			Action::Show(show) => write!(io::stdout(), "{}", find(&show.name)?.text)?,
			Action::Status(selection) => return selection.run(false, false),
			Action::Install(install) => return install.selection.run(true, install.dry_run),
		}
		Ok(0)
	}
}

impl Selection {
	fn run(&self, install: bool, preview: bool) -> Result<u8> {
		let root = self.project.root()?;
		let mut plan = Plan::inspect(&root, &self.client, self.only.as_deref())?;
		let blocked = plan.blocked().is_some();
		if install && !preview && !blocked {
			plan.write()?;
		}
		if self.json {
			writeln!(
				io::stdout(),
				"{}",
				serde_json::json!({
					"client": self.client, "skills": plan.entries, "dryRun": preview, "blocked": blocked
				})
			)?;
		} else {
			plan.print(&mut io::stdout(), preview)?;
			if blocked && install {
				writeln!(
					io::stderr(),
					"No se instaló ninguna guía. Revisa las rutas y compara con lunarc skills show NOMBRE."
				)?;
			}
		}
		Ok(u8::from(
			blocked || (!install && plan.entries.iter().any(|entry| entry.state == State::Missing)),
		))
	}
}

/// The wizard never enables skills implicitly, even with --yes or --client.
#[derive(Debug, usage_rs::Args)]
pub struct Options {
	/// Añade las tres skills de Lunarc en este proyecto.
	#[usage(long, conflicts = "--no-skills")]
	skills: bool,
	/// Omite la pregunta sobre skills.
	#[usage(long)]
	no_skills: bool,
	/// Instala las guías para este cliente, incluso sin MCP.
	#[usage(long, choices("codex", "claude", "vscode", "cursor"), conflicts = "--no-skills")]
	skills_client: Option<String>,
}

impl Options {
	pub fn choose(self, root: &Path, interactive: bool, mcp: Option<&str>) -> Result<Plan> {
		let explicit = self.skills || self.skills_client.is_some();
		let client = self.skills_client.as_deref().or(mcp);
		if !explicit {
			if self.no_skills || !interactive {
				return Ok(Plan::default());
			}
			let target = client.map_or(String::new(), |name| format!(" para {name}"));
			if !prompt::opt_in(&format!(
				"¿Añadir skills de desarrollo, Studio y modelado{target} en este proyecto?"
			))? {
				return Ok(Plan::default());
			}
		}
		let client = match client {
			Some(client) => client,
			None if interactive => prompt::select(
				"¿Dónde se instalarán las skills?",
				&[
					("codex", "Codex · .agents/skills"),
					("claude", "Claude Code · .claude/skills"),
					("vscode", "VS Code · .github/skills"),
					("cursor", "Cursor · .cursor/skills"),
				],
			)?,
			None => "codex",
		};
		let plan = Plan::inspect(root, client, None)?;
		if let Some(path) = plan.blocked() {
			return Err(format!(
				"Se conserva {}. Revisa lunarc skills show o continúa con --no-skills.",
				path.display()
			)
			.into());
		}
		Ok(plan)
	}
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum State {
	Missing,
	Current,
	Custom,
	Blocked,
	Installed,
}

#[derive(Serialize)]
struct Entry {
	name: &'static str,
	path: PathBuf,
	state: State,
	#[serde(skip)]
	text: &'static str,
}

#[derive(Default)]
pub struct Plan {
	root: PathBuf,
	entries: Vec<Entry>,
}

impl Plan {
	fn inspect(root: &Path, client: &str, only: Option<&str>) -> Result<Self> {
		let folder = match client {
			"codex" => ".agents",
			"claude" => ".claude",
			"vscode" => ".github",
			"cursor" => ".cursor",
			_ => return Err("Cliente de skills desconocido.".into()),
		};
		let mut entries = Vec::new();
		for skill in CATALOG {
			if only.is_some_and(|name| name != skill.name) {
				continue;
			}
			let path = Path::new(folder).join("skills").join(skill.name).join("SKILL.md");
			let state = inspect(root, &path, skill.text)?;
			entries.push(Entry {
				name: skill.name,
				path,
				state,
				text: skill.text,
			});
		}
		Ok(Self {
			root: root.to_owned(),
			entries,
		})
	}

	fn blocked(&self) -> Option<&Path> {
		self.entries
			.iter()
			.find(|entry| matches!(entry.state, State::Blocked | State::Custom))
			.map(|e| e.path.as_path())
	}

	fn write(&mut self) -> Result<()> {
		for entry in &mut self.entries {
			if entry.state != State::Missing {
				continue;
			}
			let file = self.root.join(&entry.path);
			if inspect(&self.root, &entry.path, entry.text)? != State::Missing {
				return Err(format!("Cambió {} durante la instalación.", file.display()).into());
			}
			let parent = file.parent().ok_or("Falta la carpeta de la skill.")?;
			fs::create_dir_all(parent)?;
			let mut tmp = NamedTempFile::new_in(parent)?;
			tmp.write_all(entry.text.as_bytes())?;
			tmp.persist_noclobber(file)?;
			entry.state = State::Installed;
		}
		Ok(())
	}

	fn print(&self, out: &mut impl Write, preview: bool) -> Result<()> {
		for entry in &self.entries {
			let label = match entry.state {
				State::Missing if preview => "Se crearía",
				State::Missing => "Falta",
				State::Current => "Sin cambios",
				State::Custom => "Contenido distinto, se conserva",
				State::Blocked => "Enlace o ruta incompatible",
				State::Installed => "Instalada",
			};
			writeln!(out, "{label} · {}", entry.path.display())?;
		}
		Ok(())
	}

	pub fn apply(mut self, preview: bool) -> Result<()> {
		if preview {
			self.print(&mut io::stderr(), true)
		} else {
			self.write()?;
			self.print(&mut io::stdout(), false)
		}
	}
}

/// Inspect each component beneath the selected project without reading through links.
fn inspect(root: &Path, relative: &Path, text: &str) -> Result<State> {
	let mut path = root.to_owned();
	let mut parts = relative.iter().peekable();
	while let Some(part) = parts.next() {
		path.push(part);
		let meta = match fs::symlink_metadata(&path) {
			Ok(meta) => meta,
			Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(State::Missing),
			Err(error) => return Err(error.into()),
		};
		if parts.peek().is_none() && meta.is_file() {
			return Ok(
				if meta.len() == text.len() as u64 && fs::read(path)? == text.as_bytes() {
					State::Current
				} else {
					State::Custom
				},
			);
		}
		if !meta.is_dir() {
			return Ok(State::Blocked);
		}
	}
	Ok(State::Blocked)
}
