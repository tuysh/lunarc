//! Optional local modeling. The project, MCP gateway and network are not involved.

mod blender;
mod map;
mod motion;
mod view;
pub use view::{pbr, validate_asset};

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use serde_json::{Value, json};

use crate::{INTERRUPTED, Result};

#[derive(Debug, usage_rs::Args)]
pub struct Model {
	#[usage(subcommand)]
	command: Action,
}

#[derive(Debug, usage_rs::Subcommands)]
enum Action {
	/// Comprueba Blender, Cycles y los formatos de intercambio.
	Doctor(Settings),
	/// Crea un modelo original y editable en Blender.
	New(New),
	/// Revisa las mallas, los materiales, las dimensiones y el presupuesto por malla.
	Check(Check),
	/// Exporta mallas estáticas a GLB o FBX y vuelve a abrir el resultado.
	Export(Export),
	/// Aísla una animación esquelética de Blender, la exporta y mide el resultado.
	Motion(motion::Motion),
	/// Prepara un mapa de Blender por zonas, con maqueta, colisiones y guía de Studio.
	Map(map::Map),
	/// Comprueba la integridad de una entrega de mapa, sin abrir Blender ni Studio.
	Verify(map::Verify),
	/// Renderiza una vista PNG con Cycles y CPU sin modificar el original.
	Preview(Preview),
	/// Genera un visor 3D sin conexión para uno o varios GLB, sin Blender.
	View(view::View),
}

#[derive(Debug, usage_rs::Args)]
struct Settings {
	/// Tiempo máximo de Blender en segundos. Usa 0 para desactivarlo.
	#[usage(long, default = "300")]
	timeout: u32,
	/// Imprime el informe en JSON para automatizar las revisiones.
	#[usage(long)]
	json: bool,
}

#[derive(Debug, usage_rs::Args)]
struct New {
	/// Archivo .blend nuevo en una carpeta existente.
	#[usage(arg, value_name = "ARCHIVO", value_hint = usage_rs::ValueHint::FilePath)]
	output: PathBuf,
	/// Faro, puente, caja, islas, patrón de calibración o ave animada.
	#[usage(
		long,
		choices("lighthouse", "bridge", "crate", "island", "calibration", "bird"),
		default = "lighthouse"
	)]
	template: String,
	/// Colores de puerto, bosque o atardecer.
	#[usage(long, choices("harbor", "alpine", "dusk"), default = "harbor")]
	palette: String,
	/// Añade materiales procedurales editables para probar model map --bake.
	#[usage(long)]
	textured: bool,
	#[usage(flatten)]
	settings: Settings,
}

#[derive(Debug, usage_rs::Args)]
struct Input {
	/// Archivo de confianza .blend, .fbx o .glb.
	#[usage(arg, value_name = "MODELO", value_hint = usage_rs::ValueHint::FilePath)]
	source: PathBuf,
	/// Usa solo las mallas visibles de esta colección y sus subcolecciones.
	#[usage(long)]
	collection: Option<String>,
	#[usage(flatten)]
	settings: Settings,
}

#[derive(Debug, usage_rs::Args)]
struct Check {
	#[usage(flatten)]
	input: Input,
	#[usage(flatten)]
	limits: Limits,
}

#[derive(Debug, usage_rs::Args)]
struct Limits {
	/// Límite por malla después de aplicar modificadores, entre 1 y 20000.
	#[usage(long, default = "20000")]
	max_triangles: u32,
	/// Trata los avisos como errores.
	#[usage(long)]
	strict: bool,
}

#[derive(Debug, usage_rs::Args)]
struct Export {
	#[usage(flatten)]
	check: Check,
	/// Archivo .glb o .fbx nuevo en una carpeta existente.
	#[usage(long, short = 'o', value_name = "ARCHIVO", value_hint = usage_rs::ValueHint::FilePath)]
	output: PathBuf,
}

#[derive(Debug, usage_rs::Args)]
struct Preview {
	#[usage(flatten)]
	input: Input,
	/// Imagen .png nueva en una carpeta existente.
	#[usage(long, short = 'o', value_name = "IMAGEN", value_hint = usage_rs::ValueHint::FilePath)]
	output: PathBuf,
	/// Ángulo de la cámara ortográfica.
	#[usage(long, choices("iso", "front", "side", "top"), default = "iso")]
	view: String,
	/// Lado de la imagen en píxeles, entre 128 y 2048.
	#[usage(long, default = "768")]
	size: u16,
	/// Muestras de Cycles por píxel, entre 1 y 512.
	#[usage(long, default = "32")]
	samples: u16,
	/// Fondo transparente sin plano de apoyo.
	#[usage(long)]
	transparent: bool,
}

impl Model {
	pub fn run(&self) -> Result<u8> {
		ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::Relaxed))?;
		match &self.command {
			Action::Doctor(settings) => settings.run(json!({"action":"doctor"}), None, None),
			Action::New(new) if new.template == "bird" && new.textured => {
				Err("La plantilla bird ya incluye su textura. Omite --textured.".into())
			}
			Action::New(new) => new.settings.run(
				json!({"action":"new","template":new.template,"palette":new.palette,"textured":new.textured}),
				None,
				Some(&new.output),
			),
			Action::Check(check) => check.run(None),
			Action::Export(export) => export.check.run(Some(&export.output)),
			Action::Motion(motion) => motion.run(),
			Action::Map(map) => map.run(),
			Action::Verify(verify) => verify.run(),
			Action::Preview(preview) => preview.run(),
			Action::View(view) => view.run(),
		}
	}
}

impl Limits {
	fn validate(&self) -> Result<()> {
		if !(1..=20_000).contains(&self.max_triangles) {
			return Err("--max-triangles admite de 1 a 20000 triángulos por malla.".into());
		}
		Ok(())
	}
}

impl Check {
	fn run(&self, output: Option<&Path>) -> Result<u8> {
		self.limits.validate()?;
		let job = json!({
			"action": if output.is_some() { "export" } else { "check" },
			"collection": self.input.collection,
			"strict": self.limits.strict, "maxTriangles":self.limits.max_triangles,
		});
		self.input.settings.run(job, Some(&self.input.source), output)
	}
}

impl Preview {
	fn run(&self) -> Result<u8> {
		if !(128..=2048).contains(&self.size) || !(1..=512).contains(&self.samples) {
			return Err("Usa --size de 128 a 2048 píxeles y --samples de 1 a 512.".into());
		}
		let job = json!({
			"action":"preview", "collection":self.input.collection, "view": self.view, "size": self.size,
			"samples": self.samples, "transparent": self.transparent,
		});
		self.input
			.settings
			.run(job, Some(&self.input.source), Some(&self.output))
	}
}

impl Settings {
	fn run(&self, job: Value, source: Option<&Path>, output: Option<&Path>) -> Result<u8> {
		let result = blender::process(job, source, output, self.timeout);
		if INTERRUPTED.load(Ordering::Relaxed) {
			return Ok(130);
		}
		let report = match result {
			Ok(report) => report,
			Err(err) => {
				if self.json {
					writeln!(io::stdout(), "{}", json!({"ok":false, "error":err.to_string()}))?;
				} else {
					writeln!(io::stderr(), "Modelo · {err}")?;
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
}

fn summary(report: &Value) -> Result<()> {
	let mut out = io::stdout().lock();
	let info = &report["blender"];
	let available = |key: &str| if info[key] == true { "disponible" } else { "falta" };
	writeln!(
		out,
		"Blender {} · GLB {} · FBX {} · Cycles {}",
		info["version"].as_str().unwrap_or("?"),
		available("glb"),
		available("fbx"),
		available("cycles")
	)?;
	if report["action"] == "doctor" {
		return Ok(());
	}
	if report["action"] == "motion" {
		return motion::summary(report, &mut out);
	}
	if report["action"] == "map-scenes" {
		return map::list_scenes(report, &mut out);
	}
	if report["action"] == "map" {
		map::selection(report, &mut out)?;
		if report["meshCount"] == 0 && report["ok"] == false {
			let error = report["error"].as_str().unwrap_or("No hay mallas visibles.");
			writeln!(out, "{}", error.replace(char::is_control, " "))?;
			return Ok(());
		}
	}
	let total = crate::cli::count(report["meshCount"].as_u64().unwrap_or(0), "malla", "mallas");
	let size = &report["bounds"]["size"];
	writeln!(
		out,
		"{} · {} · XYZ {:.3} × {:.3} × {:.3} unidades de Blender",
		total,
		crate::cli::count(report["triangles"].as_u64().unwrap_or(0), "triángulo", "triángulos"),
		size[0].as_f64().unwrap_or_default(),
		size[1].as_f64().unwrap_or_default(),
		size[2].as_f64().unwrap_or_default()
	)?;
	if report["action"] == "map" {
		map::summary(report, &mut out)?;
	}
	if report["action"] == "check"
		&& let Some(items) = report["meshes"].as_array()
	{
		for item in items {
			writeln!(
				out,
				"  {} · {} / {} triángulos · {} UV · {}",
				item["name"].as_str().unwrap_or("?"),
				item["triangles"],
				report["maxTriangles"],
				item["uvSets"],
				crate::cli::count(item["materials"].as_u64().unwrap_or_default(), "material", "materiales")
			)?;
		}
	}
	if report["template"] == "calibration" && report["ok"] == true {
		writeln!(
			out,
			"Calibración · 8 × 2 × 4 studs (X, Y, Z) · cubo de 1 stud · 6 studs entre postes"
		)?;
		writeln!(
			out,
			"Usa model map con --compare y revisa en Planta la brújula, las tres ranuras y los cuatro relieves."
		)?;
	}
	if let Some(n) = report["proceduralMeshes"].as_u64().filter(|n| *n > 0) {
		writeln!(
			out,
			"Materiales procedurales en {}. En Blender usa la vista previa de materiales. Para Studio prueba model map con --bake 1024 --compare.",
			crate::cli::count(n, "malla", "mallas")
		)?;
	}
	if let Some(items) = report["issues"].as_array() {
		for item in items {
			let label = if item["severity"] == "error" { "Error" } else { "Aviso" };
			let object = item["object"].as_str().unwrap_or("escena");
			writeln!(out, "{label} · {object} · {}", item["message"].as_str().unwrap_or("?"))?;
		}
	}
	if let Some(status) = report["reimport"].as_object() {
		writeln!(
			out,
			"Reimportación · {} · {}",
			crate::cli::count(status["meshCount"].as_u64().unwrap_or(0), "malla", "mallas"),
			crate::cli::count(status["triangles"].as_u64().unwrap_or(0), "triángulo", "triángulos")
		)?;
	}
	if let Some(path) = report["output"].as_str() {
		writeln!(out, "Guardado · {path} · {} bytes", report["bytes"])?;
	} else if report["ok"] == false {
		writeln!(out, "Revisión pendiente. No se generó ningún archivo.")?;
	}
	Ok(())
}
