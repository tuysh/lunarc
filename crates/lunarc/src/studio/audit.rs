//! Check only the local roblox-studio entry. Never resolve or run untrusted paths.

use std::fs;
use std::io::{self, Read as _, Write as _};
use std::path::Path;

use jsonc_parser::tokens::Token;
use serde::Serialize;
use serde_json::Value;
use tempfile::NamedTempFile;

use super::client::{config, file_name, launcher, render};
use super::profile::Profile;
use crate::Result;
use crate::manifest::ProjectDir;

const FORMATS: [&str; 4] = ["codex", "claude", "vscode", "cursor"];
const MAX_SIZE: u64 = 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum State {
	Current,
	ProjectMoved,
	LauncherMoved,
	Disabled,
	External,
	Unreadable,
	Linked,
}

#[derive(Serialize)]
pub struct Entry {
	client: &'static str,
	file: &'static str,
	state: State,
	generated: bool,
}

impl Entry {
	pub const fn issue(&self) -> bool {
		!matches!(self.state, State::Current | State::External)
	}

	pub fn message(&self) -> String {
		let name = self.client;
		let detail = match self.state {
			State::Current => "Rutas correctas.",
			State::ProjectMoved => "La entrada apunta a otra carpeta de proyecto.",
			State::LauncherMoved => "La entrada apunta a otro lanzador de Lunarc.",
			State::Disabled => "Existe una entrada de Lunarc pero el perfil local está desactivado.",
			State::External => "Entrada personalizada. Comprueba el comando en tu cliente.",
			State::Unreadable => "No se pudo revisar el archivo. Comprueba el formato y el límite de 1 MiB.",
			State::Linked => "Se omitió un enlace simbólico.",
		};
		let hint = match self.state {
			State::ProjectMoved | State::LauncherMoved if self.generated => {
				format!(" Revisa con lunarc mcp repair --client {name}.")
			}
			State::ProjectMoved | State::LauncherMoved => {
				format!(" Integra la entrada de lunarc mcp config --format {name}.")
			}
			_ => String::new(),
		};
		format!("{name} · {} · {detail}{hint}", self.file)
	}
}

// The client files can also contain unrelated credentials. Keep their contents,
// absolute paths and parser errors out of the report and out of the repair preview.
fn read(path: &Path) -> std::result::Result<Option<String>, State> {
	let parent = path.parent().ok_or(State::Unreadable)?;
	if parent.is_symlink() {
		return Err(State::Linked);
	}
	let meta = match path.symlink_metadata() {
		Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
		Err(_) => return Err(State::Unreadable),
		Ok(meta) => meta,
	};
	if meta.is_symlink() {
		return Err(State::Linked);
	}
	if !meta.is_file() || meta.len() > MAX_SIZE {
		return Err(State::Unreadable);
	}
	let mut text = String::new();
	fs::File::open(path)
		.and_then(|file| file.take(MAX_SIZE + 1).read_to_string(&mut text))
		.map_err(|_| State::Unreadable)?;
	if text.len() as u64 > MAX_SIZE {
		return Err(State::Unreadable);
	}
	Ok(Some(text))
}

fn parse(name: &str, text: &str) -> Option<Value> {
	if name == "codex" {
		return toml::from_str(text).ok();
	}
	// Bound recursion before asking the JSONC parser to construct an AST.
	let mut scanner = jsonc_parser::Scanner::new(text);
	let mut depth = 0u16;
	while let Some(token) = scanner.scan().ok()? {
		match token {
			Token::OpenBrace | Token::OpenBracket if depth == 128 => return None,
			Token::OpenBrace | Token::OpenBracket => depth += 1,
			Token::CloseBrace | Token::CloseBracket => depth = depth.checked_sub(1)?,
			_ => {}
		}
	}
	jsonc_parser::parse_to_serde_value(text, &jsonc_parser::ParseOptions::default()).ok()?
}

fn examine(root: &Path, command: &Path, enabled: bool, name: &'static str) -> Option<Entry> {
	let file = file_name(name);
	let client = Entry {
		client: name,
		file,
		state: State::Unreadable,
		generated: false,
	};
	let text = match read(&root.join(file)) {
		Ok(text) => text?,
		Err(state) => return Some(Entry { state, ..client }),
	};
	classify(root, command, enabled, client, &text)
}

fn classify(root: &Path, command: &Path, enabled: bool, mut client: Entry, text: &str) -> Option<Entry> {
	let name = client.client;
	let Some(value) = parse(name, text).filter(Value::is_object) else {
		return Some(client);
	};
	let section = match name {
		"codex" => "mcp_servers",
		"vscode" => "servers",
		_ => "mcpServers",
	};
	let entry = value.get(section)?.get("roblox-studio")?;
	client.state = State::External;
	let (Some(program), Some([first, second, project])) = (
		entry["command"].as_str().map(Path::new),
		entry["args"].as_array().map(Vec::as_slice),
	) else {
		return Some(client);
	};
	let Some(project) = project.as_str().map(Path::new) else {
		return Some(client);
	};
	if first != "mcp"
		|| second != "run"
		|| !project.is_absolute()
		|| !program.is_absolute()
		|| (program != command && program.file_name().is_none_or(|n| n != "lunarc"))
	{
		return Some(client);
	}
	// Exact round-trip, including whitespace. Even a single comment means this
	// file belongs to the user and must only be updated by hand.
	client.generated = render(project, name, program).is_ok_and(|original| original == text);
	client.state = if project != root {
		State::ProjectMoved
	} else if program != command {
		State::LauncherMoved
	} else if !enabled {
		State::Disabled
	} else {
		State::Current
	};
	Some(client)
}

pub fn inspect(root: &Path, enabled: bool) -> Result<Vec<Entry>> {
	let command = launcher()?;
	Ok(FORMATS
		.into_iter()
		.filter_map(|name| examine(root, &command, enabled, name))
		.collect())
}

#[derive(Debug, usage_rs::Args)]
pub struct Repair {
	#[usage(flatten)]
	project: ProjectDir,
	/// Cliente creado por Lunarc. Se conservan los archivos personalizados.
	#[usage(long, choices("codex", "claude", "vscode", "cursor"))]
	client: String,
	/// Confirma el cambio de rutas. Sin esta opción solo se revisa el archivo.
	#[usage(long)]
	apply: bool,
}

impl Repair {
	pub fn run(self) -> Result<()> {
		let root = self.project.root()?;
		let name = FORMATS
			.into_iter()
			.find(|name| *name == self.client)
			.ok_or("Indica --client.")?;
		let enabled = !matches!(Profile::load(&root)?, Profile::None);
		let path = root.join(file_name(name));
		let original = read(&path)
			.ok()
			.flatten()
			.ok_or("Falta el archivo de cliente o no se puede revisar. Usa lunarc mcp status.")?;
		let client = classify(
			&root,
			&launcher()?,
			enabled,
			Entry {
				client: name,
				file: file_name(name),
				state: State::Unreadable,
				generated: false,
			},
			&original,
		)
		.ok_or("Falta roblox-studio. Integra la entrada de lunarc mcp config en tu cliente.")?;
		writeln!(io::stdout(), "{}", client.message())?;
		if client.state == State::Current {
			return Ok(());
		}
		if !client.generated {
			return Err(format!(
				"Se conserva el archivo. Integra solo la entrada de lunarc mcp config --format {name}."
			)
			.into());
		}
		if !enabled {
			return Err("Configura el perfil de esta carpeta con lunarc mcp setup antes de reparar las rutas.".into());
		}
		if !self.apply {
			writeln!(
				io::stdout(),
				"Sin cambios. Para actualizar ambas rutas usa lunarc mcp repair --client {name} --apply."
			)?;
			return Ok(());
		}
		let mut file = NamedTempFile::new_in(path.parent().ok_or("Falta la carpeta del cliente MCP.")?)?;
		file.write_all(config(&root, name)?.as_bytes())?;
		if read(&path).ok().flatten() != Some(original) {
			return Err("El archivo cambió durante la revisión. Repite lunarc mcp status.".into());
		}
		file.persist(path)?;
		writeln!(io::stdout(), "Rutas actualizadas. Reinicia el cliente {name}.")?;
		Ok(())
	}
}
