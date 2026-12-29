//! An isolated end-to-end check, including the actual launcher and Rojo servers.

#[cfg(unix)]
mod session;

#[derive(Debug, usage_rs::Args)]
pub struct Rehearse {
	/// Muestra las etapas sin rutas, puertos, nombres de máquina ni mensajes del proyecto.
	#[usage(long)]
	json: bool,
}

impl Rehearse {
	#[cfg(unix)]
	pub fn run(self) -> crate::Result<u8> {
		session::run(self.json)
	}

	#[cfg(not(unix))]
	pub fn run(self) -> crate::Result<u8> {
		let _ = self.json;
		Err("El ensayo de Lunarc se ejecuta en Linux.".into())
	}
}
