//! Resolve embedded glTF textures once per texture index, with a decoded-pixel
//! budget shared between all the models in a portable viewer.

use std::collections::HashMap;

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Document, INVALID, LARGE, Limits, UNSUPPORTED};
use crate::Result;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Image {
	buffer_view: Option<usize>,
	mime_type: Option<String>,
	uri: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Texture {
	source: Option<usize>,
	sampler: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Sampler {
	wrap_s: Option<u32>,
	wrap_t: Option<u32>,
	min_filter: Option<u32>,
	mag_filter: Option<u32>,
}

#[derive(Serialize)]
pub struct Embedded {
	pub(super) mime: &'static str,
	pub(super) width: usize,
	pub(super) height: usize,
	pub(super) data: String,
	pub(super) wrap: [u32; 2],
	pub(super) filter: [u32; 2],
}

#[derive(Default)]
pub(super) struct Library {
	ids: HashMap<usize, usize>,
	pub(super) images: Vec<Embedded>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Material {
	#[serde(skip)]
	pub(super) extra: bool,
	pub(super) base: Option<usize>,
	pub(super) packed: Option<usize>,
	pub(super) normal: Option<usize>,
	pub(super) emission: Option<usize>,
	pub(super) alpha: &'static str,
	pub(super) cutoff: f32,
	pub(super) roughness: f32,
	pub(super) metalness: f32,
	normal_scale: f32,
	pub(super) emissive: [f32; 3],
}

impl Material {
	pub(super) const fn textured(&self) -> bool {
		self.base.is_some() || self.packed.is_some() || self.normal.is_some() || self.emission.is_some()
	}
}

fn factor(field: &Value, fallback: f32, min: f32, max: f32) -> Result<f32> {
	if field.is_null() {
		return Ok(fallback);
	}
	let value: f32 = serde_json::from_value(field.clone())?;
	if !(min..=max).contains(&value) {
		return Err(INVALID.into());
	}
	Ok(value)
}

fn color<const N: usize>(field: &Value, fallback: [f32; N]) -> Result<[f32; N]> {
	if field.is_null() {
		return Ok(fallback);
	}
	let input = field.as_array().filter(|c| c.len() == N).ok_or(INVALID)?;
	let mut rgb = fallback;
	for (slot, value) in rgb.iter_mut().zip(input) {
		if value.is_null() {
			return Err(INVALID.into());
		}
		*slot = factor(value, 0., 0., 1.)?;
	}
	Ok(rgb)
}

fn sampling(sampler: Option<&Sampler>) -> Result<([u32; 2], [u32; 2])> {
	let (wrap, filter) = sampler.map_or(([10497; 2], [9987, 9729]), |s| {
		(
			[s.wrap_s.unwrap_or(10497), s.wrap_t.unwrap_or(10497)],
			[s.min_filter.unwrap_or(9987), s.mag_filter.unwrap_or(9729)],
		)
	});
	if wrap.iter().any(|mode| !matches!(mode, 33071 | 33648 | 10497))
		|| !matches!(filter[0], 9728 | 9729 | 9984..=9987)
		|| !matches!(filter[1], 9728 | 9729)
	{
		return Err(INVALID.into());
	}
	Ok((wrap, filter))
}

fn embedded<'a>(doc: &Document, bin: &'a [u8], image: &Image) -> Result<&'a [u8]> {
	let view = doc
		.buffer_views
		.get(image.buffer_view.ok_or(UNSUPPORTED)?)
		.ok_or(INVALID)?;
	if image.uri.is_some() || view.buffer != 0 || view.byte_stride.is_some() || view.extensions.is_some() {
		return Err(UNSUPPORTED.into());
	}
	bin.get(view.byte_offset..)
		.and_then(|d| d.get(..view.byte_length))
		.ok_or_else(|| INVALID.into())
}

fn identify(data: &[u8], mime: Option<&str>) -> Result<&'static str> {
	match (mime, imagesize::image_type(data)) {
		(Some("image/png"), Ok(imagesize::ImageType::Png)) => Ok("image/png"),
		(Some("image/jpeg"), Ok(imagesize::ImageType::Jpeg)) => Ok("image/jpeg"),
		_ => Err("La textura no es una imagen PNG o JPEG integrada válida.".into()),
	}
}

pub(super) fn validate_images(doc: &Document, bin: &[u8]) -> Result<()> {
	for image in &doc.images {
		let decoded;
		let (bytes, mime) = if let Some(uri) = &image.uri {
			let (mime, payload) = uri
				.strip_prefix("data:")
				.and_then(|s| s.split_once(";base64,"))
				.ok_or("Incorpora las texturas en el GLB sin referencias externas.")?;
			if image.buffer_view.is_some() || image.mime_type.as_ref().is_some_and(|m| m != mime) {
				return Err(INVALID.into());
			}
			decoded = base64::engine::general_purpose::STANDARD
				.decode(payload)
				.map_err(|_| INVALID)?;
			(decoded.as_slice(), Some(mime))
		} else {
			(embedded(doc, bin, image)?, image.mime_type.as_deref())
		};
		let kind = identify(bytes, mime)?;
		if !imagesize::blob_size(bytes).is_ok_and(|s| s.width > 0 && s.height > 0)
			|| (kind == "image/png" && !bytes.ends_with(b"\0\0\0\0IEND\xae\x42\x60\x82"))
			|| (kind == "image/jpeg" && !bytes.ends_with(&[0xff, 0xd9]))
		{
			return Err("Una textura integrada en el GLB está incompleta.".into());
		}
	}
	for texture in &doc.textures {
		doc.images.get(texture.source.ok_or(INVALID)?).ok_or(INVALID)?;
	}
	for material in &doc.materials {
		let pbr = &material["pbrMetallicRoughness"];
		for map in [
			&pbr["baseColorTexture"],
			&pbr["metallicRoughnessTexture"],
			&material["normalTexture"],
			&material["emissiveTexture"],
			&material["occlusionTexture"],
		] {
			if !map.is_null() {
				let index = usize::try_from(map["index"].as_u64().ok_or(INVALID)?)?;
				doc.textures
					.get(index)
					.ok_or("Falta una textura indicada por el material del GLB.")?;
			}
		}
	}
	Ok(())
}

impl Library {
	fn resolve(&mut self, doc: &Document, bin: &[u8], limits: &mut Limits, info: &Value) -> Result<Option<usize>> {
		if info.is_null() {
			return Ok(None);
		}
		if info.get("texCoord").is_some_and(|v| v != 0) || !info["extensions"]["KHR_texture_transform"].is_null() {
			return Err(
				"El visor requiere la primera UV sin transformaciones de textura. Prueba a hornear el material.".into(),
			);
		}
		let id = usize::try_from(info["index"].as_u64().ok_or(INVALID)?)?;
		if let Some(&index) = self.ids.get(&id) {
			return Ok(Some(index));
		}
		let spec = doc.textures.get(id).ok_or(INVALID)?;
		let image = doc.images.get(spec.source.ok_or(UNSUPPORTED)?).ok_or(INVALID)?;
		let data = embedded(doc, bin, image)?;
		let mime = identify(data, image.mime_type.as_deref())?;
		let imagesize::ImageSize { width, height } = imagesize::blob_size(data).map_err(|_| INVALID)?;
		if !(1..=4096).contains(&width) || !(1..=4096).contains(&height) {
			return Err("El visor admite imágenes de hasta 4096 píxeles por lado.".into());
		}
		limits.pixels = limits.pixels.checked_sub(width * height).ok_or(LARGE)?;
		limits.images = limits.images.checked_sub(1).ok_or(LARGE)?;
		limits.image_bytes = limits.image_bytes.checked_sub(data.len()).ok_or(LARGE)?;
		let sampler = spec.sampler.map(|i| doc.samplers.get(i).ok_or(INVALID)).transpose()?;
		let (wrap, filter) = sampling(sampler)?;
		let index = self.images.len();
		self.images.push(Embedded {
			mime,
			width,
			height,
			wrap,
			filter,
			data: base64::engine::general_purpose::STANDARD.encode(data),
		});
		self.ids.insert(id, index);
		Ok(Some(index))
	}

	pub(super) fn read(
		&mut self,
		doc: &Document,
		bin: &[u8],
		limits: &mut Limits,
		id: Option<usize>,
	) -> Result<([f32; 4], Material)> {
		let value = id
			.map(|i| doc.materials.get(i).ok_or(INVALID))
			.transpose()?
			.unwrap_or(&Value::Null);
		let pbr = &value["pbrMetallicRoughness"];
		let rgba = color(&pbr["baseColorFactor"], [1.; 4])?;
		let mut map = |slot: &Value| self.resolve(doc, bin, limits, slot);
		let base = map(&pbr["baseColorTexture"])?;
		let packed = map(&pbr["metallicRoughnessTexture"])?;
		let normal = map(&value["normalTexture"])?;
		let emission = map(&value["emissiveTexture"])?;
		let alpha = match value.get("alphaMode") {
			None => "OPAQUE",
			Some(mode) if mode == "OPAQUE" => "OPAQUE",
			Some(mode) if mode == "MASK" => "MASK",
			Some(mode) if mode == "BLEND" => "BLEND",
			_ => return Err(INVALID.into()),
		};
		let cutoff = factor(&value["alphaCutoff"], 0.5, 0., f32::MAX)?;
		let roughness = factor(&pbr["roughnessFactor"], 1., 0., 1.)?;
		let metalness = factor(&pbr["metallicFactor"], 1., 0., 1.)?;
		let normal_scale = factor(&value["normalTexture"]["scale"], 1., f32::MIN, f32::MAX)?;
		let strength = factor(
			&value["extensions"]["KHR_materials_emissive_strength"]["emissiveStrength"],
			1.,
			0.,
			f32::MAX,
		)?;
		let emissive = color(&value["emissiveFactor"], [0.; 3])?.map(|v| v * strength);
		Ok((
			rgba,
			Material {
				extra: value["extensions"]
					.as_object()
					.is_some_and(|ext| ext.keys().any(|key| key != "KHR_materials_emissive_strength")),
				base,
				packed,
				normal,
				emission,
				alpha,
				cutoff,
				roughness,
				metalness,
				normal_scale,
				emissive,
			},
		))
	}
}
