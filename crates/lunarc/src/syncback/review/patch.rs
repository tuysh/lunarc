//! Produce one reviewable Git patch. Git only sees two private trees containing
//! the selected script pairs, with no repository, user attributes or diff drivers.

use std::env;
use std::fs;
use std::io::{self, Seek as _, Write as _};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;

use tempfile::Builder;

use super::{Change, State, model};
use crate::{INTERRUPTED, Result, run};

pub(super) fn emit(changes: &[Change], source: &Path) -> Result<u8> {
	if !changes.iter().any(|change| change.status == State::Ready) {
		writeln!(io::stderr(), "No hay scripts pendientes para el parche.")?;
		return Ok(0);
	}
	if env::temp_dir().canonicalize()?.starts_with(source.canonicalize()?) {
		return Err("Usa TMPDIR fuera de las fuentes para preparar el parche.".into());
	}
	let mut builder = Builder::new();
	builder.prefix("lunarc-review-");
	#[cfg(unix)]
	{
		use std::os::unix::fs::PermissionsExt as _;
		builder.permissions(fs::Permissions::from_mode(0o700));
	}
	let work = builder.tempdir()?;
	let root = work.path().canonicalize()?;
	for change in changes {
		let Some((before, after)) = &change.sources else {
			continue;
		};
		let path = change.file.as_ref().ok_or("Falta el destino del cambio.")?;
		for (side, bytes) in [("a", before), ("b", after)] {
			let file = root.join(side).join(path);
			fs::create_dir_all(file.parent().ok_or("Falta la carpeta del cambio.")?)?;
			fs::write(file, bytes)?;
		}
	}
	let mut output = tempfile::tempfile_in(&root)?;
	let mut git = Command::new("git");
	git.current_dir(&root)
		.env_clear()
		.env("PATH", env::var_os("PATH").unwrap_or_default())
		.env("HOME", &root)
		.env("GIT_CEILING_DIRECTORIES", root.parent().ok_or("Revisa TMPDIR.")?)
		.env("GIT_ATTR_NOSYSTEM", "1")
		.env("GIT_CONFIG_NOSYSTEM", "1")
		.args([
			"--no-pager",
			"diff",
			"--no-index",
			"--no-prefix",
			"--no-color",
			"--no-renames",
			"--no-ext-diff",
			"--no-textconv",
			"--full-index",
			"--",
			"a",
			"b",
		])
		.stdin(Stdio::null())
		.stdout(output.try_clone()?);
	// git diff --no-index returns 1 for different trees.
	let status = run(&mut [git], false).map_err(|e| format!("Instala Git para crear un parche. {e}"))?;
	if status == 130 || INTERRUPTED.load(Ordering::Relaxed) {
		return Ok(130);
	}
	if status != 1 || output.metadata()?.len() == 0 {
		return Err("Git no pudo crear el parche de los scripts.".into());
	}
	// A save during comparison invalidates the review. Never print a partial
	// patch or silently include the second edit in the proposed replacement.
	for change in changes {
		if let (Some(path), Some((before, _))) = (&change.file, &change.sources)
			&& (!model::safe_file(path) || fs::read(path)? != *before)
		{
			return Err(format!("Cambió {} durante la revisión. Repite la comparación.", path.display()).into());
		}
	}
	output.rewind()?;
	io::copy(&mut output, &mut io::stdout().lock())?;
	Ok(0)
}
