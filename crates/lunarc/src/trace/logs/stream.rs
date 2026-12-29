//! A bounded line decoder. In follow mode keep incomplete UTF-8 until newline,
//! then resolve a batch against the current sources instead of caching stale maps.

use std::collections::VecDeque;
use std::io::{self, Read as _, Write as _};

use super::output::{Event, Level, Parser, plain};
use super::{Config, Logs};
use crate::Result;
use crate::trace::locate;

pub(super) struct Stream<'a> {
	args: &'a Logs,
	config: Option<Config>,
	origin: &'static str,
	parser: Parser,
	line: Vec<u8>,
	skipping: bool,
	row: usize,
	oversized: usize,
	emitted: usize,
	pending: VecDeque<Event>,
	limited: bool,
	pub trimmed: bool,
}

impl<'a> Stream<'a> {
	pub fn new(args: &'a Logs, config: Option<Config>, origin: &'static str) -> Self {
		Self {
			args,
			config,
			origin,
			parser: Parser::default(),
			line: Vec::new(),
			skipping: false,
			row: 0,
			oversized: 0,
			emitted: 0,
			pending: VecDeque::new(),
			limited: false,
			trimmed: false,
		}
	}

	pub const fn skip_partial(&mut self, partial: bool) {
		self.skipping = partial;
	}

	pub fn reset(&mut self) {
		self.parser = Parser::default();
		self.line.clear();
		self.skipping = false;
	}

	fn live(&self) -> bool {
		self.args.follow || (self.args.jsonl && self.origin == "stdin")
	}

	fn accept(&mut self) {
		self.row += 1;
		if self.skipping {
			self.skipping = false;
			return;
		}
		let text = String::from_utf8_lossy(&self.line);
		let event = self.parser.parse(self.row, &text, self.args.messages);
		self.line.clear();
		if let Some(event) = event
			&& event.level >= self.args.level.unwrap_or(Level::Info)
			&& (!self.args.frames_only || event.frame.is_some())
		{
			if !self.live() && self.pending.len() == self.args.limit.unwrap_or(50) {
				self.pending.pop_front();
				self.limited = true;
			}
			self.pending.push_back(event);
		}
	}

	pub fn push(&mut self, block: &[u8]) -> Result<bool> {
		for fragment in block.split_inclusive(|&b| b == b'\n') {
			let data = fragment.strip_suffix(b"\n").unwrap_or(fragment);
			if !self.skipping {
				if self.line.len() + data.len() > 64 * 1024 {
					self.skipping = true;
					self.line.clear();
					self.oversized += 1;
					self.parser = Parser::default();
				} else {
					self.line.extend_from_slice(data);
				}
			}
			if fragment.ends_with(b"\n") {
				self.accept();
				if self.live() && self.args.limit == Some(self.emitted + self.pending.len()) {
					self.flush()?;
					return Ok(true);
				}
			}
		}
		if self.live() && !self.pending.is_empty() {
			self.flush()?;
		}
		Ok(false)
	}

	fn flush(&mut self) -> Result<()> {
		if let Some(config) = &self.config {
			let frames = self.pending.iter_mut().filter_map(|e| e.frame.as_mut());
			locate(config, frames, self.args.place.as_ref())?;
		}
		let mut out = io::stdout().lock();
		if self.args.json {
			let report = serde_json::json!({
				"kind":"logs", "ok":true, "source":self.origin, "mapping": self.config.is_some(),
				"lines":self.row, "trimmed":self.trimmed, "oversized":self.oversized,
				"limited":self.limited, "events":self.pending,
			});
			writeln!(out, "{report}")?;
		} else {
			for event in &self.pending {
				if self.args.jsonl {
					serde_json::to_writer(&mut out, event)?;
					writeln!(out)?;
				} else {
					display(&mut out, event, self.config.is_some())?;
				}
			}
		}
		out.flush()?;
		self.emitted += self.pending.len();
		self.pending.clear();
		Ok(())
	}

	pub fn finish(mut self) -> Result<u8> {
		if !self.line.is_empty() || self.skipping {
			self.accept();
		}
		self.flush()?;
		if !self.args.json && !self.args.jsonl && self.emitted == 0 {
			writeln!(
				io::stderr(),
				"Sin coincidencias. Prueba --tail 1000 o --messages si el registro es de confianza."
			)?;
		}
		Ok(0)
	}

	pub fn pipe(mut self) -> Result<u8> {
		let mut buf = vec![0; 64 * 1024];
		let mut stdin = io::stdin();
		loop {
			let n = stdin.read(&mut buf)?;
			if n == 0 {
				return self.finish();
			}
			if self.push(&buf[..n])? {
				return Ok(0);
			}
		}
	}
}

fn display(out: &mut impl io::Write, event: &Event, mapping: bool) -> io::Result<()> {
	if let Some(stamp) = &event.timestamp {
		write!(out, "{stamp}  ")?;
	}
	write!(out, "{}", event.level.label())?;
	if let Some(message) = &event.message {
		write!(out, " · {message}")?;
	} else if let Some(frame) = &event.frame {
		write!(out, " · {}:{}", plain(&frame.instance), frame.line)?;
	} else {
		write!(out, " · mensaje omitido")?;
	}
	writeln!(out)?;
	if let Some(frame) = &event.frame {
		if mapping && frame.matches.is_empty() {
			writeln!(out, "  Sin coincidencias locales.")?;
		}
		for item in &frame.matches {
			let location = item.source.as_ref().unwrap_or(&item.generated);
			write!(out, "  {} · {}", plain(&item.place), plain(&location.to_string()))?;
			if let Some(reason) = item.reason {
				write!(out, " · {}", reason.message())?;
			}
			writeln!(out)?;
		}
	}
	Ok(())
}
