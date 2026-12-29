//! Embedded pixels only. Decode sRGB before interpolation for color maps.
//! The alpha, roughness and metallic channels are always linear.
use std::io::Cursor;

use base64::Engine as _;
use jpeg_decoder::{Decoder as Jpeg, PixelFormat};
use png::{BitDepth, ColorType, Decoder, Limits, Transformations};

use super::super::Embedded;
use crate::Result;

const BROKEN: &str = "No se pudo medir una imagen integrada. Exporta PNG o JPEG RGB de hasta 4096 px por lado.";

pub(super) struct Pixels {
	data: Vec<u8>,
	stride: usize,
	wide: bool,
	size: [u16; 2],
	wrap: [u32; 2],
	nearest: bool,
}

fn jpeg(bytes: &[u8], size: [usize; 2]) -> Result<(Vec<u8>, usize, bool)> {
	let mut decoder = Jpeg::new(Cursor::new(bytes));
	decoder.set_max_decoding_buffer_size(4096 * 4096 * 3);
	decoder.read_info().map_err(|_| BROKEN)?;
	let info = decoder.info().ok_or(BROKEN)?;
	if [usize::from(info.width), usize::from(info.height)] != size {
		return Err(BROKEN.into());
	}
	let stride = match info.pixel_format {
		PixelFormat::L8 => 1,
		PixelFormat::RGB24 => 3,
		_ => return Err(BROKEN.into()),
	};
	Ok((decoder.decode().map_err(|_| BROKEN)?, stride, false))
}

fn png(bytes: &[u8], size: [usize; 2]) -> Result<(Vec<u8>, usize, bool)> {
	let mut decoder = Decoder::new_with_limits(
		Cursor::new(bytes),
		Limits {
			bytes: 128 * 1024 * 1024,
		},
	);
	decoder.set_ignore_text_chunk(true);
	decoder.set_ignore_iccp_chunk(true);
	decoder.set_transformations(Transformations::EXPAND);
	let mut reader = decoder.read_info().map_err(|_| BROKEN)?;
	let head = reader.info();
	if head.animation_control.is_some() || [head.width as usize, head.height as usize] != size {
		return Err(BROKEN.into());
	}
	let mut data = vec![
		0;
		reader
			.output_buffer_size()
			.filter(|&n| n <= 4096 * 4096 * 8)
			.ok_or(BROKEN)?
	];
	let info = reader.next_frame(&mut data).map_err(|_| BROKEN)?;
	reader.finish().map_err(|_| BROKEN)?;
	if info.color_type == ColorType::Indexed
		|| !matches!(info.bit_depth, BitDepth::Eight | BitDepth::Sixteen)
		|| [info.width as usize, info.height as usize] != size
	{
		return Err(BROKEN.into());
	}
	Ok((data, info.color_type.samples(), info.bit_depth == BitDepth::Sixteen))
}

pub(super) fn linear(n: f64) -> f64 {
	if n <= 0.04045 {
		n / 12.92
	} else {
		((n + 0.055) / 1.055).powf(2.4)
	}
}

impl Pixels {
	pub(super) fn read(image: &Embedded) -> Result<Self> {
		let bytes = base64::engine::general_purpose::STANDARD
			.decode(&image.data)
			.map_err(|_| BROKEN)?;
		let size = [image.width, image.height];
		let (data, stride, wide) = match image.mime {
			"image/png" => png(&bytes, size)?,
			"image/jpeg" => jpeg(&bytes, size)?,
			_ => return Err(BROKEN.into()),
		};
		if data.len() != size[0] * size[1] * stride * (1 + usize::from(wide)) {
			return Err(BROKEN.into());
		}
		Ok(Self {
			data,
			size: [u16::try_from(size[0])?, u16::try_from(size[1])?],
			stride,
			wide,
			wrap: image.wrap,
			nearest: image.filter[1] == 9728,
		})
	}

	fn texel(&self, x: usize, y: usize, color: bool) -> [f64; 4] {
		let start = (y * usize::from(self.size[0]) + x) * self.stride;
		let channel = |index: usize| {
			let i = start + index;
			if self.wide {
				f64::from(u16::from_be_bytes([self.data[2 * i], self.data[2 * i + 1]])) / 65535.0
			} else {
				f64::from(self.data[i]) / 255.0
			}
		};
		let [red, green, blue] = if self.stride < 3 {
			[channel(0); 3]
		} else {
			[channel(0), channel(1), channel(2)]
		};
		let alpha = if self.stride.is_multiple_of(2) {
			channel(self.stride - 1)
		} else {
			1.0
		};
		if color {
			[linear(red), linear(green), linear(blue), alpha]
		} else {
			[red, green, blue, alpha]
		}
	}

	// Size was checked against 1..=4096 at GLB decode. Reduce repeats before
	// converting to integers so even very large finite UV coordinates are safe.
	#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
	fn axis(&self, axis: usize, coordinate: f64) -> (usize, usize, f64) {
		let length = i32::from(self.size[axis]);
		let wrap = self.wrap[axis];
		let wrapped = match wrap {
			33071 => coordinate.clamp(0.0, 1.0),
			33648 => coordinate.rem_euclid(2.0),
			_ => coordinate.rem_euclid(1.0),
		};
		let index = |v: i32| -> usize {
			let idx = match wrap {
				33071 => v.clamp(0, length - 1),
				33648 => {
					let mirror = v.rem_euclid(length * 2);
					mirror.min(length * 2 - 1 - mirror)
				}
				_ => v.rem_euclid(length),
			};
			idx as usize
		};
		let pixel = wrapped * f64::from(length);
		if self.nearest {
			let id = index(pixel.floor() as i32);
			return (id, id, 0.0);
		}
		let base = (pixel - 0.5).floor();
		let id = base as i32;
		(index(id), index(id + 1), pixel - 0.5 - base)
	}

	pub(super) fn sample(&self, uv: [f64; 2], color: bool) -> [f64; 4] {
		let (x, xx, fx) = self.axis(0, uv[0]);
		let (y, yy, fy) = self.axis(1, uv[1]);
		let top_left = self.texel(x, y, color);
		if self.nearest {
			return top_left;
		}
		let top_right = self.texel(xx, y, color);
		let bottom_left = self.texel(x, yy, color);
		let bottom_right = self.texel(xx, yy, color);
		let mix = |p: f64, q: f64, t: f64| (q - p).mul_add(t, p);
		std::array::from_fn(|i| {
			mix(
				mix(top_left[i], top_right[i], fx),
				mix(bottom_left[i], bottom_right[i], fx),
				fy,
			)
		})
	}
}
