//! The folders the server writes to itself: the data directory, where the
//! database and the instance key live, and the artwork, transcode cache and
//! canvas folders.
//!
//! A library root must not hold one of them. A root of `/` — the whole file
//! system — holds them all, and then every write the server makes is a change
//! inside a library: the watcher answers the database's own journal with a
//! scan, the scan writes to the database, and the server spins a core on
//! nothing while its writer gate starves every other request. Creating or
//! moving a library refuses such a root, and for one already registered the
//! walk leaves those folders out and the watcher ignores what happens in them.
//!
//! A root *inside* one of them is left alone: nothing the server writes lands
//! under it, and the test suite keeps its music in the data directory.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

#[cfg(test)]
mod tests;

/// The server's own folders, resolved as [`OwnDirs::new`] says.
#[derive(Clone, Debug, Default)]
pub struct OwnDirs(Arc<[PathBuf]>);

impl OwnDirs {
    /// Resolves `dirs` once, so a comparison with a canonical root is a
    /// comparison of components. A folder that does not exist yet is still
    /// where the server will write: its deepest existing ancestor is resolved
    /// and the rest appended, so a data directory reached through a link
    /// names its cache as a root will once the cache is made.
    pub fn new(dirs: impl IntoIterator<Item = PathBuf>) -> Self {
        let mut dirs: Vec<PathBuf> = dirs.into_iter().map(resolve).collect();
        dirs.sort();
        dirs.dedup();
        Self(dirs.into())
    }

    /// The folders a running server writes to, from its configuration.
    /// Every one is a place a scan could find audio the server made or keeps:
    /// transcodes, downloaded episodes.
    pub fn from_config(config: &crate::Config) -> Self {
        let parent = |path: &Path| path.parent().map(Path::to_path_buf);
        Self::new(
            [
                Some(config.data_dir.clone()),
                parent(&config.database_path),
                parent(&config.instance_key_path),
                Some(config.artwork_dir.clone()),
                Some(config.transcode_cache_dir.clone()),
                Some(config.canvas_dir.clone()),
                Some(config.podcasts.dir.clone()),
            ]
            .into_iter()
            .flatten()
            .filter(|dir| !dir.as_os_str().is_empty()),
        )
    }

    /// The first of the server's folders that a library at `root`, a
    /// canonical path, would hold: the folder itself or one of its ancestors.
    pub fn held_by(&self, root: &Path) -> Option<&Path> {
        self.0
            .iter()
            .find(|dir| dir.starts_with(root))
            .map(PathBuf::as_path)
    }

    /// Whether `path`, a canonical path, is one of the server's folders.
    pub fn is_own(&self, path: &Path) -> bool {
        self.0.iter().any(|dir| dir == path)
    }

    /// Whether a change at `path`, in the library at `root`, is the server's
    /// own write: `path` lies in one of its folders, and that folder lies
    /// under the root.
    pub fn shadows(&self, root: &Path, path: &Path) -> bool {
        self.0
            .iter()
            .any(|dir| dir.starts_with(root) && path.starts_with(dir))
    }
}

/// `dir` canonical when it exists; otherwise its deepest existing ancestor
/// canonical, with the components below it appended as written.
fn resolve(dir: PathBuf) -> PathBuf {
    let absolute = std::path::absolute(&dir).unwrap_or(dir);
    let mut missing = Vec::new();
    let mut existing = absolute.as_path();
    loop {
        if let Ok(canonical) = std::fs::canonicalize(existing) {
            return missing
                .iter()
                .rev()
                .fold(canonical, |path, part| path.join(part));
        }
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                missing.push(name.to_os_string());
                existing = parent;
            }
            _ => return absolute,
        }
    }
}
