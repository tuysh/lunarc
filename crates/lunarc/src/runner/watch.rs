//! Coalesce saves while Lune is running. Do not watch the compiler's own output
//! unless another session is responsible for producing it (--no-compile).

use std::env;
use std::io::{self, Write as _};
use std::path::Path;

use serde_json::json;

use super::Tests;
use crate::Result;
use crate::edits::{Links, Listener};
use crate::manifest::{Config, FILE, Language};

fn listen(config: &Config, no_compile: bool) -> Result<Listener> {
	let cwd = env::current_dir()?;
	let ts = config.project.language == Language::Typescript;
	let code = if ts && no_compile {
		config.project.mount_root()
	} else {
		config.project.source()
	};
	let roots = [cwd.join("tests"), cwd.join(code)];
	let mut files = vec![cwd.join(FILE)];
	if ts && !no_compile {
		files.push(
			cwd.join(
				config
					.project
					.tsconfig
					.as_deref()
					.unwrap_or_else(|| Path::new("tsconfig.json")),
			),
		);
		files.push(
			cwd.join(
				config
					.compiler
					.rojo
					.as_deref()
					.unwrap_or_else(|| Path::new("default.project.json")),
			),
		);
	}
	Listener::open(&roots, files, Links::Reject)
}

impl Tests {
	pub(super) fn watch(&self, count: u32, first: Option<u32>) -> Result<u8> {
		let mut config = Config::load()?;
		let mut listener = listen(&config, self.no_compile)?;
		if !self.json {
			writeln!(io::stdout(), "Pruebas al guardar · Ctrl+C para terminar")?;
		}
		loop {
			let result = (|| -> Result<u8> {
				if listener.reload() {
					let next = Config::load()?;
					listener = listen(&next, self.no_compile)?;
					config = next;
				}
				let files = super::files(self.filter.as_deref())?;
				self.run_once(&config, &files, count, first)
			})();
			if let Err(err) = result {
				if self.json {
					let details = json!({"ok":false,"error":err.to_string(),"tests":[]});
					writeln!(io::stdout(), "{details}")?;
				} else {
					writeln!(io::stderr(), "Lunarc · {err}")?;
				}
			}
			if !listener.changed()? {
				return Ok(130);
			}
		}
	}
}
