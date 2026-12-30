//! Finding the root folders of many files without repeating the search.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::Options;
use crate::node_path::node_relative;
use crate::relative_path::DEFAULT_ROOT_MARKER;
use crate::types::RootMarkerError;

/// A finder of files' root folders that remembers the root of each folder.
///
/// It gives the roots that [`Options::root_of`] does. A run's files share
/// most of their folders, so remembering what was found avoids looking for
/// the root marker in the same folders for every file. A marker added or
/// removed after a folder is searched isn't noticed.
#[derive(Debug)]
pub(crate) struct RootFinder<'a> {
    options: &'a Options,
    /// The root folder of each folder searched, or `None` if it has none.
    ///
    /// Folders are told apart by their text. As paths, two that differ only
    /// in the case of a Windows drive letter are equal, so one would be given
    /// a root spelled like the other's.
    roots: Mutex<HashMap<OsString, Option<PathBuf>>>,
}

impl<'a> RootFinder<'a> {
    /// Creates a finder of roots under the given settings.
    #[must_use]
    pub(crate) fn new(options: &'a Options) -> Self {
        Self {
            options,
            roots: Mutex::default(),
        }
    }

    /// Returns the root folder of `file`, which is a file and not a folder.
    ///
    /// # Errors
    ///
    /// Returns the errors [`Options::root_of`] returns.
    pub(crate) fn root_of(&self, file: &Path) -> Result<PathBuf, RootMarkerError> {
        let marker = self
            .options
            .root_marker
            .as_deref()
            .unwrap_or(DEFAULT_ROOT_MARKER);
        // Nothing with a plain name can be inside a file, so the search can
        // start from the file's folder. A marker that's a path, such as an
        // absolute one, can be found from the file itself, so it needs the
        // full search.
        let starts_in_folder =
            self.options.root.is_none() && file.is_absolute() && is_plain_name(marker);
        let Some(folder) = file.parent().filter(|_| starts_in_folder) else {
            return self.options.root_of(file);
        };
        self.closest_root(folder, marker)
            .ok_or_else(|| RootMarkerError::NotFound {
                marker: marker.to_owned(),
                from: file.to_path_buf(),
            })
    }

    /// Makes the path of a file relative to its root folder.
    ///
    /// A path that's already relative is returned as it is.
    ///
    /// # Errors
    ///
    /// Returns the errors [`Options::root_relative`] returns.
    pub(crate) fn root_relative(&self, file: &Path) -> Result<PathBuf, RootMarkerError> {
        if !file.is_absolute() {
            return Ok(file.to_path_buf());
        }
        let root = self.root_of(file)?;
        // Both paths are absolute, so the folder relative paths would be
        // resolved against is never used.
        Ok(node_relative(&root, &root, file))
    }

    /// Finds the closest folder at or above `folder` that contains `marker`.
    ///
    /// The search stops at the first folder whose root is known, and what it
    /// finds is remembered for every folder it went through.
    fn closest_root(&self, folder: &Path, marker: &str) -> Option<PathBuf> {
        let mut searched = Vec::new();
        let mut root = None;
        for candidate in folder.ancestors() {
            let known = self.lock_roots().get(candidate.as_os_str()).cloned();
            if let Some(known) = known {
                root = known;
                break;
            }
            searched.push(candidate.as_os_str().to_owned());
            if candidate.join(marker).exists() {
                root = Some(candidate.to_path_buf());
                break;
            }
        }
        self.lock_roots()
            .extend(searched.into_iter().map(|folder| (folder, root.clone())));
        root
    }

    /// Locks the known roots.
    ///
    /// The map is whole even if a thread panicked while it held the lock, so
    /// it's used all the same.
    fn lock_roots(&self) -> MutexGuard<'_, HashMap<OsString, Option<PathBuf>>> {
        self.roots.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Checks whether a root marker is just a name, rather than a path with folders in it.
fn is_plain_name(marker: &str) -> bool {
    let mut components = Path::new(marker).components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use tempfile::TempDir;

    use super::RootFinder;
    use crate::options::Options;
    use crate::types::RootMarkerError;

    const MARKER: &str = "checksync-test-marker";

    fn options() -> Options {
        Options::new(Vec::new()).with_root_marker(Some(MARKER.to_owned()))
    }

    /// Creates the folders `a/b/c`, with the root marker in each of `marked`.
    fn tree(marked: &[&str]) -> TempDir {
        let dir = TempDir::new().unwrap();
        fs::create_dir_all(dir.path().join("a/b/c")).unwrap();
        for folder in marked {
            fs::write(dir.path().join(folder).join(MARKER), "").unwrap();
        }
        dir
    }

    #[test]
    fn finds_the_closest_folder_with_the_marker() {
        // Arrange
        let dir = tree(&["a", "a/b"]);
        let options = options();
        let finder = RootFinder::new(&options);

        // Act
        let result = finder.root_of(&dir.path().join("a/b/c/file.js"));

        // Assert
        assert_eq!(result, Ok(dir.path().join("a/b")));
    }

    #[test]
    fn looks_for_the_default_marker_when_none_is_set() {
        // Arrange
        let dir = tree(&[]);
        fs::write(dir.path().join("a/package.json"), "").unwrap();
        let options = Options::new(Vec::new());
        let finder = RootFinder::new(&options);

        // Act
        let result = finder.root_of(&dir.path().join("a/b/file.js"));

        // Assert
        assert_eq!(result, Ok(dir.path().join("a")));
    }

    #[test]
    fn remembers_the_root_of_a_folder_it_searched() {
        // Arrange
        let dir = tree(&["a"]);
        let options = options();
        let finder = RootFinder::new(&options);
        finder.root_of(&dir.path().join("a/b/c/first.js")).unwrap();
        fs::remove_file(dir.path().join("a").join(MARKER)).unwrap();

        // Act
        let result = finder.root_of(&dir.path().join("a/b/second.js"));

        // Assert
        assert_eq!(result, Ok(dir.path().join("a")));
    }

    #[test]
    fn finds_a_closer_root_below_a_folder_it_searched() {
        // Arrange
        let dir = tree(&["a", "a/b/c"]);
        let options = options();
        let finder = RootFinder::new(&options);
        finder.root_of(&dir.path().join("a/b/first.js")).unwrap();

        // Act
        let result = finder.root_of(&dir.path().join("a/b/c/second.js"));

        // Assert
        assert_eq!(result, Ok(dir.path().join("a/b/c")));
    }

    #[test]
    fn names_each_file_whose_root_cannot_be_found() {
        // Arrange
        let dir = tree(&[]);
        let options = options();
        let finder = RootFinder::new(&options);
        finder
            .root_of(&dir.path().join("a/b/first.js"))
            .unwrap_err();
        let second = dir.path().join("a/b/second.js");

        // Act
        let result = finder.root_of(&second);

        // Assert
        assert_eq!(
            result,
            Err(RootMarkerError::NotFound {
                marker: MARKER.to_owned(),
                from: second,
            })
        );
    }

    #[test]
    fn uses_the_root_folder_the_settings_give() {
        // Arrange
        let dir = tree(&["a/b"]);
        let options = options().with_root(Some(dir.path().to_path_buf()));
        let finder = RootFinder::new(&options);

        // Act
        let result = finder.root_of(&dir.path().join("a/b/file.js"));

        // Assert
        assert_eq!(result, Ok(dir.path().to_path_buf()));
    }

    #[test]
    fn searches_from_the_file_itself_for_a_marker_that_is_a_path() {
        // Arrange
        let dir = tree(&["a"]);
        let marker = dir.path().join("a").join(MARKER);
        let options = options().with_root_marker(Some(marker.to_string_lossy().into_owned()));
        let file = dir.path().join("a/b/file.js");
        let expected = options.root_of(&file);

        // Act
        let result = RootFinder::new(&options).root_of(&file);

        // Assert
        assert_eq!(result, expected);
    }

    #[test]
    fn rejects_a_relative_path() {
        // Arrange
        let options = options();
        let finder = RootFinder::new(&options);

        // Act
        let result = finder.root_of(Path::new("a.js"));

        // Assert
        assert_eq!(
            result,
            Err(RootMarkerError::RelativeStart {
                from: PathBuf::from("a.js"),
            })
        );
    }

    #[test]
    fn makes_a_file_relative_to_its_root() {
        // Arrange
        let dir = tree(&["a"]);
        let options = options();
        let finder = RootFinder::new(&options);

        // Act
        let result = finder.root_relative(&dir.path().join("a/b/file.js"));

        // Assert
        assert_eq!(result, Ok(Path::new("b").join("file.js")));
    }

    #[test]
    fn keeps_a_path_that_is_already_relative() {
        // Arrange
        let options = options();
        let finder = RootFinder::new(&options);

        // Act
        let result = finder.root_relative(Path::new("a/b.js"));

        // Assert
        assert_eq!(result, Ok(PathBuf::from("a/b.js")));
    }

    #[test]
    fn fails_to_make_a_file_without_a_root_relative() {
        // Arrange
        let dir = tree(&[]);
        let file = dir.path().join("a/file.js");
        let options = options();
        let finder = RootFinder::new(&options);

        // Act
        let result = finder.root_relative(&file);

        // Assert
        assert_eq!(
            result,
            Err(RootMarkerError::NotFound {
                marker: MARKER.to_owned(),
                from: file,
            })
        );
    }
}
