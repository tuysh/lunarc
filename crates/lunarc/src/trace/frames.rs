//! Extract locations only. Drop console messages, usernames from cloned paths and unrelated lines.

use super::Frame;

fn number(text: &str) -> Option<(u32, &str)> {
	let end = text.bytes().take_while(u8::is_ascii_digit).count();
	let value = text[..end].parse().ok()?;
	(value > 0).then_some((value, &text[end..]))
}

fn location(text: &str) -> Option<(&str, u32, Option<u32>)> {
	// Script 'ServerScriptService.Main.main', Line 12 - function run
	if let Some((name, tail)) = [("Script '", "',"), ("Script ‘", "’,")]
		.iter()
		.find_map(|(open, end)| text.split_once(open)?.1.split_once(end))
	{
		let (prefix, digits) = tail.trim_start().split_once(char::is_whitespace)?;
		if matches!(prefix, "Line" | "Línea" | "línea" | "Linea" | "line") {
			return Some((name, number(digits.trim_start())?.0, None));
		}
	}
	let text = text.trim();
	let text = match text.split_once(char::is_whitespace) {
		Some((stamp, rest))
			if stamp.matches(':').count() == 2 && stamp.bytes().all(|c| c.is_ascii_digit() || b".:[]".contains(&c)) =>
		{
			rest.trim_start()
		}
		_ => text,
	};
	// ServerScriptService.Main.main:12: message, or a pasted game/Service/Name:12:3.
	let (name, tail) = match text.strip_prefix("[string \"") {
		Some(wrapped) => wrapped.split_once("\"]:")?,
		None => text.split_once(':')?,
	};
	let (line, rest) = number(tail)?;
	if !rest.is_empty() && !rest.starts_with([':', ' ', '\t']) {
		return None;
	}
	let column = rest.strip_prefix(':').and_then(number).map(|(n, _)| n);
	Some((name, line, column))
}

fn from_player(path: &str, separator: char) -> Option<String> {
	let mut parts = path.splitn(4, separator);
	if parts.next()? != "Players" || parts.next()?.is_empty() {
		return None;
	}
	let starter = match parts.next()? {
		"PlayerScripts" => "StarterPlayer.StarterPlayerScripts",
		"PlayerGui" => "StarterGui",
		"Backpack" => "StarterPack",
		_ => return None,
	};
	let base = if separator == '/' {
		starter.replace('.', "/")
	} else {
		starter.into()
	};
	Some(format!("{base}{separator}{}", parts.next()?))
}

pub(super) fn parse(row: usize, text: &str) -> Option<Frame> {
	let (name, line, column) = location(text)?;
	let name = name
		.strip_prefix("game.")
		.or_else(|| name.strip_prefix("game/"))
		.unwrap_or(name);
	let (service, rest) = name.split_once(['.', '/'])?;
	if rest.is_empty() || service.is_empty() || !service.chars().all(|c| c.is_alphanumeric() || c == '_') {
		return None;
	}
	let starter = from_player(name, '.').or_else(|| from_player(name, '/'));
	Some(Frame {
		row,
		line,
		column,
		from_player: starter.is_some(),
		instance: starter.unwrap_or_else(|| name.to_owned()),
		matches: Vec::new(),
	})
}

#[cfg(test)]
mod tests {
	use super::parse;

	#[test]
	fn studio_formats_and_clone_origins() {
		let cases = [
			(
				"09:31:44.090  Script 'game.Workspace.Isla.1', Line 15 - Studio",
				"Workspace.Isla.1",
				15,
			),
			("Script 'game/StarterGui/Vista', Línea 8", "StarterGui/Vista", 8),
			(
				"Info: Script ‘ServerScriptService.Reloj’, Line 12",
				"ServerScriptService.Reloj",
				12,
			),
			(
				r#"[string "ReplicatedStorage.Shared.Uno"]:42: falló"#,
				"ReplicatedStorage.Shared.Uno",
				42,
			),
			(
				"Script 'Workspace.Puente', Line 5 - function 'abrir', interno",
				"Workspace.Puente",
				5,
			),
			(
				"13:01:01.234  ReplicatedStorage.Shared.g:2: error",
				"ReplicatedStorage.Shared.g",
				2,
			),
			(
				"Players.P.PlayerScripts.Main.main:12",
				"StarterPlayer.StarterPlayerScripts.Main.main",
				12,
			),
			("game/Players/P/PlayerGui/UI/Shop:8", "StarterGui/UI/Shop", 8),
			("Players.P.Backpack.sword.handle:1", "StarterPack.sword.handle", 1),
		];
		for (text, name, line) in cases {
			let frame = parse(1, text).unwrap();
			assert_eq!(frame.instance, name);
			assert_eq!(frame.line, line);
		}
		for text in [
			"12:15:55.006  Stack Begin",
			"Server:2",
			"game.Service.Module:0",
			"invalid",
		] {
			assert!(parse(1, text).is_none());
		}
	}
}
