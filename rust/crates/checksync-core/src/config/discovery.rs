//! Finding the configuration file that applies to a working folder.

use std::path::{Path, PathBuf};

use crate::output::Log;
use crate::relative_path::{DEFAULT_ROOT_MARKER, closesdir};

/// The names a configuration file can have, in the order they're preferred.
const CONFIG_FILE_NAMES: [&str; 3] = [".checksyncrc", ".checksyncrc.json", "checksync.json"];

/// Returns the configuration file that applies to the working folder `cwd`, if there is one.
///
/// `cwd` is an absolute path.
///
/// A configuration file beside the root marker wins: the closest folder at
/// or above `cwd` that contains `root_marker`, or [`DEFAULT_ROOT_MARKER`]
/// when that's `None`, is checked first. Otherwise the configuration file
/// closest to `cwd`, in it or a folder above it, is used. Where one folder
/// has more than one, `.checksyncrc` wins, then `.checksyncrc.json`, then
/// `checksync.json`. Each step of the search is written to `log` as a
/// verbose message.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "configuration files are found in a later change")
)]
pub(crate) fn find_config_file(
    cwd: &Path,
    root_marker: Option<&str>,
    log: &mut dyn Log,
) -> Option<PathBuf> {
    log.verbose(&|| Some("Looking for configuration file based on root marker...".to_owned()));
    match closesdir(cwd, root_marker.unwrap_or(DEFAULT_ROOT_MARKER)) {
        Ok(root) => {
            for path in CONFIG_FILE_NAMES.map(|name| root.join(name)) {
                log.verbose(&|| Some(format!("Checking {}...", path.display())));
                if path.exists() {
                    log.verbose(&|| Some(format!("Found configuration file: {}", path.display())));
                    return Some(path);
                }
            }
        }
        Err(_) => {
            log.verbose(&|| Some("Root marker based configuration not found".to_owned()));
        }
    }
    log.verbose(&|| {
        Some(format!(
            "Looking for configuration based on current working directory: {}",
            cwd.display()
        ))
    });
    let closest = cwd.ancestors().find_map(|folder| {
        CONFIG_FILE_NAMES
            .map(|name| folder.join(name))
            .into_iter()
            .find(|path| path.exists())
    });
    log.verbose(&|| {
        Some(match &closest {
            Some(path) => format!("Found configuration file: {}", path.display()),
            None => "No configuration file found.".to_owned(),
        })
    });
    closest
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use tempfile::TempDir;

    use super::find_config_file;
    use crate::marker_cache::real_path;
    use crate::output::{Format, Logger};

    /// Creates a folder holding `files`, empty, and returns it with its links resolved.
    fn folder(files: &[&str]) -> (TempDir, PathBuf) {
        let dir = TempDir::new().unwrap();
        let path = real_path(dir.path()).unwrap();
        for file in files {
            let file = path.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "{}").unwrap();
        }
        (dir, path)
    }

    /// Finds the configuration file for `cwd`, and returns it with the verbose messages written.
    fn find(cwd: &Path, root_marker: Option<&str>) -> (Option<PathBuf>, String) {
        let mut log = Logger::new(Vec::new(), Vec::new(), Format::new(false), true);
        let found = find_config_file(cwd, root_marker, &mut log);
        let (out, _) = log.into_streams();
        (found, String::from_utf8(out).unwrap())
    }

    #[test]
    fn finds_the_file_beside_the_root_marker() {
        // Arrange
        let (_dir, root) = folder(&["package.json", ".checksyncrc.json", "a/.checksyncrc"]);

        // Act
        let (found, _) = find(&root.join("a"), None);

        // Assert
        assert_eq!(found, Some(root.join(".checksyncrc.json")));
    }

    #[test]
    fn finds_the_file_beside_the_root_marker_given() {
        // Arrange
        let (_dir, root) = folder(&[".root", ".checksyncrc", "a/package.json", "a/b/x"]);

        // Act
        let (found, _) = find(&root.join("a/b"), Some(".root"));

        // Assert
        assert_eq!(found, Some(root.join(".checksyncrc")));
    }

    #[test]
    fn prefers_the_name_without_an_extension_beside_the_root_marker() {
        // Arrange
        let (_dir, root) = folder(&["package.json", ".checksyncrc", ".checksyncrc.json"]);

        // Act
        let (found, _) = find(&root, None);

        // Assert
        assert_eq!(found, Some(root.join(".checksyncrc")));
    }

    #[test]
    fn finds_the_closest_file_when_none_is_beside_the_root_marker() {
        // Arrange
        let (_dir, root) = folder(&["package.json", "a/.checksyncrc.json", "a/b/c/x"]);

        // Act
        let (found, _) = find(&root.join("a/b/c"), None);

        // Assert
        assert_eq!(found, Some(root.join("a/.checksyncrc.json")));
    }

    #[test]
    fn finds_the_closest_file_of_either_name() {
        // Arrange
        let (_dir, root) = folder(&[".checksyncrc", "a/.checksyncrc.json", "a/b/x"]);

        // Act
        let (found, _) = find(&root.join("a/b"), Some(".none"));

        // Assert
        assert_eq!(found, Some(root.join("a/.checksyncrc.json")));
    }

    #[test]
    fn prefers_the_name_without_an_extension_in_the_closest_folder() {
        // Arrange
        let (_dir, root) = folder(&["a/.checksyncrc", "a/.checksyncrc.json"]);

        // Act
        let (found, _) = find(&root.join("a"), Some(".none"));

        // Assert
        assert_eq!(found, Some(root.join("a/.checksyncrc")));
    }

    #[test]
    fn finds_a_plain_json_name_beside_the_root_marker() {
        // Arrange
        let (_dir, root) = folder(&["package.json", "checksync.json", "a/.checksyncrc"]);

        // Act
        let (found, _) = find(&root.join("a"), None);

        // Assert
        assert_eq!(found, Some(root.join("checksync.json")));
    }

    #[test]
    fn finds_a_plain_json_name_in_the_closest_folder() {
        // Arrange
        let (_dir, root) = folder(&[".checksyncrc", "a/checksync.json", "a/b/x"]);

        // Act
        let (found, _) = find(&root.join("a/b"), Some(".none"));

        // Assert
        assert_eq!(found, Some(root.join("a/checksync.json")));
    }

    #[test]
    fn prefers_the_dot_names_to_the_plain_json_name() {
        // Arrange
        let (_dir, root) = folder(&["a/.checksyncrc.json", "a/checksync.json"]);

        // Act
        let (found, _) = find(&root.join("a"), Some(".none"));

        // Assert
        assert_eq!(found, Some(root.join("a/.checksyncrc.json")));
    }

    #[test]
    fn finds_nothing_without_a_configuration_file() {
        // Arrange
        let (_dir, root) = folder(&["package.json"]);

        // Act
        let (found, _) = find(&root, Some(".none"));

        // Assert
        assert_eq!(found, None);
    }

    #[test]
    fn describes_a_search_beside_the_root_marker() {
        // Arrange
        let (_dir, root) = folder(&["package.json", ".checksyncrc.json"]);

        // Act
        let (_, messages) = find(&root, None);

        // Assert
        assert_eq!(
            messages,
            format!(
                "Verbose  Looking for configuration file based on root marker...\n\
                 Verbose  Checking {0}...\n\
                 Verbose  Checking {1}...\n\
                 Verbose  Found configuration file: {1}\n",
                root.join(".checksyncrc").display(),
                root.join(".checksyncrc.json").display(),
            )
        );
    }

    #[test]
    fn describes_a_search_that_finds_nothing() {
        // Arrange
        let (_dir, root) = folder(&["x"]);

        // Act
        let (_, messages) = find(&root, Some(".none"));

        // Assert
        assert_eq!(
            messages,
            format!(
                "Verbose  Looking for configuration file based on root marker...\n\
                 Verbose  Root marker based configuration not found\n\
                 Verbose  Looking for configuration based on current working directory: {}\n\
                 Verbose  No configuration file found.\n",
                root.display(),
            )
        );
    }

    #[test]
    fn describes_finding_the_closest_file() {
        // Arrange
        let (_dir, root) = folder(&[".checksyncrc"]);

        // Act
        let (_, messages) = find(&root, Some(".none"));

        // Assert
        assert!(messages.ends_with(&format!(
            "Verbose  Found configuration file: {}\n",
            root.join(".checksyncrc").display()
        )));
    }
}
