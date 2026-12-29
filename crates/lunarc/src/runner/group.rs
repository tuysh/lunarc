//! Limit the lifetime of a test's subprocesses to its own Linux process group.

use std::os::unix::process::CommandExt as _;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rustix::io::Errno;
use rustix::process::{
	Pid, Signal, WaitId, WaitIdOptions, WaitOptions, child_subreaper, kill_process_group, set_child_subreaper, waitid,
	waitpgid,
};

use crate::{INTERRUPTED, Result};

// If Lune exits before its helpers we inherit them, instead of handing them
// to PID 1. Only enable this while executing an explicit test file.
struct Reaper(Option<Pid>);

impl Reaper {
	fn install() -> Result<Self> {
		let old = child_subreaper()?;
		set_child_subreaper(Some(Pid::INIT))?;
		Ok(Self(old))
	}
}

impl Drop for Reaper {
	fn drop(&mut self) {
		let _ = set_child_subreaper(self.0);
	}
}

fn poll(pid: Pid, limit: Option<Duration>, cancelled: &AtomicBool) -> Result<Option<u8>> {
	let start = Instant::now();
	// Keep the leader waitable until after group cleanup. Its PID cannot be
	// reused by a different group between the status check and the signal.
	let flags = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT | WaitIdOptions::NOHANG;
	loop {
		if INTERRUPTED.load(Ordering::Relaxed) || cancelled.load(Ordering::Relaxed) {
			return Ok(Some(130));
		}
		match waitid(WaitId::Pid(pid), flags) {
			Ok(Some(_)) => return Ok(None),
			Ok(None) | Err(Errno::INTR) => {}
			Err(error) => return Err(error.into()),
		}
		if limit.is_some_and(|t| start.elapsed() >= t) {
			return Ok(Some(124));
		}
		std::thread::sleep(Duration::from_millis(5));
	}
}

fn reap(group: Pid) -> Result<()> {
	let start = Instant::now();
	while start.elapsed() < Duration::from_secs(1) {
		match waitpgid(group, WaitOptions::NOHANG) {
			Err(Errno::CHILD) => return Ok(()),
			Ok(Some(_)) | Err(Errno::INTR) => {}
			Ok(None) => std::thread::sleep(Duration::from_millis(5)),
			Err(error) => return Err(error.into()),
		}
	}
	Err("No se pudo confirmar el cierre de los procesos auxiliares de la prueba.".into())
}

pub(super) fn run(mut command: Command, limit: Option<Duration>, cancelled: &AtomicBool) -> Result<u8> {
	if INTERRUPTED.load(Ordering::Relaxed) || cancelled.load(Ordering::Relaxed) {
		return Ok(130);
	}
	let _reaper = Reaper::install()?;
	let mut child = command
		.process_group(0)
		.spawn()
		.map_err(|e| format!("No se pudo iniciar Lune. Ejecuta lunarc setup. {e}"))?;
	let group = Pid::from_child(&child);
	let reason = poll(group, limit, cancelled);
	if kill_process_group(group, Signal::KILL).is_err() {
		let _ = child.kill();
	}
	let status = child.wait()?;
	reap(group)?;
	Ok(reason?.unwrap_or_else(|| status.code().and_then(|code| u8::try_from(code).ok()).unwrap_or(1)))
}
