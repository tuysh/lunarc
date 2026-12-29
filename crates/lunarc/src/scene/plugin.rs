//! Export a local Studio plugin. Its only input is the same small object
//! accepted by `lunarc_place`. Never serialize a confirmation or executable.
use std::io::{self, Write as _};
use std::path::PathBuf;

use serde_json::Value;

use super::{KERNEL, Placement, save};
use crate::Result;

#[derive(Debug, usage_rs::Args)]
pub(super) struct Plugin {
	/// Archivo .lua nuevo. Revisa el código antes de copiarlo a Plugins.
	#[usage(long,short='o',value_name="LunarcScene.lua",value_hint=usage_rs::ValueHint::FilePath)]
	output: PathBuf,
}

#[derive(Debug, usage_rs::Args)]
pub(super) struct Intent {
	#[usage(flatten)]
	placement: Placement,
	/// Archivo .json nuevo. Omite esta opción para ver el JSON en pantalla.
	#[usage(long,short='o',value_name="PEDIDO.json",value_hint=usage_rs::ValueHint::FilePath)]
	output: Option<PathBuf>,
}

impl Intent {
	pub(super) fn run(self) -> Result<u8> {
		let mut data = self.placement.request()?;
		if let Some(fields) = data.as_object_mut() {
			fields.retain(|k, v| {
				k != "action"
					&& !(v == &Value::Bool(false) && matches!(k.as_str(), "opposed" | "findFree" | "keepContacts"))
			});
		}
		let mut json = serde_json::to_vec_pretty(&data)?;
		json.push(b'\n');
		if let Some(path) = self.output {
			save(&path, &json, "json")?;
		} else {
			io::stdout().write_all(&json)?;
		}
		Ok(0)
	}
}

impl Plugin {
	pub(super) fn run(&self) -> Result<u8> {
		write_plugin(&self.output)?;
		writeln!(
			io::stdout(),
			"Complemento local generado. Revisa el archivo .lua antes de copiarlo a Plugins en Studio."
		)?;
		Ok(0)
	}
}

pub(super) fn write_plugin(path: &std::path::Path) -> Result<()> {
	let apply = format!("if expected then\n{}\nend", include_str!("commit.luau"));
	let engine = include_str!("studio.luau")
		.replace("-- LUNARC_SCENE", KERNEL)
		.replace("-- LUNARC_COMMIT", &apply)
		.replace("__EXPECTED__", "guard")
		.replace("__REQUEST__", "params")
		.replace("__REPLY__", "report");
	let source = include_str!("plugin.luau")
		.replace("__VERSION__", env!("CARGO_PKG_VERSION"))
		.replace("-- LUNARC_ENGINE", &engine)
		.replace("-- LUNARC_INPUT", include_str!("intent.luau"))
		.replace("-- LUNARC_VIEW", include_str!("viewport.luau"));
	save(path, source.as_bytes(), "lua")
}
