//! Shared launcher roots. Do not scan Wine prefixes, runtime or session data.

use std::env;
use std::path::PathBuf;

use super::profile::{home, xdg};
use crate::Result;

pub const VINEGAR: &str = "org.vinegarhq.Vinegar";
pub const TUXBLOX: &str = "net.tuxblox.TuxBlox";

pub fn vinegar() -> Result<[(bool, PathBuf); 2]> {
	Ok([
		(false, xdg("XDG_DATA_HOME", ".local/share")?.join("vinegar")),
		(true, home()?.join(".var/app").join(VINEGAR).join("data/vinegar")),
	])
}

pub fn tuxblox() -> Result<Vec<(bool, PathBuf)>> {
	if let Some(root) = env::var_os("TUXBLOX_ROOT").filter(|s| !s.is_empty()) {
		let root = PathBuf::from(root);
		if !root.is_absolute() {
			return Err("TUXBLOX_ROOT debe ser una ruta absoluta.".into());
		}
		return Ok(vec![(false, root)]);
	}
	let home = home()?;
	let mut candidates = vec![
		(false, home.join(".tuxblox")),
		(false, xdg("XDG_DATA_HOME", ".local/share")?.join("tuxblox")),
	];
	let appimage = home.join(".local/share/tuxblox");
	if candidates[1].1 != appimage {
		candidates.push((false, appimage));
	}
	candidates.push((true, home.join(".var/app").join(TUXBLOX).join("data/tuxblox")));
	Ok(candidates)
}
