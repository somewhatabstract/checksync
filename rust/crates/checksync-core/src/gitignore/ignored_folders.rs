//! Remembering which folders an ignore file ignores.

use std::collections::HashMap;
use std::sync::{PoisonError, RwLock};

/// The folders an ignore file has decided about, and whether each is ignored.
///
/// A run's files share most of their folders, so remembering each folder's
/// answer avoids matching it against every pattern again for each file in it.
/// Folders are named by their paths relative to the ignore file's folder, with
/// `/` between names.
#[derive(Debug, Default)]
pub(super) struct IgnoredFolders {
    /// Whether each folder decided about is ignored, itself or through a
    /// folder above it.
    known: RwLock<HashMap<Vec<u8>, bool>>,
}

impl IgnoredFolders {
    /// Returns whether `folder` or any folder above it is ignored.
    ///
    /// `matches_ignored` says whether the patterns ignore one folder, without
    /// regard to those above it. It must always give the same answer for the
    /// same folder. It's asked only about folders that aren't known yet, from the
    /// top down, and not about any below an ignored one. No lock is held while it
    /// runs, so threads that need the same new folder at once may each ask.
    pub(super) fn is_ignored(
        &self,
        folder: &[u8],
        matches_ignored: &impl Fn(&[u8]) -> bool,
    ) -> bool {
        if let Some(ignored) = self.recall(folder) {
            return ignored;
        }
        let ignored = parent(folder).is_some_and(|above| self.is_ignored(above, matches_ignored))
            || matches_ignored(folder);
        self.remember(folder, ignored);
        ignored
    }

    /// Returns whether a folder is ignored, or `None` if it isn't known yet.
    ///
    /// The map is whole even if a thread panicked while it held the lock, so
    /// it's used all the same.
    fn recall(&self, folder: &[u8]) -> Option<bool> {
        self.known
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(folder)
            .copied()
    }

    /// Remembers whether a folder is ignored.
    fn remember(&self, folder: &[u8], ignored: bool) {
        let folder = folder.to_vec();
        self.known
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(folder, ignored);
    }
}

/// Returns the folder a path is in, or `None` if it's at the top.
#[must_use]
pub(super) fn parent(path: &[u8]) -> Option<&[u8]> {
    path.iter()
        .rposition(|&byte| byte == b'/')
        .map(|end| &path[..end])
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::{IgnoredFolders, parent};

    /// Asks about each of `folders` in turn, where only `a/b` matches a pattern.
    ///
    /// Returns the folders that were matched, in order.
    fn matched_folders(folders: &[&str]) -> Vec<String> {
        let matched = RefCell::new(Vec::new());
        let ignored_folders = IgnoredFolders::default();
        for folder in folders {
            ignored_folders.is_ignored(folder.as_bytes(), &|folder| {
                matched
                    .borrow_mut()
                    .push(String::from_utf8(folder.to_vec()).unwrap());
                folder == b"a/b"
            });
        }
        matched.into_inner()
    }

    #[test]
    fn matches_the_folders_above_first() {
        // Arrange
        let folders = ["x/y/z"];

        // Act
        let result = matched_folders(&folders);

        // Assert
        assert_eq!(result, ["x", "x/y", "x/y/z"]);
    }

    #[test]
    fn matches_a_folder_once_when_asked_twice() {
        // Arrange
        let folders = ["x", "x"];

        // Act
        let result = matched_folders(&folders);

        // Assert
        assert_eq!(result, ["x"]);
    }

    #[test]
    fn matches_only_the_new_folder_below_a_known_one() {
        // Arrange
        let folders = ["x/y", "x/z"];

        // Act
        let result = matched_folders(&folders);

        // Assert
        assert_eq!(result, ["x", "x/y", "x/z"]);
    }

    #[test]
    fn matches_nothing_new_for_a_folder_above_a_known_one() {
        // Arrange
        let folders = ["x/y", "x"];

        // Act
        let result = matched_folders(&folders);

        // Assert
        assert_eq!(result, ["x", "x/y"]);
    }

    #[test]
    fn matches_nothing_below_an_ignored_folder() {
        // Arrange
        let folders = ["a/b/c/d"];

        // Act
        let result = matched_folders(&folders);

        // Assert
        assert_eq!(result, ["a", "a/b"]);
    }

    #[test]
    fn finds_the_folder_a_path_is_in() {
        // Arrange
        let path = b"a/b/c.js";

        // Act
        let result = parent(path);

        // Assert
        assert_eq!(result, Some(b"a/b".as_slice()));
    }

    #[test]
    fn finds_no_folder_for_a_path_at_the_top() {
        // Arrange
        let path = b"c.js";

        // Act
        let result = parent(path);

        // Assert
        assert_eq!(result, None);
    }
}
