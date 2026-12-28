//! An explicit, read-only MCP client. Never call a tool during a connection test.

use std::io::{self, BufRead, BufReader, Read as _, Write as _};
use std::process::{ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use super::Project;
use super::profile::Profile;
use crate::Result;

const PROTOCOL: &str = "2025-11-25";

#[derive(Debug, usage_rs::Args)]
pub struct Test {
	#[usage(flatten)]
	project: Project,
	/// Tiempo máximo en segundos para la conexión y la consulta de herramientas.
	#[usage(long, default = "15")]
	timeout: u16,
	/// Exige que tools/list incluya el nombre exacto de esta herramienta.
	#[usage(long, value_name = "NOMBRE")]
	require_tool: Option<String>,
	/// Imprime el resultado en JSON.
	#[usage(long)]
	json: bool,
}

#[derive(Serialize)]
struct Report {
	server: String,
	protocol: String,
	tools: Vec<String>,
}

impl Test {
	pub fn run(&self) -> Result<u8> {
		if !(1..=120).contains(&self.timeout) {
			return Err("--timeout debe estar entre 1 y 120 segundos.".into());
		}
		if self
			.require_tool
			.as_ref()
			.is_some_and(|tool| tool.trim().is_empty() || tool.chars().any(char::is_control))
		{
			return Err("Indica un nombre de herramienta válido en --require-tool.".into());
		}
		let result = self.connect();
		match result {
			Ok(report)
				if self
					.require_tool
					.as_ref()
					.is_some_and(|name| !report.tools.contains(name)) =>
			{
				let name = self.require_tool.as_deref().unwrap_or_default();
				let message = format!(
					"El servidor MCP respondió, pero no ofrece {name:?}. Revisa el proveedor y la versión de Studio."
				);
				if self.json {
					writeln!(
						io::stdout(),
						"{}",
						json!({ "ok": false, "error": message, "result": report })
					)?;
				} else {
					writeln!(io::stderr(), "MCP · {message}")?;
				}
				return Ok(1);
			}
			Ok(report) if self.json => {
				writeln!(io::stdout(), "{}", json!({ "ok": true, "result": report }))?;
			}
			Ok(report) => {
				writeln!(
					io::stdout(),
					"MCP · {} · protocolo {} · {} herramientas disponibles",
					report.server.escape_default(),
					report.protocol,
					report.tools.len()
				)?;
				writeln!(
					io::stdout(),
					"El servidor respondió. Comprueba el lugar activo en Studio."
				)?;
			}
			Err(err) => {
				let message = format!("{err} Comprueba lunarc mcp status y activa el servidor en Studio.");
				if self.json {
					writeln!(io::stdout(), "{}", json!({ "ok": false, "error": message }))?;
				} else {
					writeln!(io::stderr(), "MCP · {message}")?;
				}
				return Ok(1);
			}
		}
		Ok(0)
	}

	fn connect(&self) -> Result<Report> {
		let root = self.project.root()?;
		let command = Profile::load(&root)?.command()?;
		probe(command, Duration::from_secs(u64::from(self.timeout)))
	}
}

fn probe(mut command: Command, timeout: Duration) -> Result<Report> {
	let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
	let stdin = child.stdin.take().ok_or("Falta stdin de MCP.")?;
	let stdout = child.stdout.take().ok_or("Falta stdout de MCP.")?;
	let (tx, rx) = mpsc::channel();
	let worker = std::thread::spawn(move || {
		let report = Session {
			stdin,
			stdout: BufReader::new(stdout),
		}
		.discover()
		.map_err(|err| err.to_string());
		let _ = tx.send(report);
	});
	let result = rx.recv_timeout(timeout);
	// Closing stdin normally terminates a stdio transport. Allow it to exit
	// on EOF before cleaning up a stalled process, including on malformed replies.
	if result.is_ok() {
		let _ = worker.join();
		for _ in 0..20 {
			if child.try_wait()?.is_some() {
				break;
			}
			std::thread::sleep(Duration::from_millis(10));
		}
	}
	let _ = child.kill();
	let status = child.wait()?;
	match result {
		Ok(Ok(report)) => Ok(report),
		Ok(Err(message)) => Err(format!("{message} ({status}).").into()),
		Err(mpsc::RecvTimeoutError::Timeout) => Err(format!("Sin respuesta MCP en {} s.", timeout.as_secs()).into()),
		Err(mpsc::RecvTimeoutError::Disconnected) => Err("Se interrumpió la consulta MCP.".into()),
	}
}

struct Session {
	stdin: ChildStdin,
	stdout: BufReader<ChildStdout>,
}

impl Session {
	fn send(&mut self, message: &Value) -> Result<()> {
		writeln!(self.stdin, "{message}")?;
		self.stdin.flush()?;
		Ok(())
	}

	fn request(&mut self, id: u32, method: &str, params: &Value) -> Result<Value> {
		self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))?;
		loop {
			let mut line = String::new();
			if self.stdout.by_ref().take(8 * 1024 * 1024).read_line(&mut line)? == 0 {
				return Err(format!("El servidor cerró la conexión durante {method}.").into());
			}
			if !line.ends_with('\n') {
				return Err("Mensaje MCP truncado o mayor de 8 MiB.".into());
			}
			let mut reply: Value =
				serde_json::from_str(&line).map_err(|_| "El servidor envió texto ajeno a JSON-RPC por stdout.")?;
			if reply["jsonrpc"] != "2.0" {
				return Err("Versión JSON-RPC inválida.".into());
			}
			if let Some(method) = reply["method"].as_str() {
				if !reply["id"].is_null() {
					let response = if method == "ping" {
						json!({ "jsonrpc": "2.0", "id": reply["id"], "result": {} })
					} else {
						json!({ "jsonrpc": "2.0", "id": reply["id"], "error": {"code": -32601, "message": "Method not found"} })
					};
					self.send(&response)?;
				}
				continue;
			}
			if reply["id"] != id {
				return Err(format!("Identificador inesperado durante {method}.").into());
			}
			if let Some(error) = reply.get("error") {
				let reason = error["message"].as_str().unwrap_or("Error del servidor");
				return Err(format!("{method}: {}", reason.escape_default()).into());
			}
			return reply
				.get_mut("result")
				.map(Value::take)
				.ok_or_else(|| "Falta result en la respuesta MCP.".into());
		}
	}

	fn discover(&mut self) -> Result<Report> {
		let initialized = self.request(
			1,
			"initialize",
			&json!({
				"protocolVersion": PROTOCOL,
				"capabilities": {},
				"clientInfo": { "name": "lunarc", "version": env!("CARGO_PKG_VERSION") }
			}),
		)?;
		let protocol = initialized["protocolVersion"]
			.as_str()
			.ok_or("Falta la versión del protocolo MCP.")?;
		if !matches!(protocol, PROTOCOL | "2025-06-18" | "2025-03-26" | "2024-11-05") {
			return Err("Versión de MCP no compatible.".into());
		}
		let server = initialized["serverInfo"]["name"]
			.as_str()
			.ok_or("Falta el nombre del servidor MCP.")?;
		self.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))?;
		let mut tools = Vec::new();
		let mut params = json!({});
		for id in 2..=33 {
			let page = self.request(id, "tools/list", &params)?;
			for tool in page["tools"].as_array().ok_or("Lista de herramientas MCP inválida.")? {
				tools.push(
					tool["name"]
						.as_str()
						.filter(|name| !name.trim().is_empty())
						.ok_or("Herramienta sin nombre.")?
						.to_owned(),
				);
			}
			let Some(cursor) = page["nextCursor"].as_str().filter(|s| !s.is_empty()) else {
				if tools.is_empty() {
					return Err("El servidor no ofrece herramientas. Abre un lugar en Studio.".into());
				}
				return Ok(Report {
					server: server.into(),
					protocol: protocol.into(),
					tools,
				});
			};
			params = json!({ "cursor": cursor });
		}
		Err("Demasiadas páginas de herramientas MCP.".into())
	}
}
