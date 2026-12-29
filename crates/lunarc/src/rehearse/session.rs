use std::env;
use std::fs;
use std::io::{self, Write as _};
use std::net::{Ipv4Addr, TcpListener};
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process, kill_process_group};
use serde_json::{Value, json};
use tempfile::{Builder, NamedTempFile};

use crate::{INTERRUPTED, Result, rojo};

const BEFORE: &str = "return { projectName = 'revision_a' }";
const AFTER: &str = "return { projectName = 'revision_b' }";
const MODULE: &str = "demo/src/shared/config.luau";
const DEADLINE: Duration = Duration::from_secs(30);

struct Report {
	json: bool,
	steps: Vec<Value>,
}

impl Report {
	fn step<T>(&mut self, id: &str, label: &str, action: impl FnOnce() -> Result<T>) -> Result<T> {
		if !self.json {
			writeln!(io::stdout(), "Ensayo · {label}")?;
		}
		let start = Instant::now();
		let result = action();
		self.steps
			.push(json!({"id":id, "ok":result.is_ok(), "durationMs":start.elapsed().as_millis()}));
		result
	}
}

pub fn run(json: bool) -> Result<u8> {
	ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::Relaxed))?;
	if !json {
		writeln!(
			io::stdout(),
			"Solo en este equipo · Rojo real · MCP de Studio y SSH simulados"
		)?;
	}
	let mut report = Report {
		json,
		steps: Vec::new(),
	};
	let start = Instant::now();
	let result = rehearse(&mut report);
	let code = if INTERRUPTED.load(Ordering::Relaxed) {
		130
	} else {
		u8::from(result.is_err())
	};
	if json {
		let summary = json!({
			"ok":code == 0, "code":code, "version":env!("CARGO_PKG_VERSION"),
			"simulated":["studioMcp","ssh"], "durationMs":start.elapsed().as_millis(), "steps":report.steps
		});
		writeln!(io::stdout(), "{summary}")?;
	} else if let Err(err) = result {
		writeln!(io::stderr(), "Ensayo detenido · {err}")?;
	} else {
		writeln!(
			io::stdout(),
			"Ensayo completado · Se cerraron los dos servidores y se retiró el juego temporal."
		)?;
	}
	Ok(code)
}

// Each command gets its own group, including all children of dev. On timeout,
// error or interruption, stop the whole test group before removing its files.
struct Task {
	child: Child,
	log: NamedTempFile,
	disconnect: Option<PathBuf>,
}

impl Task {
	fn start(mut command: Command, dir: &Path) -> Result<Self> {
		let log = NamedTempFile::new_in(dir)?;
		let child = command
			.process_group(0)
			.current_dir(dir)
			.stdin(Stdio::null())
			.stdout(log.as_file().try_clone()?)
			.stderr(log.as_file().try_clone()?)
			.spawn()?;
		Ok(Self {
			child,
			log,
			disconnect: None,
		})
	}

	fn wait_until(&mut self, mut ready: impl FnMut(&Path) -> Result<bool>) -> Result<()> {
		within(|| {
			if self.child.try_wait()?.is_some() {
				return Err(
					"La sesión de ensayo terminó antes de tiempo. Revisa lunarc doctor y los permisos de TMPDIR."
						.into(),
				);
			}
			ready(self.log.path())
		})
	}

	fn finish(mut self, code: i32) -> Result<()> {
		within(|| {
			let Some(status) = self.child.try_wait()? else {
				return Ok(false);
			};
			if status.code() != Some(code) {
				return Err(
					format!("Resultado inesperado ({status}). Revisa lunarc setup --verify y lunarc doctor.").into(),
				);
			}
			Ok(true)
		})
	}
}

impl Drop for Task {
	fn drop(&mut self) {
		if matches!(self.child.try_wait(), Ok(Some(_))) {
			return;
		}
		// First let dev observe the simulated disconnect and reap its children.
		// A signal sent to the entire group at once would orphan those children.
		let pid = Pid::from_child(&self.child);
		for attempt in 0..50 {
			if attempt == 0
				&& let Some(file) = &self.disconnect
			{
				let _ = fs::write(file, b"");
			}
			if attempt == 12 || (attempt == 0 && self.disconnect.is_none()) {
				let _ = kill_process(pid, Signal::TERM);
			}
			if matches!(self.child.try_wait(), Ok(Some(_))) {
				return;
			}
			std::thread::sleep(Duration::from_millis(20));
		}
		let _ = kill_process_group(pid, Signal::KILL);
		let _ = self.child.wait();
	}
}

fn within(mut done: impl FnMut() -> Result<bool>) -> Result<()> {
	let start = Instant::now();
	while start.elapsed() < DEADLINE {
		if INTERRUPTED.load(Ordering::Relaxed) {
			return Err("Interrumpido.".into());
		}
		if done()? {
			return Ok(());
		}
		std::thread::sleep(Duration::from_millis(40));
	}
	Err("Se agotó el tiempo de esta etapa (30 s).".into())
}

struct Lab {
	dir: PathBuf,
	launcher: PathBuf,
	bin: PathBuf,
	ports: [u16; 2],
}

impl Lab {
	fn create(dir: PathBuf) -> Result<Self> {
		let launcher = env::var_os("LUNARC_LAUNCHER")
			.map(PathBuf::from)
			.ok_or("Usa el lanzador lunarc del repositorio.")?;
		let mut check = Command::new(&launcher);
		check
			.args(["setup", "--verify"])
			.env_clear()
			.env("PATH", "/usr/bin:/bin");
		Task::start(check, &dir)?.finish(0)?;
		let bin = dir.join("bin");
		fs::create_dir(&bin)?;
		for entry in ["rojo", "lune", "luau-lsp"] {
			symlink(
				launcher.with_file_name("target").join("lunarc/bin").join(entry),
				bin.join(entry),
			)?;
		}
		let transport = bin.join("ssh");
		fs::write(&transport, include_bytes!("transport.sh"))?;
		fs::set_permissions(transport, fs::Permissions::from_mode(0o700))?;
		Ok(Self {
			dir,
			launcher,
			bin,
			ports: ports()?,
		})
	}

	fn task(&self, args: &[&str]) -> Result<Task> {
		let mut command = Command::new(env::current_exe()?);
		// Never fall back to system ssh or read the developer's profile. join_paths
		// rejects a colon in TMPDIR before it could add another PATH component.
		command
			.args(args)
			.env_clear()
			.env("PATH", env::join_paths([&self.bin])?)
			.env("HOME", &self.dir)
			.env("TMPDIR", &self.dir)
			.env("XDG_CONFIG_HOME", self.dir.join("settings"))
			.env("LUNARC_LAUNCHER", &self.launcher)
			.env(
				"LUNARC_LUAU_TYPES",
				self.launcher
					.with_file_name("target")
					.join("lunarc/globalTypes.None.d.luau"),
			)
			.env("FIRST", self.ports[0].to_string())
			.env("SECOND", self.ports[1].to_string());
		if args.first() == Some(&"dev") {
			let mut task = Task::start(command, &self.dir.join("demo"))?;
			task.disconnect = Some(self.dir.join("disconnect"));
			return Ok(task);
		}
		Task::start(command, &self.dir)
	}

	fn delivered(&self, source: &str) -> Result<bool> {
		for (port, name) in self.ports.into_iter().zip(["Ensayo-lobby", "Ensayo-game"]) {
			if !rojo::contains(port, name, source)? {
				return Ok(false);
			}
		}
		Ok(true)
	}

	fn session(&self, report: &mut Report) -> Result<()> {
		report.step("project", "Crear dos mapas de Luau", || {
			self.task(&[
				"new",
				"demo",
				"--yes",
				"--language",
				"luau",
				"--name",
				"Ensayo",
				"--template",
				"multiplace",
				"--port",
				&self.ports[0].to_string(),
				"--mcp",
				"remote",
				"--host",
				"studio.invalid",
			])?
			.finish(0)
		})?;
		report.step("verify", "Comprobar tipos, pruebas y empaquetado", || {
			self.task(&["verify", "demo"])?.finish(0)
		})?;
		report.step("mcp", "Negociar MCP con el servidor simulado", || {
			self.task(&["mcp", "test", "demo", "--require-tool", "list_roblox_studios"])?
				.finish(0)
		})?;
		let file = self.dir.join(MODULE);
		let mut dev = report.step("rojo", "Consultar ambos árboles de Rojo", || {
			fs::write(&file, BEFORE)?;
			let mut dev = self.task(&["dev", "--safe-sync", "--tunnel"])?;
			dev.wait_until(|_| {
				if !self.dir.join("connected").is_file() {
					return Ok(false);
				}
				self.delivered(BEFORE)
			})?;
			Ok(dev)
		})?;
		report.step("hold", "Provocar un error y conservar la revisión anterior", || {
			fs::write(&file, "if then")?;
			dev.wait_until(|log| Ok(fs::read_to_string(log)?.contains("Rojo conserva la revisión")))?;
			if !self.delivered(BEFORE)? {
				return Err("Rojo perdió la revisión anterior.".into());
			}
			Ok(())
		})?;
		report.step(
			"recover",
			"Corregir el módulo y confirmar el cambio en ambos mapas",
			|| {
				fs::write(&file, AFTER)?;
				dev.wait_until(|_| self.delivered(AFTER))
			},
		)?;
		report.step(
			"disconnect",
			"Cortar el túnel simulado y comprobar los dos puertos",
			|| {
				fs::write(self.dir.join("disconnect"), b"")?;
				dev.finish(41)?;
				for port in self.ports {
					TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
				}
				Ok(())
			},
		)
	}
}

fn ports() -> Result<[u16; 2]> {
	for _ in 0..20 {
		let first = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
		let port = first.local_addr()?.port();
		if port < u16::MAX && TcpListener::bind((Ipv4Addr::LOCALHOST, port + 1)).is_ok() {
			return Ok([port, port + 1]);
		}
	}
	Err("Se necesitan dos puertos locales consecutivos libres.".into())
}

fn rehearse(report: &mut Report) -> Result<()> {
	let dir = report.step("isolate", "Preparar un directorio temporal privado", || {
		Ok(Builder::new()
			.prefix("lunarc-rehearsal-")
			.permissions(fs::Permissions::from_mode(0o700))
			.tempdir()?)
	})?;
	let result = report
		.step("tools", "Verificar las cinco descargas de Lunarc", || {
			Lab::create(dir.path().canonicalize()?)
		})
		.and_then(|lab| lab.session(report));
	report.step("cleanup", "Eliminar el proyecto temporal", || Ok(dir.close()?))?;
	result
}
