//! Run only bundled code against a private snapshot, with no user script paths.
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use tempfile::TempDir;

use super::{intent, save, xml};
use crate::runner::snapshot as run;
use crate::{Result, cloud, sha256};

const LOCAL: &str = include_str!("local.luau");
const LIMIT: u64 = 128 * 1024 * 1024;

pub(super) fn demo(output: &Path) -> Result<()> {
	let stage = TempDir::new()?;
	run(stage.path(), include_str!("demo.luau"))?;
	save(output, &fs::read(stage.path().join("sample"))?, "rbxlx")
}

pub(super) fn bind(path: &Path) -> Result<PathBuf> {
	let path = std::path::absolute(path)?;
	if !matches!(path.extension().and_then(|x| x.to_str()), Some("rbxlx" | "rbxl"))
		|| path.ancestors().any(Path::is_symlink)
		|| !path.is_file()
	{
		return Err("Indica un lugar .rbxlx o .rbxl sin enlaces simbólicos.".into());
	}
	Ok(path)
}

pub(super) fn execute(path: &Path, request: &Value, apply: Option<(&str, &Path)>) -> Result<Value> {
	let file = bind(path)?;
	let xml = file.extension().is_some_and(|e| e == "rbxlx");
	if !xml && apply.is_some() {
		return Err("Para escribir otra copia, guarda primero el lugar como .rbxlx.".into());
	}
	let original = cloud::local::read_bound(&file, LIMIT)?;
	let stage = TempDir::new()?;
	let dir = stage.path();
	let mut input = request.clone();
	input["edits"] = Value::Bool(apply.is_some());
	fs::write(dir.join("original"), &original)?;
	fs::write(dir.join("request.json"), serde_json::to_vec(&input)?)?;
	let code = LOCAL.replace("-- LUNARC_SCENE", super::KERNEL);
	run(dir, &code)?;
	let mut report: Value = serde_json::from_slice(&fs::read(dir.join("report.json"))?)?;
	report["source"] = "file".into();
	if report["action"] == "list" && report["items"].is_object() {
		report["items"] = serde_json::json!([]);
	}
	if report["ok"] != true || report["action"] != "place" {
		return Ok(report);
	}
	report["editable"] = xml.into();
	if !xml {
		return Ok(report);
	}
	let hash = intent(request, &sha256(&original)?)?;
	if let Some((confirmation, dest)) = apply {
		if confirmation != hash {
			return Err(super::CHANGED.into());
		}
		let edits: Vec<Vec<xml::Edit>> = serde_json::from_slice(&fs::read(dir.join("edits.json"))?)?;
		if edits.len() as u64 != request["count"].as_u64().unwrap_or(1) {
			return Err(super::CHANGED.into());
		}
		let trial = xml::apply(&original, &edits, request["copy"].as_str(), &hash, LIMIT)?;
		if trial.len() as u64 > LIMIT {
			return Err("El resultado supera 128 MiB.".into());
		}
		fs::write(dir.join("trial"), &trial)?;
		run(dir, include_str!("verify.luau"))?;
		if fs::read(dir.join("checked"))? != b"ok" || cloud::local::read_bound(&file, LIMIT)? != original {
			return Err(super::CHANGED.into());
		}
		save(dest, &trial, "rbxlx")?;
		report["applied"] = true.into();
	} else {
		report["confirmation"] = hash.into();
	}
	Ok(report)
}
