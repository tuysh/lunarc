//! Own all processes used by an interactive Rojo session.

use std::env;
use std::io::{self, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::process::Command;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::manifest::{Config, Language, Place, ProjectDir};
use crate::{
	INTERRUPTED, Inputs, Processes, Result, compiler_path, doctor, luau, package, rojo, run, selection, sourcemap,
	studio,
};

#[derive(Debug, usage_rs::Args)]
pub struct Dev {
	#[usage(flatten)]
	session: Session,
	/// Empaqueta los lugares seleccionados una vez antes de abrir Rojo.
	#[usage(long)]
	build: bool,
	#[usage(flatten)]
	protection: crate::safe_sync::Options,
	/// Empaqueta un mapa y abre Studio local cuando Rojo esté listo.
	#[usage(long)]
	open: bool,
	/// Aplicación local para --open. Por defecto se usa el proveedor local del perfil MCP.
	#[usage(long, value_enum, requires = "--open")]
	launcher: Option<studio::open::Launcher>,
}

#[derive(Debug, usage_rs::Args)]
pub struct Session {
	/// Alias del mapa en lunarc.toml. Sin alias, sirve todos los mapas.
	#[usage(arg, value_name = "MAPA", complete = crate::shell::places)]
	place: Option<String>,
	/// Puerto temporal para un mapa.
	#[usage(arg, value_name = "PUERTO", complete = crate::shell::after_dir)]
	port: Option<String>,
	/// Asigna un puerto local libre a cada mapa cuyo puerto ya esté ocupado.
	#[usage(long)]
	auto_port: bool,
	/// Sincroniza .lunarc/sourcemap.json para el editor. Elige un único mapa.
	#[usage(long)]
	sourcemap: bool,
	/// Inicia SSH cuando Rojo esté listo. Usa el perfil remoto o indica --host.
	#[usage(long)]
	tunnel: bool,
	#[usage(flatten)]
	target: studio::Target,
}

#[derive(Clone, Copy)]
enum Mode {
	Serve,
	Watch,
	Build,
	Open(Option<studio::open::Launcher>),
}

impl Dev {
	pub fn execute(self) -> Result<u8> {
		let mode = if self.open {
			Mode::Open(self.launcher)
		} else if self.build {
			Mode::Build
		} else {
			Mode::Watch
		};
		self.session.launch(mode, &self.protection)
	}
}

impl Session {
	pub fn serve(self) -> Result<u8> {
		self.launch(Mode::Serve, &crate::safe_sync::Options::default())
	}

	fn launch(self, mode: Mode, protection: &crate::safe_sync::Options) -> Result<u8> {
		if !self.tunnel && self.target.is_explicit() {
			return Err("Usa --tunnel junto con --host para iniciar SSH.".into());
		}
		if self.auto_port && self.port.is_some() {
			return Err("Elige un puerto explícito o --auto-port.".into());
		}
		let root = ProjectDir::default().root()?;
		env::set_current_dir(&root)?;
		ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::Relaxed))?;
		let config = Config::load()?;
		let args: Vec<_> = self.place.into_iter().chain(self.port).collect();
		let (places, port) = selection(&config, &args, true)?;
		if places.is_empty() {
			return Err("No hay mapas en [rojo].".into());
		}
		if self.sourcemap && places.len() != 1 {
			return Err("Selecciona un solo mapa para --sourcemap. Consulta lunarc list.".into());
		}
		let launch = if let Mode::Open(launcher) = mode {
			let [place] = places.as_slice() else {
				return Err("Selecciona un solo mapa para --open. Consulta lunarc list.".into());
			};
			Some(studio::open::plan(&root, place, launcher, false)?)
		} else {
			None
		};

		let (sockets, ports) = reserve(&places, port, self.auto_port)?;
		let tunnel = if self.tunnel {
			Some(self.target.profile(&root)?.tunnel(&ports)?)
		} else {
			None
		};

		let mut inputs = Inputs::default();
		let mut commands = Vec::new();
		let build = matches!(mode, Mode::Build | Mode::Open(_));
		let mut guard = protection
			.safe_sync
			.then(|| crate::safe_sync::Guard::new(&config, &places, self.sourcemap, protection))
			.transpose()?;
		if let Some(guard) = &mut guard {
			let status = guard.start(&ports, build, &mut commands)?;
			if status != 0 {
				return Ok(status);
			}
		} else {
			for (place, &local) in places.iter().zip(&ports) {
				commands.push(inputs.rojo_task(&config, place, crate::inputs::RojoTask::Serve(local))?);
			}
			if !matches!(mode, Mode::Serve) {
				let status = prepare(&config, &mut inputs, &mut commands, build)?;
				if status != 0 {
					return Ok(status);
				}
			}
			if build {
				let status = package(&config, &places, &mut inputs)?;
				if status != 0 {
					return Ok(status);
				}
			}
		}
		if build {
			for place in &places {
				writeln!(io::stderr(), "Abre en Studio · {}", root.join(&place.output).display())?;
			}
		}

		let mut children = Processes::default();
		let mut syntax =
			if !matches!(mode, Mode::Serve) && !protection.safe_sync && config.project.language == Language::Luau {
				Some(luau::Watch::start(config.project.source())?)
			} else {
				None
			};
		let watch = if self.sourcemap && !protection.safe_sync {
			Some(sourcemap::Watch::start(&config, places[0], &mut inputs, &mut children)?)
		} else {
			None
		};
		drop(sockets);
		for command in &mut commands {
			if INTERRUPTED.load(Ordering::Relaxed) {
				return Ok(130);
			}
			children.start(command)?;
		}
		let tick = || {
			if let Some(checks) = &mut syntax {
				checks.update()?;
			}
			if let Some(watch) = &watch {
				watch.update(true)?;
			}
			if let Some(guard) = &mut guard {
				guard.update()?;
			}
			Ok(())
		};
		supervise(&config, &places, &ports, &mut children, tick, tunnel, launch)
	}
}

fn reserve(places: &[&Place], port: Option<u16>, auto: bool) -> Result<(Vec<TcpListener>, Vec<u16>)> {
	// Reserve all preferred ports first. An ephemeral port must never displace
	// another map whose preferred port was available.
	let sockets: Vec<_> = places
		.iter()
		.map(|p| doctor::reserve(p, port.unwrap_or(p.port), auto))
		.collect::<Result<_>>()?;
	let sockets: Vec<_> = sockets
		.into_iter()
		.map(|sock| sock.map_or_else(|| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)), Ok))
		.collect::<io::Result<_>>()?;
	let ports: Vec<_> = sockets
		.iter()
		.map(|s| s.local_addr().map(|a| a.port()))
		.collect::<io::Result<_>>()?;
	Ok((sockets, ports))
}

// Reuse the settings and compiler for the initial build and the file watcher.
fn prepare(config: &Config, inputs: &mut Inputs, commands: &mut Vec<Command>, build: bool) -> Result<u8> {
	if config.project.language == Language::Luau {
		return if build {
			luau::check(config.project.source(), &[], false)
		} else {
			Ok(0)
		};
	}
	let mut compiler = inputs.compiler(config, &compiler_path())?;
	let status = run(std::slice::from_mut(&mut compiler), false)?;
	if status != 0 {
		return Ok(status);
	}
	compiler.args(["--watch", "--no-clear"]);
	commands.insert(0, compiler);
	Ok(0)
}

fn supervise(
	config: &Config,
	places: &[&Place],
	ports: &[u16],
	children: &mut Processes,
	mut tick: impl FnMut() -> Result<()>,
	mut tunnel: Option<Command>,
	mut launch: Option<Command>,
) -> Result<u8> {
	let start = Instant::now();
	let mut pending: Vec<_> = places.iter().copied().zip(ports.iter().copied()).collect();
	let mut ssh = Processes::default();
	loop {
		if let Some(code) = children.poll(true)? {
			return Ok(code);
		}
		if let Some(code) = ssh.poll(true)? {
			writeln!(io::stderr(), "Terminó el túnel SSH. Se detiene la sesión de Rojo.")?;
			return Ok(code);
		}
		tick()?;
		if !pending.is_empty() {
			for i in (0..pending.len()).rev() {
				let (place, port) = pending[i];
				if rojo::identify(config, place, port)?.is_some() {
					writeln!(io::stderr(), "Rojo · {} → 127.0.0.1:{port}", place.alias)?;
					pending.swap_remove(i);
				} else if start.elapsed() > Duration::from_secs(30) {
					return Err(format!("Rojo sigue sin responder para {} en 127.0.0.1:{port}.", place.alias).into());
				}
			}
			if pending.is_empty() {
				if let Some(command) = tunnel.as_mut() {
					writeln!(io::stderr(), "Abriendo el túnel SSH para Rojo en los mismos puertos…")?;
					ssh.start(command)?;
				}
				if let Some(command) = launch.as_mut() {
					studio::open::start(command)?;
				}
				writeln!(
					io::stderr(),
					"Conecta el plugin de Rojo en Studio. Ctrl+C detiene los procesos de desarrollo."
				)?;
			}
		}
		std::thread::sleep(Duration::from_millis(50));
	}
}
