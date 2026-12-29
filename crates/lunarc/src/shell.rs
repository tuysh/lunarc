//! Shell completions and help for the commands dispatched by the Linux launcher.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use usage_rs::complete::{Candidate, CompleteCtx, Shell};
use usage_rs::install::{self, Env, Loading, OnForeign, Wrote};

use crate::Result;
use crate::manifest::{self, FILE, ProjectDir};

#[derive(Debug, usage_rs::Args)]
pub struct Generate {
	/// Terminal donde se usará el autocompletado.
	#[usage(arg, choices("bash", "zsh", "fish", "elvish", "nu", "nushell", "powershell", "pwsh"))]
	shell: String,
	/// Guarda el archivo de autocompletado sin editar el perfil de la terminal.
	#[usage(long)]
	install: bool,
}

impl Generate {
	pub fn run(self) -> Result<u8> {
		let shell = Shell::from_name(&self.shell).ok_or("Terminal desconocida.")?;
		let script = usage_rs::script::script("lunarc", shell);
		let mut out = io::stdout().lock();
		if !self.install {
			out.write_all(script.as_bytes())?;
			return Ok(0);
		}
		let plan = install::plan("lunarc", shell, &Env::from_process())?;
		if plan.path.is_symlink() || (plan.path.try_exists()? && !plan.path.is_file()) {
			return Err(format!("Se conserva {}. Elige un archivo normal.", plan.path.display()).into());
		}
		let installed = install::write(&plan, &script, OnForeign::Refuse)?;
		let status = match installed.wrote {
			Wrote::Created => "Instalado",
			Wrote::Unchanged => "Sin cambios",
			_ => "Actualizado",
		};
		writeln!(out, "{status} · {}", plan.path.display())?;
		if let Loading::Manual { file, line, .. } = plan.loading {
			writeln!(out, "Para activarlo, añade una vez a {file}\n{line}")?;
		}
		if self.shell == "bash" {
			writeln!(
				out,
				"Activa bash-completion o usa source <(lunarc completion bash) en esta sesión."
			)?;
		}
		Ok(0)
	}
}

fn root(words: &[String]) -> Option<PathBuf> {
	for (index, word) in words.iter().enumerate() {
		if word == "--project" {
			return words.get(index + 1).map(PathBuf::from);
		}
		if let Some(project) = word.strip_prefix("--project=") {
			return Some(PathBuf::from(project));
		}
	}
	if let Some(first) = words.first()
		&& !first.starts_with('-')
		&& Path::new(first).join(FILE).is_file()
	{
		return Some(PathBuf::from(first));
	}
	manifest::discover().ok().flatten()
}

// Tab must never execute a project, open sockets or inspect a Studio profile.
// Read just the table keys, even when another part of the manifest is incomplete.
fn keys(ctx: &CompleteCtx<'_>, table: &str) -> Vec<Candidate<'static>> {
	let Some(dir) = root(ctx.command_words) else {
		return Vec::new();
	};
	let file = dir.join(FILE);
	if file.is_symlink() || !file.is_file() {
		return Vec::new();
	}
	let Some(manifest) = fs::read_to_string(file)
		.ok()
		.and_then(|s| toml::from_str::<toml::Table>(&s).ok())
	else {
		return Vec::new();
	};
	let Some(maps) = manifest.get(table).and_then(toml::Value::as_table) else {
		return Vec::new();
	};
	let mut selected = ctx.command_words;
	if selected
		.first()
		.is_some_and(|first| Path::new(first).join(FILE).is_file())
	{
		selected = &selected[1..];
	}
	let building = ctx.words.get(1).is_some_and(|command| command == "build");
	maps.keys()
		.filter(|alias| (table != "rojo" || alias.as_str() != "parallel") && manifest::check_alias(alias).is_ok())
		.filter(|alias| !building || !selected.contains(alias))
		.map(|alias| {
			Candidate::described(
				alias,
				if table == "rojo" {
					"Mapa de Rojo"
				} else {
					"Entorno de publicación"
				},
			)
		})
		.collect()
}

pub fn places<T>(_: &T, ctx: &CompleteCtx<'_>) -> Vec<Candidate<'static>> {
	keys(ctx, "rojo")
}

pub fn environments<T>(_: &T, ctx: &CompleteCtx<'_>) -> Vec<Candidate<'static>> {
	keys(ctx, "publish")
}

pub fn after_dir<T>(partial: &T, ctx: &CompleteCtx<'_>) -> Vec<Candidate<'static>> {
	if ctx
		.command_words
		.first()
		.is_some_and(|word| Path::new(word).join(FILE).is_file())
	{
		places(partial, ctx)
	} else {
		Vec::new()
	}
}

// These declarations describe flags parsed by Bash, Lune, Node or the forwarding
// layer. Execution stays there so existing Sloptor options continue to pass through.
#[derive(Debug, usage_rs::Args)]
pub struct Setup {
	#[usage(flatten)]
	tools: ToolSource,
	/// Comprueba los requisitos sin instalar nada.
	#[usage(long)]
	check: bool,
	/// Prepara Luau sin compilar Sloptor.
	#[usage(long)]
	luau_only: bool,
	/// Crea un enlace al lanzador en ~/.local/bin.
	#[usage(long)]
	link: bool,
	/// Ejecuta Cargo en el contenedor indicado.
	#[usage(long)]
	distrobox: Option<String>,
}

#[derive(Debug, usage_rs::Args)]
struct ToolSource {
	/// Valida las cinco descargas por SHA-256, sin ejecutarlas ni instalar nada.
	#[usage(long)]
	verify: bool,
	/// Usa las herramientas locales y la caché de Cargo sin descargar archivos.
	#[usage(long)]
	offline: bool,
	/// Reutiliza las cinco descargas de otra carpeta target/lunarc.
	#[usage(long, value_hint = usage_rs::ValueHint::DirPath)]
	tools_from: Option<PathBuf>,
}

#[derive(Debug, usage_rs::Args)]
pub struct List {
	#[usage(flatten)]
	project: ProjectDir,
	/// Devuelve puertos, mapas y salidas en JSON.
	#[usage(long)]
	json: bool,
}

#[derive(Debug, usage_rs::Args)]
pub struct Check {
	#[usage(flatten)]
	project: ProjectDir,
	/// Repite la comprobación al guardar.
	#[usage(long, short = 'w')]
	watch: bool,
	/// Emite los diagnósticos como JSON.
	#[usage(long)]
	json: bool,
}

#[derive(Debug, usage_rs::Args)]
pub struct Build {
	/// Puedes empezar por la carpeta del proyecto. Sin mapas se generan todos.
	#[usage(arg, value_name = "PROYECTO O MAPA", complete = places)]
	targets: Vec<String>,
}

#[derive(Debug, usage_rs::Args)]
pub struct Watch {
	#[usage(flatten)]
	project: ProjectDir,
	/// Imprime eventos y diagnósticos para el editor.
	#[usage(long)]
	json: bool,
}

#[derive(Debug, usage_rs::Args)]
pub struct Inspect {
	/// Lugar empaquetado con Rojo.
	#[usage(arg, value_hint = usage_rs::ValueHint::FilePath, extensions("rbxl", "rbxlx"))]
	file: PathBuf,
	#[usage(flatten)]
	changes: Changes,
	/// Selecciona los contenedores que se suelen replicar.
	#[usage(long)]
	shared: bool,
	/// Omite el inventario detallado.
	#[usage(long)]
	summary: bool,
	/// Limita los bytes de código de los scripts seleccionados.
	#[usage(long)]
	max_bytes: Option<u64>,
	#[usage(flatten)]
	output: ReportFormat,
}

#[derive(Debug, usage_rs::Args)]
struct ReportFormat {
	/// Imprime el informe en JSON.
	#[usage(long)]
	json: bool,
	/// Imprime el informe HTML interactivo. Redirige la salida a un archivo.
	#[usage(long)]
	html: bool,
}

#[derive(Debug, usage_rs::Args)]
struct Changes {
	/// Compara con este lugar anterior.
	#[usage(long, value_hint = usage_rs::ValueHint::FilePath, extensions("rbxl", "rbxlx"))]
	diff: Option<PathBuf>,
	/// Falla si se detectan diferencias.
	#[usage(long, requires = "--diff")]
	fail_on_change: bool,
}

#[derive(Debug, usage_rs::Args)]
pub struct Compare {
	#[usage(arg, value_hint = usage_rs::ValueHint::FilePath, extensions("rbxl", "rbxlx"))]
	reference: PathBuf,
	#[usage(arg, value_hint = usage_rs::ValueHint::FilePath, extensions("rbxl", "rbxlx"))]
	candidate: PathBuf,
}

#[derive(Debug, usage_rs::Args)]
pub struct Bench {
	/// Directorio del proyecto de TypeScript.
	#[usage(arg, value_hint = usage_rs::ValueHint::DirPath)]
	project: PathBuf,
	/// Archivo JSON con los casos de prueba.
	#[usage(arg, value_hint = usage_rs::ValueHint::FilePath, extensions("json"))]
	case: PathBuf,
	/// Número de repeticiones.
	#[usage(long)]
	runs: Option<u32>,
	/// Archivo de resultados.
	#[usage(long, value_hint = usage_rs::ValueHint::FilePath)]
	report: Option<PathBuf>,
}
