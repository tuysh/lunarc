//! Decode static, self-contained GLB 2.0 triangles. Never dereference URIs or extensions.

mod material;
pub mod pbr;
pub use material::Embedded;

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Result;

type Point = [f32; 3];
type Matrix = [[f32; 4]; 4];

const INVALID: &str = "Estructura de GLB incompleta o no válida.";
const UNSUPPORTED: &str = "Usa un GLB 2.0 de mallas estáticas trianguladas, sin compresión, rig ni datos externos.";
const LARGE: &str = "El modelo es demasiado grande para el visor portátil. Exporta una colección más pequeña.";

#[derive(Serialize)]
pub struct Part {
	name: String,
	surfaces: Vec<Surface>,
}

#[derive(Serialize)]
struct Surface {
	color: [f32; 4],
	#[serde(skip_serializing_if = "Option::is_none")]
	colors: Option<Vec<[f32; 4]>>,
	positions: Vec<Point>,
	#[serde(skip_serializing_if = "Option::is_none")]
	normals: Option<Vec<Point>>,
	#[serde(skip_serializing_if = "Option::is_none")]
	tangents: Option<Vec<[f32; 4]>>,
	#[serde(skip_serializing_if = "Option::is_none")]
	coordinates: Option<Vec<[f32; 2]>>,
	material: material::Material,
	indices: Vec<u32>,
	uv: bool,
	textured: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Document {
	asset: Asset,
	nodes: Vec<Node>,
	meshes: Vec<Mesh>,
	scenes: Vec<Scene>,
	#[serde(default)]
	scene: usize,
	buffers: Vec<Buffer>,
	buffer_views: Vec<View>,
	accessors: Vec<Accessor>,
	#[serde(default)]
	materials: Vec<Value>,
	#[serde(default)]
	images: Vec<material::Image>,
	#[serde(default)]
	textures: Vec<material::Texture>,
	#[serde(default)]
	samplers: Vec<material::Sampler>,
	#[serde(default)]
	animations: Vec<Value>,
	#[serde(default)]
	skins: Vec<Value>,
}

#[derive(Deserialize)]
struct Asset {
	version: String,
}

#[derive(Deserialize)]
struct Scene {
	nodes: Vec<usize>,
}

#[derive(Deserialize)]
struct Node {
	mesh: Option<usize>,
	name: Option<String>,
	#[serde(default)]
	children: Vec<usize>,
	translation: Option<Point>,
	rotation: Option<[f32; 4]>,
	scale: Option<Point>,
	matrix: Option<[f32; 16]>,
	extensions: Option<Value>,
}

#[derive(Deserialize)]
struct Mesh {
	name: Option<String>,
	primitives: Vec<Primitive>,
}

#[derive(Clone, Deserialize)]
struct Primitive {
	attributes: Attributes,
	indices: Option<usize>,
	material: Option<usize>,
	mode: Option<u32>,
	targets: Option<Value>,
	extensions: Option<Value>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
struct Attributes {
	position: usize,
	normal: Option<usize>,
	tangent: Option<usize>,
	texcoord_0: Option<usize>,
	color_0: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Buffer {
	byte_length: usize,
	uri: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct View {
	buffer: usize,
	#[serde(default)]
	byte_offset: usize,
	byte_length: usize,
	byte_stride: Option<usize>,
	extensions: Option<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Accessor {
	buffer_view: usize,
	#[serde(default)]
	byte_offset: usize,
	component_type: u32,
	#[serde(default)]
	normalized: bool,
	#[serde(rename = "type")]
	kind: String,
	count: usize,
	sparse: Option<Value>,
}

struct Row<'a> {
	data: &'a [u8],
	width: usize,
	stride: usize,
	count: usize,
}

impl<'a> Row<'a> {
	fn iter(&self) -> impl Iterator<Item = &'a [u8]> {
		self.data
			.chunks(self.stride)
			.take(self.count)
			.map(|row| &row[..self.width])
	}
}

fn u32_at(bytes: &[u8], index: usize) -> Result<u32> {
	Ok(u32::from_le_bytes(
		bytes.get(index..index + 4).ok_or(INVALID)?.try_into()?,
	))
}

fn chunk<'a>(bytes: &mut &'a [u8], kind: &[u8]) -> Result<&'a [u8]> {
	let size = u32_at(bytes, 0)? as usize;
	if bytes.get(4..8) != Some(kind) || !size.is_multiple_of(4) {
		return Err(INVALID.into());
	}
	let (data, rest) = bytes
		.get(8..)
		.and_then(|tail| tail.split_at_checked(size))
		.ok_or(INVALID)?;
	*bytes = rest;
	Ok(data)
}

const IDENTITY: Matrix = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 1.]];

fn product(matrix: &Matrix, col: [f32; 4]) -> [f32; 4] {
	std::array::from_fn(|i| (0..4).map(|k| matrix[k][i] * col[k]).sum())
}

impl Node {
	// Column-major glTF convention, local transform T × R × S.
	fn transform(&self) -> Matrix {
		let [x, y, z, w] = self.rotation.unwrap_or([0., 0., 0., 1.]);
		let [sx, sy, sz] = self.scale.unwrap_or([1.; 3]);
		let [tx, ty, tz] = self.translation.unwrap_or([0.; 3]);
		let diagonal = |a: f32, b: f32| (-2.0_f32).mul_add(a.mul_add(a, b * b), 1.);
		[
			[
				sx * diagonal(y, z),
				sx * 2. * x.mul_add(y, w * z),
				sx * 2. * x.mul_add(z, -w * y),
				0.,
			],
			[
				sy * 2. * x.mul_add(y, -w * z),
				sy * diagonal(x, z),
				sy * 2. * y.mul_add(z, w * x),
				0.,
			],
			[
				sz * 2. * x.mul_add(z, w * y),
				sz * 2. * y.mul_add(z, -w * x),
				sz * diagonal(x, y),
				0.,
			],
			[tx, ty, tz, 1.],
		]
	}

	fn world(&self, parent: &Matrix) -> Matrix {
		let local = self.matrix.as_ref().map_or_else(
			|| self.transform(),
			|m| std::array::from_fn(|i| std::array::from_fn(|j| m[i * 4 + j])),
		);
		local.map(|column| product(parent, column))
	}
}

struct Decoder<'a> {
	doc: Document,
	bin: &'a [u8],
	visited: HashSet<usize>,
	parts: Vec<Part>,
	library: material::Library,
	limits: &'a mut Limits,
}

pub struct Limits {
	points: usize,
	triangles: usize,
	parts: usize,
	images: usize,
	pixels: usize,
	image_bytes: usize,
}

impl Default for Limits {
	fn default() -> Self {
		// Bound expansion even if thousands of nodes reference the same geometry.
		Self {
			points: 2_000_000,
			triangles: 1_000_000,
			parts: 2048,
			images: 256,
			pixels: 64 * 1024 * 1024,
			image_bytes: super::LIMIT,
		}
	}
}

impl<'a> Decoder<'a> {
	fn rows(&self, id: usize, kind: &str) -> Result<Row<'a>> {
		self.attribute(id, kind, false)
	}

	fn attribute(&self, id: usize, kind: &str, color: bool) -> Result<Row<'a>> {
		let accessor = self.doc.accessors.get(id).ok_or(INVALID)?;
		let view = self.doc.buffer_views.get(accessor.buffer_view).ok_or(INVALID)?;
		if accessor.kind != kind
			|| accessor.sparse.is_some()
			|| accessor.count == 0
			|| view.buffer != 0
			|| view
				.extensions
				.as_ref()
				.is_some_and(|v| v.get("EXT_meshopt_compression").is_some())
		{
			return Err(UNSUPPORTED.into());
		}
		let width = match (kind, accessor.component_type, accessor.normalized) {
			("VEC3", 5121, true) if color => 3,
			("VEC4", 5121, true) if color => 4,
			("VEC3", 5123, true) if color => 6,
			("VEC4", 5123, true) if color => 8,
			("VEC4", 5126, false) => 16,
			("VEC3", 5126, false) => 12,
			("VEC2", 5126, false) => 8,
			("SCALAR", 5121, false) => 1,
			("SCALAR", 5123, false) | ("VEC2", 5121, true) => 2,
			("SCALAR", 5125, false) | ("VEC2", 5123, true) => 4,
			_ => return Err(UNSUPPORTED.into()),
		};
		let stride = view.byte_stride.unwrap_or(width);
		let size = (accessor.count - 1)
			.checked_mul(stride)
			.and_then(|n| n.checked_add(width))
			.ok_or(INVALID)?;
		if stride < width || stride > 252 {
			return Err(INVALID.into());
		}
		let data = self
			.bin
			.get(view.byte_offset..)
			.and_then(|slice| slice.get(..view.byte_length))
			.and_then(|slice| slice.get(accessor.byte_offset..))
			.and_then(|slice| slice.get(..size))
			.ok_or(INVALID)?;
		Ok(Row {
			data,
			width,
			stride,
			count: accessor.count,
		})
	}

	fn vertex_colors(&self, id: usize, count: usize) -> Result<Vec<[f32; 4]>> {
		let accessor = self.doc.accessors.get(id).ok_or(INVALID)?;
		let channels = match accessor.kind.as_str() {
			"VEC3" => 3,
			"VEC4" => 4,
			_ => return Err(UNSUPPORTED.into()),
		};
		let rows = self.attribute(id, &accessor.kind, true)?;
		if rows.count != count {
			return Err(INVALID.into());
		}
		let mut colors = Vec::with_capacity(count);
		for row in rows.iter() {
			let mut rgba = [1.; 4];
			for (channel, bytes) in rgba.iter_mut().zip(row.chunks_exact(rows.width / channels)) {
				*channel = match *bytes {
					[v] => f32::from(v) / 255.,
					[lo, hi] => f32::from(u16::from_le_bytes([lo, hi])) / 65535.,
					_ => f32::from_le_bytes(bytes.try_into()?),
				};
				if !(0.0..=1.0).contains(channel) {
					return Err(INVALID.into());
				}
			}
			colors.push(rgba);
		}
		Ok(colors)
	}

	fn coordinates(&self, id: usize, count: usize) -> Result<Vec<[f32; 2]>> {
		let rows = self.rows(id, "VEC2")?;
		if rows.count != count {
			return Err(INVALID.into());
		}
		let mut values = Vec::with_capacity(count);
		for row in rows.iter() {
			let uv = match rows.width {
				2 => [row[0], row[1]].map(|n| f32::from(n) / 255.),
				4 => [[row[0], row[1]], [row[2], row[3]]].map(|n| f32::from(u16::from_le_bytes(n)) / 65535.),
				_ => [u32_at(row, 0)?, u32_at(row, 4)?].map(f32::from_bits),
			};
			if !uv.iter().all(|n| n.is_finite()) {
				return Err(INVALID.into());
			}
			values.push(uv);
		}
		Ok(values)
	}

	fn normals(&self, id: usize, world: &Matrix, count: usize) -> Result<(Vec<Point>, f32)> {
		let rows = self.rows(id, "VEC3")?;
		if rows.count != count {
			return Err(INVALID.into());
		}
		// The columns of the cofactor matrix yield the inverse transpose
		// after dividing by det. Keep its sign when normalizing a reflection.
		let cross = |a: [f32; 4], b: [f32; 4]| -> Point {
			std::array::from_fn(|i| {
				let j = (i + 1) % 3;
				let k = (i + 2) % 3;
				a[j].mul_add(b[k], -a[k] * b[j])
			})
		};
		let x = cross(world[1], world[2]);
		let y = cross(world[2], world[0]);
		let z = cross(world[0], world[1]);
		let det: f32 = (0..3).map(|i| x[i] * world[0][i]).sum();
		if !det.is_finite() || det == 0. {
			return Err("No se pueden transformar las normales de una malla con escala nula.".into());
		}
		let mut values = Vec::with_capacity(count);
		for row in rows.iter() {
			let [nx, ny, nz] = [u32_at(row, 0)?, u32_at(row, 4)?, u32_at(row, 8)?].map(f32::from_bits);
			let n: Point = std::array::from_fn(|i| nx.mul_add(x[i], ny.mul_add(y[i], nz * z[i])));
			let length = n[0].hypot(n[1]).hypot(n[2]);
			if !length.is_finite() {
				return Err(INVALID.into());
			}
			// A zero normal on a degenerate face falls back to face shading.
			values.push(if length == 0. {
				[0.; 3]
			} else {
				n.map(|v| v / length * det.signum())
			});
		}
		Ok((values, det.signum()))
	}

	fn tangents(&self, id: usize, world: &Matrix, count: usize, orientation: f32) -> Result<Vec<[f32; 4]>> {
		let rows = self.rows(id, "VEC4")?;
		if rows.count != count {
			return Err(INVALID.into());
		}
		let mut values = Vec::with_capacity(count);
		for row in rows.iter() {
			let read = |offset| u32_at(row, offset).map(f32::from_bits);
			// A tangent follows the surface, not the inverse transpose used
			// for its normal. A reflection also flips bitangent handedness.
			let [x, y, z, _] = product(world, [read(0)?, read(4)?, read(8)?, 0.]);
			let sign = read(12)?;
			let length = x.hypot(y).hypot(z);
			if !length.is_finite() || length == 0. || !matches!(sign, -1. | 1.) {
				return Err("El GLB contiene una tangente no válida. Revisa las UV y las normales.".into());
			}
			values.push([x / length, y / length, z / length, sign * orientation]);
		}
		Ok(values)
	}

	fn surface(&mut self, primitive: &Primitive, world: &Matrix) -> Result<Surface> {
		if primitive.mode.unwrap_or(4) != 4
			|| primitive.targets.is_some()
			|| primitive
				.extensions
				.as_ref()
				.is_some_and(|x| x.get("KHR_draco_mesh_compression").is_some())
		{
			return Err(UNSUPPORTED.into());
		}
		let rows = self.rows(primitive.attributes.position, "VEC3")?;
		self.limits.points = self.limits.points.checked_sub(rows.count).ok_or(LARGE)?;
		let index_rows = primitive.indices.map(|id| self.rows(id, "SCALAR")).transpose()?;
		let count = index_rows.as_ref().map_or(rows.count, |rows| rows.count);
		if !count.is_multiple_of(3) {
			return Err(INVALID.into());
		}
		self.limits.triangles = self.limits.triangles.checked_sub(count / 3).ok_or(LARGE)?;
		let mut positions = Vec::with_capacity(rows.count);
		for row in rows.iter() {
			let read = |offset| u32_at(row, offset).map(f32::from_bits);
			let [x, y, z, _] = product(world, [read(0)?, read(4)?, read(8)?, 1.]);
			if ![x, y, z].iter().all(|c| c.is_finite()) {
				return Err("El modelo contiene posiciones que no son finitas.".into());
			}
			positions.push([x, y, z]);
		}
		let indices = if let Some(rows) = index_rows {
			let mut values = Vec::with_capacity(count);
			for row in rows.iter() {
				let index = match rows.width {
					1 => u32::from(row[0]),
					2 => u32::from(u16::from_le_bytes(row.try_into()?)),
					_ => u32_at(row, 0)?,
				};
				if index as usize >= positions.len() {
					return Err(INVALID.into());
				}
				values.push(index);
			}
			values
		} else {
			(0..u32::try_from(count)?).collect()
		};
		let (color, material) = self
			.library
			.read(&self.doc, self.bin, self.limits, primitive.material)?;
		let (normals, tangents) = if let Some(id) = primitive.attributes.normal {
			let (normals, orientation) = self.normals(id, world, positions.len())?;
			let tangents = primitive
				.attributes
				.tangent
				.filter(|_| material.normal.is_some())
				.map(|id| self.tangents(id, world, positions.len(), orientation))
				.transpose()?;
			(Some(normals), tangents)
		} else {
			(None, None)
		};
		let coordinates = primitive
			.attributes
			.texcoord_0
			.map(|id| self.coordinates(id, positions.len()))
			.transpose()?;
		if material.textured() && coordinates.is_none() {
			return Err("La malla con textura no tiene coordenadas UV.".into());
		}
		let colors = primitive
			.attributes
			.color_0
			.map(|id| self.vertex_colors(id, positions.len()))
			.transpose()?;
		Ok(Surface {
			color,
			colors,
			positions,
			indices,
			uv: coordinates.is_some(),
			textured: material.textured(),
			material,
			normals,
			tangents,
			coordinates,
		})
	}

	fn visit(&mut self, id: usize, parent: &Matrix, depth: usize) -> Result<()> {
		if depth > 64 || !self.visited.insert(id) {
			return Err("El árbol del modelo es cíclico, compartido o demasiado profundo.".into());
		}
		let node = self.doc.nodes.get(id).ok_or(INVALID)?;
		if node
			.extensions
			.as_ref()
			.is_some_and(|x| x.get("EXT_mesh_gpu_instancing").is_some())
		{
			return Err(UNSUPPORTED.into());
		}
		let world = node.world(parent);
		let children = node.children.clone();
		if let Some(index) = node.mesh {
			let mesh = self.doc.meshes.get(index).ok_or(INVALID)?;
			let name = node.name.as_ref().or(mesh.name.as_ref()).map_or_else(
				|| format!("Malla {}", id + 1),
				|name| name.chars().filter(|c| !c.is_control()).take(160).collect(),
			);
			if mesh.primitives.is_empty() {
				return Err(INVALID.into());
			}
			self.limits.parts = self.limits.parts.checked_sub(mesh.primitives.len()).ok_or(LARGE)?;
			let primitives = mesh.primitives.clone();
			let surfaces = primitives
				.iter()
				.map(|primitive| self.surface(primitive, &world))
				.collect::<Result<_>>()?;
			self.parts.push(Part { name, surfaces });
		}
		for child in children {
			self.visit(child, &world, depth + 1)?;
		}
		Ok(())
	}
}

fn unpack(bytes: &[u8]) -> Result<(Document, &[u8])> {
	if !bytes.starts_with(b"glTF") || u32_at(bytes, 4)? != 2 || u32_at(bytes, 8)? as usize != bytes.len() {
		return Err(INVALID.into());
	}
	let mut rest = bytes.get(12..).ok_or(INVALID)?;
	let doc: Document = serde_json::from_slice(chunk(&mut rest, b"JSON")?).map_err(|_| INVALID)?;
	let bin = chunk(&mut rest, b"BIN\0")?;
	if doc.asset.version != "2.0" || doc.buffers.len() != 1 || doc.buffers[0].uri.is_some() {
		return Err("Exporta un GLB 2.0 con todos los datos en su bloque binario.".into());
	}
	let size = doc.buffers[0].byte_length;
	if size == 0 || bin.len().saturating_sub(size) > 3 {
		return Err(INVALID.into());
	}
	Ok((doc, bin.get(..size).ok_or(INVALID)?))
}

/// Check referenced bytes without imposing the offline viewer's restrictions
/// on rigs, poses, render budgets, or shader options.
pub fn validate_asset(bytes: &[u8]) -> Result<()> {
	let (doc, bin) = unpack(bytes)?;
	if doc.meshes.is_empty() || doc.scenes.get(doc.scene).is_none() {
		return Err("Faltan la escena o sus mallas en el GLB.".into());
	}
	for view in &doc.buffer_views {
		if view.buffer != 0
			|| view.byte_length == 0
			|| bin.get(view.byte_offset..).is_none_or(|s| s.len() < view.byte_length)
		{
			return Err("Un bloque de geometría o textura queda fuera del GLB.".into());
		}
	}
	for accessor in &doc.accessors {
		let view = doc.buffer_views.get(accessor.buffer_view).ok_or(INVALID)?;
		if accessor.count == 0 || accessor.byte_offset >= view.byte_length {
			return Err(INVALID.into());
		}
	}
	for mesh in &doc.meshes {
		if mesh.primitives.is_empty() {
			return Err(INVALID.into());
		}
		for item in &mesh.primitives {
			let attributes = &item.attributes;
			for index in [
				Some(attributes.position),
				attributes.normal,
				attributes.texcoord_0,
				attributes.tangent,
				item.indices,
			]
			.into_iter()
			.flatten()
			{
				doc.accessors.get(index).ok_or(INVALID)?;
			}
			if let Some(material) = item.material {
				doc.materials.get(material).ok_or(INVALID)?;
			}
		}
	}
	material::validate_images(&doc, bin)
}

pub fn decode(bytes: &[u8], limits: &mut Limits) -> Result<(Vec<Part>, Vec<Embedded>)> {
	let (doc, bin) = unpack(bytes)?;
	if !doc.animations.is_empty() || !doc.skins.is_empty() {
		return Err(UNSUPPORTED.into());
	}
	let roots = doc.scenes.get(doc.scene).ok_or(INVALID)?.nodes.clone();
	let mut decoder = Decoder {
		doc,
		bin,
		parts: Vec::new(),
		visited: HashSet::new(),
		library: material::Library::default(),
		limits,
	};
	for node in roots {
		decoder.visit(node, &IDENTITY, 0)?;
	}
	if decoder.parts.is_empty() {
		return Err("La escena activa no contiene mallas.".into());
	}
	Ok((decoder.parts, decoder.library.images))
}

impl Part {
	pub fn triangles(&self) -> usize {
		self.surfaces.iter().map(|surface| surface.indices.len() / 3).sum()
	}
}
