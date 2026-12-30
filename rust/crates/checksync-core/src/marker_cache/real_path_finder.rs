//! Resolving the symlinks in many files' paths without repeating the work.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::real_path::{real_path, resolve_as_text};

/// A finder of files' real paths that remembers which folders have no symlinks.
///
/// It gives the paths that [`real_path`] does. That checks every name in a
/// path, and a run's files share most of their folders, so once a folder's path
/// is known to have no symlinks, only the names of its files are checked. A
/// folder replaced by a symlink after that isn't noticed.
#[derive(Debug, Default)]
pub(super) struct RealPathFinder {
    /// The folders whose paths have no symlinks in them.
    unlinked: Mutex<HashSet<PathBuf>>,
}

impl RealPathFinder {
    /// Returns a file's path with every symlink in it resolved.
    ///
    /// # Errors
    ///
    /// Returns the errors [`real_path`] returns.
    pub(super) fn real_path(&self, file: &Path) -> io::Result<PathBuf> {
        let path = resolve_as_text(file);
        let in_unlinked_folder = path
            .parent()
            .is_some_and(|folder| self.lock_unlinked().contains(folder));
        if in_unlinked_folder && !fs::symlink_metadata(&path)?.file_type().is_symlink() {
            return Ok(path);
        }
        let real = real_path(&path)?;
        if real == path
            && let Some(folder) = path.parent()
        {
            self.lock_unlinked().insert(folder.to_path_buf());
        }
        Ok(real)
    }

    /// Locks the folders known to have no symlinks.
    ///
    /// The set is whole even if a thread panicked while it held the lock, so
    /// it's used all the same.
    fn lock_unlinked(&self) -> MutexGuard<'_, HashSet<PathBuf>> {
        self.unlinked.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::RealPathFinder;
    use crate::marker_cache::real_path;

    #[test]
    fn keeps_the_path_of_a_file_with_no_links() {
        // Arrange
        let dir = TempDir::new().unwrap();
        let file = real_path(dir.path()).unwrap().join("a.js");
        fs::write(&file, "").unwrap();

        // Act
        let result = RealPathFinder::default().real_path(&file).unwrap();

        // Assert
        assert_eq!(result, file);
    }

    #[test]
    fn keeps_the_path_of_another_file_in_the_same_folder() {
        // Arrange
        let dir = TempDir::new().unwrap();
        let root = real_path(dir.path()).unwrap();
        fs::write(root.join("a.js"), "").unwrap();
        fs::write(root.join("b.js"), "").unwrap();
        let finder = RealPathFinder::default();
        finder.real_path(&root.join("a.js")).unwrap();

        // Act
        let result = finder.real_path(&root.join("b.js")).unwrap();

        // Assert
        assert_eq!(result, root.join("b.js"));
    }

    #[test]
    fn reports_a_missing_file_in_a_folder_it_checked_as_real_path_does() {
        // Arrange
        let dir = TempDir::new().unwrap();
        let root = real_path(dir.path()).unwrap();
        fs::write(root.join("a.js"), "").unwrap();
        let finder = RealPathFinder::default();
        finder.real_path(&root.join("a.js")).unwrap();
        let missing = root.join("missing.js");
        let expected = real_path(&missing).unwrap_err().to_string();

        // Act
        let result = finder.real_path(&missing).unwrap_err().to_string();

        // Assert
        assert_eq!(result, expected);
    }

    #[cfg(unix)]
    #[test]
    fn resolves_a_link_in_a_folder_it_checked() {
        // Arrange
        let dir = TempDir::new().unwrap();
        let root = real_path(dir.path()).unwrap();
        fs::write(root.join("a.js"), "").unwrap();
        std::os::unix::fs::symlink("a.js", root.join("link.js")).unwrap();
        let finder = RealPathFinder::default();
        finder.real_path(&root.join("a.js")).unwrap();

        // Act
        let result = finder.real_path(&root.join("link.js")).unwrap();

        // Assert
        assert_eq!(result, root.join("a.js"));
    }

    #[cfg(unix)]
    #[test]
    fn resolves_every_file_in_a_linked_folder() {
        // Arrange
        let dir = TempDir::new().unwrap();
        let root = real_path(dir.path()).unwrap();
        fs::create_dir(root.join("real")).unwrap();
        fs::write(root.join("real/a.js"), "").unwrap();
        fs::write(root.join("real/b.js"), "").unwrap();
        std::os::unix::fs::symlink("real", root.join("linked")).unwrap();
        let finder = RealPathFinder::default();
        finder.real_path(&root.join("linked/a.js")).unwrap();

        // Act
        let result = finder.real_path(&root.join("linked/b.js")).unwrap();

        // Assert
        assert_eq!(result, root.join("real/b.js"));
    }
}
