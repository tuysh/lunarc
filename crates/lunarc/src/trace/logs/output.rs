//! Recognise Studio Output, keeping stack severity separate for each `FLog` thread.

use std::collections::HashMap;

use serde::Serialize;

use super::super::{Frame, frames};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, usage_rs::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub(super) enum Level {
	Info,
	Warning,
	Error,
}

impl Level {
	pub const fn label(self) -> &'static str {
		match self {
			Self::Info => "Info",
			Self::Warning => "Aviso",
			Self::Error => "Error",
		}
	}
}

#[derive(Serialize)]
pub(super) struct Event {
	pub level: Level,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub timestamp: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub message: Option<String>,
	#[serde(flatten)]
	pub frame: Option<Frame>,
}

// Never print terminal control sequences or unbounded lines from logs.
pub(super) fn plain(text: &str) -> String {
	let mut chars = text
		.chars()
		.filter(|&c| !c.is_control() && !matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'));
	let mut out: String = chars.by_ref().take(1024).collect();
	if chars.next().is_some() {
		out.push('…');
	}
	out
}

#[derive(Default)]
pub(super) struct Parser {
	threads: HashMap<String, (Level, bool)>,
}

struct Entry<'a> {
	stamp: Option<&'a str>,
	output: bool,
	thread: &'a str,
	level: Level,
	body: &'a str,
}

fn timestamp(s: &str) -> bool {
	(8..=32).contains(&s.len())
		&& s.matches(':').count() == 2
		&& s.bytes().all(|b| b.is_ascii_digit() || b".-:TZ+".contains(&b))
}

fn entry(line: &str) -> Option<Entry<'_>> {
	let line = line.trim_start_matches('\u{feff}').trim();
	let mut stamp = None;
	let mut thread = "";
	let mut level = Level::Info;
	let mut body = line;
	let mut output = false;
	if let Some((prefix, rest)) = line.split_once("[FLog::") {
		let (channel, tail) = rest.split_once(']')?;
		level = match channel {
			"Error" => Level::Error,
			"Warning" => Level::Warning,
			"Output" => Level::Info,
			_ => return None,
		};
		output = true;
		body = tail.trim_start();
		let mut columns = prefix.trim().split(',');
		stamp = columns.next().filter(|s| timestamp(s));
		if let Some(id) = columns.nth(1)
			&& id.len() <= 16
			&& id.bytes().all(|b| b.is_ascii_hexdigit())
		{
			thread = id;
		}
	} else if let Some((time, rest)) = line.split_once(char::is_whitespace)
		&& timestamp(time)
	{
		stamp = Some(time);
		body = rest.trim_start();
	}
	for (label, severity) in [
		("Info:", Level::Info),
		("Warning:", Level::Warning),
		("Error:", Level::Error),
	] {
		if let Some(text) = body.strip_prefix(label) {
			output = true;
			level = level.max(severity);
			body = text.trim_start();
			break;
		}
	}
	if body.is_empty() {
		return None;
	}
	Some(Entry {
		stamp,
		output,
		thread,
		level,
		body,
	})
}

impl Parser {
	pub fn parse(&mut self, row: usize, text: &str, messages: bool) -> Option<Event> {
		let Entry {
			stamp,
			output,
			thread,
			mut level,
			body,
		} = entry(text)?;
		if body == "Stack End" {
			self.threads.remove(thread);
			return None;
		}
		if body == "Stack Begin" {
			if let Some((_, active)) = self.threads.get_mut(thread) {
				*active = true;
			}
			return None;
		}
		let mut frame = frames::parse(row, body);
		if let Some(item) = &mut frame {
			if item.instance.len() > 1024 || item.instance.chars().any(char::is_control) {
				return None;
			}
			// Clone paths are translated to Starter*. Do not reveal other players' names.
			if let Some(path) = item
				.instance
				.strip_prefix("Players.")
				.or_else(|| item.instance.strip_prefix("Players/"))
			{
				let rest = path.find(['.', '/']).map_or("", |i| &path[i..]);
				item.instance = format!("Players.<player>{rest}");
			}
			if level == Level::Info
				&& let Some((severity, true)) = self.threads.get(thread)
			{
				level = *severity;
			}
		} else if level == Level::Info {
			self.threads.remove(thread);
			if !messages || (!output && stamp.is_none()) {
				return None;
			}
		}
		if level != Level::Info {
			if self.threads.len() >= 128 {
				self.threads.clear();
			}
			if !matches!(self.threads.get(thread), Some((_, true))) || frame.is_none() {
				self.threads.insert(thread.to_owned(), (level, false));
			}
		}
		Some(Event {
			level,
			timestamp: stamp.map(str::to_owned),
			message: messages.then(|| plain(body)),
			frame,
		})
	}
}
