//! Loading ignore files and checking files against them.

use std::path::{Path, PathBuf};

use rayon::prelude::*;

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

/// Leaves out the files that a set of ignore files ignores.
///
/// Each ignore file with an opinion replaces the previous one's, so with the
/// ignore files ordered from the top folder down, one closer to a file
/// overrides one further up. A file is left out if the last opinion is that
/// it's ignored, and kept otherwise, including when no ignore file has an
/// opinion on it. The files that are kept stay in the order given. `files`
/// are absolute paths.
///
/// Each opinion is written to `log` as a verbose message, with paths
/// relative to `cwd`, the working folder. Files are decided on in parallel,
/// but the messages are in the order of the files.
#[must_use]
pub(super) fn drop_ignored_files(
    ignore_files: &[LoadedIgnoreFile],
    files: Vec<PathBuf>,
    cwd: &Path,
    log: &mut dyn Log,
) -> Vec<PathBuf> {
    let opinions: Vec<Vec<Opinion>> = files
        .par_iter()
        .map(|file| opinions_on(ignore_files, file))
        .collect();
    let format = log.format();
    files
        .into_iter()
        .zip(opinions)
        .filter(|(file, opinions)| {
            for opinion in opinions {
                let label = if opinion.ignored {
                    "IGNORED  "
                } else {
                    "UNIGNORED"
                };
                log.verbose(&|| {
                    Some(format!(
                        "{label}: {} by {}",
                        format.cwd_file_path(cwd, file),
                        format.cwd_file_path(cwd, opinion.ignore_file)
                    ))
                });
            }
            opinions.last().is_none_or(|opinion| !opinion.ignored)
        })
        .map(|(file, _)| file)
        .collect()
}

/// What an ignore file that has an opinion on a file says about it.
struct Opinion<'a> {
    /// The ignore file's absolute path.
    ignore_file: &'a Path,
    /// Whether the file is ignored, rather than explicitly unignored.
    ignored: bool,
}

/// Returns the opinions a set of ignore files has on a file, in their order.
fn opinions_on<'a>(ignore_files: &'a [LoadedIgnoreFile], file: &Path) -> Vec<Opinion<'a>> {
    ignore_files
        .iter()
        .filter_map(|ignore_file| {
            let ignored = match ignore_file.file.decide(file) {
                IgnoreDecision::Ignored => true,
                IgnoreDecision::Unignored => false,
                IgnoreDecision::NoOpinion => return None,
            };
            Some(Opinion {
                ignore_file: &ignore_file.path,
                ignored,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use tempfile::TempDir;

    use super::{LoadedIgnoreFile, drop_ignored_files, find_ignore_files, load_found_ignore_files};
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
        let file = dir.path().join("a.js");

        // Act
        let result = drop_ignored_files(&[], vec![file.clone()], dir.path(), &mut logger(false));

        // Assert
        assert_eq!(result, [file]);
    }

    #[test]
    fn rejects_an_ignored_file() {
        // Arrange
        let dir = TempDir::new().unwrap();
        let files = [ignore_file(dir.path(), "*.js\n")];
        let file = dir.path().join("a.js");

        // Act
        let result = drop_ignored_files(&files, vec![file.clone()], dir.path(), &mut logger(false));

        // Assert
        assert!(result.is_empty());
    }

    #[test]
    fn lets_a_closer_ignore_file_unignore_a_file() {
        // Arrange
        let dir = TempDir::new().unwrap();
        let files = [
            ignore_file(dir.path(), "*.js\n"),
            ignore_file(&dir.path().join("sub"), "!a.js\n"),
        ];
        let file = dir.path().join("sub/a.js");

        // Act
        let result = drop_ignored_files(&files, vec![file.clone()], dir.path(), &mut logger(false));

        // Assert
        assert_eq!(result, [file]);
    }

    #[test]
    fn keeps_an_earlier_opinion_when_a_later_file_has_none() {
        // Arrange
        let dir = TempDir::new().unwrap();
        let files = [
            ignore_file(dir.path(), "*.js\n"),
            ignore_file(&dir.path().join("sub"), "*.log\n"),
        ];
        let file = dir.path().join("sub/a.js");

        // Act
        let result = drop_ignored_files(&files, vec![file.clone()], dir.path(), &mut logger(false));

        // Assert
        assert!(result.is_empty());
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
        let _ = drop_ignored_files(
            &files,
            vec![dir.path().join("sub/a.js")],
            dir.path(),
            &mut log,
        );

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

    #[test]
    fn keeps_the_other_files_in_the_order_given() {
        // Arrange
        let dir = TempDir::new().unwrap();
        let ignore_files = [ignore_file(dir.path(), "b.js\n")];
        let files = ["c.js", "b.js", "a.js"].map(|name| dir.path().join(name));

        // Act
        let result = drop_ignored_files(
            &ignore_files,
            files.to_vec(),
            dir.path(),
            &mut logger(false),
        );

        // Assert
        assert_eq!(result, [dir.path().join("c.js"), dir.path().join("a.js")]);
    }

    #[test]
    fn writes_messages_in_the_order_of_the_files() {
        // Arrange
        let dir = TempDir::new().unwrap();
        let ignore_files = [ignore_file(dir.path(), "*.js\n")];
        let names: Vec<String> = (0..100).map(|index| format!("{index}.js")).collect();
        let files = names.iter().map(|name| dir.path().join(name)).collect();
        let expected: Vec<String> = names
            .iter()
            .map(|name| format!("Verbose  IGNORED  : {name} by .gitignore"))
            .collect();
        let mut log = logger(true);

        // Act
        let _ = drop_ignored_files(&ignore_files, files, dir.path(), &mut log);
        let output = written(log);
        let messages: Vec<&str> = output.lines().collect();

        // Assert
        assert_eq!(messages, expected);
    }
}
