//! Optional, inspectable Agent Skills. Only project-local Markdown is installed.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use tempfile::NamedTempFile;
use usage_rs::spec::ValueEnum as _;

use crate::manifest::ProjectDir;
use crate::{Result, prompt};

mod catalog;

use catalog::{CATALOG, Pack, find};

pub fn search(topic: &str) -> Result<serde_json::Value> {
	let mut found = catalog::search(Pack::All, Some(topic))?;
	let total = found.len();
	found.truncate(4);
	Ok(serde_json::json!({"skills":found,"omitted":total-found.len()}))
}

pub fn guide(name: &str, reference: Option<&str>) -> Option<serde_json::Value> {
	let skill = find(name).ok()?;
	let more = references(name);
	let text = match reference {
		Some(id) => more.iter().find(|(key, _)| *key == id)?.1,
		None => skill.text,
	};
	let topics: Vec<_> = more.iter().map(|(key, _)| *key).collect();
	Some(serde_json::json!({"name":skill.name,"reference":reference,"references":topics,"text":text}))
}

/// Export a built-in guide and only its own references into a fresh kit.
pub fn export_builtin(root: &Path, name: &str) -> Result<()> {
	let skill = find(name)?;
	let folder = root.join(skill.name);
	std::fs::create_dir(&folder)?;
	std::fs::write(folder.join("SKILL.md"), skill.text)?;
	let more = references(skill.name);
	if !more.is_empty() {
		let refs = folder.join("references");
		std::fs::create_dir(&refs)?;
		for (key, text) in more {
			std::fs::write(refs.join(format!("{key}.md")), text)?;
		}
	}
	Ok(())
}

// Short entry points stay cheap to load. A client can open just one of the
// static Markdown references when it needs that part of the workflow.
fn references(name: &str) -> &'static [(&'static str, &'static str)] {
	if name == "lunarc-lighting" {
		&[
			(
				"luz",
				include_str!("../templates/skills/lunarc-lighting/references/luz.md"),
			),
			(
				"materiales",
				include_str!("../templates/skills/lunarc-lighting/references/materiales.md"),
			),
			(
				"pruebas",
				include_str!("../templates/skills/lunarc-lighting/references/pruebas.md"),
			),
		]
	} else if name == "lunarc-blender-map" {
		&[
			(
				"materiales",
				include_str!("../templates/skills/lunarc-blender-map/references/materiales.md"),
			),
			(
				"formas",
				include_str!("../templates/skills/lunarc-blender-map/references/formas.md"),
			),
			(
				"studio",
				include_str!("../templates/skills/lunarc-blender-map/references/studio.md"),
			),
		]
	} else {
		&[]
	}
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
	/// Busca por tema sin conectarse a Internet, por ejemplo «ahorrar tokens».
	Search(Search),
	/// Lee una guía completa sin instalarla.
	Show(Show),
	/// Revisa las copias instaladas en este proyecto.
	Status(Selection),
	/// Crea solo las guías que faltan, sin sobrescribir cambios.
	Install(Install),
}

#[derive(Debug, usage_rs::Args)]
struct Search {
	/// Una palabra o frase entre comillas.
	#[usage(arg, value_name = "TEMA")]
	query: String,
	#[usage(flatten)]
	options: List,
}

#[derive(Debug, usage_rs::Args)]
struct List {
	/// Filtra por grupo. La lista completa incluye todos los grupos.
	#[usage(long, value_enum)]
	pack: Option<Pack>,
	#[usage(long)]
	json: bool,
}

#[derive(Debug, usage_rs::Args)]
struct Show {
	/// Nombre de la guía incluida en Lunarc.
	#[usage(arg, complete = catalog::names)]
	name: String,
	/// Lee solo una referencia de la guía, por ejemplo materiales, formas o studio.
	#[usage(long, value_name = "TEMA")]
	reference: Option<String>,
}

#[derive(Debug, usage_rs::Args)]
struct Selection {
	#[usage(flatten)]
	project: ProjectDir,
	/// Cliente de destino en el proyecto.
	#[usage(long, choices("codex", "claude", "vscode", "cursor"), default = "codex")]
	client: String,
	/// Solo una de las guías del catálogo.
	#[usage(long, complete = catalog::names)]
	only: Option<String>,
	/// Grupo de guías. Sin selección se usa core.
	#[usage(long, value_enum, conflicts = "--only")]
	pack: Option<Pack>,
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
	/// Reemplaza solo copias intactas de versiones anteriores conocidas.
	#[usage(long)]
	update: bool,
}

impl Skills {
	pub fn run(self) -> Result<u8> {
		match self.command {
			Action::List(list) => catalog::list(list.pack.unwrap_or(Pack::All), None, list.json)?,
			Action::Search(search) => catalog::list(
				search.options.pack.unwrap_or(Pack::All),
				Some(&search.query),
				search.options.json,
			)?,
			Action::Show(show) => {
				let skill = find(&show.name)?;
				let text = if let Some(topic) = show.reference {
					references(skill.name)
						.iter()
						.find_map(|(name, text)| (*name == topic).then_some(*text))
						.ok_or("Referencia desconocida. Consulta las referencias de la guía con skills show NOMBRE.")?
				} else {
					skill.text
				};
				write!(io::stdout(), "{text}")?;
			}
			Action::Status(selection) => return selection.run(None),
			Action::Install(install) => return install.selection.run(Some(&install)),
		}
		Ok(0)
	}
}

impl Selection {
	fn run(&self, options: Option<&Install>) -> Result<u8> {
		let install = options.is_some();
		let preview = options.is_some_and(|option| option.dry_run);
		let update = options.is_some_and(|option| option.update);
		let root = self.project.root()?;
		let mut plan = Plan::inspect(&root, &self.client, self.pack.unwrap_or_default(), self.only.as_deref())?;
		let blocked = plan.blocked(update).is_some();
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
			blocked || (!install && plan.documents().any(|entry| entry.state == State::Missing)),
		))
	}
}

/// The wizard never enables skills implicitly, even with --yes or --client.
#[derive(Debug, usage_rs::Args)]
pub struct Options {
	/// Añade las tres guías básicas, salvo que elijas otro grupo.
	#[usage(long, conflicts = "--no-skills")]
	skills: bool,
	/// Omite la pregunta sobre skills.
	#[usage(long)]
	no_skills: bool,
	/// Instala las guías para este cliente, incluso sin MCP.
	#[usage(long, choices("codex", "claude", "vscode", "cursor"), conflicts = "--no-skills")]
	skills_client: Option<String>,
	/// Añade al proyecto solo el grupo de guías elegido.
	#[usage(long, value_enum, conflicts = "--no-skills")]
	skills_pack: Option<Pack>,
}

impl Options {
	pub fn choose(self, root: &Path, interactive: bool, mcp: Option<&str>) -> Result<Plan> {
		let explicit = self.skills || self.skills_client.is_some() || self.skills_pack.is_some();
		let mut pack = self.skills_pack.unwrap_or_default();
		let client = self.skills_client.as_deref().or(mcp);
		if !explicit {
			if self.no_skills || !interactive {
				return Ok(Plan::default());
			}
			let target = client.map_or(String::new(), |name| format!(" para {name}"));
			writeln!(
				io::stderr(),
				"  Grupos opcionales · design (diseño), systems (sistemas), quality (pruebas), lean (ahorro de tokens), all (todos)"
			)?;
			let question =
				format!("¿Añadir skills de desarrollo, Studio y modelado{target}? También puedes escribir otro grupo");
			let Some(chosen) = prompt::opt_in(&question, Pack::Core, Pack::from_choice)? else {
				return Ok(Plan::default());
			};
			pack = chosen;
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
		let plan = Plan::inspect(root, client, pack, None)?;
		if let Some(path) = plan.blocked(false) {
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
	Outdated,
	Updated,
	Custom,
	Blocked,
	Installed,
}

#[derive(Serialize)]
struct Entry {
	name: &'static str,
	#[serde(flatten)]
	main: Document,
	#[serde(skip_serializing_if = "Vec::is_empty")]
	references: Vec<Document>,
}

#[derive(Serialize)]
struct Document {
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
	fn inspect(root: &Path, client: &str, pack: Pack, only: Option<&str>) -> Result<Self> {
		let folder = match client {
			"codex" => ".agents",
			"claude" => ".claude",
			"vscode" => ".github",
			"cursor" => ".cursor",
			_ => return Err("Cliente de skills desconocido.".into()),
		};
		let single = only.map(find).transpose()?;
		let mut entries = Vec::new();
		for skill in CATALOG {
			if !single.map_or_else(|| pack.includes(skill), |wanted| wanted.name == skill.name) {
				continue;
			}
			let path = Path::new(folder).join("skills").join(skill.name);
			let document = |path: PathBuf, text: &'static str| -> Result<Document> {
				let state = inspect(root, &path, skill.name, text)?;
				Ok(Document { path, state, text })
			};
			let main = document(path.join("SKILL.md"), skill.text)?;
			let mut extra = Vec::new();
			for (name, text) in references(skill.name) {
				extra.push(document(path.join("references").join(format!("{name}.md")), text)?);
			}
			entries.push(Entry {
				name: skill.name,
				main,
				references: extra,
			});
		}
		Ok(Self {
			root: root.to_owned(),
			entries,
		})
	}

	fn documents(&self) -> impl Iterator<Item = &Document> {
		self.entries
			.iter()
			.flat_map(|e| std::iter::once(&e.main).chain(&e.references))
	}

	fn blocked(&self, update: bool) -> Option<&Path> {
		self.documents()
			.find(|entry| {
				matches!(entry.state, State::Blocked | State::Custom) || (!update && entry.state == State::Outdated)
			})
			.map(|e| e.path.as_path())
	}

	fn write(&mut self) -> Result<()> {
		for guide in &mut self.entries {
			// Publish the entry point last, after its references have been written.
			for entry in guide.references.iter_mut().chain(std::iter::once(&mut guide.main)) {
				if !matches!(entry.state, State::Missing | State::Outdated) {
					continue;
				}
				let file = self.root.join(&entry.path);
				if inspect(&self.root, &entry.path, guide.name, entry.text)? != entry.state {
					return Err(format!("Cambió {} durante la instalación.", file.display()).into());
				}
				let parent = file.parent().ok_or("Falta la carpeta de la skill.")?;
				fs::create_dir_all(parent)?;
				let mut tmp = NamedTempFile::new_in(parent)?;
				tmp.write_all(entry.text.as_bytes())?;
				if entry.state == State::Outdated {
					if inspect(&self.root, &entry.path, guide.name, entry.text)? != State::Outdated {
						return Err(format!("Cambió {} durante la actualización.", file.display()).into());
					}
					tmp.persist(file)?;
					entry.state = State::Updated;
				} else {
					tmp.persist_noclobber(file)?;
					entry.state = State::Installed;
				}
			}
		}
		Ok(())
	}

	fn print(&self, out: &mut impl Write, preview: bool) -> Result<()> {
		for entry in self.documents() {
			let label = match entry.state {
				State::Missing if preview => "Se crearía",
				State::Missing => "Falta",
				State::Current => "Sin cambios",
				State::Outdated => "Versión anterior, usa install --update",
				State::Updated => "Actualizada",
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
fn inspect(root: &Path, relative: &Path, name: &str, text: &str) -> Result<State> {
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
			if meta.len() > 64 * 1024 {
				return Ok(State::Custom);
			}
			let contents = fs::read(path)?;
			if contents == text.as_bytes() {
				return Ok(State::Current);
			}
			// Each bundled document has its own history. A reference from an
			// unrelated file must not be mistaken for an upgradeable original.
			let file = relative.file_name().and_then(|n| n.to_str()).unwrap_or_default();
			let fingerprint = crate::sha256(&contents)?;
			return Ok(match (name, file, fingerprint.as_str()) {
				// Known originals, including pre-release guides on dev.
				(
					"lunarc-dev",
					"SKILL.md",
					"35384a81e6369eee107e85877e7fc4ee54e317bd577426842eed66a9e88aa8dd"
					| "09af8a797bb97dbed18727d17f7a535af07098bb777a55bbef5fd91d31ff3aee",
				)
				| ("lunarc-assets", "SKILL.md", "bfbe0b03722cea73cf836c5e67866f37f5c268710b57bffbe240dfa34c87afea")
				| ("lunarc-debug", "SKILL.md", "08c4320e8f581cb82839da991d6604ddf8210b0108dfbe3e0b9e1421f1978ce7")
				| (
					"lunarc-performance",
					"SKILL.md",
					"95136d73b59fd82bd4bcc11f20edd80bea20c95fc0fd71cd9e42a7e24ced1203",
				)
				| ("lunarc-ui", "SKILL.md", "06356adf8a6f5594243e860fbc0473bf082a0f24c3dccafdb55cd236e6b1fc24")
				| (
					"lunarc-scene",
					"SKILL.md",
					"b6b3d8303e6542a96046c258753162a2aed0ce1a6ba9cc7e1815c93e9720f983"
					| "343629bef3ec86568eb0bd8f18299cbde2122ff4af7a8e969fe4a348d56dd405"
					| "f100963c3fdac0579feeb395ca00f918b4e9d457840def86583f7a6067223f6c"
					| "7d318e8c32430ddea258a84161dcab8a5c5157d540f8c4a227e123584e64d914"
					| "5dafe4d233d9307c7f4494bb974c15793467876f92722df77838abbcb4328663",
				)
				| (
					"lunarc-playtest",
					"SKILL.md",
					"163d867b5e0a1fc2ecd48892fdcc86697a3db9bd6fb3a9d5f2e5e06c8692acf0"
					| "2f119d00226d318e55ddb734a5aea347a215008002f72bfd4db7d76f1ed7f5fc",
				)
				| (
					"lunarc-release",
					"SKILL.md",
					"cdde4d170f58b7a516435d46e2e2483ece48f29b966a1264b78c6ef11a1904c1"
					| "58af879df60e93df1b18838051114ae67bf44e16477555b5070ce0e43b3f1395",
				)
				| (
					"lunarc-modeling",
					"SKILL.md",
					"d6c7640b47b3416b828756706d83db86919b732b963a0c05b4861ec0a0c7c33a"
					| "2d630ea917e8cc111e64fa9b16e07b313e4e402d5a069077886fe5ad29e754b9"
					| "72d7657959bb733b057b041072bc6e4ab6225ae7cbe7fa93efbf1e239d5223ff",
				)
				| (
					"lunarc-blender-map",
					"SKILL.md",
					"b4c1b8a51e90fd438ea1601a8d6d0d2e16c4455d41a788180f1f67224a70bac4"
					| "b1dafea6b486e7120718f9fa52bdf9eb2abd92f79bc644e80b6b32abd2178668"
					| "a93f5525f40bedcbd17f6e3c1217d36441cf6fd8a283bc2785afffda0628ed88"
					| "c48a15bc4ead5416140341edb0fe6846e2d299baa430b40e37a7ea1381b2b57c"
					| "26d53e2fc207d50240e863a899168162d02996924a991cd0a958d45f3ac919b3",
				)
				| (
					"lunarc-blender-map",
					"materiales.md",
					"c9979cd2bf708df5aa47b4d4521c971e28ceb2cd387cdae1a0427c166b63089f"
					| "d5ed6efdbc00ccead8775813c64f5f7545a00e3ba519361cd5db3f243a1bd06d"
					| "0657b10c9d9712af6232f16e633f71657a1f447659f4bd8fcf7b4f97a8039ea8",
				)
				| (
					"lunarc-blender-map",
					"formas.md",
					"61539b6609a3120292283c9184298640d7db7c66a1858cfdcef8da56e01ca5da"
					| "802ed5d9407102e042e0ab1a0fbe5d3d8d3da30cb2454f5044fc35bb49a97971",
				)
				| (
					"lunarc-blender-map",
					"studio.md",
					"76d08ac2edc8113dee3fa5c98570353e303ce39e3d8dfa29f9c5dab56c741f63"
					| "7f0606c5c7614fcdfeca9ff3656be4768b70ed3b122742d12b399aed00b18b84"
					| "dedafe320d66fa2a4ba674c666784969afba430f0880c30884a3f88891ffbc6f",
				) => State::Outdated,
				_ => State::Custom,
			});
		}
		if !meta.is_dir() {
			return Ok(State::Blocked);
		}
	}
	Ok(State::Blocked)
}
