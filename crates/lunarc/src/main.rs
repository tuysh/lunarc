//! Project orchestration for the Linux launcher.

mod analyze;
mod cli;
mod doctor;
mod inputs;
mod luau;
mod manifest;
mod prompt;
mod rojo;
mod runner;
mod scaffold;
mod sourcemap;
mod studio;
mod why;

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Child, Command, ExitCode};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use inputs::Inputs;
use manifest::{Config, Language, Layout, Place};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

static INTERRUPTED: AtomicBool = AtomicBool::new(false);

fn main() -> ExitCode {
	match execute() {
		Ok(status) => ExitCode::from(status),
		Err(error) => {
			let _ = writeln!(io::stderr(), "Lunarc · {error}");
			ExitCode::from(2)
		}
	}
}

fn execute() -> Result<u8> {
	let mut args = env::args().skip(1);
	let action = args.next().ok_or("Falta el comando")?;
	let args: Vec<_> = args.collect();
	if matches!(action.as_str(), "version" | "--version" | "-V") {
		writeln!(io::stdout(), "lunarc {}", env!("CARGO_PKG_VERSION"))?;
		return Ok(0);
	}
	if matches!(
		action.as_str(),
		"new" | "init" | "mcp" | "tunnel" | "doctor" | "test" | "sourcemap" | "analyze" | "why"
	) {
		return cli::execute();
	}
	if action == "compile" && !args.is_empty() {
		return Err(format!("{action} no acepta más argumentos").into());
	}
	env::set_current_dir(manifest::ProjectDir::default().root()?)?;
	let config = Config::load()?;
	if action == "list" {
		return list(&config, &args);
	}
	run_project(&config, &action, &args)
}

fn compiler_path() -> PathBuf {
	env::var_os("LUNARC_BIN").map_or_else(|| PathBuf::from("sloptor"), PathBuf::from)
}

fn run_project(config: &Config, action: &str, args: &[String]) -> Result<u8> {
	ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::Relaxed))?;
	let mut inputs = Inputs::default();
	let native = config.project.language == Language::Luau;
	if native && matches!(action, "check" | "watch" | "compile") {
		return luau::check(config.project.source(), args, action == "watch");
	}
	let binary = compiler_path();
	if action == "check" {
		let mut check = inputs.check(config, &binary)?;
		check.args(args);
		return run(
			&mut [check],
			args.iter().any(|arg| matches!(arg.as_str(), "--watch" | "-w")),
		);
	}
	if action == "watch" {
		let mut watch = inputs.compiler(config, &binary)?;
		watch.arg("--watch").args(args);
		return run(&mut [watch], true);
	}
	if !matches!(action, "dev" | "build" | "compile" | "serve") {
		return Err(format!("Comando desconocido: {action}").into());
	}
	let serve = matches!(action, "dev" | "serve");
	let (places, port) = selection(config, args, serve)?;
	if serve && places.is_empty() {
		return Err("No hay mapas en [rojo]".into());
	}
	if serve {
		for place in &places {
			doctor::check_port(place, port.unwrap_or(place.port))?;
		}
	}
	let mut tasks = Vec::new();
	if action != "compile" {
		for place in &places {
			let port = serve.then_some(port.unwrap_or(place.port));
			tasks.push(inputs.rojo_task(config, place, port)?);
		}
	}
	if native {
		if action == "build" {
			let status = luau::check(config.project.source(), &[], false)?;
			if status != 0 {
				return Ok(status);
			}
		} else if action == "dev" {
			let mut watch = Command::new(env::current_exe()?);
			watch.args(["check", "--watch"]);
			tasks.insert(0, watch);
		}
	} else if action != "serve" {
		let mut compiler = inputs.compiler(config, &binary)?;
		let status = run(std::slice::from_mut(&mut compiler), false)?;
		if status != 0 || action == "compile" {
			return Ok(status);
		}
		if action == "dev" {
			compiler.args(["--watch", "--no-clear"]);
			tasks.insert(0, compiler);
		}
	}
	if serve {
		for place in &places {
			writeln!(
				io::stderr(),
				"Rojo · {} → 127.0.0.1:{}",
				place.alias,
				port.unwrap_or(place.port)
			)?;
		}
		writeln!(
			io::stderr(),
			"Conecta el plugin de Rojo en Studio. Ctrl+C detiene toda la sesión."
		)?;
	} else {
		for place in places {
			if let Some(parent) = place.output.parent() {
				fs::create_dir_all(parent)?;
			}
		}
	}
	if serve || config.parallel {
		return run(&mut tasks, serve);
	}
	for command in tasks {
		let status = run(&mut [command], false)?;
		if status != 0 {
			return Ok(status);
		}
	}
	Ok(0)
}

fn list(config: &Config, args: &[String]) -> Result<u8> {
	if args == ["--json"] {
		let places: Vec<_> = config
			.places
			.iter()
			.map(|place| {
				serde_json::json!({
					"alias": place.alias, "output": place.output,
					"address": "127.0.0.1", "port": place.port,
				})
			})
			.collect();
		writeln!(
			io::stdout(),
			"{}",
			serde_json::json!({"name": config.name(), "places": places})
		)?;
		return Ok(0);
	}
	if !args.is_empty() {
		return Err("Uso: lunarc list [PROYECTO] [--json]".into());
	}
	writeln!(io::stdout(), "{}", config.summary())?;
	for place in &config.places {
		let input = match &place.layout {
			Layout::File(path) => path.display().to_string(),
			Layout::Paths(paths) => format!("{} rutas en el TOML", paths.len()),
		};
		writeln!(
			io::stdout(),
			"  {} · {} → {} · 127.0.0.1:{}",
			place.alias,
			input,
			place.output.display(),
			place.port
		)?;
	}
	Ok(0)
}

fn selection<'a>(config: &'a Config, args: &[String], serve: bool) -> Result<(Vec<&'a Place>, Option<u16>)> {
	let (names, port) = if serve && args.len() >= 2 {
		let port = args[1].parse::<u16>().ok().filter(|n| *n > 0);
		if port.is_none() || args.len() != 2 {
			return Err("Usa un mapa y un puerto entre 1 y 65535, o ninguno para servir todos".into());
		}
		(&args[..1], port)
	} else {
		(args, None)
	};
	if names.is_empty() {
		return Ok((config.places.iter().collect(), port));
	}
	let mut selected = Vec::new();
	for (i, alias) in names.iter().enumerate() {
		if names[..i].contains(alias) {
			return Err(format!("Mapa repetido: {alias}").into());
		}
		selected.push(
			config
				.places
				.iter()
				.find(|p| &p.alias == alias)
				.ok_or_else(|| format!("Mapa desconocido: {alias}. Consulta lunarc list."))?,
		);
	}
	Ok((selected, port))
}

#[derive(Default)]
struct Processes(Vec<Child>);

impl Drop for Processes {
	fn drop(&mut self) {
		for child in &mut self.0 {
			let _ = child.kill();
			let _ = child.wait();
		}
	}
}

// Stop every sibling on startup failure, a failed build, or the end of a live session.
fn run(commands: &mut [Command], live: bool) -> Result<u8> {
	run_for(commands, live, None)
}

fn run_for(commands: &mut [Command], live: bool, timeout: Option<Duration>) -> Result<u8> {
	let start = std::time::Instant::now();
	let mut children = Processes::default();
	for command in commands {
		if INTERRUPTED.load(Ordering::Relaxed) {
			return Ok(130);
		}
		let child = command
			.spawn()
			.map_err(|err| format!("No se pudo iniciar {}: {err}", command.get_program().to_string_lossy()))?;
		children.0.push(child);
	}
	while !children.0.is_empty() {
		if INTERRUPTED.load(Ordering::Relaxed) {
			return Ok(130);
		}
		if timeout.is_some_and(|limit| start.elapsed() >= limit) {
			return Ok(124);
		}
		for i in (0..children.0.len()).rev() {
			if children.0[i].try_wait()?.is_some() {
				let status = children.0.swap_remove(i).wait()?;
				if live || !status.success() {
					return Ok(status.code().and_then(|code| u8::try_from(code).ok()).unwrap_or(1));
				}
			}
		}
		if !children.0.is_empty() {
			std::thread::sleep(Duration::from_millis(if live { 100 } else { 5 }));
		}
	}
	Ok(0)
}
