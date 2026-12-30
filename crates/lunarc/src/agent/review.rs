//! Thin adapters around the CLI's existing readers and digest format. Never
//! return the raw child output, stderr, credentials, destinations or plan IDs.

use std::env;
use std::fs::File;
use std::io::{Read as _, Seek as _, Write as _};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::{Value, json};

use super::{Answer, Server, project, regular};
use crate::manifest::{self, Config};
use crate::{Result, context, runner};

const LIMIT: u64 = 16 * 1024 * 1024;
const MANIFEST: &str = "Revisa el manifiesto y los nombres de los mapas con lunarc_project.";
const DIAGNOSIS: &str = "No se pudo resumir el diagnóstico. Revisa el comando localmente.";

fn read(mut file: File) -> Result<Value> {
	file.rewind()?;
	let mut bytes = Vec::new();
	file.take(LIMIT + 1).read_to_end(&mut bytes)?;
	if bytes.len() as u64 > LIMIT {
		return Err("Informe demasiado grande.".into());
	}
	Ok(serde_json::from_slice(&bytes)?)
}

// This is deliberately not a generic command tool. Each case is read-only,
// and the only command-line values from a client are known aliases and levels.
#[derive(Clone, Copy)]
pub(super) enum Review<'a> {
	Assets,
	Editor {
		name: &'a str,
		place: Option<&'a str>,
	},
	Publish {
		environment: &'a str,
		place: Option<&'a str>,
	},
	Logs {
		level: &'a str,
		place: Option<&'a str>,
		bytes: &'a [u8],
	},
}

fn check_place(config: &Config, place: Option<&str>) -> bool {
	place.is_none_or(|p| manifest::check_alias(p).is_ok() && config.places.iter().any(|m| m.alias == p))
}

impl Server {
	pub(super) fn run(&self, action: Review<'_>) -> Result<Value> {
		let config = project()?;
		let tools = self.launcher.with_file_name("target").join("lunarc/bin");
		let output = tempfile::tempfile()?;
		let mut cmd = Command::new(env::current_exe()?);
		cmd.env_clear()
			.env("PATH", env::join_paths([&tools])?)
			.env("LUNARC_LAUNCHER", &self.launcher)
			.env("LUNARC_ROJO", tools.join("rojo"))
			.stderr(Stdio::null())
			.stdout(output.try_clone()?)
			.stdin(Stdio::null());
		let alias = match action {
			Review::Editor { name, place } => {
				let install = self.launcher.with_file_name("target");
				cmd.args(["editor", "status", "--editor", name])
					.env("LUNARC_BIN", install.join("fastrel/sloptor"))
					.env("LUNARC_LUAU_TYPES", install.join("lunarc/globalTypes.None.d.luau"));
				place
			}
			Review::Assets => {
				cmd.args(["assets", "--dry-run"]);
				None
			}
			Review::Publish { environment, place } => {
				manifest::check_alias(environment)?;
				if !config.publish.contains_key(environment) {
					return Err(MANIFEST.into());
				}
				cmd.args(["publish", "--dry-run", "--env", environment]);
				place
			}
			Review::Logs { level, place, bytes } => {
				let mut input = tempfile::tempfile()?;
				input.write_all(bytes)?;
				input.rewind()?;
				cmd.args([
					"logs",
					"--file",
					"-",
					"--level",
					level,
					"--frames-only",
					"--limit",
					"1000",
				])
				.stdin(input);
				place
			}
		};
		if !check_place(&config, alias) {
			return Err(MANIFEST.into());
		}
		if let Some(alias) = alias {
			cmd.args(["--place", alias]);
		}
		cmd.arg("--json");
		let status = runner::review(cmd, Duration::from_secs(25))?;
		if status > 2 {
			return Err(DIAGNOSIS.into());
		}
		read(output)
	}

	pub(super) fn editor(&self, name: &str, place: Option<&str>) -> Answer {
		let report = self
			.run(Review::Editor { name, place })
			.map_err(|_| "Revisa el editor y el alias con lunarc editor status.")?;
		let mut summary = json!({
			"kind": "editor", "ok": report["ok"], "editor":name, "files":report["profiles"][name],
			"tools": report["tools"], "sourcemap":report["sourcemap"], "next": report["next"]
		});
		if summary.to_string().len() > self.budget {
			summary["next"] = json!(["lunarc editor status"]);
			summary["sourcemap"] = json!({"state":report["sourcemap"]["state"]});
			summary["truncated"] = json!(true);
		}
		Ok(summary)
	}

	pub(super) fn brief(&self, place: Option<&str>) -> Answer {
		let config = project().map_err(|_| MANIFEST)?;
		let mut digest = context::agent_project(&config, place, self.budget).map_err(|_| MANIFEST)?;
		let names = |items: Vec<&String>| {
			let selected = items.iter().filter(|n| n.len() <= 128).take(16).collect::<Vec<_>>();
			json!({"names":selected,"omitted":items.len()-selected.len()})
		};
		digest["places"] = names(config.places.iter().map(|p| &p.alias).collect());
		digest["environments"] = names(config.publish.keys().collect());
		digest["assetsConfigured"] = json!(config.assets.is_some());
		digest["installation"] = crate::doctor::installation();
		digest["logBound"] = json!(self.log.is_some());
		digest["mapBound"] = json!(self.map.is_some());
		digest["profileBound"] = json!(self.profile.is_some());
		digest["motionBound"] = json!(self.motion.is_some());
		digest["pbrBound"] = json!(self.pbr.is_some());
		digest["lightingBound"] = json!(self.lighting.is_some());
		digest["uiBound"] = json!(self.ui.is_some());
		digest["smokeBound"] = json!(self.smoke.is_some());
		if let Some(binding) = &self.smoke {
			digest["smokePlace"] = json!(binding.place);
		}
		digest["scope"] = json!("Manifiesto local. No se han ejecutado pruebas ni consultado Roblox.");
		Ok(digest)
	}

	pub(super) fn motion_report(&self, file: &Path, focus: Option<&str>) -> Answer {
		let hint = "Revisa el informe de model motion --json y el identificador del hueso.";
		if !regular(file) {
			return Err(hint);
		}
		let input = crate::trace::logs::open_file(file).map_err(|_| hint)?;
		if input.metadata().map_err(|_| hint)?.len() > 4 * 1024 * 1024 {
			return Err(hint);
		}
		let data = read(input).map_err(|_| hint)?;
		if data["action"] != "motion" {
			return Err(hint);
		}
		context::agent_report(&data, focus, self.budget).map_err(|_| hint)
	}

	pub(super) fn performance(&self, file: &Path) -> Answer {
		let hint = "Revisa el informe local con lunarc profile diff.";
		if !regular(file) {
			return Err(hint);
		}
		let input = crate::trace::logs::open_file(file).map_err(|_| hint)?;
		if input.metadata().map_err(|_| hint)?.len() > 128 * 1024 {
			return Err(hint);
		}
		let data = read(input).map_err(|_| hint)?;
		if data["kind"] != "profile" {
			return Err(hint);
		}
		let mut result = context::agent_report(&data, None, self.budget).map_err(|_| hint)?;
		result["example"] = data["example"].clone();
		Ok(result)
	}

	pub(super) fn interface(&self, file: &Path, focus: Option<&str>) -> Answer {
		let hint = "Revisa ui.json y el identificador C1, C2… con lunarc ui check.";
		if !regular(file) {
			return Err(hint);
		}
		let input = crate::trace::logs::open_file(file).map_err(|_| hint)?;
		if input.metadata().map_err(|_| hint)?.len() > 1024 * 1024 {
			return Err(hint);
		}
		let data = read(input).map_err(|_| hint)?;
		if data["kind"] != "ui" {
			return Err(hint);
		}
		let mut result = context::agent_report(&data, focus, self.budget).map_err(|_| hint)?;
		result["counts"] = data["summary"].clone();
		result["example"] = data["example"].clone();
		result["scope"] =
			json!("Medidas locales. El estado se refiere al conjunto completo. Comprueba el tacto y el foco en Play.");
		Ok(result)
	}

	pub(super) fn assets(&self) -> Answer {
		let data = self.run(Review::Assets).map_err(|_| DIAGNOSIS)?;
		if data["state"] == "invalid" {
			// Classify known local failures, without copying paths or the original error.
			let error = data["error"].as_str().unwrap_or_default();
			return Err(if error.contains("map_mode") {
				"Revisa map_mode en [assets]. Elige el mapa completo o sus zonas."
			} else if error.contains("map.json") || error.contains("GLB") {
				"Revisa el GLB y sus huellas con lunarc model verify."
			} else if error.contains("inventario") || error.contains("lock.json") {
				"Revisa el inventario de ese propietario antes de continuar."
			} else {
				"Revisa [assets], la carpeta y el módulo localmente con lunarc assets."
			});
		}
		let mut result = context::agent_report(&data, None, self.budget).map_err(|_| DIAGNOSIS)?;
		result["state"] = data["state"].clone();
		result["counts"] = data["summary"].clone();
		result["ignored"] = json!(data["ignored"].as_array().map_or(0, Vec::len));
		result["moduleCurrent"] = data["module"]["current"].clone();
		for kind in ["Image", "Audio", "Model"] {
			let n = data["items"]
				.as_array()
				.into_iter()
				.flatten()
				.filter(|v| v["kind"] == kind && v["action"] == "create")
				.count();
			result["newByKind"][kind] = json!(n);
		}
		if let Some(maps) = data["maps"].as_array().filter(|v| !v.is_empty()) {
			let mut totals = [0_u64; 2];
			for map in maps {
				for (count, key) in totals.iter_mut().zip(["selected", "excluded"]) {
					*count = count.saturating_add(map[key].as_u64().unwrap_or_default());
				}
			}
			result["maps"] = json!({"deliveries":maps.len(),"selected":totals[0],"excluded":totals[1]});
		}
		Ok(result)
	}

	pub(super) fn publish(&self, environment: &str, place: Option<&str>) -> Answer {
		let data = self.run(Review::Publish { environment, place }).map_err(|_| MANIFEST)?;
		if data["state"] != "planned" || data["uploadAttempted"] != false {
			return Err(
				"Comprueba el entorno, el alias, el paquete y sus reglas con lunarc publish --env ENTORNO --place MAPA.",
			);
		}
		let mut result = context::agent_report(&data, None, self.budget).map_err(|_| DIAGNOSIS)?;
		result["state"] = json!("planned");
		result["mode"] = data["target"]["mode"].clone();
		result["sharedTargets"] = json!(data["sharedWith"].as_array().map_or(0, Vec::len));
		result["studioOnly"] = data["studioOnly"].clone();
		Ok(result)
	}

	pub(super) fn delivery(&self, file: &Path, focus: Option<&str>) -> Answer {
		let hint = "Revisa map.json y el identificador de la zona, pieza o marcador.";
		if !regular(file) {
			return Err(hint);
		}
		let data = File::open(file)
			.map_err(|_| hint)
			.and_then(|f| read(f).map_err(|_| hint))?;
		if data["action"] == "map-scenes" && focus.is_none() {
			return context::agent_report(&data, None, self.budget).map_err(|_| hint);
		}
		if data["action"] == "verify-map" {
			let mut result = context::agent_report(&data, focus, self.budget)
				.map_err(|_| "Revisa el informe de model verify. Para focus elige una pieza con límites visuales.")?;
			result["scope"] =
				json!("Informe guardado de model verify. El estado es global. No se volvieron a revisar los archivos.");
			return Ok(result);
		}
		if data["action"] != "map" || data["schemaVersion"] != 1 {
			return Err(hint);
		}
		let mut result = context::agent_report(&data, focus, self.budget).map_err(|_| hint)?;
		if focus.is_none() {
			let zones = data["zones"].as_array().ok_or(hint)?;
			let ids: Vec<_> = zones
				.iter()
				.filter_map(|z| z["id"].as_str())
				.filter(|s| s.len() <= 12 && s.starts_with('Z') && s[1..].bytes().all(|c| c.is_ascii_digit()))
				.take(24)
				.collect();
			result["zones"] = json!({"ids":ids,"omitted":zones.len()-ids.len()});
		}
		result["scope"] = if data["dryRun"] == true || data["ok"] == false {
			json!("Revisión local de Blender. No confirma una entrega.")
		} else {
			json!("Entrega Blender–GLB. No verifica el resultado del importador de Studio.")
		};
		Ok(result)
	}
}
