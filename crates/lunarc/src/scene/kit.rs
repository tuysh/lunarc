//! A self-contained, script-free practice place with an optional local
//! plugin. Solve the exercises during generation to verify what is shipped.
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::{Placement, local, plugin, preview};
use crate::{Result, stage};

#[derive(Debug, usage_rs::Args)]
pub(super) struct Kit {
	/// Carpeta nueva para el taller, dentro de un directorio existente.
	#[usage(long,short='o',value_name="CARPETA",value_hint=usage_rs::ValueHint::DirPath)]
	output: PathBuf,
}

const INVALID: &str = "No se pudo comprobar el ejercicio. Revisa Lune y vuelve a crear el taller.";

fn exercise(root: &Path, name: &str, fields: &Value) -> Result<()> {
	let mut bytes = serde_json::to_vec_pretty(fields)?;
	bytes.push(b'\n');
	fs::write(root.join(format!("{name}.json")), bytes)?;
	let mut request = serde_json::from_value::<Placement>(fields.clone())?.request()?;
	request["draw"] = true.into();
	let place = root.join("Plaza.rbxlx");
	let result = local::execute(&place, &request, None)?;
	if name == "Choque" {
		if result["reason"] != "collision" || result["blockers"][0] != "Farola" {
			return Err(INVALID.into());
		}
	} else if result["ok"] != true {
		return Err(INVALID.into());
	}
	preview::save(&root.join(format!("{name}.svg")), &result)?;
	if matches!(name, "Banco" | "Fila") {
		let output = root.join(format!("Con{name}.rbxlx"));
		let code = result["confirmation"].as_str().ok_or(INVALID)?;
		request.as_object_mut().ok_or(INVALID)?.remove("draw");
		let applied = local::execute(&place, &request, Some((code, &output)))?;
		if applied["applied"] != true
			|| applied["after"] != result["after"]
			|| applied["placements"] != result["placements"]
		{
			return Err(INVALID.into());
		}
	}
	Ok(())
}

impl Kit {
	pub(super) fn run(&self) -> Result<u8> {
		stage::workshop(&self.output, |root| {
			local::demo(&root.join("Plaza.rbxlx"))?;
			plugin::write_plugin(&root.join("LunarcScene.lua"))?;
			let mut bench = json!({"object":"Banco","copy":"Banco Este","on":"Plaza","beside":"Camino","side":"right","gap":1,"face":"Fuente"});
			exercise(root, "Choque", &bench)?;
			bench["findFree"] = true.into();
			exercise(root, "Banco", &bench)?;
			exercise(
				root,
				"Fila",
				&json!({"object":"Banco","copy":"Banco Este","on":"Plaza","from":"Plaza/Inicio","to":"Plaza/Fin","count":3,"face":"Fuente"}),
			)?;
			exercise(
				root,
				"Cerca",
				&json!({"object":"Banco","on":"Plaza","near":"Fuente","face":"Fuente"}),
			)?;
			exercise(
				root,
				"Encaje",
				&json!({"object":"Farol","snap":"Farol/Base","to":"Farola/Arriba"}),
			)?;
			fs::write(
				root.join("EMPIEZA.md"),
				include_str!("kit.md").replace("__VERSION__", env!("CARGO_PKG_VERSION")),
			)?;
			fs::write(root.join("LICENSE"), include_str!("../../../../LICENSE"))?;
			Ok(())
		})?;
		writeln!(
			io::stdout(),
			"Taller listo. Abre EMPIEZA.md y compara Choque.svg con Banco.svg."
		)?;
		Ok(0)
	}
}
