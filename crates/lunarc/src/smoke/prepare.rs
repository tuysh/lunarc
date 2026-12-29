use std::fs::{self, DirBuilder, File};
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::{Value, json};

use super::{LIMIT, OBSERVER, Prepare, SCHEMA, Settings, Trial};
use crate::cloud::local;
use crate::manifest::{self, Config};
use crate::studio::open;
use crate::{Result, runner, sha256, sourcemap};

fn create(path: &Path) -> Result<File> {
	let mut opts = File::options();
	opts.write(true).create_new(true);
	#[cfg(unix)]
	{
		use std::os::unix::fs::OpenOptionsExt as _;
		opts.mode(0o600);
	}
	Ok(opts.open(path)?)
}

fn expectation(path: Option<String>, client: bool) -> Result<String> {
	let Some(path) = path else { return Ok(String::new()) };
	let mut parts = path.split('/');
	let root = parts.next().unwrap_or_default();
	let supported = matches!(root, "Workspace" | "ReplicatedStorage" | "Lighting" | "SoundService")
		|| client && root == "PlayerGui"
		|| !client && matches!(root, "ServerScriptService" | "ServerStorage");
	if !supported
		|| !path.contains('/')
		|| path.len() > 512
		|| path.chars().any(char::is_control)
		|| parts.any(|p| p.trim() != p || matches!(p, "" | "." | ".."))
	{
		return Err(if client {
			"Revisa --expect-client. Usa una ruta desde PlayerGui, Workspace, ReplicatedStorage, Lighting o SoundService, separada por /."
		} else {
			"Revisa --expect-server. Usa una ruta desde Workspace, ReplicatedStorage, ServerScriptService, ServerStorage, Lighting o SoundService, separada por /."
		}.into());
	}
	Ok(path)
}

fn instrument(stage: &Path, settings: &Settings, id: &str, bytes: &[u8]) -> Result<Vec<u8>> {
	fs::write(stage.join("original"), bytes)?;
	fs::write(stage.join("observer.luau"), OBSERVER)?;
	let mut params = serde_json::to_value(settings)?;
	params["id"] = json!(id);
	fs::write(stage.join("settings.json"), serde_json::to_vec(&params)?)?;
	fs::write(stage.join("instrument.luau"), include_str!("instrument.luau"))?;
	run_lune(stage)?;
	let file = stage.join("trial");
	if settings.xml {
		fs::write(&file, super::xml::insert(stage, id, bytes)?)?;
		run_lune(stage)?;
	}
	let meta = fs::symlink_metadata(&file)?;
	if !meta.is_file() || meta.len() == 0 || meta.len() > LIMIT {
		return Err("Lune no generó una copia válida de hasta 100 MiB.".into());
	}
	Ok(fs::read(file)?)
}

fn run_lune(stage: &Path) -> Result<()> {
	let mut command = Command::new("lune");
	command
		.current_dir(stage)
		.args(["run", "instrument.luau"])
		.env_remove("ROBLOX_API_KEY")
		.stdin(Stdio::null())
		.stdout(Stdio::null())
		.stderr(Stdio::null());
	if runner::review(command, Duration::from_secs(60))? != 0 {
		return Err("Lune no pudo preparar y releer la copia. Comprueba el lugar original, sin observadores de smoke, y lunarc setup --verify.".into());
	}
	Ok(())
}

impl Prepare {
	pub(super) fn prepare(self, root: &Path, config: &Config) -> Result<Value> {
		if !(1..=30).contains(&self.seconds) {
			return Err("Indica entre 1 y 30 segundos para --seconds.".into());
		}
		let server = expectation(self.expect_server, false)?;
		let client = expectation(self.expect_client, true)?;
		let place = sourcemap::single(config, self.place.as_ref())?;
		let folder = manifest::destination(&self.out, "--out")?;
		if self.out.ancestors().any(Path::is_symlink)
			|| folder.try_exists()?
			|| folder.parent().is_none_or(|p| !p.is_dir())
			|| config.places.iter().any(|p| root.join(&p.output).starts_with(&folder))
			|| folder.starts_with(root.join(config.project.source()))
		{
			return Err("Elige una carpeta nueva, fuera de las fuentes, con padre existente y sin enlaces.".into());
		}
		let bytes = local::read(&place.output, LIMIT).map_err(|_| {
			format!(
				"Revisa el lugar de hasta 100 MiB o ejecuta lunarc build {}.",
				place.alias
			)
		})?;
		let binary = bytes.starts_with(b"<roblox!\x89\xff\r\n\x1a\n");
		if place.output.extension().and_then(|ext| ext.to_str()) != Some(if binary { "rbxl" } else { "rbxlx" }) {
			return Err("Se necesita un .rbxl o .rbxlx cuyo formato coincida con la extensión.".into());
		}
		let mut builder = tempfile::Builder::new();
		#[cfg(unix)]
		{
			use std::os::unix::fs::PermissionsExt as _;
			builder.permissions(fs::Permissions::from_mode(0o700));
		}
		let stage = builder.prefix("lunarc-play-").rand_bytes(20).tempdir()?;
		let settings = Settings {
			schema: SCHEMA.to_owned(),
			nonce: stage
				.path()
				.file_name()
				.ok_or("Falta la carpeta temporal.")?
				.to_string_lossy()
				.into_owned(),
			place: place.alias.clone(),
			source_sha256: sha256(&bytes)?,
			seconds: self.seconds,
			server,
			client,
			xml: !binary,
		};
		let file = folder.join(settings.name());
		let launcher = self
			.open
			.then(|| open::plan_file(root, &file, self.launcher, false))
			.transpose()?;
		let id = settings.key()?;
		let copy = instrument(stage.path(), &settings, &id, &bytes)?;
		let trial = Trial {
			id,
			settings,
			copy_sha256: sha256(&copy)?,
		};
		let dir = &mut DirBuilder::new();
		#[cfg(unix)]
		{
			use std::os::unix::fs::DirBuilderExt as _;
			dir.mode(0o700);
		}
		dir.create(&folder)?;
		// Keep the disposable build out of Git without changing the project's rules.
		let name = trial.settings.name();
		writeln!(
			create(&folder.join(".gitignore"))?,
			"/.gitignore\n/smoke.json\n/{name}\n/{name}.lock"
		)?;
		create(&file)?.write_all(&copy)?;
		serde_json::to_writer_pretty(create(&folder.join("smoke.json"))?, &trial)?;
		if let Some(mut command) = launcher {
			command.env_remove("ROBLOX_API_KEY");
			open::start(&mut command)?;
		}
		Ok(json!({
			"kind":"smoke","state":"prepared","phase":"prepared","ok":true,"passed":false,
			"roundTrip":false,"place":place.alias,"file":file,
			"launchRequested":self.open,"trial":trial,
			"hint":"Prueba preparada. Inicia Play con un cliente. No guardes ni publiques la copia. Usa lunarc smoke check CARPETA."
		}))
	}
}
