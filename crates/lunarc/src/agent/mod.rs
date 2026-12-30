//! Project-scoped local MCP tools. No Studio connection or Open Cloud
//! credentials are necessary. The owner binds all file inputs at startup.

mod catalog;
mod log;
pub mod protocol;
mod review;

use std::env;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::manifest::{self, Config, ProjectDir};
use crate::{Result, cloud, studio};

#[derive(Debug, usage_rs::Args)]
pub struct Agent {
	#[usage(flatten)]
	project: ProjectDir,
	/// Solo imprime la configuración MCP del cliente. No modifica sus archivos.
	#[usage(
		long,
		choices("json", "codex", "claude", "vscode", "cursor", "zed"),
		conflicts = "--list"
	)]
	config: Option<String>,
	/// Lista las herramientas MCP disponibles como JSON sin iniciar el servidor.
	#[usage(long)]
	list: bool,
	/// Autoriza una entrega, las escenas de Blender o un informe de model map o model verify.
	#[usage(long, value_name = "ENTREGA", value_hint = usage_rs::ValueHint::FilePath)]
	map: Option<PathBuf>,
	/// Autoriza una única ruta de registro de Studio. Comparte solo ubicaciones y recuentos.
	#[usage(long, value_name = "REGISTRO", value_hint = usage_rs::ValueHint::FilePath)]
	log: Option<PathBuf>,
	/// Habilita la revisión de esta prueba de Play y del registro autorizado con --log.
	#[usage(long, requires = "--log", value_name = "CARPETA", value_hint = usage_rs::ValueHint::DirPath)]
	smoke: Option<PathBuf>,
	/// Autoriza el resumen de una comparación de interfaz (carpeta o ui.json).
	#[usage(long, value_name = "PANTALLAS", value_hint = usage_rs::ValueHint::FilePath)]
	ui: Option<PathBuf>,
	/// Autoriza solo un informe JSON de model motion, sin acceso a Blender ni a la animación.
	#[usage(long, value_name = "INFORME", value_hint = usage_rs::ValueHint::FilePath)]
	motion: Option<PathBuf>,
	/// Autoriza el resumen de una comparación de rendimiento (carpeta o profile.json).
	#[usage(long, value_name="RENDIMIENTO",value_hint=usage_rs::ValueHint::FilePath)]
	profile: Option<PathBuf>,
	/// Autoriza un lugar, registro de lighting probe o informe JSON para revisar iluminación.
	#[usage(long,value_name="LUZ",value_hint=usage_rs::ValueHint::FilePath)]
	lighting: Option<PathBuf>,
	/// Autoriza un GLB o informe de lighting pbr para leer materiales sin compartir imágenes.
	#[usage(long,value_name="GLB_O_INFORME",value_hint=usage_rs::ValueHint::FilePath)]
	pbr: Option<PathBuf>,
	/// Presupuesto por diagnóstico compacto en bytes (512 a 16384).
	#[usage(long, default = "1600")]
	max_bytes: usize,
}

struct Server {
	launcher: PathBuf,
	map: Option<PathBuf>,
	log: Option<PathBuf>,
	smoke: Option<crate::smoke::Binding>,
	ui: Option<PathBuf>,
	profile: Option<PathBuf>,
	lighting: Option<PathBuf>,
	motion: Option<PathBuf>,
	pbr: Option<PathBuf>,
	budget: usize,
}

pub type Answer = std::result::Result<Value, &'static str>;

fn regular(path: &Path) -> bool {
	!path.ancestors().any(Path::is_symlink) && path.is_file()
}

fn bound(path: &Path, report: Option<&str>) -> Result<PathBuf> {
	let mut file = std::path::absolute(path)?;
	if let Some(name) = report
		&& file.is_dir()
	{
		file.push(name);
	}
	if !regular(&file) || report.is_some_and(|name| file.file_name().is_none_or(|n| n != name)) {
		return Err("Elige un registro, informe o lugar normal, sin enlaces simbólicos.".into());
	}
	Ok(file.canonicalize()?)
}

fn bound_motion(path: &Path) -> Result<PathBuf> {
	if path.extension().is_none_or(|ext| ext != "json") {
		return Err("Usa --motion con un informe .json de model motion.".into());
	}
	bound(path, None)
}

fn bound_map(path: &Path) -> Result<PathBuf> {
	// The CLI can also emit a scene catalogue or a dry-run to a named
	// JSON file. Only an explicit operator binding can broaden this choice.
	if !path.is_dir() && path.extension().is_some_and(|ext| ext == "json") {
		return bound(path, None);
	}
	bound(path, Some("map.json"))
}

fn project() -> Result<Config> {
	let bytes = cloud::local::read(Path::new(manifest::FILE), 1024 * 1024)?;
	Config::parse(std::str::from_utf8(&bytes)?)
}

impl Agent {
	pub fn run(self) -> Result<u8> {
		let root = self.project.root()?;
		if !(512..=16_384).contains(&self.max_bytes) {
			return Err("Usa --max-bytes entre 512 y 16384.".into());
		}
		let mut server = Server {
			launcher: studio::client::launcher()?.canonicalize()?,
			motion: self.motion.as_deref().map(bound_motion).transpose()?,
			pbr: self.pbr.as_deref().map(|p| bound(p, None)).transpose()?,
			lighting: self.lighting.as_deref().map(|p| bound(p, None)).transpose()?,
			map: self.map.as_deref().map(bound_map).transpose()?,
			profile: self
				.profile
				.as_deref()
				.map(|p| bound(p, Some("profile.json")))
				.transpose()?,
			ui: self.ui.as_deref().map(|p| bound(p, Some("ui.json"))).transpose()?,
			log: self.log.as_deref().map(|p| bound(p, None)).transpose()?,
			smoke: None,
			budget: self.max_bytes,
		};
		env::set_current_dir(&root)?;
		let config = project()
			.map_err(|_| "Revisa lunarc.toml. Debe ser un manifiesto válido, sin enlaces y de hasta 1 MiB.")?;
		server.smoke = self
			.smoke
			.map(|folder| crate::smoke::Binding::bind(&config, folder))
			.transpose()?;
		if let Some(format) = self.config {
			let mut args = vec![
				"agent".to_owned(),
				root.to_str().ok_or("Usa una ruta UTF-8.")?.to_owned(),
			];
			for (flag, selected) in [
				("--map", server.map.as_ref()),
				("--log", server.log.as_ref()),
				("--smoke", server.smoke.as_ref().map(|s| &s.folder)),
				("--ui", server.ui.as_ref()),
				("--profile", server.profile.as_ref()),
				("--motion", server.motion.as_ref()),
				("--lighting", server.lighting.as_ref()),
				("--pbr", server.pbr.as_ref()),
			] {
				if let Some(path) = selected {
					args.push(flag.to_owned());
					args.push(path.to_str().ok_or("Usa una ruta UTF-8.")?.to_owned());
				}
			}
			if server.budget != 1600 {
				args.extend(["--max-bytes".to_owned(), server.budget.to_string()]);
			}
			let config = studio::client::entry("lunarc", &format, &server.launcher, &args)?;
			io::stdout().write_all(config.as_bytes())?;
		} else if self.list {
			writeln!(io::stdout(), "{}", server.tools())?;
		} else {
			protocol::serve(&mut server)?;
		}
		Ok(0)
	}
}
