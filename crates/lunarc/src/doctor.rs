//! Non-invasive project and toolchain diagnostics. Never execute project scripts or connect to Studio.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};

use crate::manifest::{self, Config, Language, Layout, Place};
use crate::studio::profile::Profile;
use crate::studio::transport::find;
use crate::{Result, inputs};

#[derive(Debug, usage_rs::Args)]
pub struct Doctor {
	/// Sin carpeta ni lunarc.toml revisa solo el equipo.
	#[usage(arg, value_name = "PROYECTO")]
	project: Option<PathBuf>,
	#[usage(flatten)]
	output: Output,
	/// Devuelve un código de error también si hay avisos.
	#[usage(long)]
	strict: bool,
	/// Consulta el nombre y la versión de los servidores locales de Rojo.
	#[usage(long)]
	live: bool,
}

#[derive(Debug, usage_rs::Args)]
struct Output {
	/// Genera un informe legible desde un editor o CI.
	#[usage(long)]
	json: bool,
	/// Genera un resumen JSON sin nombres de proyectos, alias, rutas, puertos ni mensajes.
	#[usage(long)]
	share: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Status {
	Ok,
	Warning,
	Error,
}

#[derive(Serialize)]
struct Check {
	id: String,
	status: Status,
	message: String,
}

#[derive(Default)]
struct Report {
	checks: Vec<Check>,
	language: Option<&'static str>,
}

pub fn installation() -> serde_json::Value {
	json!({
		"portable": env::var_os("LUNARC_PORTABLE").is_some(),
		"luauDefault": env::var_os("LUNARC_LUAU_ONLY").is_some(),
		"typescriptTraces": cfg!(feature = "typescript-traces"),
	})
}

impl Doctor {
	pub fn run(self) -> Result<u8> {
		let mut report = Report::default();
		let mut native = env::var_os("LUNARC_LUAU_ONLY").is_some();
		let root = match self.project {
			Some(path) => Some(path),
			None => manifest::discover()?,
		};
		if let Some(root) = root {
			if let Err(err) = env::set_current_dir(&root) {
				report.add("project", Status::Error, format!("{}: {err}", root.display()));
			} else {
				native = report.project(self.live) == Language::Luau;
			}
		}
		if !native {
			report.program(
				"sloptor",
				env::var("LUNARC_BIN").as_deref().unwrap_or("sloptor"),
				true,
				"Para usar TypeScript ejecuta lunarc setup sin --luau-only desde el repositorio completo.",
			);
			report.program("node", "node", false, "Instala Node.js para usar npm y los benchmarks.");
			report.program("npm", "npm", false, "Instala npm si vas a usar lunarc new --install.");
		}
		report.program(
			"rojo",
			env::var("LUNARC_ROJO").as_deref().unwrap_or("rojo"),
			true,
			"Ejecuta lunarc setup.",
		);
		report.program(
			"lune",
			"lune",
			native,
			"Ejecuta lunarc setup para comprobar Luau y comparar lugares.",
		);
		if native {
			report.program(
				"luau-lsp",
				"luau-lsp",
				false,
				"Ejecuta lunarc setup para analizar tipos de Luau.",
			);
			if let Some(defs) = env::var_os("LUNARC_LUAU_TYPES")
				&& !Path::new(&defs).is_file()
			{
				report.add(
					"roblox.types",
					Status::Warning,
					"Faltan las definiciones de Roblox para Luau. Ejecuta lunarc setup.",
				);
			}
		}
		report.print(&self.output, self.strict)
	}
}

impl Report {
	fn add(&mut self, id: &str, status: Status, message: impl Into<String>) {
		self.checks.push(Check {
			id: id.to_owned(),
			status,
			message: message.into(),
		});
	}

	fn program(&mut self, id: &str, name: &str, required: bool, help: &str) {
		if let Some(path) = find(name) {
			self.add(id, Status::Ok, path.display().to_string());
		} else {
			let status = if required { Status::Error } else { Status::Warning };
			self.add(id, status, format!("No se puede ejecutar {name}. {help}"));
		}
	}

	fn project(&mut self, live: bool) -> Language {
		let mut language = Language::default();
		match Config::load() {
			Ok(config) => {
				language = config.project.language;
				self.language = Some(match language {
					Language::Luau => "luau",
					Language::Typescript => "typescript",
				});
				self.add("project", Status::Ok, config.summary());
				self.sources(&config, live);
				self.places(&config, live);
			}
			Err(_) if !Path::new(manifest::FILE).exists() => {
				let status = if Path::new("tsconfig.json").exists() {
					Status::Warning
				} else {
					Status::Error
				};
				self.add(
					"project",
					status,
					"Falta lunarc.toml. Usa lunarc init para importar el proyecto.",
				);
			}
			Err(err) => self.add("project", Status::Error, format!("Revisa lunarc.toml. {err}")),
		}
		if language == Language::Typescript {
			self.packages();
		}
		let result = Profile::load(Path::new(".")).and_then(|profile| {
			let enabled = !matches!(profile, Profile::None);
			for client in crate::studio::audit::inspect(&env::current_dir()?, enabled)? {
				if client.issue() {
					self.add("mcp.client", Status::Warning, client.message());
				}
			}
			if matches!(profile, Profile::None) {
				return Ok("Desactivado. Opcional con lunarc mcp setup.".to_owned());
			}
			profile.command()?;
			Ok(format!("{} · prueba la conexión con lunarc mcp test", profile.name()))
		});
		match result {
			Ok(message) => self.add("mcp", Status::Ok, message),
			Err(err) => self.add("mcp", Status::Warning, err.to_string()),
		}
		language
	}

	fn sources(&mut self, config: &Config, live: bool) {
		// Let TypeScript resolve custom rootDirs, extends and JSONC.
		let project = &config.project;
		if project.language == Language::Typescript
			&& project.source.is_none()
			&& (project.tsconfig.is_some() || Path::new("tsconfig.json").is_file())
		{
			let path = project
				.tsconfig
				.as_deref()
				.unwrap_or_else(|| Path::new("tsconfig.json"));
			self.add(
				"typescript",
				Status::Ok,
				format!("{}. Comprueba los tipos con lunarc check.", path.display()),
			);
		} else {
			let source = project.source();
			if source.is_dir() {
				self.add("source", Status::Ok, source.display().to_string());
			} else {
				self.add(
					"source",
					Status::Error,
					format!("Falta {}. Revisa project.source.", source.display()),
				);
			}
		}
		if project.language == Language::Luau {
			return;
		}
		for file in [".lunarc.tsconfig.json", ".lunarc-compiler.project.json"] {
			let path = Path::new(file);
			let Ok(meta) = path.symlink_metadata() else { continue };
			if live && meta.is_file() && inputs::compiler_locked(path) {
				self.add(
					"session",
					Status::Ok,
					format!("Sesión activa de compilación · {file} en uso."),
				);
				continue;
			}
			self.add(
				"session",
				Status::Warning,
				format!("Existe {file}. Comprueba si hay otra sesión de compilación antes de iniciar dev."),
			);
		}
	}

	fn places(&mut self, config: &Config, live: bool) {
		if config.places.is_empty() {
			self.add(
				"rojo.maps",
				Status::Warning,
				"Declara al menos un mapa en [rojo] para usar lunarc dev.",
			);
			return;
		}
		if let Err(err) = inputs::validate_trees(config) {
			self.add("rojo.tree", Status::Error, err.to_string());
		}
		for place in &config.places {
			if let Layout::Paths(paths) = &place.layout
				&& config.project.language == Language::Luau
			{
				for (mount, path) in paths {
					let file = config.project.source().join(path);
					if !file.exists() {
						self.add(
							&format!("rojo.{}.paths", place.alias),
							Status::Error,
							format!("Falta {} para {mount}.", file.display()),
						);
					}
				}
			}
			if let Layout::File(file) = &place.layout {
				let id = format!("rojo.{}.project", place.alias);
				match crate::rojo::read_project(file) {
					Ok(project) if project["tree"].is_object() => self.add(&id, Status::Ok, file.display().to_string()),
					Ok(_) => self.add(
						&id,
						Status::Error,
						format!("{} necesita una tabla tree.", file.display()),
					),
					Err(err) => self.add(&id, Status::Error, err.to_string()),
				}
			}
			if live {
				let id = format!("rojo.{}.server", place.alias);
				match crate::rojo::identify(config, place, place.port) {
					Ok(Some(server)) => self.add(
						&id,
						Status::Ok,
						format!(
							"Rojo {} · {:?} · 127.0.0.1:{}",
							server.server_version, server.project_name, place.port
						),
					),
					Ok(None) => self.add(
						&id,
						Status::Warning,
						format!(
							"Sin servicio en 127.0.0.1:{}. Inicia lunarc dev {}.",
							place.port, place.alias
						),
					),
					Err(e) => self.add(&id, Status::Error, e.to_string()),
				}
				continue;
			}
			let id = format!("rojo.{}.port", place.alias);
			match check_port(place, place.port) {
				Ok(()) => self.add(&id, Status::Ok, format!("127.0.0.1:{} disponible", place.port)),
				Err(err) => self.add(&id, Status::Warning, err.to_string()),
			}
		}
	}

	fn packages(&mut self) {
		let path = Path::new("package.json");
		if !path.exists() {
			self.add(
				"packages",
				Status::Warning,
				"No hay package.json. Comprueba los tipos de Roblox con lunarc check.",
			);
			return;
		}
		let package: Value = match fs::read(path)
			.map_err(|e| e.to_string())
			.and_then(|bytes| serde_json::from_slice(&bytes).map_err(|e| e.to_string()))
		{
			Ok(value) => value,
			Err(err) => {
				self.add("packages", Status::Error, format!("Revisa package.json. {err}"));
				return;
			}
		};
		let Some(dir) = env::current_dir().ok() else { return };
		let missing: Vec<_> = ["@rbxts/types", "@rbxts/compiler-types"]
			.into_iter()
			.filter(|name| {
				["dependencies", "devDependencies"]
					.iter()
					.any(|group| package[group].get(name).is_some())
			})
			.filter(|name| {
				!dir.ancestors()
					.any(|d| d.join("node_modules").join(name).join("package.json").is_file())
			})
			.collect();
		if missing.is_empty() {
			self.add(
				"packages",
				Status::Ok,
				"package.json · comprueba la resolución completa con lunarc check.",
			);
			return;
		}
		let install = ["pnpm-lock.yaml", "bun.lock", "bun.lockb", "yarn.lock"]
			.into_iter()
			.find(|name| dir.ancestors().any(|d| d.join(name).is_file()));
		let command = match install {
			Some("pnpm-lock.yaml") => "pnpm install",
			Some("bun.lock" | "bun.lockb") => "bun install",
			Some("yarn.lock") => "yarn install",
			_ => "npm install --ignore-scripts",
		};
		self.add(
			"packages",
			Status::Error,
			format!("Faltan {}. Ejecuta {command}.", missing.join(", ")),
		);
	}

	// Only the check kind and its status may leave the private report. Do not try
	// to scrub arbitrary text from tool locations, manifest errors or responses.
	fn summary(&self) -> Vec<Value> {
		let mut maps = std::collections::BTreeMap::new();
		self.checks
			.iter()
			.map(|check| {
				let id = match check.id.as_str() {
					id @ ("project" | "source" | "packages" | "session" | "typescript" | "node" | "npm" | "sloptor"
					| "mcp" | "mcp.client" | "lune" | "luau-lsp" | "roblox.types" | "rojo" | "rojo.tree"
					| "rojo.maps") => id.to_owned(),
					id => match id.strip_prefix("rojo.").and_then(|suffix| suffix.rsplit_once('.')) {
						Some((alias, kind @ ("paths" | "project" | "port" | "server"))) => {
							let next = maps.len() + 1;
							let number = maps.entry(alias).or_insert(next);
							format!("rojo.{number}.{kind}")
						}
						_ => "other".into(),
					},
				};
				json!({ "id": id, "status": check.status })
			})
			.collect()
	}

	fn print(&self, output: &Output, strict: bool) -> Result<u8> {
		let errors = self.checks.iter().filter(|c| c.status == Status::Error).count();
		let warnings = self.checks.iter().filter(|c| c.status == Status::Warning).count();
		let ok = errors == 0 && (!strict || warnings == 0);
		let mut out = io::stdout().lock();
		if output.share {
			let summary = json!({
				"version": env!("CARGO_PKG_VERSION"), "os": env::consts::OS, "arch": env::consts::ARCH,
				"language": self.language, "ok": ok, "errors": errors, "warnings": warnings, "checks": self.summary(),
			});
			writeln!(out, "{summary}")?;
		} else if output.json {
			writeln!(
				out,
				"{}",
				json!({
					"version": env!("CARGO_PKG_VERSION"), "ok": ok, "errors": errors, "warnings": warnings, "checks": self.checks,
					"installation":installation(),
				})
			)?;
		} else {
			writeln!(out, "Lunarc {} · Diagnóstico\n", env!("CARGO_PKG_VERSION"))?;
			for check in &self.checks {
				let status = match check.status {
					Status::Ok => "OK",
					Status::Warning => "AVISO",
					Status::Error => "ERROR",
				};
				writeln!(out, "  {status:5}  {} · {}", check.id, check.message)?;
			}
			let errors = crate::cli::count(errors as u64, "error", "errores");
			let warnings = crate::cli::count(warnings as u64, "aviso", "avisos");
			writeln!(out, "\n{errors} · {warnings}")?;
		}
		Ok(u8::from(!ok))
	}
}

pub fn check_port(place: &Place, port: u16) -> Result<()> {
	reserve(place, port, false).map(drop)
}

pub fn reserve(place: &Place, port: u16, auto: bool) -> Result<Option<TcpListener>> {
	match TcpListener::bind((Ipv4Addr::LOCALHOST, port)) {
		Ok(socket) => Ok(Some(socket)),
		Err(err) if auto && err.kind() == io::ErrorKind::AddrInUse => Ok(None),
		Err(err) => Err(format!(
			"{} · No se puede usar 127.0.0.1:{port} ({err}). Prueba lunarc dev {} OTRO_PUERTO.",
			place.alias, place.alias
		)
		.into()),
	}
}
