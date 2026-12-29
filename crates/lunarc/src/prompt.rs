//! Line-based questions work in an editor terminal, over SSH and with redirected input.

use std::io::{self, IsTerminal, Write};

use crate::Result;

#[derive(Debug, Default, usage_rs::Args)]
pub struct Interaction {
	/// Usa los valores predeterminados sin preguntar.
	#[usage(long, short = 'y', alias = "non-interactive", conflicts = "--interactive")]
	yes: bool,
	/// Pregunta también al leer respuestas desde una tubería.
	#[usage(long, short = 'i')]
	interactive: bool,
}

impl Interaction {
	pub fn enabled(&self) -> bool {
		!self.yes && (self.interactive || io::stdin().is_terminal())
	}
}

pub fn ask(question: &str, default: Option<&str>) -> Result<String> {
	read(question, default, false)
}

/// EOF from a script written for an older wizard must not opt into new files.
pub fn optional(question: &str) -> Result<String> {
	read(question, Some("no"), true)
}

fn read(question: &str, default: Option<&str>, optional: bool) -> Result<String> {
	let mut err = io::stderr().lock();
	loop {
		write!(err, "  {question}")?;
		if let Some(value) = default {
			write!(err, " [{value}]")?;
		}
		write!(err, " › ")?;
		err.flush()?;
		let mut line = String::new();
		if io::stdin().read_line(&mut line)? == 0 {
			if optional {
				writeln!(err)?;
				return Ok(String::from("no"));
			}
			return Err("Entrada interrumpida. Usa --yes para aceptar los valores predeterminados.".into());
		}
		let answer = line.trim();
		if answer.is_empty() {
			if let Some(value) = default {
				return Ok(value.to_owned());
			}
			writeln!(err, "  Escribe un valor para continuar.")?;
		} else {
			return Ok(answer.to_owned());
		}
	}
}

/// Accept a key or the displayed number. The first option is the default.
pub fn select<'a>(question: &str, options: &[(&'a str, &str)]) -> Result<&'a str> {
	let mut err = io::stderr().lock();
	writeln!(err, "\n  {question}")?;
	for (index, (key, label)) in options.iter().enumerate() {
		writeln!(err, "    {}. {label} ({key})", index + 1)?;
	}
	drop(err);
	loop {
		let answer = ask("Opción", Some("1"))?;
		for (index, (key, _)) in options.iter().enumerate() {
			if answer == (index + 1).to_string() || answer.eq_ignore_ascii_case(key) {
				return Ok(key);
			}
		}
		writeln!(io::stderr(), "  Elige una opción entre 1 y {}.", options.len())?;
	}
}

pub fn confirm(question: &str, default: bool) -> Result<bool> {
	confirmation(question, default, false)
}

/// Additional questions at the end of the wizard must not force an opt-in
/// or break a pipe which stopped after the answers for an older version.
pub fn optional_confirm(question: &str) -> Result<bool> {
	confirmation(question, false, true)
}

fn confirmation(question: &str, default: bool, optional: bool) -> Result<bool> {
	loop {
		let answer = read(question, Some(if default { "S/n" } else { "s/N" }), optional)?;
		match answer.to_lowercase().as_str() {
			"s" | "si" | "sí" | "y" | "yes" => return Ok(true),
			"n" | "no" => return Ok(false),
			"s/n" => return Ok(default),
			_ => writeln!(io::stderr(), "  Responde sí o no.")?,
		}
	}
}

/// Existing scripts can still answer yes, decline, or end before this last optional question.
pub fn opt_in<T>(question: &str, yes: T, choice: impl Fn(&str) -> Option<T>) -> Result<Option<T>> {
	loop {
		let answer = read(question, Some("s/N"), true)?;
		match answer.to_lowercase().as_str() {
			"s" | "si" | "sí" | "y" | "yes" => return Ok(Some(yes)),
			"n" | "no" | "s/n" => return Ok(None),
			other => {
				if let Some(selected) = choice(other) {
					return Ok(Some(selected));
				}
				writeln!(io::stderr(), "  Responde sí, no o el nombre de un grupo.")?;
			}
		}
	}
}
