//! Build the practice place in isolation and audit the serialized result.
//! Scripts are kept outside the place for manual inspection and use.
use std::fs;
use std::io::{self, Write as _};
use std::path::PathBuf;

use crate::{Result, runner, skills, stage};

use super::{audit, enrich, probe, trial};

#[derive(Debug, usage_rs::Args)]
pub(super) struct Kit {
	/// Carpeta nueva para el patio, informe y ensayos.
	#[usage(long,short='o',value_name="CARPETA",value_hint=usage_rs::ValueHint::DirPath)]
	output: PathBuf,
}

impl Kit {
	pub(super) fn run(&self) -> Result<u8> {
		stage::workshop(&self.output, |root| {
			let dir = tempfile::TempDir::new()?;
			runner::snapshot(dir.path(), include_str!("patio.luau"))?;
			let place = root.join("Patio.rbxlx");
			fs::copy(dir.path().join("Patio.rbxlx"), &place)?;
			let report = enrich(audit::place(&place)?)?;
			let sample = &report.data["sample"];
			let parts = &sample["materials"];
			if parts["whitePlastic"] != 8
				|| parts["reflective"] != 1
				|| parts["neon"] != 2
				|| parts["lights"] != 1
				|| sample["lighting"]["bloom"] != 1
				|| sample["sky"]["exposure"] != 0.75
			{
				return Err("Faltan controles de luz en el patio. Comprueba tu instalación de Lune.".into());
			}
			let mut bytes = serde_json::to_vec_pretty(&report)?;
			bytes.push(b'\n');
			fs::write(root.join("Informe.json"), bytes)?;
			fs::write(root.join("Comparar.html"), super::VIEWER)?;
			fs::write(
				root.join("EMPIEZA.md"),
				include_str!("kit.md").replace("__VERSION__", env!("CARGO_PKG_VERSION")),
			)?;
			fs::write(root.join("LICENSE"), include_str!("../../../../LICENSE"))?;
			fs::write(root.join("Medir.luau"), probe::source(false, false))?;
			fs::write(root.join("MedirSeleccion.luau"), probe::source(true, false))?;
			let tests = root.join("Ensayos");
			fs::create_dir(&tests)?;
			for mode in trial::MODES {
				fs::write(tests.join(format!("{mode}.luau")), trial::source(mode, 8)?)?;
			}
			skills::export_builtin(root, "lunarc-lighting")
		})?;
		writeln!(
			io::stdout(),
			"Taller listo. Abre EMPIEZA.md y compara los relieves, los reflejos y los escalones de Patio.rbxlx."
		)?;
		Ok(0)
	}
}
