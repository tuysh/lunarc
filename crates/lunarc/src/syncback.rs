//! Always ask Rojo for a dry-run. Never apply Studio edits to sources or generated files.

use std::env;
use std::io::{self, BufRead as _, BufReader, Seek as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;

use serde_json::json;

use crate::manifest::{Config, Language, ProjectDir};
use crate::{INTERRUPTED, Inputs, Result, run, sourcemap};

#[derive(Debug, usage_rs::Args)]
pub struct Preview {
	#[usage(flatten)]
	project: ProjectDir,
	/// Copia del lugar guardada en Studio. Ruta desde la terminal actual.
	#[usage(long, short = 'i', value_name = "ARCHIVO", value_hint = usage_rs::ValueHint::FilePath, extensions("rbxl", "rbxlx"))]
	input: PathBuf,
	/// Mapa de referencia. Si hay varios, elige uno.
	#[usage(long, value_name = "MAPA", complete = crate::shell::places)]
	place: Option<String>,
	/// Devuelve código 1 si hay cambios propuestos.
	#[usage(long)]
	fail_on_change: bool,
	/// Muestra la base y dos listas de rutas en JSON.
	#[usage(long)]
	json: bool,
}

impl Preview {
	pub fn run(self) -> Result<u8> {
		let input = self
			.input
			.canonicalize()
			.map_err(|e| format!("{}: {e}", self.input.display()))?;
		if !input.is_file() || !matches!(input.extension().and_then(|s| s.to_str()), Some("rbxlx" | "rbxl")) {
			return Err("Usa --input con un lugar .rbxl o .rbxlx guardado en Studio.".into());
		}
		env::set_current_dir(self.project.root()?)?;
		ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::Relaxed))?;
		let config = Config::load()?;
		let place = sourcemap::single(&config, self.place.as_ref())?;
		let generated = config.project.language == Language::Typescript;
		let mut inputs = Inputs::default();
		let file = inputs.rojo(&config, place)?;
		// Rojo's --list paths are relative to the folder of its .project.json.
		let parent = file.parent().ok_or("Falta la carpeta del proyecto de Rojo.")?;
		let root = env::current_dir()?;
		let base = parent.strip_prefix(&root).unwrap_or(parent);
		let base = if base.as_os_str().is_empty() {
			Path::new(".")
		} else {
			base
		};
		let mut list = tempfile::tempfile()?;
		let mut command = Command::new(env::var_os("LUNARC_ROJO").unwrap_or_else(|| "rojo".into()));
		command
			.arg("syncback")
			.arg(file.as_path())
			.args(["--dry-run", "--list", "--color", "never", "--input"])
			.arg(&input)
			.stdin(Stdio::null())
			.stdout(list.try_clone()?);
		let code = run(&mut [command], false)?;
		if code != 0 {
			if generated && code != 130 {
				writeln!(
					io::stderr(),
					"La vista previa requiere una salida de TypeScript existente. Comprueba lunarc compile."
				)?;
			}
			return Ok(code);
		}
		list.rewind()?;
		let mut writes = Vec::new();
		let mut removals = Vec::new();
		for line in BufReader::new(list).lines() {
			let line = line?;
			match line.split_once(' ') {
				Some(("Writing", path)) => writes.push(path.to_owned()),
				Some(("Removing", path)) => removals.push(path.to_owned()),
				_ => return Err("Salida inesperada de rojo syncback --list. Revisa la versión de Rojo.".into()),
			}
		}
		writes.sort();
		removals.sort();
		let changed = !writes.is_empty() || !removals.is_empty();
		let mut out = io::stdout().lock();
		if self.json {
			let data = json!({
				"place": place.alias, "base": base, "dryRun": true, "typescript": generated, "changed": changed,
				"writes": writes, "removals": removals,
			});
			writeln!(out, "{data}")?;
		} else {
			writeln!(out, "Vista previa · {} · base {}", place.alias, base.display())?;
			if generated {
				writeln!(
					out,
					"TypeScript · Revisa los cambios en el Luau generado y trasládalos a las fuentes."
				)?;
			}
			for path in &writes {
				writeln!(out, "+ Escribir · {path}")?;
			}
			for path in &removals {
				writeln!(out, "- Quitar · {path}")?;
			}
			writeln!(
				out,
				"Escrituras {} · Eliminaciones {} · Sin aplicar cambios.",
				writes.len(),
				removals.len()
			)?;
		}
		Ok(u8::from(self.fail_on_change && changed))
	}
}
