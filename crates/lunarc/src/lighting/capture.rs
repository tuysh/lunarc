//! Compare display-referred channel values in a fixed SDR screenshot crop.
//! No image reconstruction, RGB data, profile bytes or filenames in reports.
use std::io::Cursor;
use std::path::{Path, PathBuf};

use png::{BitDepth, ColorType, Decoder, Limits, Transformations};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{INVALID, Output, complete};
use crate::{Result, cloud};

const MAX_PIXELS: u32 = 24_000_000;
const AREA: &str = "Usa --region X,Y,ANCHO,ALTO en píxeles dentro de ambas imágenes.";
const IMAGE: &str = "Usa un PNG SDR estático de hasta 24 megapíxeles y 8 bits por canal.";

#[derive(Debug, usage_rs::Args)]
pub(super) struct Diff {
	/// Captura inicial del juego en PNG.
	#[usage(arg,value_name="ANTES.png",value_hint=usage_rs::ValueHint::FilePath)]
	before: PathBuf,
	/// Captura nueva con la misma cámara y resolución.
	#[usage(arg,value_name="DESPUES.png",value_hint=usage_rs::ValueHint::FilePath)]
	after: PathBuf,
	/// Zona que vas a comparar, con origen arriba a la izquierda. Por defecto se usa el cuadro completo.
	#[usage(long, value_name = "X,Y,ANCHO,ALTO")]
	region: Option<String>,
	#[usage(flatten)]
	output: Output,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Stats {
	near_white: u32,
	near_black: u32,
	high_channel: u32,
	p05: u8,
	p50: u8,
	p95: u8,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Pair {
	#[serde(default)]
	detail: Option<Detail>,
	size: [u32; 2],
	region: [u32; 4],
	before: Stats,
	after: Stats,
}

// Keep just two bytes per pixel in the region. Compare exactly the same
// horizontal and vertical neighbors across both images, without crossing
// row boundaries. A lower highlight count alone can mean flat gray.
#[derive(Clone, Copy, PartialEq)]
enum Tone {
	White,
	Black,
	Other,
}
#[derive(Clone, Copy)]
struct Pixel {
	tone: Tone,
	luma: u8,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Detail {
	white_pairs_before: u32,
	separated_after: u32,
	black_pairs_after: u32,
	separated_before: u32,
}

impl Detail {
	fn compare(before: &[Pixel], after: &[Pixel], width: usize) -> Self {
		let mut detail = Self::default();
		let mut inspect = |i: usize, j: usize| {
			if before[i].tone == Tone::White && before[j].tone == Tone::White {
				detail.white_pairs_before += 1;
				detail.separated_after += u32::from(after[i].luma.abs_diff(after[j].luma) >= 16);
			}
			if after[i].tone == Tone::Black && after[j].tone == Tone::Black {
				detail.black_pairs_after += 1;
				detail.separated_before += u32::from(before[i].luma.abs_diff(before[j].luma) >= 16);
			}
		};
		for i in 0..before.len() {
			if !i.is_multiple_of(width) {
				inspect(i, i - 1);
			}
			if i >= width {
				inspect(i, i - width);
			}
		}
		detail
	}

	fn describe(&self, size: [u32; 2], prior: &Stats, current: &Stats, rows: &mut Vec<String>) -> Result<()> {
		let [width, height] = size;
		let max_pairs = width * height * 2 - width - height;
		if self.separated_after > self.white_pairs_before
			|| self.separated_before > self.black_pairs_after
			|| self.white_pairs_before > max_pairs.min(prior.near_white.saturating_sub(1) * 2)
			|| self.black_pairs_after > max_pairs.min(current.near_black.saturating_sub(1) * 2)
		{
			return Err(INVALID.into());
		}
		if self.white_pairs_before > 0 {
			rows.push(format!(
				"Pares vecinos antes casi blancos · {} de {} tienen ahora una diferencia de luma de 16 o más.",
				self.separated_after, self.white_pairs_before
			));
			if self.separated_after == 0 && current.near_white < prior.near_white {
				rows.push(
					"Hay menos blanco, pero esas zonas podrían seguir planas. Revisa una junta o un borde.".into(),
				);
			}
		}
		if self.separated_before > 0 {
			rows.push(format!(
				"Pares vecinos ahora casi negros · {} de {} tenían una diferencia de luma de 16 o más. Revisa el interior.",
				self.separated_before, self.black_pairs_after
			));
		}
		Ok(())
	}
}

fn checked([w, h]: [u32; 2], [x, y, width, height]: [u32; 4]) -> Result<u32> {
	if w.saturating_mul(h) > MAX_PIXELS || w.max(h) > 32768 || w.min(h) == 0 {
		return Err(IMAGE.into());
	}
	if width == 0 || height == 0 || x.saturating_add(width) > w || y.saturating_add(height) > h {
		return Err(AREA.into());
	}
	Ok(width * height)
}

fn region(text: Option<&str>, [w, h]: [u32; 2]) -> Result<[u32; 4]> {
	let Some(value) = text else { return Ok([0, 0, w, h]) };
	let mut numbers = value.split(',');
	let mut number = || numbers.next().ok_or(AREA)?.parse::<u32>().map_err(|_| AREA);
	let result = [number()?, number()?, number()?, number()?];
	if numbers.next().is_some() {
		return Err(AREA.into());
	}
	Ok(result)
}

fn rank(hist: &[u32; 256], n: u32, percent: u32) -> Result<u8> {
	let target = (n * percent).div_ceil(100);
	let mut sum = 0;
	for (i, count) in hist.iter().enumerate() {
		sum += count;
		if sum >= target {
			return Ok(u8::try_from(i)?);
		}
	}
	Err(INVALID.into())
}

fn measure(
	bytes: &[u8],
	color: ColorType,
	stride: u32,
	[x, y, width, height]: [u32; 4],
) -> Result<(Stats, Vec<Pixel>)> {
	let count = width * height;
	let mut samples = Vec::with_capacity(count as usize);
	let channels = color.samples();
	let mut hist = [0_u32; 256];
	let (mut white, mut black, mut high) = (0, 0, 0);
	for row in y..y + height {
		let start = (row * stride + x) as usize * channels;
		let end = start + width as usize * channels;
		for pixel in bytes[start..end].chunks_exact(channels) {
			let (red, green, blue) = match pixel {
				&[gray] | &[gray, 255] => (gray, gray, gray),
				&[red, green, blue] | &[red, green, blue, 255] => (red, green, blue),
				_ => return Err("Usa capturas opacas o una región sin píxeles transparentes.".into()),
			};
			let max = red.max(green).max(blue);
			high += u32::from(max >= 250);
			white += u32::from(red.min(green).min(blue) >= 250);
			black += u32::from(max <= 5);
			// Rec.709 weights applied to encoded sRGB bytes, not scene luminance.
			let luma = (2126 * usize::from(red) + 7152 * usize::from(green) + 722 * usize::from(blue) + 5000) / 10000;
			hist[luma] += 1;
			let tone = if max <= 5 {
				Tone::Black
			} else if red.min(green).min(blue) >= 250 {
				Tone::White
			} else {
				Tone::Other
			};
			samples.push(Pixel {
				tone,
				luma: u8::try_from(luma)?,
			});
		}
	}
	Ok((
		Stats {
			near_white: white,
			near_black: black,
			high_channel: high,
			p05: rank(&hist, count, 5)?,
			p50: rank(&hist, count, 50)?,
			p95: rank(&hist, count, 95)?,
		},
		samples,
	))
}

struct Frame {
	samples: Vec<Pixel>,
	size: [u32; 2],
	area: [u32; 4],
	stats: Stats,
	profile: Profile,
}

#[derive(PartialEq)]
struct Profile {
	icc: Option<Vec<u8>>,
	gamma: Option<u32>,
	primaries: Option<png::SourceChromaticities>,
	codes: Option<png::CodingIndependentCodePoints>,
}

fn read(path: &Path, rect: Option<&str>) -> Result<Frame> {
	let bytes = cloud::local::read_bound(&std::path::absolute(path)?, 64 * 1024 * 1024)?;
	let mut decoder = Decoder::new_with_limits(
		Cursor::new(bytes),
		Limits {
			bytes: 64 * 1024 * 1024,
		},
	);
	decoder.set_ignore_text_chunk(true);
	decoder.set_transformations(Transformations::EXPAND);
	let mut reader = decoder.read_info().map_err(|_| IMAGE)?;
	let header = reader.info();
	let size = [header.width, header.height];
	let area = region(rect, size)?;
	checked(size, area)?;
	let gamma = header.source_gamma.map(png::ScaledFloat::into_scaled);
	let profile = Profile {
		icc: header.icc_profile.as_deref().map(<[u8]>::to_vec),
		gamma,
		primaries: header.source_chromaticities,
		codes: header.coding_independent_code_points,
	};
	if header.animation_control.is_some()
		|| header.bit_depth == BitDepth::Sixteen
		|| header.coding_independent_code_points.is_some_and(|c| {
			c.transfer_function != 13
				|| c.color_primaries != 1
				|| c.matrix_coefficients != 0
				|| !c.is_video_full_range_image
		})
		|| gamma.is_some_and(|g| !(45000..=46000).contains(&g))
	{
		return Err(IMAGE.into());
	}
	let len = reader
		.output_buffer_size()
		.filter(|&n| n <= (MAX_PIXELS as usize) * 4)
		.ok_or(IMAGE)?;
	let mut pixels = vec![0; len];
	let image = reader.next_frame(&mut pixels).map_err(|_| IMAGE)?;
	reader.finish().map_err(|_| IMAGE)?;
	if image.bit_depth != BitDepth::Eight
		|| [image.width, image.height] != size
		|| image.color_type == ColorType::Indexed
		|| len != image.color_type.samples() * (size[0] * size[1]) as usize
	{
		return Err(IMAGE.into());
	}
	let (stats, samples) = measure(&pixels, image.color_type, size[0], area)?;
	Ok(Frame {
		samples,
		size,
		area,
		stats,
		profile,
	})
}

impl Diff {
	pub(super) fn run(&self) -> Result<u8> {
		let a = read(&self.before, self.region.as_deref())?;
		let b = read(&self.after, self.region.as_deref())?;
		if a.size != b.size || a.profile != b.profile {
			return Err("Las capturas deben tener la misma resolución y el mismo perfil de color.".into());
		}
		let pair = Pair {
			detail: Some(Detail::compare(&a.samples, &b.samples, a.area[2] as usize)),
			size: a.size,
			region: a.area,
			before: a.stats,
			after: b.stats,
		};
		self.output.show(complete("diff", serde_json::to_value(pair)?))
	}
}

pub(super) fn describe(data: Value) -> Result<(String, Vec<String>)> {
	let pair: Pair = serde_json::from_value(data)?;
	let count = checked(pair.size, pair.region)?;
	let [x, y, width, height] = pair.region;
	let prior = pair.before;
	let current = pair.after;
	for stats in [&prior, &current] {
		if stats.p05 > stats.p50
			|| stats.p50 > stats.p95
			|| stats.near_white > stats.high_channel
			|| stats.high_channel.saturating_add(stats.near_black) > count
		{
			return Err(INVALID.into());
		}
	}
	let pct = |value| f64::from(value) * 100.0 / f64::from(count);
	let change = |title: &str, before, after| {
		let delta = pct(after) - pct(before);
		let detail = if before != after && delta.abs() < 0.01 {
			format!("{before} → {after} píxeles")
		} else {
			format!("{delta:+.2} puntos")
		};
		format!("{title} · {:.2} % → {:.2} % ({detail}).", pct(before), pct(after))
	};
	let mut rows = vec![
		change("Casi blanco (RGB ≥ 250)", prior.near_white, current.near_white),
		change("Casi negro (RGB ≤ 5)", prior.near_black, current.near_black),
		change("Algún canal ≥ 250", prior.high_channel, current.high_channel),
		format!(
			"Luma p05 / p50 / p95 · {} / {} / {} → {} / {} / {}.",
			prior.p05, prior.p50, prior.p95, current.p05, current.p50, current.p95
		),
	];
	if let Some(detail) = pair.detail {
		detail.describe([width, height], &prior, &current, &mut rows)?;
	}
	if current.near_white < prior.near_white && current.near_black > prior.near_black {
		rows.push("Disminuye el blanco y aumenta el negro. Comprueba el detalle en las sombras.".into());
	}
	Ok((
		format!("Región {width} × {height} en ({x}, {y}). Verifica el mismo encuadre y revisa el detalle visual."),
		rows,
	))
}
