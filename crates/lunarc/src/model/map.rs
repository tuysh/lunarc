//! Stage a static Blender map as one portable directory with a script-free Roblox blockout.

mod bundle;
mod saved;
mod verify;
mod visual;

pub(super) use verify::Verify;

use std::fmt::Write as _;
use std::fs;
use std::io::{Read as _, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use super::{Limits, Settings, blender, view};
use crate::{INTERRUPTED, Result};

const GUIDE: &str = include_str!("../../templates/model/import_map.md");
const VERIFY: &str = include_str!("../../templates/model/verify_map.luau");
const GEOMETRY: &str = include_str!("../../templates/model/mesh_bounds.luau");
const INVALID: &str = "La entrega del mapa está incompleta. Se conserva el destino.";

#[derive(Debug, usage_rs::Args)]
pub(super) struct Map {
	/// Archivo .blend de confianza. Se conserva el original.
	#[usage(arg, value_name = "MAPA", value_hint = usage_rs::ValueHint::FilePath)]
	source: PathBuf,
	#[usage(flatten)]
	selection: Selection,
	/// Colección raíz. Sus colecciones hijas definen las zonas.
	#[usage(long, value_name = "NOMBRE")]
	collection: Option<String>,
	#[usage(flatten)]
	limits: Limits,
	#[usage(flatten)]
	settings: Settings,
	/// Carpeta nueva con los GLB, la maqueta y las instrucciones de importación.
	#[usage(long, short = 'o', value_name = "CARPETA", value_hint = usage_rs::ValueHint::DirPath)]
	output: Option<PathBuf>,
	/// Studs por unidad de Blender. Por defecto se usa la escala de la escena y 0,28 m por stud.
	#[usage(long, value_name = "FACTOR")]
	studs_per_unit: Option<f64>,
	#[usage(flatten)]
	conversion: Conversion,
	/// Exporta las zonas separadas sin crear el GLB combinado.
	#[usage(long)]
	zones_only: bool,
	/// Revisa nombres, coordenadas y dimensiones sin escribir archivos de entrega.
	#[usage(long)]
	dry_run: bool,
}

#[derive(Debug, usage_rs::Args)]
struct Selection {
	/// Muestra las escenas, sus intervalos y los marcadores de tiempo sin exportar.
	#[usage(long)]
	list_scenes: bool,
	/// Escena de Blender por nombre exacto. Por defecto usa la escena activa.
	#[usage(long, value_name = "NOMBRE")]
	scene: Option<String>,
	/// Fotograma entero que se evalúa antes de seleccionar la colección.
	#[usage(long, allow_negative_numbers, value_name = "N")]
	frame: Option<i32>,
	/// Acepta congelar la pose evaluada. No transfiere animaciones ni esqueletos.
	#[usage(long)]
	static_snapshot: bool,
}

#[derive(Debug, usage_rs::Args)]
struct Conversion {
	/// Hornea materiales no portátiles con Cycles en una copia. Resolución por malla de 128 a 2048.
	#[usage(long, value_name = "PX")]
	bake: Option<u16>,
	/// Convierte curvas, superficies y texto estáticos a mallas en la copia temporal.
	#[usage(long)]
	convert_curves: bool,
	/// Convierte instancias de Geometry Nodes en geometría real en la copia temporal.
	#[usage(long)]
	realize_instances: bool,
	/// Compara tres vistas de Cycles y permite añadir capturas de Studio al visor local.
	#[usage(long)]
	compare: bool,
	/// Compara una sola malla aislada por nombre exacto o ID. Usa la opción una vez por entrega.
	#[usage(long, var, value_name = "PIEZA")]
	compare_mesh: Vec<String>,
	/// Compara de 2 a 8 mallas aisladas, por nombre exacto o ID, en la misma entrega.
	#[usage(long, var, variadic, value_name = "PIEZA")]
	compare_each: Vec<String>,
}

impl Map {
	fn list(&self) -> Result<u8> {
		let c = &self.conversion;
		if self.output.is_some()
			|| self.selection.scene.is_some()
			|| self.selection.frame.is_some()
			|| self.selection.static_snapshot
			|| self.collection.is_some()
			|| self.studs_per_unit.is_some()
			|| self.zones_only
			|| self.dry_run
			|| self.limits.strict
			|| self.limits.max_triangles != 20_000
			|| c.bake.is_some()
			|| c.convert_curves
			|| c.realize_instances
			|| c.compare
			|| !c.compare_mesh.is_empty()
			|| !c.compare_each.is_empty()
		{
			return Err("Combina --list-scenes solo con el archivo, --json o --timeout.".into());
		}
		self.settings
			.run(json!({"action":"map-scenes"}), Some(&self.source), None)
	}

	pub(super) fn run(&self) -> Result<u8> {
		// A scalar flag would discard earlier selections before we can warn.
		let focus = match self.conversion.compare_mesh.as_slice() {
			[] => None,
			[name] if name.trim().is_empty() => return Err("Indica una malla con --compare-mesh NOMBRE o ID.".into()),
			[name] => Some(name),
			_ => {
				return Err(
					"--compare-mesh se repitió. Usa --compare-each A B para varias piezas o --compare para el mapa completo."
						.into(),
				);
			}
		};
		let batch = &self.conversion.compare_each;
		if !batch.is_empty() {
			if focus.is_some() {
				return Err("Elige --compare-mesh para una pieza o --compare-each para varias.".into());
			}
			if !(2..=8).contains(&batch.len()) || batch.iter().any(|name| name.trim().is_empty()) {
				return Err("Indica entre 2 y 8 piezas con --compare-each A B. Para una usa --compare-mesh A.".into());
			}
			if batch.iter().enumerate().any(|(i, name)| batch[..i].contains(name)) {
				return Err("Hay una pieza repetida en --compare-each.".into());
			}
		}
		blender::extension(&self.source, &["blend"])?;
		if self.selection.list_scenes {
			return self.list();
		}
		if self.selection.scene.as_ref().is_some_and(|name| name.trim().is_empty()) {
			return Err("Indica un nombre de escena con --scene o consulta --list-scenes.".into());
		}
		if self
			.selection
			.frame
			.is_some_and(|n| !(-1_048_574..=1_048_574).contains(&n))
		{
			return Err("Indica un fotograma entre -1048574 y 1048574.".into());
		}
		if self.output.is_none() && !self.dry_run {
			return Err("Indica una carpeta nueva con -o CARPETA o usa --dry-run.".into());
		}
		if self
			.studs_per_unit
			.is_some_and(|n| !n.is_finite() || n <= 0.0 || n > 1_000_000.0)
		{
			return Err("Indica un factor positivo de hasta 1000000 studs por unidad.".into());
		}
		self.limits.validate()?;
		if self
			.conversion
			.bake
			.is_some_and(|px| !(128..=2048).contains(&px) || !px.is_power_of_two())
		{
			return Err("Usa --bake con una resolución de 128, 256, 512, 1024 o 2048 píxeles.".into());
		}
		let job = json!({
			"action": "map", "collection": self.collection, "studsPerUnit": self.studs_per_unit,
			"scene": self.selection.scene, "frame": self.selection.frame, "staticSnapshot": self.selection.static_snapshot,
			"strict": self.limits.strict, "maxTriangles": self.limits.max_triangles,
			"zonesOnly": self.zones_only, "dryRun": self.dry_run,
			"bake": self.conversion.bake, "compare": self.conversion.compare || focus.is_some() || !batch.is_empty(),
			"compareMesh": focus, "compareEach": batch,
			"convertCurves": self.conversion.convert_curves,
			"realizeInstances": self.conversion.realize_instances,
		});
		let output = if self.dry_run { None } else { self.output.as_deref() };
		self.settings.run(job, Some(&self.source), output)
	}
}

fn vector(value: &Value) -> Result<[f64; 3]> {
	let mut numbers = [0.0; 3];
	for (i, number) in numbers.iter_mut().enumerate() {
		*number = value[i].as_f64().filter(|n| n.is_finite()).ok_or(INVALID)?;
	}
	Ok(numbers)
}

fn dimensions(report: &Value) -> Result<String> {
	let [x, y, z] = vector(&report["studs"]["size"])?;
	Ok(format!("{x:.3} × {y:.3} × {z:.3} studs (X, Y, Z)"))
}

fn zones(report: &Value) -> Result<&[Value]> {
	Ok(report["zones"]
		.as_array()
		.filter(|zones| !zones.is_empty())
		.ok_or(INVALID)?)
}

pub(super) fn list_scenes(report: &Value, out: &mut impl Write) -> Result<()> {
	for scene in report["scenes"].as_array().ok_or(INVALID)? {
		let name = scene["name"].as_str().ok_or(INVALID)?.replace(char::is_control, " ");
		let active = if scene["active"] == true { " · activa" } else { "" };
		writeln!(
			out,
			"{name}{active} · fotograma {} · intervalo {}–{} · objetos {}",
			scene["frame"], scene["start"], scene["end"], scene["objects"]
		)?;
		for marker in scene["markers"].as_array().ok_or(INVALID)? {
			let label = marker["name"].as_str().ok_or(INVALID)?.replace(char::is_control, " ");
			writeln!(out, "  {} · {label}", marker["frame"])?;
		}
	}
	Ok(())
}

pub(super) fn selection(report: &Value, out: &mut impl Write) -> Result<()> {
	if let Some(name) = report["scene"].as_str() {
		let mode = if report["staticSnapshot"] == true {
			" · copia estática"
		} else {
			""
		};
		writeln!(
			out,
			"Escena {} · fotograma {}{mode} · objetos omitidos {} de {} · ocultos {}",
			name.replace(char::is_control, " "),
			report["frame"],
			report["omittedObjects"],
			report["sourceObjects"],
			report["hiddenObjects"]
		)?;
	}
	Ok(())
}

pub(super) fn summary(report: &Value, out: &mut impl Write) -> Result<()> {
	let groups = zones(report)?;
	writeln!(
		out,
		"Studio · {} · {} · {} · {}",
		dimensions(report)?,
		crate::cli::count(groups.len() as u64, "zona", "zonas"),
		crate::cli::count(report["collisions"].as_u64().ok_or(INVALID)?, "colisión", "colisiones"),
		crate::cli::count(
			report["spawns"].as_u64().ok_or(INVALID)?,
			"punto de aparición",
			"puntos de aparición"
		)
	)?;
	for zone in groups {
		let name = zone["name"].as_str().ok_or(INVALID)?;
		let file = zone["file"].as_str().unwrap_or("marcadores");
		writeln!(
			out,
			"  {file} · {} · {}",
			name.replace(char::is_control, " "),
			crate::cli::count(zone["triangles"].as_u64().ok_or(INVALID)?, "triángulo", "triángulos")
		)?;
	}
	if let Some(needs) = report["appearance"]["requiresBake"].as_u64().filter(|&n| n > 0) {
		writeln!(
			out,
			"Horneado · {}/{}",
			report["appearance"]["baked"],
			crate::cli::count(needs, "malla", "mallas")
		)?;
	}
	if let Some(n) = report["appearance"]["srgbMeshes"].as_u64() {
		writeln!(
			out,
			"Conversión a sRGB sin cambiar las UV · {}",
			crate::cli::count(n, "malla", "mallas")
		)?;
	}
	if let Some(n) = report["convertedCurves"].as_u64().filter(|n| *n > 0) {
		writeln!(out, "Curvas, textos y superficies evaluados como mallas · {n}")?;
	}
	if let Some(n) = report["realizedInstances"].as_u64().filter(|n| *n > 0) {
		writeln!(out, "Instancias de Geometry Nodes convertidas · {n}")?;
	}
	if let Some(key) = report["visualFocus"]["id"].as_str() {
		writeln!(out, "Comparación visual de una pieza · {key}")?;
	}
	let comparisons = report["visualComparisons"].as_array();
	if let Some(items) = comparisons {
		let ids = items
			.iter()
			.map(|p| p["id"].as_str().ok_or(INVALID))
			.collect::<std::result::Result<Vec<_>, _>>()?;
		writeln!(out, "Comparación por pieza · {}", ids.join(", "))?;
	}
	if report["dryRun"] == true {
		writeln!(
			out,
			"Vista previa. No se exportaron archivos ni se comprobó la reimportación."
		)?;
	} else if report["ok"] == true {
		if let Some(verified) = report["appearance"]["textureChannels"].as_u64() {
			writeln!(
				out,
				"Comprobación de GLB · {} esquinas · {}",
				report["appearance"]["corners"],
				crate::cli::count(verified, "canal de textura", "canales de textura")
			)?;
		}
		writeln!(
			out,
			"Lee IMPORTAR.md. Abre Maqueta.rbxlx para ensayar el recorrido. Sin conexión a Studio."
		)?;
		if report["viewer"] == false {
			writeln!(
				out,
				"No se pudo incluir el visor portátil. Revisa cada zona por separado con model view."
			)?;
		}
		if report["visual"].is_array() || comparisons.is_some() {
			writeln!(out, "Diferencias entre el original y el GLB reimportado en Blender")?;
			if let Some(items) = comparisons {
				for item in items {
					writeln!(out, "Pieza · {}", item["id"].as_str().ok_or(INVALID)?)?;
					visual::measurements(&item["views"], out)?;
				}
			} else {
				visual::measurements(&report["visual"], out)?;
			}
			writeln!(
				out,
				"Abre Comparar.html y usa «Ampliar el detalle» para revisar la zona con mayor diferencia. Puedes añadir una captura de Studio."
			)?;
		}
	}
	Ok(())
}

fn guide(report: &Value) -> Result<String> {
	let mut files = String::new();
	if report["staticSnapshot"] == true {
		// Keep authored names out of generated Markdown and Studio scripts.
		let frame = report["frame"].as_i64().ok_or(INVALID)?;
		let omitted = report["omittedObjects"].as_u64().ok_or(INVALID)?;
		writeln!(
			files,
			"Copia estática del fotograma {frame}. Se omitieron {omitted} objetos. Consulta la escena y la capa en `map.json`. El GLB conserva la pose visible sin transferir la animación ni el rig.\n"
		)?;
	}
	if report["file"] == "Mapa.glb" {
		files.push_str("- `Mapa.glb` incluye todas las mallas en su posición.\n");
	}
	if zones(report)?
		.iter()
		.any(|zone| zone["file"].as_str().is_some_and(|f| f.starts_with("zonas/")))
	{
		files.push_str(
			"- `zonas/` contiene un archivo por zona con mallas. Para el mapa completo selecciona todos sus GLB.\n",
		);
	}
	if report["viewer"] == true {
		files.push_str(
			"\nAbre `Vista.html` en un navegador con WebGL 2 para revisar la escala y las texturas locales. En **Materiales** puedes recuperar los mapas de cada pieza.\n",
		);
	}
	if report["visual"].is_array() || report["visualComparisons"].is_array() {
		if report["visualComparisons"].is_array() {
			files.push_str("\nElige una malla en **Pieza** para recorrer sus tres vistas. El visor conserva las capturas por pieza y ángulo mientras está abierto.\n");
		}
		files.push_str("\nEn `Comparar.html` pulsa **Ampliar el detalle** para localizar la región de mayor cambio en las tres vistas de Cycles. Compara las costuras, la silueta y los recortes transparentes. En una copia de Studio, captura la misma vista y usa **Añadir captura de Studio**. El ajuste de cámara es opcional. Revisa el comando y conserva la orden de restauración de Output. Las métricas corresponden a Blender.\n");
	}
	let markers = if report["collisions"] != 0 {
		"Las cajas de la maqueta son visuales. Las piezas azules de `Colisiones` definen las superficies sólidas. Para usar estos mismos volúmenes en el lugar final, copia `Colisiones` desde la maqueta conservando sus coordenadas o inserta `Colisiones.rbxmx` una sola vez. Verifica su posición tras insertarlo. Revisa antes qué superficies cubren y evita duplicar la colisión de las mallas decorativas."
	} else if report["spawns"] != 0 {
		"La maqueta usa cajas sólidas aproximadas y los puntos de aparición de `Colisiones.rbxmx`. Comprueba el suelo bajo cada punto. Para definir superficies precisas, añade vacíos de tipo cubo con el prefijo `COL_` en Blender."
	} else {
		"La maqueta usa cajas sólidas aproximadas. Añade un punto de aparición antes de probarla. Para definir colisiones y puntos de aparición, añade vacíos de tipo cubo con los prefijos `COL_` y `SPAWN_` en Blender."
	};
	Ok(GUIDE
		.replace("<!-- LUNARC_FILES -->", files.trim_end())
		.replace("<!-- LUNARC_MARKERS -->", markers)
		.replace(
			"<!-- LUNARC_SIZE -->",
			&format!("Dimensiones esperadas del mapa completo · {}", dimensions(report)?),
		))
}

/// Only indices generated here and finite numbers enter the Command Bar script.
/// Object names, paths and strings from the artist's file stay outside its source.
fn verifier(report: &Value) -> Result<String> {
	let mut lines = String::new();
	for (i, zone) in zones(report)?.iter().enumerate() {
		for (j, mesh) in zone["meshes"].as_array().ok_or(INVALID)?.iter().enumerate() {
			let key = format!("Z{:03}_{:04}", i + 1, j + 1);
			if mesh["id"] != key {
				return Err(INVALID.into());
			}
			let [x, y, z] = vector(&mesh["center"])?;
			let [width, height, depth] = vector(&mesh["size"])?;
			let channels: Vec<String> = serde_json::from_value(mesh["textureChannels"].clone()).map_err(|_| INVALID)?;
			if !bundle::valid_channels(&channels) {
				return Err(INVALID.into());
			}
			// Only a fixed vocabulary is interpolated into the Command Bar source.
			let names = channels
				.iter()
				.map(|name| format!("\"{name}\""))
				.collect::<Vec<_>>()
				.join(", ");
			writeln!(
				lines,
				"\t{key} = {{ Vector3.new({x:.6}, {y:.6}, {z:.6}), Vector3.new({width:.6}, {height:.6}, {depth:.6}), {{{names}}} }},"
			)?;
		}
	}
	Ok(VERIFY
		.replace("-- LUNARC_BOUNDS", lines.trim_end())
		.replace("-- LUNARC_GEOMETRY", GEOMETRY.trim_end()))
}

fn fingerprint(mut input: fs::File) -> Result<(u64, String)> {
	let mut hash = Sha256::new();
	let mut bytes = 0;
	let mut buffer = [0; 16_384];
	loop {
		if INTERRUPTED.load(Ordering::Relaxed) {
			return Err("Operación cancelada.".into());
		}
		let n = input.read(&mut buffer)?;
		if n == 0 {
			break;
		}
		hash.update(&buffer[..n]);
		bytes += n as u64;
	}
	let mut sha = String::with_capacity(64);
	for b in hash.finalize() {
		write!(sha, "{b:02x}")?;
	}
	Ok((bytes, sha))
}

fn record(path: &Path, name: &str, files: &mut Vec<Value>) -> Result<u64> {
	let (bytes, sha) = fingerprint(fs::File::open(path)?)?;
	files.push(json!({"path":name, "bytes":bytes, "sha256":sha}));
	Ok(bytes)
}

fn include(source: &Path, stage: &Path, name: &str, files: &mut Vec<Value>) -> Result<u64> {
	let file = source.join(name);
	let metadata = fs::symlink_metadata(&file)?;
	if !metadata.is_file() || metadata.len() == 0 {
		return Err(INVALID.into());
	}
	let path = stage.join(name);
	fs::copy(file, &path)?;
	record(&path, name, files)
}

fn artifacts(source: &Path, stage: &Path, report: &mut Value) -> Result<u64> {
	if !fs::symlink_metadata(source)?.is_dir() {
		return Err(INVALID.into());
	}
	let mut files = Vec::new();
	let mut bytes = include(source, stage, "Maqueta.rbxlx", &mut files)?;
	if report["collisions"] != 0 || report["spawns"] != 0 {
		bytes += include(source, stage, "Colisiones.rbxmx", &mut files)?;
	}
	if report["visual"].is_array() || report["visualComparisons"].is_array() {
		bytes += include(source, stage, "Comparar.html", &mut files)?;
	}
	let mut models = Vec::new();
	if report["file"] == "Mapa.glb" {
		bytes += include(source, stage, "Mapa.glb", &mut files)?;
		models.push(stage.join("Mapa.glb"));
	}
	let mut separate = false;
	for (index, zone) in zones(report)?.iter().enumerate() {
		if zone["file"].is_null() || zone["file"] == "Mapa.glb" {
			continue;
		}
		let name = format!("zonas/Z{:03}.glb", index + 1);
		if zone["file"] != name {
			return Err(INVALID.into());
		}
		if !separate {
			if !fs::symlink_metadata(source.join("zonas"))?.is_dir() {
				return Err(INVALID.into());
			}
			fs::create_dir(stage.join("zonas"))?;
			separate = true;
		}
		bytes += include(source, stage, &name, &mut files)?;
		if report["zonesOnly"] == true {
			models.push(stage.join(&name));
		}
	}
	if models.is_empty() {
		return Err(INVALID.into());
	}
	let viewer = stage.join("Vista.html");
	let included = view::for_map(models, viewer.clone(), zones(report)?).is_ok();
	if included {
		bytes += record(&viewer, "Vista.html", &mut files)?;
	}
	report["viewer"] = json!(included);
	for (name, content) in [("IMPORTAR.md", guide(report)?), ("Comprobar.luau", verifier(report)?)] {
		let path = stage.join(name);
		fs::write(&path, content)?;
		bytes += record(&path, name, &mut files)?;
	}
	report["artifacts"] = json!(files);
	report["lunarcVersion"] = json!(env!("CARGO_PKG_VERSION"));
	let mut manifest = report.clone();
	manifest.as_object_mut().ok_or(INVALID)?.remove("source");
	let text = serde_json::to_vec_pretty(&manifest)?;
	fs::write(stage.join("map.json"), &text)?;
	Ok(bytes + text.len() as u64)
}

pub(super) fn publish(source: &Path, output: &Path, report: &mut Value) -> Result<u64> {
	let stage = tempfile::Builder::new()
		.prefix(".lunarc-map-")
		.tempdir_in(output.parent().ok_or(INVALID)?)?;
	let bytes = artifacts(source, stage.path(), report)?;
	crate::stage::finish(stage, output)?;
	Ok(bytes)
}
