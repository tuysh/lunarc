//! Patch the selected XML span. Do not serialize a whole user place via a
//! reflection database which might not understand every property in Studio.
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::ops::Range;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use serde::Deserialize;

use crate::Result;

const INVALID: &str = "No se pudo identificar el árbol XML exacto. Usa una copia .rbxlx guardada por Studio.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Edit {
	slot: usize,
	class: String,
	root: bool,
	frame: Option<[f32; 12]>,
}

fn attr(tag: &BytesStart<'_>, name: &str) -> Result<Option<String>> {
	Ok(tag.try_get_attribute(name)?.map(|a| a.value.into_owned()))
}

fn pos(reader: &Reader<&[u8]>) -> Result<usize> {
	Ok(usize::try_from(reader.buffer_position())?)
}

#[derive(Clone, Copy)]
enum Depth {
	Root,
	Inside,
	Other,
}

// Lune numbers Workspace descendants in pre-order. The second Lune pass
// also checks the complete tree after the patch, before the file is exposed.
fn locate(bytes: &[u8], slot: usize) -> Result<Range<usize>> {
	let mut reader = Reader::from_reader(bytes);
	let mut stack = Vec::new();
	let mut seen = false;
	let mut count = 0;
	let mut selected = None;
	loop {
		let from = pos(&reader)?;
		match reader.read_event()? {
			Event::Start(tag) => {
				let context = match (stack.last(), tag.name().as_ref()) {
					(None, "roblox") => Depth::Root,
					(Some(Depth::Root), "Item") if attr(&tag, "class")?.as_deref() == Some("Workspace") => {
						if seen {
							return Err(INVALID.into());
						}
						seen = true;
						Depth::Inside
					}
					(Some(Depth::Inside), "Item") => {
						count += 1;
						if count == slot {
							reader.read_to_end(tag.name())?;
							selected = Some(from..pos(&reader)?);
							continue;
						}
						Depth::Inside
					}
					_ => Depth::Other,
				};
				if stack.len() >= 512 {
					return Err(INVALID.into());
				}
				stack.push(context);
			}
			Event::Empty(tag) if tag.name().as_ref() == "Item" => return Err(INVALID.into()),
			Event::End(_) => {
				stack.pop().ok_or(INVALID)?;
			}
			Event::Eof => break,
			_ => {}
		}
	}
	if !stack.is_empty() {
		return Err(INVALID.into());
	}
	selected.ok_or_else(|| INVALID.into())
}

struct Replace {
	span: Range<usize>,
	text: String,
}

#[derive(Default)]
struct Patches {
	replacements: Vec<Replace>,
	referents: BTreeMap<String, String>,
	links: Vec<(Range<usize>, String)>,
}

fn frame_xml(frame: &[f32; 12], key: &str) -> Result<String> {
	let optional = key == "WorldPivotData";
	let mut xml = if optional {
		String::from("<OptionalCoordinateFrame name=\"WorldPivotData\"><CFrame>")
	} else {
		format!("<CoordinateFrame name=\"{key}\">")
	};
	for (axis, value) in [
		"X", "Y", "Z", "R00", "R01", "R02", "R10", "R11", "R12", "R20", "R21", "R22",
	]
	.iter()
	.zip(frame)
	{
		if !value.is_finite() {
			return Err(INVALID.into());
		}
		write!(xml, "<{axis}>{value}</{axis}>")?;
	}
	xml.push_str(if optional {
		"</CFrame></OptionalCoordinateFrame>"
	} else {
		"</CoordinateFrame>"
	});
	Ok(xml)
}

impl Patches {
	fn properties(
		&mut self,
		reader: &mut Reader<&[u8]>,
		data: &[u8],
		edit: &Edit,
		copy: bool,
		name: Option<&str>,
	) -> Result<()> {
		let frame_key = if edit.class == "Model" {
			"WorldPivotData"
		} else {
			"CFrame"
		};
		let mut found_frame = false;
		let mut found_name = false;
		let new_name = name.map(|s| format!("<string name=\"Name\">{}</string>", quick_xml::escape::escape(s)));
		loop {
			let start = pos(reader)?;
			let event = reader.read_event()?;
			let (tag, content) = match event {
				Event::Start(tag) => {
					let raw = reader.read_to_end(tag.name())?;
					let inner = &data[usize::try_from(raw.start)?..usize::try_from(raw.end)?];
					(tag, inner)
				}
				Event::Empty(tag) => (tag, &[][..]),
				Event::End(tag) if tag.name().as_ref() == "Properties" => {
					let mut text = String::new();
					if let Some(value) = &edit.frame
						&& !found_frame
					{
						text.push_str(&frame_xml(value, frame_key)?);
					}
					if let Some(value) = new_name
						&& !found_name
					{
						text.push_str(&value);
					}
					if !text.is_empty() {
						self.replacements.push(Replace {
							span: start..start,
							text,
						});
					}
					return Ok(());
				}
				Event::Eof | Event::End(_) => return Err(INVALID.into()),
				_ => continue,
			};
			let span = start..pos(reader)?;
			let key = attr(&tag, "name")?.ok_or(INVALID)?;
			let text = if let Some(frame) = &edit.frame
				&& (key == frame_key || edit.class == "Model" && key == "WorldPivot")
			{
				if found_frame {
					return Err(INVALID.into());
				}
				found_frame = true;
				frame_xml(frame, &key)?
			} else if key == "Name"
				&& let Some(name) = &new_name
			{
				if found_name {
					return Err(INVALID.into());
				}
				found_name = true;
				name.clone()
			} else if copy && tag.name().as_ref() == "Ref" {
				let value = std::str::from_utf8(content)?.trim();
				if value != "null" && !value.is_empty() {
					self.links.push((span, value.to_owned()));
				}
				continue;
			} else if copy && (tag.name().as_ref() == "UniqueId" || matches!(key.as_str(), "UniqueId" | "HistoryId")) {
				String::new()
			} else {
				continue;
			};
			self.replacements.push(Replace { span, text });
		}
	}

	fn render(mut self, data: &[u8]) -> Result<Vec<u8>> {
		for (span, key) in self.links {
			let referent = self
				.referents
				.get(&key)
				.ok_or("La copia hace referencia a un objeto externo. Se conserva el original.")?;
			let original = std::str::from_utf8(&data[span.clone()])?;
			let (open, rest) = original.split_once('>').ok_or(INVALID)?;
			let (_, close) = rest.rsplit_once('<').ok_or(INVALID)?;
			self.replacements.push(Replace {
				span,
				text: format!("{open}>{referent}<{close}"),
			});
		}
		self.replacements.sort_by_key(|change| change.span.start);
		let mut offset = 0;
		let mut result = Vec::new();
		for change in self.replacements {
			result.extend_from_slice(data.get(offset..change.span.start).ok_or(INVALID)?);
			result.extend_from_slice(change.text.as_bytes());
			offset = change.span.end;
		}
		result.extend_from_slice(&data[offset..]);
		Ok(result)
	}
}

// Resolve all slots in the same source document. Insert a complete row
// next to each original while preserving unrelated XML byte for byte.
// Independent namespaces keep PrimaryPart, attachments and internal refs
// local to the corresponding copy. No intermediate file is published.
pub(super) fn apply(
	bytes: &[u8],
	batches: &[Vec<Edit>],
	copy: Option<&str>,
	hash: &str,
	limit: u64,
) -> Result<Vec<u8>> {
	let edits = batches.first().ok_or(INVALID)?;
	if !edits.first().is_some_and(|edit| edit.root) || batches.len() > 16 || (batches.len() > 1 && copy.is_none()) {
		return Err(INVALID.into());
	}
	let mut starts = edits
		.iter()
		.enumerate()
		.filter_map(|(i, e)| e.root.then_some(i))
		.collect::<Vec<_>>();
	if starts.len() > 2 {
		return Err(INVALID.into());
	}
	starts.push(edits.len());
	let prefix = format!("RBX{}", hash[..20].to_ascii_uppercase());
	if copy.is_some() && std::str::from_utf8(bytes)?.contains(&prefix) {
		return Err(INVALID.into());
	}
	let mut trial = Vec::with_capacity(bytes.len());
	let mut cursor = 0;
	for (group, bounds) in starts.windows(2).enumerate() {
		let (start, end) = (bounds[0], bounds[1]);
		let range = locate(bytes, edits[start].slot)?;
		if range.start < cursor {
			return Err(INVALID.into());
		}
		let data = &bytes[range.clone()];
		let keep = if copy.is_some() { range.end } else { range.start };
		trial.extend_from_slice(&bytes[cursor..keep]);
		cursor = range.end;
		for (i, batch) in batches.iter().enumerate() {
			let part = batch.get(start..end).ok_or(INVALID)?;
			if batch.len() != edits.len()
				|| !part[0].root
				|| part[0].slot != edits[start].slot
				|| part.iter().skip(1).any(|e| e.root)
			{
				return Err(INVALID.into());
			}
			let name = copy.map(|name| {
				if batches.len() == 1 {
					name.to_owned()
				} else {
					format!("{name} {}", i + 1)
				}
			});
			let id = format!("{prefix}{group:02X}{i:02X}");
			let patch = subtree(data, part, name.as_deref(), &id)?;
			if (trial.len() + patch.len() + bytes.len() - cursor) as u64 > limit {
				return Err("El resultado supera 128 MiB.".into());
			}
			trial.extend_from_slice(&patch);
		}
	}
	trial.extend_from_slice(&bytes[cursor..]);
	Ok(trial)
}

fn subtree(data: &[u8], edits: &[Edit], copy: Option<&str>, prefix: &str) -> Result<Vec<u8>> {
	let first = edits.first().ok_or(INVALID)?;
	let mut reader = Reader::from_reader(data);
	let mut patches = Patches::default();
	let mut index = 0;
	let mut pending = None;
	loop {
		let start = pos(&reader)?;
		match reader.read_event()? {
			Event::Start(tag) if tag.name().as_ref() == "Item" && pending.is_none() => {
				let edit = edits.get(index).ok_or(INVALID)?;
				if edit.slot != first.slot + index || attr(&tag, "class")?.as_deref() != Some(&edit.class) {
					return Err(INVALID.into());
				}
				if copy.is_some() {
					let new = format!("{prefix}{index:08X}");
					if let Some(id) = attr(&tag, "referent")?
						&& patches.referents.insert(id, new.clone()).is_some()
					{
						return Err(INVALID.into());
					}
					let class = quick_xml::escape::escape(&edit.class);
					patches.replacements.push(Replace {
						span: start..pos(&reader)?,
						text: format!("<Item class=\"{class}\" referent=\"{new}\">"),
					});
				}
				pending = Some(edit);
				index += 1;
			}
			Event::Start(tag) if tag.name().as_ref() == "Properties" => {
				let edit = pending.take().ok_or(INVALID)?;
				patches.properties(&mut reader, data, edit, copy.is_some(), copy.filter(|_| index == 1))?;
			}
			Event::Start(_) | Event::Empty(_) => return Err(INVALID.into()),
			Event::End(_) if pending.is_some() => return Err(INVALID.into()),
			Event::Eof => break,
			_ => {}
		}
	}
	if index != edits.len() || pending.is_some() {
		return Err(INVALID.into());
	}
	patches.render(data)
}
