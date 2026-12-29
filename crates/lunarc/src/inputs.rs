//! Translate the manifest into compiler and Rojo inputs without editing user files.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use tempfile::{Builder, NamedTempFile, TempPath};

use crate::manifest::{Config, Language, Layout, Place, project_file};
use crate::{Result, rojo};

/// The generated files live next to the sources so relative paths, `node_modules` and
/// project-local settings resolve exactly as for a regular tsconfig or Rojo project.
#[derive(Default)]
pub struct Inputs {
	files: Vec<TempPath>,
	#[cfg(unix)]
	compiler_locks: Vec<fs::File>,
}

// A live compiler owns the temporary inputs until Inputs removes them.
// This advisory lock is only a hint for doctor. persist_noclobber below
// remains the authority even on filesystems without support for flock.
#[cfg(unix)]
pub fn compiler_locked(path: &Path) -> bool {
	use rustix::fs::{Mode, OFlags, open};

	let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY;
	let Ok(fd) = open(path, flags, Mode::empty()) else {
		return false;
	};
	let file = fs::File::from(fd);
	file.metadata().is_ok_and(|meta| meta.is_file())
		&& matches!(file.try_lock_shared(), Err(fs::TryLockError::WouldBlock))
}

#[cfg(not(unix))]
pub const fn compiler_locked(_: &Path) -> bool {
	false
}

#[derive(Clone, Copy)]
pub enum RojoTask<'a> {
	Build(&'a Path),
	Serve(u16),
}

impl Inputs {
	// Compiler cache keys include both config filenames. Keep them stable across
	// invocations and never replace a user file or another live session's inputs.
	fn compiler_file(&mut self, name: &Path, content: &Value) -> Result<PathBuf> {
		let mut file = NamedTempFile::new_in(".")?;
		file.write_all(&serde_json::to_vec_pretty(content)?)?;
		#[cfg(unix)]
		let locked = file.as_file().try_lock().is_ok();
		let input = file.persist_noclobber(name).map_err(|e| {
			format!(
				"No se pudo crear {}. Comprueba si hay otra compilación activa. {e}",
				name.display()
			)
		})?;
		self.files.push(TempPath::try_from_path(name)?);
		#[cfg(unix)]
		if locked {
			self.compiler_locks.push(input);
		}
		#[cfg(not(unix))]
		drop(input);
		Ok(name.into())
	}

	fn tsconfig(&mut self, config: &Config, checking: bool) -> Result<PathBuf> {
		let project = &config.project;
		let base = project
			.tsconfig
			.as_deref()
			.unwrap_or_else(|| Path::new("tsconfig.json"));
		let mut value = if base.is_file() {
			if project.output.is_none() && project.source.is_none() && config.compiler.incremental.is_none() {
				return Ok(base.to_owned());
			}
			json!({ "extends": format!("./{}", base.display()), "compilerOptions": {} })
		} else {
			json!({
				"compilerOptions": {
					"noLib": true, "strict": true, "module": "commonjs", "moduleResolution": "Node",
					"moduleDetection": "force", "target": "ESNext", "resolveJsonModule": true,
					"allowSyntheticDefaultImports": true, "downlevelIteration": true,
					"typeRoots": ["node_modules/@rbxts"], "rootDir": "src", "outDir": "out",
					"incremental": true
				},
				"include": ["src"]
			})
		};
		if let Some(source) = &project.source {
			value["include"] = json!([source]);
			value["compilerOptions"]["rootDir"] = json!(source);
		}
		let opts = &mut value["compilerOptions"];
		if let Some(output) = &project.output {
			opts["outDir"] = json!(output);
		}
		if let Some(incremental) = config.compiler.incremental {
			opts["incremental"] = json!(incremental);
		}
		if opts["incremental"] == true {
			opts["tsBuildInfoFile"] = json!(".rotor/lunarc.tsbuildinfo");
		} else if opts["incremental"] == false {
			// The base may specify an explicit build info path requiring incremental.
			opts["tsBuildInfoFile"] = Value::Null;
		}
		// Checks can run beside an active dev session without using its cache or lock.
		if checking {
			return self.temporary_json(".lunarc-check-", ".json", &value);
		}
		self.compiler_file(Path::new(".lunarc.tsconfig.json"), &value)
	}

	fn typescript(&mut self, config: &Config, binary: &Path, action: &str) -> Result<Command> {
		let mut command = Command::new(binary);
		command.arg(action).arg(self.tsconfig(config, action == "check")?);
		if let Some(workers) = config.compiler.workers() {
			command
				.env("RAYON_NUM_THREADS", workers.to_string())
				.arg("--checkers")
				.arg(workers.to_string());
		}
		Ok(command)
	}

	pub fn check(&mut self, config: &Config, binary: &Path) -> Result<Command> {
		self.typescript(config, binary, "check")
	}

	// Sloptor needs strict JSON. Keep relative $path entries valid by creating the
	// compiler-only copy next to the original. Rojo always reads the original.
	fn compiler_project(&mut self, path: &Path, editor: bool) -> Result<PathBuf> {
		let text = fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
		if path.extension().is_none_or(|ext| ext != "jsonc") && serde_json::from_str::<Value>(&text).is_ok() {
			return Ok(path.to_owned());
		}
		let value = rojo::parse_project(path, &text)?;
		let name = path.with_file_name(".lunarc-compiler.project.json");
		let parent = std::path::absolute(&name)?
			.parent()
			.ok_or("Falta carpeta de Rojo.")?
			.canonicalize()?;
		if !parent.starts_with(std::env::current_dir()?) {
			return Err("El proyecto JSONC de Rojo debe estar dentro del juego.".into());
		}
		if editor {
			return self.temporary_json_in(&parent, ".lunarc-lsp-", ".json", &value);
		}
		self.compiler_file(&name, &value)
	}

	pub fn compiler(&mut self, config: &Config, binary: &Path) -> Result<Command> {
		let mut command = self.typescript(config, binary, "build")?;
		self.compiler_map(config, &mut command, false)?;
		Ok(command)
	}

	/// Like check, an editor must coexist with the active compiler. Private
	/// inputs are removed with this session and never match *.project.json.
	pub fn lsp(&mut self, config: &Config, binary: &Path) -> Result<Command> {
		let mut command = Command::new(binary);
		command.arg("lsp").arg("--project").arg(self.tsconfig(config, true)?);
		self.compiler_map(config, &mut command, true)?;
		if let Some(workers) = config.compiler.workers() {
			command.env("RAYON_NUM_THREADS", workers.to_string());
		}
		Ok(command)
	}

	fn compiler_map(&mut self, config: &Config, command: &mut Command, editor: bool) -> Result<()> {
		let default = project_file("default");
		if let Some(path) = &config.compiler.rojo {
			command.arg("--rojo").arg(self.compiler_project(path, editor)?);
		} else if default.is_file() {
			let path = self.compiler_project(&default, editor)?;
			if path != default || editor {
				command.arg("--rojo").arg(path);
			}
		} else if !config.places.is_empty() {
			// Resolve imports against all maps even when only packaging one.
			let project = if let [
				Place {
					layout: Layout::File(path),
					..
				},
			] = config.places.as_slice()
			{
				self.compiler_project(path, editor)?
			} else {
				let value = tree(config, &config.places, config.project.mount_root())?;
				if editor {
					self.temporary_json(".lunarc-lsp-", ".json", &value)?
				} else {
					self.compiler_file(Path::new(".lunarc-compiler.project.json"), &value)?
				}
			};
			command.arg("--rojo").arg(project);
		}
		Ok(())
	}

	pub fn rojo_task(&mut self, config: &Config, place: &Place, task: RojoTask<'_>) -> Result<Command> {
		let file = self.rojo(config, place)?;
		Ok(rojo_command(&file, task))
	}

	pub fn rojo(&mut self, config: &Config, place: &Place) -> Result<PathBuf> {
		if let Layout::File(file) = &place.layout {
			return Ok(file.clone());
		}
		let value = project_at(config, place, config.project.mount_root())?;
		self.temporary_json(".lunarc-", ".project.json", &value)
	}

	fn temporary_json(&mut self, prefix: &str, suffix: &str, value: &Value) -> Result<PathBuf> {
		self.temporary_json_in(Path::new("."), prefix, suffix, value)
	}

	fn temporary_json_in(&mut self, directory: &Path, prefix: &str, suffix: &str, value: &Value) -> Result<PathBuf> {
		let mut file = Builder::new().prefix(prefix).suffix(suffix).tempfile_in(directory)?;
		file.write_all(&serde_json::to_vec_pretty(value)?)?;
		let name = file.path().to_owned();
		self.files.push(file.into_temp_path());
		Ok(name)
	}
}

pub fn rojo_command(file: &Path, task: RojoTask<'_>) -> Command {
	let mut command = Command::new(std::env::var_os("LUNARC_ROJO").unwrap_or_else(|| "rojo".into()));
	match task {
		RojoTask::Serve(port) => command
			.arg("serve")
			.arg(file)
			.args(["--address", "127.0.0.1", "--port"])
			.arg(port.to_string()),
		RojoTask::Build(output) => command.arg("build").arg(file).arg("-o").arg(output),
	};
	command
}

pub fn project_at(config: &Config, place: &Place, output: &Path) -> Result<Value> {
	let mut value = tree(config, std::slice::from_ref(place), output)?;
	value["name"] = json!(format!("{}-{}", config.name(), place.alias));
	Ok(value)
}

// Only the compiler needs a combined view. Rojo always receives each original
// project's own properties, assets and services.
fn merge_paths(node: &mut Value, incoming: &Value, dir: &Path, target: &str) -> Result<()> {
	let Some(fields) = incoming.as_object() else {
		return Ok(());
	};
	if node.is_null() {
		*node = json!({});
	}
	for (name, value) in fields {
		match name.as_str() {
			"$className" if node[name].is_null() => node[name] = value.clone(),
			"$path" => {
				let path = value
					.as_str()
					.or_else(|| value["optional"].as_str())
					.ok_or("Se esperaba una ruta de Rojo")?;
				mount(node, target, &dir.join(path))?;
			}
			_ if !name.starts_with('$') => merge_paths(&mut node[name], value, dir, &format!("{target}.{name}"))?,
			_ => {}
		}
	}
	Ok(())
}

fn mount(node: &mut Value, target: &str, path: &Path) -> Result<()> {
	if let Some(old) = node["$path"].as_str()
		&& std::path::absolute(old)? != std::path::absolute(path)?
	{
		return Err(format!("Rutas distintas para {target}. Usa destinos únicos o define compiler.rojo.").into());
	}
	node["$path"] = json!(path);
	Ok(())
}

/// Exercise the compiler's combined mapping without creating any inputs.
pub fn validate_trees(config: &Config) -> Result<()> {
	if config.project.language == Language::Typescript
		&& config.compiler.rojo.is_none()
		&& !project_file("default").is_file()
	{
		tree(config, &config.places, config.project.mount_root())?;
	}
	Ok(())
}

fn tree(config: &Config, places: &[Place], output: &Path) -> Result<Value> {
	let mut root = json!({ "$className": "DataModel" });
	if config.project.language == Language::Typescript && places.iter().any(|p| matches!(p.layout, Layout::Paths(_))) {
		root["ReplicatedStorage"] = json!({"rbxts_include": {
			"$path": "include",
			"node_modules": { "$className": "Folder", "@rbxts": { "$path": "node_modules/@rbxts" } }
		}});
	}
	for place in places {
		match &place.layout {
			Layout::File(path) => {
				let project = rojo::read_project(path)?;
				merge_paths(
					&mut root,
					&project["tree"],
					path.parent().unwrap_or_else(|| Path::new(".")),
					"tree",
				)?;
			}
			Layout::Paths(paths) => {
				for (target, folder) in paths {
					let mut child = &mut root;
					for part in target.split('.') {
						child = &mut child[part];
					}
					mount(child, target, &output.join(folder))?;
				}
			}
		}
	}
	Ok(json!({ "name": config.name(), "tree": root }))
}
