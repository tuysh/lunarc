//! Explain a file's direct mounts in Rojo, or resolve an instance path back to its files.

use std::env;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use serde::Serialize;

use crate::manifest::{Config, Language, ProjectDir};
use crate::{INTERRUPTED, Result, sourcemap};

#[derive(Debug, usage_rs::Args)]
#[expect(clippy::struct_excessive_bools, reason = "Independent command-line switches.")]
pub struct Why {
	/// Archivo local o ruta de instancia separada con / si usas --instance.
	#[usage(arg, value_name = "RUTA", value_hint = usage_rs::ValueHint::FilePath)]
	query: Option<String>,
	/// Consulta el archivo activo recibido en `LUNARC_EDITOR_FILE`.
	#[usage(long, conflicts = "--instance")]
	from_editor: bool,
	/// Carpeta del proyecto, también usada como base para la ruta del archivo.
	#[usage(long, value_name = "PROYECTO", value_hint = usage_rs::ValueHint::DirPath)]
	project: Option<PathBuf>,
	/// Busca una instancia, por ejemplo ReplicatedStorage/Shared/config.
	#[usage(long)]
	instance: bool,
	/// Limita la consulta a un mapa.
	#[usage(long, value_name = "MAPA", complete = crate::shell::places)]
	place: Option<String>,
	/// Reutiliza la compilación de TypeScript que ya tienes en disco.
	#[usage(long)]
	no_compile: bool,
	/// Imprime los montajes como JSON.
	#[usage(long)]
	json: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Mount {
	place: String,
	path: Vec<String>,
	class_name: String,
	files: Vec<PathBuf>,
}

enum Query {
	Instance(Vec<String>),
	File(Vec<PathBuf>),
}

impl Query {
	fn matches(&self, node: &sourcemap::Node, path: &[String]) -> bool {
		match self {
			Self::Instance(segments) => segments == path,
			Self::File(files) => node.file_paths.iter().any(|path| files.contains(path)),
		}
	}
}

impl Why {
	fn query(&self, config: &Config, base: &Path, input: &str) -> Result<Query> {
		if self.instance {
			let path = input.strip_prefix("game/").unwrap_or(input);
			if path.split('/').any(str::is_empty) {
				return Err("Usa nombres de instancia separados con /.".into());
			}
			return Ok(Query::Instance(path.split('/').map(str::to_owned).collect()));
		}
		let file = base.join(input);
		if !file.is_file() {
			return Err(format!("Falta el archivo {}.", file.display()).into());
		}
		let root = env::current_dir()?;
		let file = file.canonicalize()?;
		let relative = file
			.strip_prefix(root)
			.map_err(|_| "El archivo debe pertenecer al proyecto.")?;
		let project = &config.project;
		let mut paths = vec![relative.to_owned()];
		if project.language == Language::Typescript
			&& matches!(relative.extension().and_then(|s| s.to_str()), Some("ts" | "tsx"))
			&& let Ok(module) = relative.strip_prefix(project.source())
		{
			let output = project.mount_root().join(module);
			paths.push(output.with_extension("luau"));
			paths.push(output.with_extension("lua"));
		}
		Ok(Query::File(paths))
	}

	pub fn run(self) -> Result<u8> {
		let input = match (&self.query, self.from_editor) {
			(None, true) => env::var("LUNARC_EDITOR_FILE")
				.ok()
				.filter(|p| !p.is_empty())
				.ok_or("Abre un archivo del proyecto en el editor.")?,
			(Some(path), false) => path.clone(),
			_ => return Err("Indica una ruta o usa --from-editor con el archivo activo.".into()),
		};
		let base = if let Some(project) = &self.project {
			env::set_current_dir(project)?;
			env::current_dir()?
		} else {
			let base = env::current_dir()?;
			env::set_current_dir(ProjectDir::default().root()?)?;
			base
		};
		ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::Relaxed))?;
		let config = Config::load()?;
		let places = sourcemap::places(&config, self.place.as_ref())?;
		let query = self.query(&config, &base, &input)?;
		let status = sourcemap::prepare(&config, self.no_compile)?;
		if status != 0 {
			return Ok(status);
		}
		let mut mounts = Vec::new();
		for place in places {
			let tree = sourcemap::read(&config, place)?;
			tree.visit(&mut |node, path| {
				if query.matches(node, path) {
					mounts.push(Mount {
						place: place.alias.clone(),
						path: path.to_owned(),
						class_name: node.class_name.clone(),
						files: node.file_paths.clone(),
					});
				}
			});
		}
		if self.json {
			writeln!(io::stdout(), "{}", serde_json::json!({"query":input, "mounts":mounts}))?;
		} else if mounts.is_empty() {
			writeln!(
				io::stderr(),
				"Sin montajes para {input}. Comprueba las rutas de Rojo y project.source."
			)?;
		} else {
			for mount in &mounts {
				let files = mount
					.files
					.iter()
					.map(|p| p.display().to_string())
					.collect::<Vec<_>>()
					.join(", ");
				writeln!(
					io::stdout(),
					"{} · game/{} · {} · {files}",
					mount.place,
					mount.path.join("/"),
					mount.class_name
				)?;
			}
		}
		Ok(u8::from(mounts.is_empty()))
	}
}
