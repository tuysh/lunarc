//! One immutable set of bound source files per watch session. Only the first load's loader
//! regions survive between builds. Edits, type checkers and program state remain per-build.

use std::collections::HashMap;
use std::sync::OnceLock;

use rotor_tsrs::P;
use rotor_tsrs::ast::{SourceFile, SourceFileParseOptions};
use rotor_tsrs::compiler::Program;
use rotor_tsrs::project::{LoaderRegions, SourceFileCache};
use rotor_tsrs::vfs::FS;

/// Bound sources from the first watch build and the regions that own them.
#[derive(Default)]
pub struct WatchCache {
	files: OnceLock<HashMap<SourceFileParseOptions, P<SourceFile>>>,
	regions: LoaderRegions,
}

impl WatchCache {
	/// Called on the base program after binding, before overlays or transformations.
	pub(crate) fn remember(&self, program: &Program) {
		self.files.get_or_init(|| {
			program
				.source_files()
				.iter()
				.map(|&file| (file.parse_options().clone(), file))
				.collect()
		});
	}
}

impl SourceFileCache for WatchCache {
	fn lookup(&self, opts: &SourceFileParseOptions, fs: &dyn FS) -> Option<P<SourceFile>> {
		let file = *self.files.get()?.get(opts)?;
		// Read through the current host, including synthetic inputs and config sanitization.
		// Do not trust event coverage, size or mtime to prove the text is unchanged.
		(fs.read_file(&opts.file_name)? == file.text()).then_some(file)
	}

	fn loader_regions(&self) -> Option<LoaderRegions> {
		// The cache owns the first load's parse and binder allocations, just as the shared
		// solution cache does. Never append new generations of edited files to those regions.
		Some(if self.files.get().is_none() {
			self.regions.clone()
		} else {
			LoaderRegions::new()
		})
	}
}
