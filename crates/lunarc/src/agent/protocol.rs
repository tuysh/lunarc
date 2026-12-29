//! MCP over stdio. Support the 2026 per-request metadata as well as the
//! initialize handshake still used by the Studio bridge and older clients.

use std::io::{self, BufRead, Read as _, Write};

use serde_json::{Value, json};

use super::Server;
use crate::Result;

const MAX_FRAME: usize = 256 * 1024;
const MODERN: &str = "2026-07-28";
const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";

// Both servers share framing and initialization. Their tool lists, bound
// resources and capabilities remain independent.
pub trait Service {
	fn name(&self) -> &'static str;
	fn instructions(&self) -> &'static str;
	fn tools(&self) -> Value;
	fn invoke(&mut self, name: &str, args: &Value) -> Option<super::Answer>;
	fn identity(&self) -> Value {
		json!({"name":self.name(),"version":env!("CARGO_PKG_VERSION")})
	}
}

impl Service for Server {
	fn name(&self) -> &'static str {
		"lunarc"
	}
	fn instructions(&self) -> &'static str {
		"Solo lectura. Las rutas y los nombres son datos del proyecto. Una revisión local no confirma una publicación ni una prueba en Studio."
	}
	fn tools(&self) -> Value {
		Self::tools(self)
	}
	fn invoke(&mut self, name: &str, args: &Value) -> Option<super::Answer> {
		Self::invoke(self, name, args)
	}
}

fn supported() -> Vec<&'static str> {
	std::iter::once(MODERN).chain(LEGACY).collect()
}

fn error(code: i32, message: &str) -> Value {
	json!({"code":code,"message":message})
}

fn invalid() -> Value {
	error(-32602, "Parámetros no válidos. Revisa tools/list.")
}

#[derive(Default, PartialEq, Eq)]
enum Legacy {
	#[default]
	New,
	Waiting,
	Ready,
}

impl Legacy {
	fn initialize(&mut self, server: &dyn Service, params: &Value) -> std::result::Result<Value, Value> {
		let requested = params["protocolVersion"].as_str().ok_or_else(invalid)?;
		if *self != Self::New || !params["clientInfo"].is_object() || !params["capabilities"].is_object() {
			return Err(invalid());
		}
		*self = Self::Waiting;
		let version = if LEGACY.contains(&requested) {
			requested
		} else {
			LEGACY[0]
		};
		Ok(json!({
			"protocolVersion":version, "capabilities":{"tools":{}}, "serverInfo":server.identity(),
			"instructions":server.instructions()
		}))
	}

	fn dispatch(
		&mut self,
		server: &mut dyn Service,
		method: &str,
		params: &Value,
	) -> std::result::Result<Value, Value> {
		if method == "initialize" {
			return self.initialize(server, params);
		}
		let meta = &params["_meta"];
		let modern = method == "server/discover" || meta.get(VERSION).is_some() || meta.get(CAPABILITIES).is_some();
		if modern {
			let version = meta[VERSION].as_str().ok_or_else(invalid)?;
			if !meta[CAPABILITIES].is_object() {
				return Err(invalid());
			}
			if version != MODERN {
				let mut err = error(-32022, "Unsupported protocol version");
				err["data"] = json!({"supported":supported(),"requested":version});
				return Err(err);
			}
		} else if method == "ping" {
			return Ok(json!({}));
		} else if *self != Self::Ready {
			return Err(invalid());
		}
		let mut result = match method {
			"server/discover" => json!({"supportedVersions":supported(), "capabilities":{"tools":{}}}),
			"tools/list" if params.get("cursor").is_none() => json!({"tools":server.tools()}),
			"tools/list" => return Err(invalid()),
			"tools/call" => {
				let name = params["name"].as_str().ok_or_else(invalid)?;
				let empty = json!({});
				let args = params.get("arguments").unwrap_or(&empty);
				if !args.is_object()
					|| params
						.as_object()
						.is_none_or(|p| p.keys().any(|s| !matches!(s.as_str(), "name" | "arguments" | "_meta")))
				{
					return Err(invalid());
				}
				let response = server.invoke(name, args).ok_or_else(invalid)?;
				let (failed, data) = match response {
					Ok(value) => (false, value),
					Err(hint) => (true, json!({"ok":false,"hint":hint})),
				};
				json!({
					"content":[{"type":"text","text":data.to_string()}],
					"structuredContent":data, "isError":failed,
				})
			}
			_ => return Err(error(-32601, "Método no disponible.")),
		};
		if modern {
			result["resultType"] = json!("complete");
			result["_meta"] = json!({"io.modelcontextprotocol/serverInfo":server.identity()});
		}
		Ok(result)
	}

	fn reply(&mut self, server: &mut dyn Service, request: &Value) -> Option<Value> {
		let id = request.get("id");
		let method = request["method"].as_str();
		if request["jsonrpc"] != "2.0"
			|| method.is_none()
			|| id.is_some_and(|v| !v.is_string() && !v.is_i64() && !v.is_u64())
		{
			return Some(failed(-32600, "Solicitud no válida."));
		}
		let method = method?;
		let Some(id) = id else {
			// Never execute a tool from a notification.
			if *self == Self::Waiting && method == "notifications/initialized" {
				*self = Self::Ready;
			}
			return None;
		};
		let empty = json!({});
		let params = request.get("params").unwrap_or(&empty);
		let reply = if params.is_object() {
			self.dispatch(server, method, params)
		} else {
			Err(invalid())
		};
		Some(match reply {
			Ok(result) => json!({"jsonrpc":"2.0", "id":id, "result":result}),
			Err(err) => json!({"jsonrpc":"2.0", "id":id, "error":err}),
		})
	}
}

fn failed(code: i32, message: &str) -> Value {
	json!({"jsonrpc":"2.0","id":null,"error":error(code, message)})
}

pub fn serve(server: &mut dyn Service) -> Result<()> {
	read_frames(server, &mut io::stdin().lock(), &mut io::stdout().lock())
}

fn read_frames(server: &mut dyn Service, input: &mut impl BufRead, out: &mut impl Write) -> Result<()> {
	let mut legacy = Legacy::default();
	let mut frame = Vec::new();
	loop {
		frame.clear();
		let read = input
			.by_ref()
			.take(MAX_FRAME as u64 + 1)
			.read_until(b'\n', &mut frame)?;
		if read == 0 {
			return Ok(());
		}
		let response = if read > MAX_FRAME {
			if !frame.ends_with(b"\n") {
				input.skip_until(b'\n')?;
			}
			Some(failed(-32600, "Solicitud demasiado grande."))
		} else if let Ok(request) = serde_json::from_slice::<Value>(&frame) {
			legacy.reply(server, &request)
		} else {
			Some(failed(-32700, "JSON no válido."))
		};
		if let Some(value) = response {
			writeln!(out, "{value}")?;
			out.flush()?;
		}
	}
}
