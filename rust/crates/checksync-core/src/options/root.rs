//! Finding the root folder of sync-tag paths under a run's settings.

use std::path::{Path, PathBuf};

use super::Options;
use crate::node_path::node_relative;
use crate::relative_path::{DEFAULT_ROOT_MARKER, closesdir, root_relative_path};
use crate::types::RootMarkerError;

impl Options {
    /// Returns the root folder of the absolute path `path`.
    ///
    /// That's the root folder these settings give, or else the closest
    /// folder at or above `path` with the root marker (see [`closesdir`]).
    ///
    /// # Errors
    ///
    /// Returns [`RootMarkerError::OutsideRoot`] when a root folder is given
    /// and `path` isn't inside it, [`RootMarkerError::RelativeStart`] when
    /// `path` is relative, and [`RootMarkerError::NotFound`] when no folder
    /// above `path` has the root marker.
    pub(crate) fn root_of(&self, path: &Path) -> Result<PathBuf, RootMarkerError> {
        let Some(root) = &self.root else {
            let marker = self.root_marker.as_deref().unwrap_or(DEFAULT_ROOT_MARKER);
            return closesdir(path, marker);
        };
        if !path.is_absolute() {
            return Err(RootMarkerError::RelativeStart {
                from: path.to_path_buf(),
            });
        }
        // Both paths are absolute, so the folder relative paths would be
        // resolved against is never used.
        let relative = node_relative(root, root, path);
        if relative.starts_with("..") || relative.is_absolute() {
            return Err(RootMarkerError::OutsideRoot {
                root: root.clone(),
                from: path.to_path_buf(),
            });
        }
        Ok(root.clone())
    }

    /// Makes an absolute file path relative to its root folder (see
    /// [`Self::root_of`]).
    ///
    /// Like [`root_relative_path`], a path that's already relative is
    /// returned as it is.
    ///
    /// # Errors
    ///
    /// Returns the [`RootMarkerError`] when the path's root folder can't be
    /// found.
    pub(crate) fn root_relative(&self, path: &Path) -> Result<PathBuf, RootMarkerError> {
        if self.root.is_none() || !path.is_absolute() {
            return root_relative_path(path, self.root_marker.as_deref());
        }
        let root = self.root_of(path)?;
        // Both paths are absolute, so the folder relative paths would be
        // resolved against is never used.
        Ok(node_relative(&root, &root, path))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use tempfile::TempDir;

    use crate::options::Options;
    use crate::types::RootMarkerError;

    /// Returns an absolute path made of `names`, which needn't exist.
    fn absolute(names: &str) -> PathBuf {
        std::env::temp_dir().join(names)
    }

    /// Returns settings with the absolute folder `root` as the root folder.
    fn rooted(root: &str) -> Options {
        Options::new(Vec::new()).with_root(Some(absolute(root)))
    }

    #[test]
    fn gives_the_root_folder_for_a_path_inside_it() {
        // Arrange
        let options = rooted("r");

        // Act
        let result = options.root_of(&absolute("r/a/b.js"));

        // Assert
        assert_eq!(result, Ok(absolute("r")));
    }

    #[test]
    fn gives_the_root_folder_for_itself() {
        // Arrange
        let options = rooted("r");

        // Act
        let result = options.root_of(&absolute("r"));

        // Assert
        assert_eq!(result, Ok(absolute("r")));
    }

    #[test]
    fn refuses_a_path_outside_the_root_folder() {
        // Arrange
        let options = rooted("r");

        // Act
        let result = options.root_of(&absolute("rx/a.js"));

        // Assert
        assert_eq!(
            result,
            Err(RootMarkerError::OutsideRoot {
                root: absolute("r"),
                from: absolute("rx/a.js"),
            })
        );
    }

    #[test]
    fn refuses_a_relative_path_with_a_root_folder() {
        // Arrange
        let options = rooted("r");

        // Act
        let result = options.root_of(Path::new("a.js"));

        // Assert
        assert_eq!(
            result,
            Err(RootMarkerError::RelativeStart {
                from: PathBuf::from("a.js"),
            })
        );
    }

    #[test]
    fn finds_the_root_marker_without_a_root_folder() {
        // Arrange
        let dir = TempDir::new().unwrap();
        fs::create_dir_all(dir.path().join("a/b")).unwrap();
        fs::write(dir.path().join("a/.root"), "").unwrap();
        let options = Options::new(Vec::new()).with_root_marker(Some(".root".to_owned()));

        // Act
        let result = options.root_of(&dir.path().join("a/b/c.js"));

        // Assert
        assert_eq!(result, Ok(dir.path().join("a")));
    }

    #[test]
    fn makes_a_path_relative_to_the_root_folder() {
        // Arrange
        let options = rooted("r");

        // Act
        let result = options.root_relative(&absolute("r/a/b.js"));

        // Assert
        assert_eq!(result, Ok(Path::new("a").join("b.js")));
    }

    #[test]
    fn refuses_to_make_a_path_outside_the_root_folder_relative() {
        // Arrange
        let options = rooted("r");

        // Act
        let result = options.root_relative(&absolute("x/b.js"));

        // Assert
        assert_eq!(
            result,
            Err(RootMarkerError::OutsideRoot {
                root: absolute("r"),
                from: absolute("x/b.js"),
            })
        );
    }

    #[test]
    fn keeps_a_relative_path_with_a_root_folder() {
        // Arrange
        let options = rooted("r");

        // Act
        let result = options.root_relative(Path::new("a/b.js"));

        // Assert
        assert_eq!(result, Ok(PathBuf::from("a/b.js")));
    }

    #[test]
    fn makes_a_path_relative_to_the_root_marker_without_a_root_folder() {
        // Arrange
        let dir = TempDir::new().unwrap();
        fs::create_dir_all(dir.path().join("a/b")).unwrap();
        fs::write(dir.path().join("a/.root"), "").unwrap();
        let options = Options::new(Vec::new()).with_root_marker(Some(".root".to_owned()));

        // Act
        let result = options.root_relative(&dir.path().join("a/b/c.js"));

        // Assert
        assert_eq!(result, Ok(Path::new("b").join("c.js")));
    }
}
