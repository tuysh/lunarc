//! Narrow Studio bridge for the bundled scene solver. An editor command
//! always targets one window, checks Edit again and never retries a mutation.
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};

mod response;

use super::assets::wire;
use super::probe::{self, Report, Session};
use super::profile::Profile;
use crate::manifest::ProjectDir;
use crate::{Result, scene, sha256};

const SCHEMA: &str = "La herramienta execute_luau debe permitir código, studio_id y datamodel_type Edit.";
const INVALID: &str = "Studio no devolvió el resultado esperado. Revisa la ventana y los permisos MCP.";
pub const UNKNOWN: &str =
	"No se confirmó el resultado en Studio. Inspecciona la escena y el historial antes de repetir la operación.";

pub struct Target {
	pub root: PathBuf,
	pub id: String,
	pub timeout: u16,
	profile: Profile,
}

impl Target {
	pub fn bind(id: String, project: Option<PathBuf>, timeout: Option<u16>) -> Result<Self> {
		let timeout = timeout.unwrap_or(30);
		if !(1..=120).contains(&timeout) || wire::identifier(&Value::String(id.clone())).is_none() {
			return Err("Usa un --studio-id de lunarc mcp studios y un --timeout entre 1 y 120 segundos.".into());
		}
		let root = if let Some(dir) = project {
			let path = dir.canonicalize()?;
			if !path.join("lunarc.toml").is_file() {
				return Err("Falta lunarc.toml en --project.".into());
			}
			path
		} else {
			ProjectDir::default().root()?
		};
		let profile = Profile::load(&root)?;
		if matches!(profile, Profile::None) {
			return Err("Usa lunarc mcp setup para conectar este proyecto con Studio.".into());
		}
		Ok(Self {
			root,
			id,
			timeout,
			profile,
		})
	}

	pub fn execute(&self, request: &Value, confirmation: Option<&str>) -> Result<Value> {
		let mut cmd = self.profile.command()?;
		cmd.env_remove("ROBLOX_API_KEY");
		let profile = sha256(&serde_json::to_vec(&(&self.root, &self.profile))?)?;
		let target = self.id.clone();
		let expected = confirmation.map(str::to_owned);
		let args = request.clone();
		let attempted = Arc::new(AtomicBool::new(false));
		let flag = Arc::clone(&attempted);
		let result = probe::with_session(cmd, self.timeout, move |session, report| {
			let window = wire::select(session, &report, Some(&target))?;
			let field = code_field(&report)?;
			ensure_edit(session, &report, &target)?;
			let mut plan = query(session, field, &target, &args, None)?;
			if expected.is_some() && plan["ok"] == true && plan["editable"] == false {
				return Err(scene::reason("noRevision").into());
			}
			if plan["ok"] != true || args["action"] == "list" || plan["editable"] == false {
				return Ok(plan);
			}
			let revision = plan.as_object_mut().and_then(|p| p.remove("revision")).ok_or(INVALID)?;
			let guard = revision
				.as_str()
				.filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
				.ok_or(INVALID)?;
			let scope = sha256(&serde_json::to_vec(&(profile, &window, guard))?)?;
			let code = scene::intent(&args, &scope)?;
			let Some(confirm) = expected else {
				plan["confirmation"] = code.into();
				return Ok(plan);
			};
			if confirm != code {
				return Err(scene::CHANGED.into());
			}
			// The second request repeats all checks inside Studio, including the
			// geometry hash, with no yield between validation and PivotTo.
			flag.store(true, Ordering::SeqCst);
			let mut applied = query(session, field, &target, &args, Some(guard))?;
			if applied["ok"] == true
				&& (applied["applied"] != true || applied["history"] != "committed" || applied["revision"] != revision)
			{
				return Err(UNKNOWN.into());
			}
			if let Some(obj) = applied.as_object_mut() {
				obj.remove("revision");
			}
			Ok(applied)
		});
		match result {
			Ok(mut data) => {
				data["source"] = "studio".into();
				Ok(data)
			}
			Err(_) if attempted.load(Ordering::SeqCst) => Err(UNKNOWN.into()),
			Err(err) => Err(err),
		}
	}
}

fn code_field(report: &Report) -> Result<&'static str> {
	report.require("execute_luau")?;
	let input = report.execute_input.as_ref().ok_or(SCHEMA)?;
	let props = &input["properties"];
	let field = ["code", "script", "luau"]
		.into_iter()
		.find(|k| props[*k]["type"] == "string")
		.ok_or(SCHEMA)?;
	let side = &props["datamodel_type"];
	if props["studio_id"].is_null()
		|| side.is_null()
		|| side["enum"]
			.as_array()
			.is_some_and(|names| !names.iter().any(|s| s == "Edit"))
		|| input["required"].as_array().is_some_and(|keys| {
			keys.iter()
				.any(|k| k != field && k != "studio_id" && k != "datamodel_type")
		}) {
		return Err(SCHEMA.into());
	}
	Ok(field)
}

fn ensure_edit(session: &mut Session, report: &Report, id: &str) -> Result<()> {
	report.require("get_studio_state")?;
	let reply = session.call("get_studio_state", &json!({"studio_id":id}))?;
	if reply["isError"] == true {
		return Err("No se pudo consultar el estado de Studio.".into());
	}
	// Versions vary between structured results and a human-readable state.
	// The in-engine IsEdit check is mandatory even when this looks idle.
	let parsed = reply["content"][0]["text"]
		.as_str()
		.and_then(|s| serde_json::from_str::<Value>(s).ok());
	let mut info = reply.get("structuredContent").or(parsed.as_ref()).unwrap_or(&reply);
	if info["result"].is_object() {
		info = &info["result"];
	}
	for key in ["play_state", "playState", "state"] {
		if info[key].as_str().is_some_and(|v| {
			matches!(
				v.to_ascii_lowercase().as_str(),
				"play" | "playing" | "paused" | "running" | "simulation"
			)
		}) {
			return Err(scene::reason("editOnly").into());
		}
	}
	if ["is_playing", "isPlaying", "isRunning", "isPaused"]
		.iter()
		.any(|key| info[*key] == true)
		|| info["datamodel_types"]
			.as_array()
			.is_some_and(|items| !items.iter().any(|s| s == "Edit"))
	{
		return Err(scene::reason("editOnly").into());
	}
	Ok(())
}

fn script(request: &Value, guard: Option<&str>) -> Result<String> {
	let mut encoded = String::new();
	for byte in serde_json::to_vec(request)? {
		write!(encoded, "\\{byte:03}")?;
	}
	let commit = if guard.is_some() {
		include_str!("../scene/commit.luau")
	} else {
		""
	};
	Ok(include_str!("../scene/studio.luau")
		.replace("-- LUNARC_SCENE", scene::KERNEL)
		.replace("-- LUNARC_COMMIT", commit)
		.replace(
			"__EXPECTED__",
			&guard.map_or_else(|| "nil".into(), |value| format!("\"{value}\"")),
		)
		.replace("__REPLY__", "http:JSONEncode(report)")
		.replace("__REQUEST__", &format!("http:JSONDecode(\"{encoded}\")")))
}

fn query(session: &mut Session, field: &str, id: &str, request: &Value, guard: Option<&str>) -> Result<Value> {
	let code = script(request, guard)?;
	let data = wire::payload(
		session,
		"execute_luau",
		&json!({"studio_id":id,"datamodel_type":"Edit",(field):code}),
	)?;
	response::validated(data, request, guard.is_some())
}
