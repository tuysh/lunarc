//! Explicit constraints on the packaged instance tree, shared by verify and saved Studio places.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering;

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::manifest::{Config, Place, ProjectDir};
use crate::{INTERRUPTED, Result, run, sourcemap};

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rules {
	require: Vec<Required>,
	forbid: Vec<Forbidden>,
	budget: Vec<Budget>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Required {
	place: Option<String>,
	path: Vec<String>,
	class: Option<String>,
	enabled: Option<bool>,
	#[serde(default)]
	private: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Forbidden {
	place: Option<String>,
	path: Vec<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Budget {
	place: Option<String>,
	max_bytes: Option<u64>,
	max_shared_bytes: Option<u64>,
}

fn validate_target(places: &[Place], alias: Option<&str>, path: Option<&[String]>) -> Result<()> {
	if let Some(name) = alias
		&& !places.iter().any(|p| p.alias == name)
	{
		return Err(format!("Mapa desconocido en [contract]: {name:?}. Comprueba lunarc list.").into());
	}
	if let Some(parts) = path
		&& (parts.is_empty() || parts.iter().any(String::is_empty))
	{
		return Err("Cada path de [contract] necesita al menos un nombre y ningún segmento vacío.".into());
	}
	Ok(())
}

impl Rules {
	pub fn validate(&self, places: &[Place]) -> Result<()> {
		for item in &self.require {
			validate_target(places, item.place.as_deref(), Some(&item.path))?;
			if item.class.as_ref().is_some_and(|s| s.trim().is_empty()) {
				return Err("Indica una clase en contract.require o quita la clave class.".into());
			}
		}
		for item in &self.forbid {
			validate_target(places, item.place.as_deref(), Some(&item.path))?;
		}
		for item in &self.budget {
			validate_target(places, item.place.as_deref(), None)?;
			if item.max_bytes.is_none() && item.max_shared_bytes.is_none() {
				return Err("Indica max_bytes o max_shared_bytes en contract.budget.".into());
			}
			if [item.max_bytes, item.max_shared_bytes]
				.into_iter()
				.flatten()
				.any(|n| n > 9_007_199_254_740_991)
			{
				return Err("Usa un máximo de 9007199254740991 bytes en contract.budget.".into());
			}
		}
		Ok(())
	}

	pub fn applies(&self, alias: &str) -> bool {
		self.require
			.iter()
			.map(|r| &r.place)
			.chain(self.forbid.iter().map(|r| &r.place))
			.chain(self.budget.iter().map(|r| &r.place))
			.any(|name| name.as_deref().is_none_or(|n| n == alias))
	}

	// Only pass the validated declarations, never the other project settings.
	pub fn command(&self, alias: &str, input: &Path, json: bool) -> Result<(Command, NamedTempFile)> {
		let mut file = NamedTempFile::new()?;
		serde_json::to_writer(file.as_file_mut(), self)?;
		let mut command = Command::new("lune");
		command
			.arg("run")
			.arg(script("contract.luau")?)
			.arg(input)
			.arg(file.path())
			.arg(alias);
		if json {
			command.arg("--json");
		}
		Ok((command, file))
	}
}

pub fn script(name: &str) -> Result<PathBuf> {
	env::var_os("LUNARC_LAUNCHER")
		.map(PathBuf::from)
		.map(|p| p.with_file_name("scripts").join("lunarc").join(name))
		.filter(|p| p.is_file())
		.ok_or_else(|| format!("Usa el lanzador lunarc del repositorio para encontrar {name}.").into())
}

#[derive(Debug, usage_rs::Args)]
pub struct Check {
	#[usage(flatten)]
	project: ProjectDir,
	/// Archivo de Rojo o Studio. Ruta desde la terminal actual.
	#[usage(long, short = 'i', value_name = "ARCHIVO", value_hint = usage_rs::ValueHint::FilePath, extensions("rbxl", "rbxlx"))]
	input: PathBuf,
	/// Mapa cuyas reglas se deben aplicar. Obligatorio si hay varios.
	#[usage(long, value_name = "MAPA", complete = crate::shell::places)]
	place: Option<String>,
	/// Imprime un informe sin el código fuente de los scripts.
	#[usage(long)]
	json: bool,
}

impl Check {
	pub fn run(self) -> Result<u8> {
		let input = self
			.input
			.canonicalize()
			.map_err(|e| format!("{}: {e}", self.input.display()))?;
		if !input.is_file() || !matches!(input.extension().and_then(|s| s.to_str()), Some("rbxlx" | "rbxl")) {
			return Err("Usa --input con un lugar .rbxl o .rbxlx.".into());
		}
		env::set_current_dir(self.project.root()?)?;
		let config = Config::load()?;
		let place = sourcemap::single(&config, self.place.as_ref())?;
		if !config.contract.applies(&place.alias) {
			return Err(format!("Faltan reglas de [contract] para {} en lunarc.toml.", place.alias).into());
		}
		ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::Relaxed))?;
		let (command, _rules) = config.contract.command(&place.alias, &input, self.json)?;
		run(&mut [command], false)
	}
}
