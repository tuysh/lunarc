//! Verify local map deliveries independently of Blender, MCP and the current project.

use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

use serde_json::{Value, json};

use super::bundle::Directory;
use super::saved::Saved;
use crate::{INTERRUPTED, Result};

#[derive(Debug, usage_rs::Args)]
pub struct Verify {
	/// Carpeta generada por lunarc model map. Se comprueban todos los archivos del inventario.
	#[usage(arg, value_name = "ENTREGA", value_hint = usage_rs::ValueHint::DirPath)]
	directory: PathBuf,
	/// Huella SHA-256 esperada de map.json, obtenida antes de la transferencia.
	#[usage(long, value_name = "HUELLA")]
	sha256: Option<String>,
	#[usage(flatten)]
	saved: Saved,
	#[usage(flatten)]
	limits: super::visual::Limits,
	/// Informe JSON para CI o para lunarc context --from.
	#[usage(long)]
	json: bool,
}

impl Verify {
	pub fn run(&self) -> Result<u8> {
		let result = self.verify();
		if INTERRUPTED.load(Ordering::Relaxed) {
			return Ok(130);
		}
		let report = match result {
			Ok(report) => report,
			Err(err) => {
				if self.json {
					writeln!(
						io::stdout(),
						"{}",
						json!({"ok":false, "action":"verify-map", "error":err.to_string()})
					)?;
				} else {
					writeln!(io::stderr(), "Mapa · {err}")?;
				}
				return Ok(1);
			}
		};
		if self.json {
			writeln!(io::stdout(), "{report}")?;
		} else {
			summary(&report)?;
		}
		Ok(u8::from(report["ok"] != true))
	}

	fn verify(&self) -> Result<Value> {
		let dir = Directory::open(&self.directory)?;
		let (bundle, digest) = dir.manifest(self.sha256.as_deref())?;
		let mut report = bundle.check(&dir, &digest)?;
		if report["ok"] == true {
			self.saved.compare(&bundle.zones, &mut report)?;
			self.limits.check(&bundle, &mut report)?;
		}
		Ok(report)
	}
}

fn summary(report: &Value) -> Result<()> {
	let mut out = io::stdout().lock();
	writeln!(
		out,
		"Entrega · {}/{} archivos verificados · {} · {}",
		report["verifiedFiles"],
		report["files"],
		crate::cli::count(report["zoneCount"].as_u64().unwrap_or(0), "zona", "zonas"),
		crate::cli::count(report["meshCount"].as_u64().unwrap_or(0), "malla", "mallas")
	)?;
	writeln!(
		out,
		"SHA-256 de map.json · {}",
		report["manifestSha256"].as_str().unwrap_or_default()
	)?;
	let check = &report["comparison"];
	super::visual::summary(&report["visualCheck"], &mut out)?;
	if check.is_object() {
		writeln!(
			out,
			"Montaje · {}/{} piezas identificadas · {} diferencias · {} ausentes · {} repetidas",
			check["checked"], check["expected"], check["failures"], check["missing"], check["duplicates"]
		)?;
		for (group, label) in [("meshes", "mallas"), ("markers", "marcadores")] {
			let transform = &check["transforms"][group];
			if let Some(scale) = transform["scale"].as_f64() {
				let [x, y, z] = super::vector(&transform["offset"])?;
				writeln!(
					out,
					"{} {label} · centro observado ≈ centro esperado × {scale:.5} + ({x:.3}, {y:.3}, {z:.3}) studs",
					transform["count"]
				)?;
			}
		}
		if let Some(checked) = check["textureChecks"].as_u64() {
			writeln!(
				out,
				"Canales de textura revisados · {checked} · diferencias {} · sin descargar recursos",
				check["textureFailures"]
			)?;
		}
	}
	if let Some(issues) = report["issues"].as_array() {
		for issue in issues.iter().take(20) {
			writeln!(
				out,
				"{} · {}",
				issue["object"]
					.as_str()
					.unwrap_or_default()
					.replace(char::is_control, " "),
				issue["message"].as_str().unwrap_or_default()
			)?;
		}
		let n = issues.len() as u64 + check["omitted"].as_u64().unwrap_or(0);
		if n > 20 {
			writeln!(out, "Otras diferencias · {}", n - 20)?;
		}
	}
	Ok(())
}
