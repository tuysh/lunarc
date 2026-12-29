//! Decode and validate a whole project before starting a compiler or a Rojo process.

use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

use crate::Result;

pub const FILE: &str = "lunarc.toml";
pub const FIRST_PORT: u16 = 34872;

/// An explicit path wins. Otherwise find the nearest game without crossing a repository boundary.
pub fn discover() -> Result<Option<PathBuf>> {
	let current = env::current_dir()?;
	for dir in current.ancestors() {
		if dir.join(FILE).is_file() {
			return Ok(Some(dir.to_owned()));
		}
		if dir.join(".git").exists() {
			break;
		}
	}
	Ok(None)
}

#[derive(Debug, Default, usage_rs::Args)]
pub struct ProjectDir {
	/// Carpeta con lunarc.toml. Se busca desde la carpeta actual si se omite.
	#[usage(arg, value_name = "PROYECTO", value_hint = usage_rs::ValueHint::DirPath)]
	path: Option<PathBuf>,
}

impl ProjectDir {
	pub const fn explicit(&self) -> bool {
		self.path.is_some()
	}

	pub fn root(&self) -> Result<PathBuf> {
		if let Some(path) = &self.path {
			let root = path.canonicalize().map_err(|e| format!("{}: {e}", path.display()))?;
			if !root.join(FILE).is_file() {
				return Err(format!("Falta {FILE} en {}. Usa lunarc new o lunarc init.", root.display()).into());
			}
			return Ok(root);
		}
		discover()?.ok_or_else(|| "Falta lunarc.toml. Indica un proyecto o usa lunarc new o lunarc init.".into())
	}
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Manifest {
	project: Project,
	compiler: Option<Compiler>,
	rojo: toml::Table,
	contract: crate::contract::Rules,
	publish: crate::cloud::publish::Environments,
	assets: Option<crate::cloud::assets::Settings>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, usage_rs::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Language {
	#[default]
	Typescript,
	Luau,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Project {
	pub name: Option<String>,
	pub language: Language,
	pub source: Option<PathBuf>,
	pub output: Option<PathBuf>,
	pub tsconfig: Option<PathBuf>,
}

impl Project {
	pub fn source(&self) -> &Path {
		self.source.as_deref().unwrap_or_else(|| Path::new("src"))
	}

	pub fn mount_root(&self) -> &Path {
		match self.language {
			Language::Typescript => self.output.as_deref().unwrap_or_else(|| Path::new("out")),
			Language::Luau => self.source(),
		}
	}

	fn validate(&self, compiler: Option<&Compiler>) -> Result<()> {
		let source = self.source();
		relative(source, "project.source")?;
		let root = env::current_dir()?;
		let src = source.canonicalize().unwrap_or_else(|_| root.join(source));
		if self.language == Language::Luau {
			if compiler.is_some() || self.output.is_some() || self.tsconfig.is_some() {
				return Err(
					"Luau usa project.source directamente. Quita project.output, project.tsconfig y [compiler].".into(),
				);
			}
			if !src.starts_with(root) || source.is_symlink() {
				return Err("project.source debe estar dentro del proyecto y sin enlaces simbólicos.".into());
			}
		} else {
			let out = destination(self.mount_root(), "project.output")?;
			if out.starts_with(&src) || src.starts_with(&out) {
				return Err("project.source y project.output deben ser carpetas separadas".into());
			}
		}
		Ok(())
	}
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Compiler {
	pub incremental: Option<bool>,
	pub profile: Profile,
	pub threads: Option<u16>,
	pub rojo: Option<PathBuf>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Profile {
	LowMemory,
	#[default]
	Balanced,
	Performance,
}

impl Compiler {
	pub fn workers(&self) -> Option<u16> {
		self.threads.or_else(|| match self.profile {
			Profile::LowMemory => Some(1),
			Profile::Balanced => None,
			Profile::Performance => {
				let cpus = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
				Some(u16::try_from(cpus).unwrap_or(u16::MAX).min(16))
			}
		})
	}
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapOptions {
	project: Option<PathBuf>,
	output: Option<PathBuf>,
	port: Option<u16>,
	paths: Option<BTreeMap<String, PathBuf>>,
}

pub enum Layout {
	File(PathBuf),
	Paths(BTreeMap<String, PathBuf>),
}

pub struct Place {
	pub alias: String,
	pub layout: Layout,
	pub output: PathBuf,
	pub port: u16,
}

pub struct Config {
	pub project: Project,
	pub compiler: Compiler,
	pub parallel: bool,
	pub places: Vec<Place>,
	pub contract: crate::contract::Rules,
	pub publish: crate::cloud::publish::Environments,
	pub assets: Option<crate::cloud::assets::Settings>,
}

pub fn folder_name() -> Result<String> {
	Ok(env::current_dir()?
		.file_name()
		.map_or_else(|| "project".into(), |name| name.to_string_lossy().into_owned()))
}

fn relative(path: &Path, field: &str) -> Result<()> {
	if path.as_os_str().is_empty()
		|| path.as_os_str().as_encoded_bytes().starts_with(b"-")
		|| path
			.components()
			.any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
	{
		return Err(format!("{field} debe ser una ruta relativa dentro del proyecto").into());
	}
	Ok(())
}

// Resolve existing ancestors as well, so two output names cannot point at the
// same destination through symlinks or write outside the project.
pub fn destination(path: &Path, field: &str) -> Result<PathBuf> {
	relative(path, field)?;
	let root = env::current_dir()?;
	let mut full = root.clone();
	for part in path.components() {
		full.push(part);
		if full.is_symlink() || full.try_exists()? {
			full = full.canonicalize()?;
		}
		if !full.starts_with(&root) || full == root && !matches!(part, Component::CurDir) {
			return Err(format!("{field} debe quedar dentro del proyecto").into());
		}
	}
	if full == root
		|| [".git", "node_modules", ".rotor"]
			.iter()
			.any(|dir| full.starts_with(root.join(dir)))
	{
		return Err(format!("{field} debe apuntar a un destino de compilación dentro del proyecto").into());
	}
	Ok(full)
}

pub fn check_alias(alias: &str) -> Result<()> {
	if !alias.starts_with(|c: char| c.is_alphanumeric() || c == '_')
		|| !alias.chars().all(|c| c.is_alphanumeric() || "._-".contains(c))
	{
		return Err(format!("Nombre de mapa inválido: {alias:?}").into());
	}
	Ok(())
}

pub fn project_file(alias: &str) -> PathBuf {
	let json = PathBuf::from(format!("{alias}.project.json"));
	let jsonc = json.with_extension("jsonc");
	if !json.is_file() && jsonc.is_file() {
		jsonc
	} else {
		json
	}
}

fn layout(alias: &str, opts: &MapOptions) -> Result<Layout> {
	if let Some(paths) = &opts.paths {
		if paths.is_empty() || opts.project.is_some() {
			return Err(format!("rojo.{alias} necesita project o una tabla paths con rutas, solo uno de ellos").into());
		}
		for (target, path) in paths {
			if target
				.split('.')
				.any(|part| part.trim().is_empty() || part.starts_with('$'))
			{
				return Err(format!("Destino de Rojo inválido en {alias}: {target}").into());
			}
			relative(path, &format!("rojo.{alias}.paths.{target}"))?;
		}
		return Ok(Layout::Paths(paths.clone()));
	}
	let path = opts.project.clone().unwrap_or_else(|| project_file(alias));
	relative(&path, &format!("rojo.{alias}.project"))?;
	if !path.is_file() {
		return Err(format!("Falta el proyecto de Rojo para {alias}: {}", path.display()).into());
	}
	Ok(Layout::File(path))
}

impl Config {
	pub fn summary(&self) -> String {
		let maps = crate::cli::count(self.places.len() as u64, "mapa", "mapas");
		format!("{} · {maps}", self.name())
	}

	pub fn name(&self) -> &str {
		self.project.name.as_deref().unwrap_or("project")
	}

	pub fn load() -> Result<Self> {
		let source = fs::read_to_string(FILE).map_err(|e| format!("{FILE}: {e}"))?;
		Self::parse(&source)
	}

	pub fn parse(source: &str) -> Result<Self> {
		let mut raw: Manifest = toml::from_str(source)?;
		if raw.project.name.is_none() {
			raw.project.name = Some(folder_name()?);
		}
		if raw.project.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
			return Err("project.name no puede estar vacío".into());
		}
		raw.project.validate(raw.compiler.as_ref())?;
		let compiler = raw.compiler.unwrap_or_default();
		if compiler.threads.is_some_and(|n| !(1..=256).contains(&n)) {
			return Err("compiler.threads debe estar entre 1 y 256".into());
		}
		for (key, path) in [
			("project.tsconfig", &raw.project.tsconfig),
			("compiler.rojo", &compiler.rojo),
		] {
			if let Some(path) = path {
				relative(path, key)?;
				if !path.is_file() {
					return Err(format!("{key} no existe: {}", path.display()).into());
				}
			}
		}
		let parallel = raw
			.rojo
			.remove("parallel")
			.map_or(Ok(false), |v| v.as_bool().ok_or("rojo.parallel debe ser true o false"))?;
		let places = parse_places(raw.rojo)?;
		raw.contract.validate(&places)?;
		crate::cloud::publish::validate(&raw.publish, &places)?;
		Ok(Self {
			publish: raw.publish,
			assets: raw.assets,
			contract: raw.contract,
			project: raw.project,
			compiler,
			parallel,
			places,
		})
	}
}

fn parse_places(table: toml::Table) -> Result<Vec<Place>> {
	let mut places = Vec::new();
	let mut ports = HashSet::new();
	let mut outputs = HashSet::new();
	for (alias, value) in table {
		check_alias(&alias)?;
		let opts: MapOptions = value.try_into().map_err(|err| format!("rojo.{alias}: {err}"))?;
		let layout = layout(&alias, &opts)?;
		let output = opts.output.unwrap_or_else(|| format!("{alias}.rbxlx").into());
		let full = destination(&output, &format!("rojo.{alias}.output"))?;
		if !matches!(output.extension().and_then(|s| s.to_str()), Some("rbxl" | "rbxlx"))
			|| output.is_dir()
			|| output.is_symlink()
		{
			return Err(format!("rojo.{alias}.output debe ser un archivo .rbxlx o .rbxl").into());
		}
		if !outputs.insert(full) {
			return Err(format!("Salida duplicada en rojo.{alias}: {}", output.display()).into());
		}
		if let Some(port) = opts.port
			&& (port == 0 || !ports.insert(port))
		{
			return Err(format!("Puerto inválido o duplicado en rojo.{alias}: {port}").into());
		}
		places.push(Place {
			alias,
			layout,
			output,
			port: opts.port.unwrap_or(0),
		});
	}
	let mut available = (FIRST_PORT..=u16::MAX).filter(|p| !ports.contains(p));
	for place in &mut places {
		if place.port == 0 {
			place.port = available.next().ok_or("No hay más puertos disponibles")?;
		}
	}
	Ok(places)
}
