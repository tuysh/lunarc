//! Scoped Studio workflows for models. Preview, permission check, one explicit POST and receipt lookup.

mod cloud;
mod file;
mod permissions;
pub(super) mod wire;

use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};

use super::probe::{self, Report, Session};
use super::{Profile, Project};
use crate::Result;
use cloud::Receipt;
use file::Model;
use permissions::Permissions;
use wire::Studio;

pub(super) use wire::failure;

#[derive(Debug, usage_rs::Args)]
pub struct Connection {
	#[usage(flatten)]
	project: Project,
	/// Tiempo máximo de toda la sesión en segundos, entre 1 y 120.
	#[usage(long, default = "30")]
	timeout: u16,
	/// Imprime el resultado en JSON.
	#[usage(long)]
	json: bool,
}

#[derive(Debug, usage_rs::Args)]
pub struct Upload {
	/// Modelo local FBX o GLB. Sin opciones solo se revisa el archivo.
	#[usage(arg, value_name = "MODELO", value_hint = usage_rs::ValueHint::FilePath)]
	file: PathBuf,
	#[usage(flatten)]
	connection: Connection,
	/// Ruta absoluta exacta del modelo en el equipo de Studio.
	#[usage(long)]
	studio_path: Option<String>,
	/// Ventana que devuelve lunarc mcp studios. Obligatoria con --apply.
	#[usage(long)]
	studio_id: Option<String>,
	/// Propietario del juego publicado, user:ID o group:ID.
	#[usage(long)]
	owner: Option<String>,
	/// Nombre del recurso. Por defecto se toma del archivo.
	#[usage(long)]
	name: Option<String>,
	/// Descripción del recurso en Roblox.
	#[usage(long)]
	description: Option<String>,
	/// Exige que la copia local conserve la huella SHA-256 de la vista previa.
	#[usage(long, value_name = "HUELLA")]
	sha256: Option<String>,
	/// Consulta las ventanas y los permisos de Studio sin publicar nada.
	#[usage(long, conflicts = "--apply")]
	check: bool,
	/// Autoriza una única subida permanente al propietario indicado. Sin reintentos.
	#[usage(long)]
	apply: bool,
}

#[derive(Debug, usage_rs::Args)]
pub struct Operation {
	/// Identificador o ruta operations/ID del recibo de Roblox.
	#[usage(arg, value_name = "ID")]
	id: String,
	#[usage(flatten)]
	connection: Connection,
	/// Ventana de Studio en la que se inició la subida.
	#[usage(long)]
	studio_id: String,
}

impl Connection {
	fn connect<T: Send + 'static>(
		&self,
		action: impl FnOnce(&mut Session, Report) -> Result<T> + Send + 'static,
	) -> Result<T> {
		let profile = Profile::load(&self.project.root()?)?;
		probe::with_session(profile.command()?, self.timeout, action)
	}

	pub fn studios(&self) -> Result<u8> {
		let result = self.connect(|session, report| wire::studios(session, &report));
		let list = match result {
			Ok(list) => list,
			Err(err) => return self.failure(&err.to_string(), false),
		};
		if self.json {
			writeln!(io::stdout(), "{}", json!({"ok":true,"studios":list}))?;
		} else {
			for studio in list {
				print_studio(&studio)?;
			}
		}
		Ok(0)
	}

	fn failure(&self, reason: &str, attempted: bool) -> Result<u8> {
		let hint = if attempted {
			" No se repetirá la subida. Revisa Creator Dashboard y las operaciones pendientes antes de volver a enviarla."
		} else {
			""
		};
		if self.json {
			writeln!(
				io::stdout(),
				"{}",
				json!({"ok":false, "uploadAttempted":attempted, "error":format!("{reason}{hint}")})
			)?;
		} else {
			writeln!(io::stderr(), "MCP · {reason}{hint}")?;
		}
		Ok(1)
	}
}

fn print_studio(studio: &Studio) -> Result<()> {
	writeln!(
		io::stdout(),
		"Studio · {} · {} · lugar {}",
		studio.id,
		studio.name,
		studio.place_id.as_deref().unwrap_or("sin ID")
	)?;
	if let Some(owner) = &studio.owner {
		writeln!(io::stdout(), "Propietario · {owner}")?;
	}
	Ok(())
}

fn print_receipt(result: &Receipt, studio_id: &str) -> Result<()> {
	if result.done
		&& let Some(asset) = &result.asset_id
	{
		writeln!(
			io::stdout(),
			"Recurso creado · {asset}. Comprueba la moderación en Creator Dashboard."
		)?;
	} else if let Some(id) = &result.operation {
		writeln!(
			io::stdout(),
			"Operación pendiente · {id}\nConsulta sin volver a subir con lunarc mcp operation {id} --studio-id {studio_id}"
		)?;
	}
	Ok(())
}

impl Operation {
	pub fn run(&self) -> Result<u8> {
		let id = cloud::operation_id(&self.id)?.to_owned();
		let wanted = self.studio_id.clone();
		let result = self.connection.connect(move |session, report| {
			let studio = wire::select(session, &report, Some(&wanted))?;
			cloud::query(session, &report, &studio.id, &id)
		});
		match result {
			Ok(receipt) if self.connection.json => writeln!(io::stdout(), "{}", json!({"ok":true, "receipt":receipt}))?,
			Ok(receipt) => print_receipt(&receipt, &self.studio_id)?,
			Err(err) => return self.connection.failure(&err.to_string(), false),
		}
		Ok(0)
	}
}

struct Review {
	model: Model,
	studio: Option<Studio>,
	permissions: Option<Permissions>,
	request: Option<Value>,
	receipt: Option<Receipt>,
}

impl Review {
	const fn local(model: Model) -> Self {
		Self {
			model,
			studio: None,
			permissions: None,
			request: None,
			receipt: None,
		}
	}

	fn online(
		mut self,
		session: &mut Session,
		report: &Report,
		id: Option<&str>,
		apply: bool,
		attempted: &AtomicBool,
	) -> Result<Self> {
		let studio = wire::select(session, report, id)?;
		if studio.place_id.as_deref() == Some("0") {
			return Err("Abre un lugar que pertenezca a una experiencia publicada antes de usar Open Cloud.".into());
		}
		if let (Some(actual), Some(owner)) = (&studio.owner, &self.model.owner)
			&& actual != owner
		{
			return Err("El propietario de la experiencia no coincide con --owner. No se envió el archivo.".into());
		}
		let permissions = Permissions::query(session, report, &studio.id)?;
		if !permissions.denied() {
			report.require("open_cloud_invoke")?;
			if self.model.studio_path.is_some() && self.model.owner.is_some() {
				let args = cloud::preview(report, &studio.id, &self.model)?;
				if apply {
					self.model.unchanged()?;
					attempted.store(true, Ordering::Release);
					self.receipt = Some(cloud::post(session, &args)?);
				}
				self.request = Some(args);
			}
		}
		self.studio = Some(studio);
		self.permissions = Some(permissions);
		Ok(self)
	}

	fn print(&self, as_json: bool) -> Result<u8> {
		let denied = self.permissions.as_ref().is_some_and(Permissions::denied);
		let mode = if self.receipt.is_some() {
			"upload"
		} else if self.studio.is_some() {
			"check"
		} else {
			"preview"
		};
		let advice =
			"Studio denegó un permiso. Revisa asset:read y asset:write en MCP Permissions. No se hizo ninguna subida.";
		if as_json {
			writeln!(
				io::stdout(),
				"{}",
				json!({
					"mode":mode,"ok":!denied, "model": self.model, "studio": self.studio, "permissions": self.permissions,
					"request": self.request, "receipt": self.receipt, "uploadAttempted":self.receipt.is_some(),
					"error": denied.then_some(advice),
					"sharingHint": self.permissions.as_ref().map(|perms|perms.upload_directories.message()),
				})
			)?;
		} else {
			self.summary()?;
			if denied {
				writeln!(io::stderr(), "{advice}")?;
			}
		}
		Ok(u8::from(denied))
	}

	fn summary(&self) -> Result<()> {
		let model = &self.model;
		writeln!(
			io::stdout(),
			"Modelo · {} · {} bytes · {}\nArchivo local · {}\nSHA-256 · {}",
			model.name,
			model.bytes,
			model.content_type,
			model.file.display(),
			model.sha256
		)?;
		if let Some(path) = &model.studio_path {
			writeln!(
				io::stdout(),
				"Ruta de Studio · {path} · comprueba que corresponde al archivo local"
			)?;
		}
		if let Some(owner) = &model.owner {
			writeln!(io::stdout(), "Propietario indicado · {owner}")?;
		}
		if let Some(studio) = &self.studio {
			print_studio(studio)?;
			if let Some(receipt) = &self.receipt {
				return print_receipt(receipt, &studio.id);
			}
		}
		if let Some(grants) = &self.permissions {
			writeln!(
				io::stdout(),
				"asset:read · {} · asset:write · {}\n{}",
				grants.read.label(),
				grants.write.label(),
				grants.upload_directories.message()
			)?;
		} else {
			writeln!(
				io::stdout(),
				"Vista local · sin conexión a Studio. Usa --check para consultar ventanas y permisos."
			)?;
		}
		writeln!(
			io::stdout(),
			"Sin subida. Solo --apply con --studio-id, --studio-path y --owner autoriza crear un recurso permanente."
		)?;
		Ok(())
	}
}

impl Upload {
	pub fn run(self) -> Result<u8> {
		let apply = self.apply;
		if apply && (self.studio_id.is_none() || self.owner.is_none() || self.studio_path.is_none()) {
			return Err(
				"Una subida permanente requiere --studio-id, --owner y --studio-path. Primero puedes usar --check."
					.into(),
			);
		}
		let model = match Model::inspect(&self.file, self.studio_path, self.name, self.description, self.owner) {
			Ok(model) => model,
			Err(error) => return self.connection.failure(&error.to_string(), false),
		};
		if self
			.sha256
			.as_ref()
			.is_some_and(|hash| !model.sha256.eq_ignore_ascii_case(hash))
		{
			return self.connection.failure(
				"La huella SHA-256 del modelo local no coincide con --sha256. Revisa la exportación.",
				false,
			);
		}
		let review = Review::local(model);
		if !self.check && !apply {
			return review.print(self.connection.json);
		}
		let attempted = Arc::new(AtomicBool::new(false));
		let posting = Arc::clone(&attempted);
		let result = self.connection.connect(move |session, report| {
			review.online(session, &report, self.studio_id.as_deref(), apply, &posting)
		});
		match result {
			Ok(review) => review.print(self.connection.json),
			Err(error) => self
				.connection
				.failure(&error.to_string(), attempted.load(Ordering::Acquire)),
		}
	}
}
