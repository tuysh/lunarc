//! Rojo project files and bounded, read-only queries on IPv4 loopback.

use std::fs;
use std::io::{self, Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::Result;
use crate::manifest::{Config, Layout, Place};

// Rojo 7.8 accepts JSONC in both .project.json and .project.jsonc.
pub fn read_project(file: &Path) -> Result<serde_json::Value> {
	let text = fs::read_to_string(file).map_err(|err| format!("{}: {err}", file.display()))?;
	parse_project(file, &text)
}

pub fn parse_project(file: &Path, text: &str) -> Result<serde_json::Value> {
	jsonc_parser::parse_to_serde_value(text, &jsonc_parser::ParseOptions::default())
		.map_err(|err| format!("{}: {err}", file.display()))?
		.ok_or_else(|| format!("{} está vacío.", file.display()).into())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
	pub project_name: String,
	pub server_version: String,
	protocol_version: u32,
	#[serde(rename = "sessionId")]
	id: String,
	#[cfg(unix)]
	#[serde(default)]
	root_instance_id: String,
}

fn project_name(config: &Config, place: &Place) -> Result<String> {
	match &place.layout {
		Layout::Paths(_) => Ok(format!("{}-{}", config.name(), place.alias)),
		Layout::File(file) => {
			let project = read_project(file)?;
			if let Some(name) = project["name"].as_str() {
				return Ok(name.to_owned());
			}
			// Rojo uses the containing folder for unnamed default projects.
			if file
				.file_name()
				.is_some_and(|name| name == "default.project.json" || name == "default.project.jsonc")
				&& let Some(name) = std::path::absolute(file)?.parent().and_then(Path::file_name)
			{
				return Ok(name.to_string_lossy().into_owned());
			}
			Err(format!(
				"Indica el campo name en {} para identificar este servidor.",
				file.display()
			)
			.into())
		}
	}
}

fn request(port: u16, resource: &str) -> Result<Option<Vec<u8>>> {
	const LIMIT: usize = 128 * 1024;
	let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
	let mut socket = match TcpStream::connect_timeout(&address, Duration::from_millis(200)) {
		Ok(stream) => stream,
		Err(err) if err.kind() == io::ErrorKind::ConnectionRefused => return Ok(None),
		Err(err) => return Err(err.into()),
	};
	let limit = Duration::from_millis(800);
	socket.set_write_timeout(Some(limit))?;
	write!(
		socket,
		"GET /api/{resource} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
	)?;
	let mut response = Vec::new();
	let start = Instant::now();
	let mut chunk = [0; 4096];
	loop {
		let remaining = limit.checked_sub(start.elapsed()).ok_or("Tiempo de espera agotado.")?;
		socket.set_read_timeout(Some(remaining))?;
		let n = socket.read(&mut chunk)?;
		if n == 0 {
			break;
		}
		if response.len() + n > LIMIT {
			return Err("Respuesta de Rojo demasiado grande.".into());
		}
		response.extend_from_slice(&chunk[..n]);
	}
	let body = response
		.windows(4)
		.position(|s| s == b"\r\n\r\n")
		.ok_or("Se esperaba HTTP de Rojo.")?
		+ 4;
	let headers = std::str::from_utf8(&response[..body])?.to_ascii_lowercase();
	if !headers.starts_with("http/1.1 200 ") || !headers.contains("\r\ncontent-type: application/msgpack") {
		return Err("El servicio no respondió como Rojo 7.8.".into());
	}
	Ok(Some(response.split_off(body)))
}

fn read(port: u16) -> Result<Option<Session>> {
	let Some(body) = request(port, "rojo")? else {
		return Ok(None);
	};
	let server: Session = rmp_serde::from_slice(&body)?;
	if server.protocol_version == 0
		|| server.id.is_empty()
		|| server.server_version.is_empty()
		|| server.server_version.chars().any(char::is_control)
	{
		return Err("Información de Rojo incompleta.".into());
	}
	Ok(Some(server))
}

// Used only for the small synthetic places launched by the offline rehearsal.
#[cfg(unix)]
pub fn contains(port: u16, name: &str, marker: &str) -> Result<bool> {
	let Some(server) = read(port)? else {
		return Ok(false);
	};
	let root = server.root_instance_id;
	if server.project_name != name || root.len() != 32 || !root.bytes().all(|b| b.is_ascii_hexdigit()) {
		return Err("Se esperaba un mapa temporal de Rojo.".into());
	}
	let Some(tree) = request(port, &format!("read/{root}"))? else {
		return Ok(false);
	};
	let data: serde_json::Value = rmp_serde::from_slice(&tree)?;
	let instances = data
		.get("instances")
		.and_then(serde_json::Value::as_object)
		.ok_or("Falta el árbol de Rojo.")?;
	Ok(
		data.get("sessionId").and_then(serde_json::Value::as_str) == Some(server.id.as_str())
			&& instances
				.values()
				.any(|instance| instance["Name"] == "config" && instance["Properties"]["Source"]["String"] == marker),
	)
}

pub fn identify(config: &Config, place: &Place, port: u16) -> Result<Option<Session>> {
	check_session(config, place, port, read(port))
}

/// Only the supervisor of a newly launched server can wait for another poll.
/// Doctor and standalone tunnels keep reporting transport errors immediately.
pub fn ready(config: &Config, place: &Place, port: u16) -> Result<bool> {
	let result = read(port);
	if let Err(error) = &result
		&& let Some(io) = error.downcast_ref::<io::Error>()
		&& matches!(
			io.kind(),
			io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted | io::ErrorKind::BrokenPipe
		) {
		return Ok(false);
	}
	Ok(check_session(config, place, port, result)?.is_some())
}

fn check_session(
	config: &Config,
	place: &Place,
	port: u16,
	response: Result<Option<Session>>,
) -> Result<Option<Session>> {
	let result = response.map_err(|e| format!("{} · 127.0.0.1:{port} · {e}", place.alias))?;
	if let Some(server) = &result {
		let name = project_name(config, place)?;
		if server.project_name != name {
			return Err(format!(
				"Rojo en 127.0.0.1:{port} sirve {:?}. Se esperaba {name:?}.",
				server.project_name
			)
			.into());
		}
	}
	Ok(result)
}
