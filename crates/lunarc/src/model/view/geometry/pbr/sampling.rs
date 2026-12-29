//! A deterministic area-stratified sample in world space. Interpolate UVs
//! and vertex color at the same point before reading any of the maps.
use super::super::Surface;
use super::image::Pixels;
use super::report::{Distribution, Metrics, Readings};
use crate::Result;

const INVALID: &str = "Revisa los triángulos y las texturas de la superficie.";

fn area(surface: &Surface, indices: &[u32]) -> f64 {
	let points = |index: usize| surface.positions[indices[index] as usize].map(f64::from);
	let origin = points(0);
	let end_a = points(1);
	let end_b = points(2);
	let cross = |index: usize| {
		let first = (index + 1) % 3;
		let second = (index + 2) % 3;
		(end_a[first] - origin[first]).mul_add(
			end_b[second] - origin[second],
			-(end_a[second] - origin[second]) * (end_b[first] - origin[first]),
		)
	};
	let [x, y, z] = [0, 1, 2].map(cross);
	x.hypot(y).hypot(z) * 0.5
}

fn radical(mut index: u32, base: u32) -> f64 {
	let mut value = 0.0;
	let mut size = 1.0;
	while index > 0 {
		size /= f64::from(base);
		value = size.mul_add(f64::from(index % base), value);
		index /= base;
	}
	value
}

fn interpolate<const N: usize>(indices: &[u32], weights: [f64; 3], values: &[[f32; N]]) -> [f64; N] {
	std::array::from_fn(|axis| {
		// Constant UVs on a texel boundary and alpha at the exact cut-off
		// must survive rounding of the three barycentric weights.
		let at = |k: usize| f64::from(values[indices[k] as usize][axis]);
		let origin = at(0);
		weights[2].mul_add(at(2) - origin, weights[1].mul_add(at(1) - origin, origin))
	})
}

fn map(cache: &[Option<Pixels>], slot: Option<usize>) -> Result<Option<&Pixels>> {
	slot.map(|i| cache.get(i).and_then(Option::as_ref).ok_or_else(|| INVALID.into()))
		.transpose()
}

fn range(mut values: Vec<f64>) -> Result<Distribution> {
	let count = values.len();
	let rank = |percent: usize| (count * percent).div_ceil(100).saturating_sub(1);
	values.sort_unstable_by(f64::total_cmp);
	let value = |percent| values.get(rank(percent)).copied().map(unit).ok_or(INVALID);
	Ok(Distribution {
		p05: value(5)?,
		p50: value(50)?,
		p95: value(95)?,
	})
}

fn unit(n: f64) -> f64 {
	(n.clamp(0.0, 1.0) * 1000.0).round() / 1000.0
}

struct Signals {
	luminance: Vec<f64>,
	rough: Vec<f64>,
	metal: Vec<f64>,
	partial: u32,
}

impl Signals {
	fn read(mut self, surface: &Surface) -> Result<Option<Readings>> {
		if self.luminance.is_empty() {
			return Ok(None);
		}
		let material = &surface.material;
		let visible = u32::try_from(self.luminance.len())?;
		let (green, blue) = if material.packed.is_some() {
			(
				Some(range(self.rough.clone())?.p50),
				Some(range(self.metal.clone())?.p50),
			)
		} else {
			(None, None)
		};
		for rough in &mut self.rough {
			*rough *= f64::from(material.roughness);
		}
		for metal in &mut self.metal {
			*metal *= f64::from(material.metalness);
		}
		Ok(Some(Readings {
			visible,
			partial: self.partial,
			green,
			blue,
			luminance: range(self.luminance)?,
			roughness: range(self.rough)?,
			metalness: range(self.metal)?,
		}))
	}
}

pub(super) fn measure(surface: &Surface, cache: &[Option<Pixels>], budget: u32) -> Result<Metrics> {
	let material = &surface.material;
	let albedo = map(cache, material.base)?;
	let packed = map(cache, material.packed)?;
	let factor = surface.color.map(f64::from);
	let mut total = 0.0;
	let mut cumulative = Vec::with_capacity(surface.indices.len() / 3);
	for indices in surface.indices.as_chunks::<3>().0 {
		total += area(surface, indices);
		cumulative.push(total);
	}
	let samples = if total > 0.0 { budget } else { 0 };
	let mut signals = Signals {
		luminance: Vec::with_capacity(samples as usize),
		rough: Vec::with_capacity(samples as usize),
		metal: Vec::with_capacity(samples as usize),
		partial: 0,
	};
	let mut triangle = 0_usize;
	for i in 1..=samples {
		// Walk the CDF once even on meshes with millions of triangles.
		let target = (f64::from(i) - 0.5) * total / f64::from(samples);
		while cumulative.get(triangle).is_some_and(|&end| end <= target) {
			triangle += 1;
		}
		let start = triangle * 3;
		let indices = surface.indices.get(start..start + 3).ok_or(INVALID)?;
		let radius = radical(i, 2).sqrt();
		let fraction = radical(i, 3);
		let weights = [1. - radius, radius * (1. - fraction), radius * fraction];
		let uv = surface
			.coordinates
			.as_ref()
			.map_or([0.; 2], |v| interpolate(indices, weights, v));
		let colors = surface
			.colors
			.as_ref()
			.map_or([1.; 4], |v| interpolate(indices, weights, v));
		let texel = albedo.map_or([1.; 4], |pixels| pixels.sample(uv, true));
		let color: [f64; 4] = std::array::from_fn(|k| texel[k] * factor[k] * colors[k]);
		let [red, green, blue, alpha] = color;
		match material.alpha {
			"MASK" if alpha < f64::from(material.cutoff) => continue,
			"BLEND" if alpha <= 0.0 => continue,
			"BLEND" if alpha < 1. - 1e-8 => signals.partial += 1,
			_ => {}
		}
		let orm = packed.map_or([1.; 4], |pixels| pixels.sample(uv, false));
		signals
			.luminance
			.push(0.2126_f64.mul_add(red, 0.7152_f64.mul_add(green, 0.0722 * blue)));
		signals.rough.push(orm[1]);
		signals.metal.push(orm[2]);
	}
	Ok(Metrics {
		samples,
		base_map: albedo.is_some(),
		packed_map: packed.is_some(),
		normal_map: material.normal.is_some(),
		vertex_color: surface.colors.is_some(),
		roughness_factor: unit(f64::from(material.roughness)),
		metallic_factor: unit(f64::from(material.metalness)),
		alpha: material.alpha.to_owned(),
		emission: material.emissive.iter().any(|&v| v > 0.0),
		extra: material.extra,
		readings: signals.read(surface)?,
	})
}
