//! Inspect only the static scene from the local viewer. The report omits node
//! names, texture bytes, raw factors unrelated to PBR, paths and asset IDs.
mod image;
mod report;
mod sampling;

use std::path::Path;

use serde_json::Value;

use super::{Limits, decode};
use crate::{Result, cloud};
use report::{Inventory, Piece};

fn budget(surfaces: u32) -> u32 {
	(2_097_152 / surfaces.max(1)).min(8192)
}

pub fn inspect(path: &Path, focus: Option<&str>) -> Result<Value> {
	if path.extension().is_none_or(|p| p != "glb") {
		return Err("Elige un modelo GLB estático con las imágenes integradas.".into());
	}
	let bytes = cloud::local::read_bound(&std::path::absolute(path)?, u64::try_from(super::super::LIMIT)?)?;
	let (parts, images) = decode(&bytes, &mut Limits::default())?;
	drop(bytes);
	let mut inventory = Inventory {
		part_count: u32::try_from(parts.len())?,
		surface_count: u32::try_from(parts.iter().map(|p| p.surfaces.len()).sum::<usize>())?,
		focus: None,
		pieces: Vec::new(),
	};
	let indices: Vec<_> = (1..=inventory.part_count)
		.zip(parts.iter().map(|p| report::identifier(&p.name)))
		.collect();
	if let Some(id) = focus {
		inventory.focus = Some(report::resolve(indices.iter().copied(), id)?);
	}
	let mut cache: Vec<Option<image::Pixels>> = (0..images.len()).map(|_| None).collect();
	for ((index, key), part) in indices.into_iter().zip(&parts) {
		if inventory.focus.is_some_and(|id| id != index) {
			continue;
		}
		let mut surfaces = Vec::new();
		for s in &part.surfaces {
			for i in [s.material.base, s.material.packed].into_iter().flatten() {
				if cache[i].is_none() {
					cache[i] = Some(image::Pixels::read(&images[i])?);
				}
			}
			surfaces.push(sampling::measure(s, &cache, budget(inventory.surface_count))?);
		}
		inventory.pieces.push(Piece {
			index,
			key: key.map(str::to_owned),
			surfaces,
		});
	}
	Ok(serde_json::to_value(inventory)?)
}

pub fn describe(value: Value, focus: Option<&str>) -> Result<(String, Vec<String>)> {
	serde_json::from_value::<Inventory>(value)?.describe(focus)
}
