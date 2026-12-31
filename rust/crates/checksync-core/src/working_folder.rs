//! Moving a run to another working folder.

use std::io;
use std::path::{Path, PathBuf};

use crate::exit_code::ExitCode;
use crate::output::Log;
use crate::real_names::RealNames;

/// Returns the working folder a run moves to when it's asked to work in `folder`.
///
/// A relative `folder` is relative to `cwd`, the absolute path of the
/// current working folder. The result is absolute, with symlinks resolved as
/// the working folder reads once it's moved there, and with the names in `folder`
/// spelled as they are on disk, even if it was typed in another case. The move is written to
/// `log` as a verbose message.
///
/// # Errors
///
/// Returns [`ExitCode::Catastrophic`], after writing an error to `log`, when
/// `folder` is empty, doesn't exist or isn't a folder.
pub fn enter_folder(cwd: &Path, folder: &Path, log: &mut dyn Log) -> Result<PathBuf, ExitCode> {
    log.verbose(&|| {
        Some(format!(
            "Changing working directory to {}",
            folder.display()
        ))
    });
    let resolved = if folder.as_os_str().is_empty() {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            "no folder was given",
        ))
    } else {
        resolved_folder(&cwd.join(RealNames::new(cwd).in_path(folder)))
    };
    resolved.map_err(|error| {
        log.error(&format!("Unable to set working directory: {error}"));
        ExitCode::Catastrophic
    })
}

/// Returns an absolute folder as the working folder reads once it's moved
/// there, which resolves its symlinks.
///
/// # Errors
///
/// Returns the error for a folder that doesn't exist or can't be read, and
/// an error of kind [`io::ErrorKind::NotADirectory`] for a path that isn't a
/// folder.
pub(crate) fn resolved_folder(folder: &Path) -> io::Result<PathBuf> {
    let resolved = resolved_path(folder)?;
    if resolved.is_dir() {
        Ok(resolved)
    } else {
        Err(io::Error::new(
            io::ErrorKind::NotADirectory,
            format!("not a folder: {}", folder.display()),
        ))
    }
}

/// Returns an absolute path with its symlinks resolved.
#[cfg(not(windows))]
fn resolved_path(path: &Path) -> io::Result<PathBuf> {
    path.canonicalize()
}

/// Returns an absolute path normalized as text, without a trailing
/// separator, which on Windows is how the working folder reads, symlinks and
/// all.
#[cfg(windows)]
fn resolved_path(path: &Path) -> io::Result<PathBuf> {
    std::fs::metadata(path)?;
    Ok(crate::node_path::node_normalize(path)
        .components()
        .collect())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use tempfile::TempDir;

    use super::{enter_folder, resolved_folder};
    use crate::exit_code::ExitCode;
    use crate::output::{Format, Logger};

    /// Creates a folder holding a folder, `sub`, and a file, `file.txt`, and
    /// returns it with its symlinks resolved.
    fn folder() -> (TempDir, std::path::PathBuf) {
        let dir = TempDir::new().unwrap();
        let path = dir.path().canonicalize().unwrap();
        fs::create_dir(path.join("sub")).unwrap();
        fs::write(path.join("file.txt"), "").unwrap();
        (dir, path)
    }

    /// Enters `folder` from `cwd`, and returns the result with what was
    /// written to the standard output and the standard error.
    fn enter(cwd: &Path, folder: &str) -> (Result<std::path::PathBuf, ExitCode>, String, String) {
        let mut log = Logger::new(Vec::new(), Vec::new(), Format::new(false), true);
        let result = enter_folder(cwd, Path::new(folder), &mut log);
        let (out, err) = log.into_streams();
        (
            result,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn enters_a_folder_relative_to_the_working_folder() {
        // Arrange
        let (_dir, cwd) = folder();

        // Act
        let (result, _, _) = enter(&cwd, "sub");

        // Assert
        assert_eq!(result, Ok(cwd.join("sub")));
    }

    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn enters_a_folder_given_in_another_case_by_its_real_name() {
        // Arrange
        let (_dir, cwd) = folder();

        // Act
        let (result, _, _) = enter(&cwd, "SUB");

        // Assert
        assert_eq!(result, Ok(cwd.join("sub")));
    }

    #[test]
    fn enters_an_absolute_folder() {
        // Arrange
        let (_dir, cwd) = folder();
        let elsewhere = cwd.join("sub");

        // Act
        let (result, _, _) = enter(Path::new("/"), &elsewhere.to_string_lossy());

        // Assert
        assert_eq!(result, Ok(elsewhere));
    }

    #[test]
    fn says_which_folder_it_enters() {
        // Arrange
        let (_dir, cwd) = folder();

        // Act
        let (_, out, _) = enter(&cwd, "sub");

        // Assert
        assert_eq!(out, "Verbose  Changing working directory to sub\n");
    }

    #[test]
    fn fails_for_a_folder_that_does_not_exist() {
        // Arrange
        let (_dir, cwd) = folder();

        // Act
        let (result, _, _) = enter(&cwd, "missing");

        // Assert
        assert_eq!(result, Err(ExitCode::Catastrophic));
    }

    #[test]
    fn fails_for_a_file() {
        // Arrange
        let (_dir, cwd) = folder();

        // Act
        let (result, _, _) = enter(&cwd, "file.txt");

        // Assert
        assert_eq!(result, Err(ExitCode::Catastrophic));
    }

    #[test]
    fn fails_for_an_empty_folder_path() {
        // Arrange
        let (_dir, cwd) = folder();

        // Act
        let (result, _, _) = enter(&cwd, "");

        // Assert
        assert_eq!(result, Err(ExitCode::Catastrophic));
    }

    #[test]
    fn says_why_it_cannot_enter_a_folder() {
        // Arrange
        let (_dir, cwd) = folder();

        // Act
        let (_, _, err) = enter(&cwd, "");

        // Assert
        assert!(
            err.contains("Unable to set working directory: no folder was given"),
            "{err}"
        );
    }

    #[test]
    fn names_a_path_that_is_not_a_folder() {
        // Arrange
        let (_dir, cwd) = folder();

        // Act
        let result = resolved_folder(&cwd.join("file.txt"));

        // Assert
        assert_eq!(
            result.map_err(|error| error.kind()),
            Err(std::io::ErrorKind::NotADirectory)
        );
    }

    #[cfg(unix)]
    #[test]
    fn enters_the_folder_a_link_leads_to() {
        // Arrange
        let (_dir, cwd) = folder();
        std::os::unix::fs::symlink(cwd.join("sub"), cwd.join("link")).unwrap();

        // Act
        let (result, _, _) = enter(&cwd, "link");

        // Assert
        assert_eq!(result, Ok(cwd.join("sub")));
    }
}
