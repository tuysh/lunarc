//! Single-purpose HTTPS client for the Assets API. The credential travels on a
//! pipe, never in argv, temporary files, the curl environment or error output.

use std::env;
use std::io::{Read as _, Write as _};
use std::process::{Command, Stdio};

use serde::Serialize;
use serde_json::Value;

use super::local::Snapshot;
use crate::Result;

pub(super) const KEY: &str = "ROBLOX_API_KEY";
const ROOT: &str = "https://apis.roblox.com/assets/v1";
const MAX_REPLY: u64 = 1024 * 1024;

pub(super) struct Api {
	key: String,
}

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "code", rename_all = "camelCase")]
pub(super) enum Failure {
	Unavailable,
	Transport,
	Http { status: u16 },
	InvalidReceipt,
	OperationFailed,
	Mismatch,
}

impl Failure {
	pub const fn hint(self) -> &'static str {
		match self {
			Self::Unavailable => "No se pudo iniciar curl. Comprueba la instalación.",
			Self::Transport => "Conexión interrumpida o respuesta demasiado grande.",
			Self::Http { status: 401 | 403 } => "Comprueba los permisos de la clave, el propietario y el destino.",
			Self::Http { status: 404 } => "Roblox no encontró el recurso o la operación.",
			Self::Http { status: 429 } => "Límite de solicitudes. Consulta las cuotas antes de continuar.",
			Self::Http { .. } => "Roblox no confirmó la solicitud. Consulta Creator Dashboard.",
			Self::InvalidReceipt => "Respuesta incompleta de Roblox. No se pudo verificar el resultado.",
			Self::OperationFailed => "Roblox notificó un fallo de la operación. Consulta Creator Dashboard.",
			Self::Mismatch => "El recurso, la operación o el modo no coincide con lo solicitado.",
		}
	}
}

type Response = std::result::Result<Value, Failure>;

impl Api {
	pub fn load() -> Result<Self> {
		let key = env::var(KEY)
			.ok()
			.filter(|s| !s.is_empty() && s.len() <= 4096 && s.bytes().all(|b| b.is_ascii_graphic()))
			.ok_or("Define ROBLOX_API_KEY en el entorno de este comando. No guardes la clave en el proyecto.")?;
		Ok(Self { key })
	}

	pub fn create(&self, metadata: &Value, file: &Snapshot) -> Response {
		self.send("POST", "assets", Some((metadata, file)), 120)
	}

	pub fn update(&self, id: u64, metadata: &Value, file: &Snapshot) -> Response {
		self.send("PATCH", &format!("assets/{id}"), Some((metadata, file)), 120)
	}

	pub fn query(&self, id: &str, timeout: u64) -> Response {
		// A receipt cannot redirect the credential or change the request path.
		let id = super::operation_id(id).map_err(|_| Failure::InvalidReceipt)?;
		self.send("GET", &format!("operations/{id}"), None, timeout.clamp(1, 30))
	}

	fn send(&self, method: &str, path: &str, upload: Option<(&Value, &Snapshot)>, timeout: u64) -> Response {
		let mut curl = Command::new("curl");
		// -q must come first. Do not read .curlrc, retry writes, or follow redirects.
		curl.args([
			"-q",
			"--silent",
			"--proto",
			"=https",
			"--max-redirs",
			"0",
			"--retry",
			"0",
			"--connect-timeout",
			"10",
			"--max-time",
			&timeout.to_string(),
			"--header",
			"@-",
			"--header",
			"Accept: application/json",
			"--write-out",
			"\n%{http_code}",
			"--request",
			method,
		])
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::null())
		.env_remove(KEY)
		.env_remove("SSLKEYLOGFILE");
		if let Some((request, file)) = upload {
			curl.current_dir(file.dir.path())
				.arg("--form-string")
				.arg(format!("request={request}"))
				.arg("--form")
				.arg(format!("fileContent=@{};type={}", file.name, file.content_type));
		}
		let mut child = curl
			.arg("--url")
			.arg(format!("{ROOT}/{path}"))
			.spawn()
			.map_err(|_| Failure::Unavailable)?;
		let mut reply = Vec::new();
		let read = (|| -> std::io::Result<()> {
			let mut input = child.stdin.take().ok_or_else(|| std::io::Error::other("stdin"))?;
			writeln!(input, "x-api-key: {}", self.key)?;
			drop(input);
			let output = child.stdout.take().ok_or_else(|| std::io::Error::other("stdout"))?;
			output.take(MAX_REPLY + 1).read_to_end(&mut reply)?;
			Ok(())
		})();
		if read.is_err() || reply.len() as u64 > MAX_REPLY {
			let _ = child.kill();
			let _ = child.wait();
			return Err(Failure::Transport);
		}
		if !child.wait().is_ok_and(|s| s.success()) {
			return Err(Failure::Transport);
		}
		let last = reply.iter().rposition(|&b| b == b'\n').ok_or(Failure::Transport)?;
		let status = std::str::from_utf8(&reply[last + 1..])
			.ok()
			.and_then(|s| s.parse::<u16>().ok())
			.filter(|n| (100..=599).contains(n))
			.ok_or(Failure::Transport)?;
		if !(200..300).contains(&status) {
			return Err(Failure::Http { status });
		}
		serde_json::from_slice(&reply[..last]).map_err(|_| Failure::InvalidReceipt)
	}
}
