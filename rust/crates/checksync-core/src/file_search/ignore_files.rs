//! Loading ignore files and checking files against them.

use std::path::{Path, PathBuf};

use crate::gitignore::IgnoreFile;
use crate::output::Log;
use crate::types::IgnoreDecision;

use super::GetFilesError;
use super::plan::GlobPlan;

/// An ignore file, with the path it was loaded from.
#[derive(Debug)]
pub(super) struct LoadedIgnoreFile {
    /// The ignore file's absolute path.
    pub path: PathBuf,
    /// The ignore file's patterns.
    pub file: IgnoreFile,
}

/// Finds the ignore files that some paths or globs name.
///
/// The paths and globs are relative to `cwd`, the absolute working folder.
/// The globs are matched as include patterns are, and the files come in path
/// order, from the top folder down, so once loaded, an ignore file in a
/// folder comes after those above it and its patterns win. A path that names
/// no file finds nothing.
///
/// # Errors
///
/// Returns [`GetFilesError::PatternTooLong`] or
/// [`GetFilesError::TooManyPatterns`] for a glob whose braces can't be
/// expanded, and [`GetFilesError::Io`] for any error finding the files.
fn find_ignore_files(
    ignore_file_globs: &[String],
    cwd: &Path,
) -> Result<Vec<PathBuf>, GetFilesError> {
    GlobPlan::try_new(ignore_file_globs, &[])?.find_files(cwd)
}

/// Finds the ignore files that some paths or globs name, then loads them.
///
/// They're found as [`find_ignore_files`] finds them, and `found` is called
/// with their paths before any is read.
///
/// # Errors
///
/// Returns the errors [`find_ignore_files`] returns, and
/// [`GetFilesError::Io`] for the first ignore file that can't be read.
pub(super) fn load_ignore_files(
    ignore_file_globs: &[String],
    cwd: &Path,
    found: impl FnOnce(&[PathBuf]),
) -> Result<Vec<LoadedIgnoreFile>, GetFilesError> {
    let paths = find_ignore_files(ignore_file_globs, cwd)?;
    found(&paths);
    load_found_ignore_files(&paths)
}

/// Loads ignore files that have been found, in the order given.
///
/// The files are given by their absolute paths.
///
/// # Errors
///
/// Returns [`GetFilesError::Io`], with its path, for the first ignore file
/// that can't be read.
fn load_found_ignore_files(files: &[PathBuf]) -> Result<Vec<LoadedIgnoreFile>, GetFilesError> {
    files
        .iter()
        .map(|file| match IgnoreFile::load(file) {
            Ok(loaded) => Ok(LoadedIgnoreFile {
                path: file.clone(),
                file: loaded,
            }),
            Err(error) => Err(GetFilesError::Io {
                path: file.clone(),
                error,
            }),
        })
        .collect()
}

/// Checks whether a set of ignore files lets checksync process a file.
///
/// Each ignore file with an opinion replaces the previous one's, so with the
/// files ordered from the top folder down, an ignore file closer to the file
/// overrides one further up. `file_path` is the file's absolute path.
///
/// Each opinion is written to `log` as a verbose message, as the JavaScript
/// writes it, with paths relative to `cwd`, the working folder.
///
/// Returns `false` if the last opinion is that the file is ignored, and
/// `true` otherwise, including when no ignore file has an opinion on it.
pub(super) fn is_allowed_by_ignore_files(
    ignore_files: &[LoadedIgnoreFile],
    file_path: &Path,
    cwd: &Path,
    log: &mut dyn Log,
) -> bool {
    let format = log.format();
    let mut allowed = None;
    for ignore_file in ignore_files {
        let decision = ignore_file.file.decide(file_path);
        let label = match decision {
            IgnoreDecision::Ignored => "IGNORED  ",
            IgnoreDecision::Unignored => "UNIGNORED",
            IgnoreDecision::NoOpinion => continue,
        };
        log.verbose(&|| {
            Some(format!(
                "{label}: {} by {}",
                format.cwd_file_path(cwd, file_path),
                format.cwd_file_path(cwd, &ignore_file.path)
            ))
        });
        allowed = Some(decision == IgnoreDecision::Unignored);
    }
    allowed.unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use tempfile::TempDir;

    use super::{
        LoadedIgnoreFile, find_ignore_files, is_allowed_by_ignore_files, load_found_ignore_files,
    };
    use crate::gitignore::IgnoreFile;
    use crate::output::{Format, Logger};

    type TestLogger = Logger<Vec<u8>, Vec<u8>>;

    fn logger(verbose: bool) -> TestLogger {
        Logger::new(Vec::new(), Vec::new(), Format::new(false), verbose)
    }

    fn written(log: TestLogger) -> String {
        String::from_utf8(log.into_streams().0).unwrap()
    }

    fn write(root: &Path, file: &str, contents: &str) {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|&value| value.to_owned()).collect()
    }

    #[test]
    fn finds_the_ignore_files_a_glob_names_from_the_top_down() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), "src/.gitignore", "");
        write(cwd.path(), ".gitignore", "");

        // Act
        let result = find_ignore_files(&strings(&["**/.gitignore"]), cwd.path()).unwrap();

        // Assert
        assert_eq!(
            result,
            vec![
                cwd.path().join(".gitignore"),
                cwd.path().join("src/.gitignore")
            ]
        );
    }

    #[test]
    fn finds_nothing_for_a_path_that_names_no_file() {
        // Arrange
        let cwd = TempDir::new().unwrap();

        // Act
        let result = find_ignore_files(&strings(&[".gitignore"]), cwd.path()).unwrap();

        // Assert
        assert!(result.is_empty());
    }

    #[test]
    fn fails_for_a_glob_whose_braces_expand_too_far() {
        // Arrange
        let cwd = TempDir::new().unwrap();

        // Act
        let result = find_ignore_files(&["{a,b}".repeat(20)], cwd.path()).map(|_| ());

        // Assert
        assert_eq!(
            result.unwrap_err().to_string(),
            format!(
                "pattern's braces expand to too many patterns: {}",
                "{a,b}".repeat(20)
            )
        );
    }

    #[test]
    fn fails_when_a_folder_cannot_be_read() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        let too_long = format!("{}/.gitignore", "a".repeat(300));

        // Act
        let result = find_ignore_files(&[too_long], cwd.path()).map(|_| ());

        // Assert
        assert!(result.unwrap_err().to_string().starts_with("cannot read "));
    }

    #[test]
    fn loads_each_ignore_file() {
        // Arrange
        let dir = TempDir::new().unwrap();
        let file = dir.path().join(".gitignore");
        fs::write(&file, "*.log\n").unwrap();

        // Act
        let result = load_found_ignore_files(&[file.clone(), file.clone()]).unwrap();

        // Assert
        let paths: Vec<_> = result.iter().map(|loaded| &loaded.path).collect();
        assert_eq!(paths, vec![&file, &file]);
    }

    #[test]
    fn fails_with_the_path_of_an_ignore_file_that_cannot_be_read() {
        // Arrange
        let dir = TempDir::new().unwrap();
        let missing = dir.path().join("missing");

        // Act
        let result = load_found_ignore_files(std::slice::from_ref(&missing)).map(|_| ());

        // Assert
        assert!(
            result
                .unwrap_err()
                .to_string()
                .starts_with(&format!("cannot read {}: ", missing.display()))
        );
    }

    /// Writes `contents` to `.gitignore` in `folder` and loads it.
    fn ignore_file(folder: &Path, contents: &str) -> LoadedIgnoreFile {
        fs::create_dir_all(folder).unwrap();
        let path = folder.join(".gitignore");
        fs::write(&path, contents).unwrap();
        LoadedIgnoreFile {
            file: IgnoreFile::load(&path).unwrap(),
            path,
        }
    }

    #[test]
    fn allows_a_file_with_no_ignore_files() {
        // Arrange
        let dir = TempDir::new().unwrap();

        // Act
        let result = is_allowed_by_ignore_files(
            &[],
            &dir.path().join("a.js"),
            dir.path(),
            &mut logger(false),
        );

        // Assert
        assert!(result);
    }

    #[test]
    fn rejects_an_ignored_file() {
        // Arrange
        let dir = TempDir::new().unwrap();
        let files = [ignore_file(dir.path(), "*.js\n")];

        // Act
        let result = is_allowed_by_ignore_files(
            &files,
            &dir.path().join("a.js"),
            dir.path(),
            &mut logger(false),
        );

        // Assert
        assert!(!result);
    }

    #[test]
    fn lets_a_closer_ignore_file_unignore_a_file() {
        // Arrange
        let dir = TempDir::new().unwrap();
        let files = [
            ignore_file(dir.path(), "*.js\n"),
            ignore_file(&dir.path().join("sub"), "!a.js\n"),
        ];

        // Act
        let result = is_allowed_by_ignore_files(
            &files,
            &dir.path().join("sub/a.js"),
            dir.path(),
            &mut logger(false),
        );

        // Assert
        assert!(result);
    }

    #[test]
    fn keeps_an_earlier_opinion_when_a_later_file_has_none() {
        // Arrange
        let dir = TempDir::new().unwrap();
        let files = [
            ignore_file(dir.path(), "*.js\n"),
            ignore_file(&dir.path().join("sub"), "*.log\n"),
        ];

        // Act
        let result = is_allowed_by_ignore_files(
            &files,
            &dir.path().join("sub/a.js"),
            dir.path(),
            &mut logger(false),
        );

        // Assert
        assert!(!result);
    }

    #[test]
    fn writes_each_opinion_as_a_verbose_message() {
        // Arrange
        let dir = TempDir::new().unwrap();
        let files = [
            ignore_file(dir.path(), "*.js\n"),
            ignore_file(&dir.path().join("sub"), "!a.js\n"),
            ignore_file(&dir.path().join("other"), "*.js\n"),
        ];
        let mut log = logger(true);

        // Act
        is_allowed_by_ignore_files(&files, &dir.path().join("sub/a.js"), dir.path(), &mut log);

        // Assert
        let file = Path::new("sub").join("a.js");
        assert_eq!(
            written(log),
            format!(
                "Verbose  IGNORED  : {} by .gitignore\nVerbose  UNIGNORED: {} by {}\n",
                file.display(),
                file.display(),
                Path::new("sub").join(".gitignore").display()
            )
        );
    }
}
