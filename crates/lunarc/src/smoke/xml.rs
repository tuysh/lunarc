//! Insert two new subtrees at XML boundaries. All bytes in the original
//! remain verbatim, including unknown Studio properties, scripts and terrain.

use std::fs;
use std::path::Path;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use crate::Result;

const INVALID: &str = "XML de lugar incompleto, ambiguo o sin contenedor para los observadores.";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Slot {
	Root,
	Server,
	Starter,
	Clients,
	Other,
}

#[derive(Default)]
struct Locations {
	root: Option<usize>,
	starter: Option<usize>,
	clients: Option<usize>,
	server: Option<usize>,
}

fn slot(parent: Option<&Slot>, tag: &BytesStart<'_>) -> Result<Slot> {
	if parent.is_none() {
		return if tag.name().as_ref() == "roblox" {
			Ok(Slot::Root)
		} else {
			Err(INVALID.into())
		};
	}
	if tag.name().as_ref() != "Item" {
		return Ok(Slot::Other);
	}
	let class = tag.try_get_attribute("class")?.ok_or(INVALID)?;
	Ok(match (parent, class.value.as_ref()) {
		(Some(Slot::Root), "ServerScriptService") => Slot::Server,
		(Some(Slot::Root), "StarterPlayer") => Slot::Starter,
		(Some(Slot::Starter), "StarterPlayerScripts") => Slot::Clients,
		_ => Slot::Other,
	})
}

fn locations(bytes: &[u8]) -> Result<Locations> {
	let mut reader = Reader::from_reader(bytes);
	let mut stack = Vec::new();
	let mut sites = Locations::default();
	let mut last_item = None;
	loop {
		let mark = usize::try_from(reader.buffer_position())?;
		match reader.read_event()? {
			Event::Start(tag) => {
				if stack.len() >= 512 {
					return Err(INVALID.into());
				}
				stack.push(slot(stack.last(), &tag)?);
			}
			Event::Empty(tag) if slot(stack.last(), &tag)? != Slot::Other => return Err(INVALID.into()),
			Event::DocType(_) => return Err(INVALID.into()),
			Event::End(tag) => {
				let current = stack.pop().ok_or(INVALID)?;
				if stack.last() == Some(&Slot::Root) && tag.name().as_ref() == "Item" {
					last_item = Some(usize::try_from(reader.buffer_position())?);
				}
				let field = match current {
					Slot::Root => &mut sites.root,
					Slot::Starter => &mut sites.starter,
					Slot::Server => &mut sites.server,
					Slot::Clients => &mut sites.clients,
					Slot::Other => continue,
				};
				if field.replace(mark).is_some() {
					return Err(INVALID.into());
				}
			}
			Event::Eof => break,
			_ => {}
		}
	}
	let end = sites.root.ok_or(INVALID)?;
	if !stack.is_empty() {
		return Err(INVALID.into());
	}
	// Keep new services before any trailing SharedStrings or metadata.
	sites.root = Some(last_item.unwrap_or(end));
	Ok(sites)
}

fn wrap(class: &str, id: &str, content: &str) -> String {
	format!(
		r#"<Item class="{class}" referent="LunarcSmoke_{id}_{class}"><Properties><string name="Name">{class}</string></Properties>{content}</Item>"#
	)
}

pub(super) fn insert(stage: &Path, id: &str, bytes: &[u8]) -> Result<Vec<u8>> {
	let client = fs::read_to_string(stage.join("client.xml"))?;
	let server = fs::read_to_string(stage.join("server.xml"))?;
	let sites = locations(bytes)?;
	let root = sites.root.ok_or(INVALID)?;
	let (client_at, client) = match (sites.clients, sites.starter) {
		(Some(pos), _) => (pos, client),
		(None, Some(pos)) => (pos, wrap("StarterPlayerScripts", id, &client)),
		(None, None) => (
			root,
			wrap("StarterPlayer", id, &wrap("StarterPlayerScripts", id, &client)),
		),
	};
	let (server_at, server) = match sites.server {
		Some(pos) => (pos, server),
		None => (root, wrap("ServerScriptService", id, &server)),
	};
	let mut additions = [(client_at, client), (server_at, server)];
	additions.sort_by_key(|(at, _)| *at);
	let mut result = Vec::with_capacity(bytes.len());
	let mut start = 0;
	for (at, xml) in additions {
		result.extend_from_slice(&bytes[start..at]);
		result.extend_from_slice(xml.as_bytes());
		start = at;
	}
	result.extend_from_slice(&bytes[start..]);
	if result.len() as u64 > super::LIMIT {
		return Err("La copia con los observadores supera los 100 MiB.".into());
	}
	Ok(result)
}
