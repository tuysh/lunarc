//! One explicit skeletal take per file. Checks also round trip in a temporary directory.
use std::{io::Write, path::PathBuf};

use serde_json::{Value, json};

use super::{Settings, blender};
use crate::Result;

#[derive(Debug, usage_rs::Args)]
pub(super) struct Motion {
	/// Archivo .blend de confianza con un esqueleto.
	#[usage(arg, value_name = "MODELO", value_hint = usage_rs::ValueHint::FilePath)]
	source: PathBuf,
	/// Muestra los esqueletos y las acciones disponibles sin exportar.
	#[usage(long)]
	list: bool,
	/// Escena del archivo .blend. Por omisión usa la activa.
	#[usage(long)]
	scene: Option<String>,
	/// Nombre del objeto Armature. Es obligatorio si hay varios visibles.
	#[usage(long)]
	armature: Option<String>,
	/// Aísla una acción por nombre sin mezclar las pistas NLA del esqueleto.
	#[usage(long, var, value_name = "ACCIÓN")]
	action: Vec<String>,
	/// Hornea la línea de tiempo de la escena, incluida su mezcla NLA.
	#[usage(long)]
	timeline: bool,
	/// Recorta el intervalo de fotogramas, por ejemplo 1,31. Incluye ambos extremos.
	#[usage(long, value_name = "INICIO,FIN")]
	frames: Option<String>,
	#[usage(flatten)]
	playback: Playback,
	/// Formato de la comprobación temporal. Sin salida se usa GLB por omisión.
	#[usage(long, choices("glb", "fbx"))]
	format: Option<String>,
	/// Archivo nuevo .glb o .fbx. Sin -o solo realiza la comprobación temporal.
	#[usage(long, short = 'o', value_name = "ARCHIVO", value_hint = usage_rs::ValueHint::FilePath)]
	output: Option<PathBuf>,
	/// Bloquea la entrega también si se detectan avisos.
	#[usage(long)]
	strict: bool,
	#[usage(flatten)]
	settings: Settings,
}

#[derive(Debug, usage_rs::Args)]
struct Playback {
	/// Comprueba que las poses inicial y final coincidan.
	#[usage(long = "loop")]
	looped: bool,
	/// Comprueba que el hueso de referencia no se aleje horizontalmente del origen inicial.
	#[usage(long)]
	in_place: bool,
	/// Hueso para medir el desplazamiento. Por omisión usa la raíz.
	#[usage(long)]
	anchor: Option<String>,
	/// Revisa un rig propio o la jerarquía R15 de creación de avatares.
	#[usage(long, choices("custom", "r15"), default = "custom")]
	target: String,
	/// Exporta solo el esqueleto y la animación para un rig existente. Requiere FBX.
	#[usage(long)]
	rig_only: bool,
}

impl Motion {
	pub(super) fn run(&self) -> Result<u8> {
		blender::extension(&self.source, &["blend"])?;
		if self.list
			&& (self.output.is_some()
				|| !self.action.is_empty()
				|| self.armature.is_some()
				|| self.timeline
				|| self.frames.is_some()
				|| self.playback.looped
				|| self.playback.in_place
				|| self.playback.anchor.is_some()
				|| self.format.is_some()
				|| self.playback.rig_only
				|| self.strict
				|| self.playback.target != "custom")
		{
			return Err("Usa --list solo con el modelo, --scene, --timeout o --json.".into());
		}
		let clip = match self.action.as_slice() {
			[] if self.list || self.timeline => None,
			[name] if !self.timeline => Some(name),
			[_, _, ..] => return Err("--action se repitió. Exporta una acción por archivo.".into()),
			_ => return Err("Elige --action NOMBRE o --timeline. Consulta --list.".into()),
		};
		for name in [
			self.scene.as_ref(),
			self.armature.as_ref(),
			clip,
			self.playback.anchor.as_ref(),
		]
		.into_iter()
		.flatten()
		{
			if name.trim().is_empty() || name.chars().any(char::is_control) {
				return Err("Elige un nombre válido. Consulta model motion MODELO.blend --list.".into());
			}
		}
		let frames = self.frames.as_deref().map(interval).transpose()?;
		let suffix = self
			.output
			.as_deref()
			.map(|p| blender::extension(p, &["glb", "fbx"]))
			.transpose()?;
		if let (Some(ext), Some(fmt)) = (&suffix, &self.format)
			&& ext != fmt
		{
			return Err("El formato debe coincidir con la extensión de la salida.".into());
		}
		let format = suffix
			.as_ref()
			.or(self.format.as_ref())
			.map_or(if self.playback.rig_only { "fbx" } else { "glb" }, String::as_str);
		if self.playback.rig_only && format != "fbx" {
			return Err("Usa --rig-only con FBX. El GLB requiere una malla con pesos.".into());
		}
		let job = json!({
			"action":"motion", "list":self.list,"scene":self.scene,"armature":self.armature,
			"clip":clip, "timeline":self.timeline,"frames":frames,"loop":self.playback.looped,
			"inPlace":self.playback.in_place,"anchor":self.playback.anchor,"target":self.playback.target,"rigOnly":self.playback.rig_only,
			"format":format,"strict":self.strict,
		});
		self.settings.run(job, Some(&self.source), self.output.as_deref())
	}
}

fn interval(raw: &str) -> Result<[u32; 2]> {
	let hint = "Usa --frames INICIO,FIN con dos enteros entre 0 y 1048574 en orden creciente.";
	let (start, end) = raw.split_once(',').ok_or(hint)?;
	let a: u32 = start.trim().parse().map_err(|_| hint)?;
	let b: u32 = end.trim().parse().map_err(|_| hint)?;
	if a >= b || b > 1_048_574 {
		return Err(hint.into());
	}
	Ok([a, b])
}

fn text(v: &Value) -> String {
	v.as_str().unwrap_or("?").replace(char::is_control, " ")
}

fn catalog(r: &Value, out: &mut impl Write) -> Result<()> {
	for rig in r["armatures"].as_array().into_iter().flatten() {
		let visibility = if rig["visible"] == true { "visible" } else { "oculto" };
		writeln!(
			out,
			"  Rig {} · {} huesos · {visibility}",
			text(&rig["name"]),
			rig["bones"]
		)?;
	}
	for clip in r["clips"].as_array().into_iter().flatten() {
		writeln!(
			out,
			"  Acción {} · {}–{} · {} huesos",
			text(&clip["name"]),
			clip["start"],
			clip["end"],
			clip["bones"]
		)?;
	}
	writeln!(
		out,
		"Elige --action NOMBRE o --timeline para usar la mezcla de la escena."
	)?;
	Ok(())
}

pub(super) fn summary(r: &Value, out: &mut impl Write) -> Result<()> {
	writeln!(out, "Escena {} · {} fps", text(&r["scene"]), r["fps"])?;
	if r["mode"] == "list" {
		return catalog(r, out);
	}
	let rig = &r["rig"];
	writeln!(
		out,
		"{} · {} · fotogramas {}–{} · {} s · {}",
		text(&rig["name"]),
		text(&r["clip"]),
		r["start"],
		r["end"],
		r["duration"],
		text(&r["format"]).to_uppercase()
	)?;
	writeln!(
		out,
		"  Huesos {} · mallas {} · vértices {} · influencias por vértice hasta {}",
		rig["bones"], rig["meshes"], rig["vertices"], rig["maxWeights"]
	)?;
	if let Some(count) = rig["unweightedBones"].as_array().map(Vec::len).filter(|&n| n > 0) {
		writeln!(
			out,
			"  {count} huesos sin pesos directos. Revisa Keep Zero Influence Bones en Studio."
		)?;
	}
	if let Some(sample) = r["sample"].as_object() {
		writeln!(
			out,
			"  {} · desplazamiento horizontal máximo {} mm · cierre {} mm / {}°",
			text(&sample["anchor"]),
			sample["path"]["horizontalMm"],
			sample["closure"]["mm"],
			sample["closure"]["degrees"]
		)?;
	}
	if let Some(measured) = r["reimport"].as_object() {
		for (field, name) in [("frames", "En fotogramas"), ("between", "Entre fotogramas")] {
			let row = &measured[field];
			writeln!(
				out,
				"  {name} · {} mm (f {}) · {}° (f {})",
				row["mm"], row["frameMm"], row["degrees"], row["frameDegrees"]
			)?;
		}
		if measured["surfaceMm"].is_number() {
			writeln!(
				out,
				"  Superficie · hasta {} mm en {} poses",
				measured["surfaceMm"], measured["surfaceSamples"]
			)?;
		}
	}
	for item in r["issues"].as_array().into_iter().flatten() {
		let label = if item["severity"] == "error" { "Error" } else { "Aviso" };
		let object = item["object"]
			.as_str()
			.map_or_else(String::new, |_| format!(" · {}", text(&item["object"])));
		writeln!(
			out,
			"  {label} {}{object} · {}",
			text(&item["code"]),
			text(&item["message"])
		)?;
	}
	if r["ok"] != true {
		writeln!(out, "Revisa los diagnósticos. No se ha entregado ningún archivo.")?;
	} else if r["output"].is_string() {
		writeln!(
			out,
			"Archivo verificado · {} · revisa el clip en Studio antes de publicar.",
			text(&r["output"])
		)?;
	} else {
		writeln!(
			out,
			"Comprobación temporal completada. Añade -o para conservar el archivo."
		)?;
	}
	Ok(())
}
