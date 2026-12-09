//! Finding the files checksync checks, from include, exclude and ignore files.
//!
//! This follows checksync's JavaScript implementation, which finds files with
//! fast-glob: include patterns are planned into folders to walk, the folders
//! are walked without following links, and files are filtered by exclude
//! patterns and `.gitignore`-style files. Matching uses the crate's
//! [`glob`](crate::glob) module, and ignore files use its
//! [`gitignore`](crate::gitignore) module.

mod excludes;
mod glob_base;
mod glob_text;
mod ignore_files;
mod pattern_set;
mod plan;
mod tidy_pattern;
mod walk;
mod walk_limits;

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use crate::glob::{GlobOptions, HiddenNames};
use crate::js::js_json_string_list;
use crate::output::Log;
use crate::separators::{normalize_separators, os_separators};

use ignore_files::{is_allowed_by_ignore_files, load_ignore_files};
use plan::GlobPlan;

/// The ignore files checksync reads when none are configured.
const DEFAULT_IGNORE_FILES: [&str; 1] = [".gitignore"];

/// How include patterns match paths, as fast-glob does by default.
///
/// They match by folder, case-sensitively, by whole characters, and without
/// wildcards matching names that start with `.`, or running over `.` or `..`.
const INCLUDE_GLOB_OPTIONS: GlobOptions = GlobOptions {
    pathname: true,
    casefold: false,
    hidden: HiddenNames::SkipDotNames,
    unicode: true,
};

/// How exclude patterns match paths, as fast-glob's do.
///
/// They match as include patterns do, except that wildcards match names that
/// start with `.` too. They still don't run over `.` or `..`.
const EXCLUDE_GLOB_OPTIONS: GlobOptions = GlobOptions {
    pathname: true,
    casefold: false,
    hidden: HiddenNames::SkipDotSegments,
    unicode: true,
};

/// Why [`get_files_with_log`] couldn't find files.
#[derive(Debug)]
pub(crate) enum GetFilesError {
    /// A pattern is too long to expand its brace groups.
    PatternTooLong {
        /// The pattern.
        pattern: String,
    },
    /// A pattern's brace groups expand to too many patterns.
    TooManyPatterns {
        /// The pattern.
        pattern: String,
    },
    /// A folder or ignore file couldn't be read.
    Io {
        /// The folder or file.
        path: PathBuf,
        /// What went wrong.
        error: io::Error,
    },
}

impl fmt::Display for GetFilesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PatternTooLong { pattern } => {
                write!(f, "pattern is too long to expand its braces: {pattern}")
            }
            Self::TooManyPatterns { pattern } => {
                write!(f, "pattern's braces expand to too many patterns: {pattern}")
            }
            Self::Io { path, error } => write!(f, "cannot read {}: {error}", path.display()),
        }
    }
}

impl std::error::Error for GetFilesError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { error, .. } => Some(error),
            Self::PatternTooLong { .. } | Self::TooManyPatterns { .. } => None,
        }
    }
}

/// Finds the files to check, as [`get_files_with_log`] does, without writing any messages.
///
/// # Errors
///
/// Returns the same errors as [`get_files_with_log`].
#[cfg(test)]
pub(crate) fn get_files(
    include_globs: &[String],
    exclude_globs: &[String],
    ignore_file_globs: &[String],
    cwd: &Path,
) -> Result<Vec<PathBuf>, GetFilesError> {
    use crate::output::{Format, Logger};

    let mut log = Logger::new(io::sink(), io::sink(), Format::new(false), false);
    get_files_with_log(
        include_globs,
        exclude_globs,
        ignore_file_globs,
        cwd,
        &mut log,
    )
}

/// Finds the files to check, and writes verbose messages about them to `log`.
///
/// This is the JavaScript `getFiles`. Include patterns are globs relative to
/// `cwd`, the absolute working folder, matched case-sensitively against
/// regular files; links found while walking are neither followed nor listed.
/// A folder named without a `*` stands for everything below it. Wildcards
/// don't match names starting with `.`, so hidden files and folders are only
/// found when a pattern names them. `{a,b}` groups are expanded, and an
/// include pattern starting with `!` excludes instead. Files that an exclude
/// pattern or an ignore file rules out are dropped. `ignore_file_globs` are
/// paths or globs naming `.gitignore`-style files.
///
/// An exclude pattern removes a file whose path it matches, and a folder
/// whose path it matches, with everything in it, wherever that folder is on
/// the way to the file. Exclude patterns match names starting with `.` too.
///
/// The result is the files' absolute paths, each listed once, sorted as
/// JavaScript sorts strings.
///
/// Deliberate differences from the JavaScript implementation, which uses
/// fast-glob:
///
/// - Excludes always prune the folders they match. fast-glob only prunes for
///   excludes without wildcards, and never a pattern's starting folder.
/// - `x/**` matches what's below `x`, not `x` itself.
/// - A pattern that walks into a file finds nothing rather than failing.
/// - Brace ranges like `{1..3}` aren't expanded, extglobs like `@(a|b)`
///   aren't supported, and patterns otherwise follow git's glob rules where
///   fast-glob's differ.
///
/// The messages are the ones the JavaScript `getFiles` writes, in the same
/// order: the ignore files found, the include and exclude patterns, each
/// ignore file's opinion on each file found, and the files that are left.
///
/// # Errors
///
/// Returns [`GetFilesError::PatternTooLong`] or
/// [`GetFilesError::TooManyPatterns`] for a pattern whose braces can't be
/// expanded, and [`GetFilesError::Io`] for any error reading a folder or an
/// ignore file.
pub(crate) fn get_files_with_log(
    include_globs: &[String],
    exclude_globs: &[String],
    ignore_file_globs: &[String],
    cwd: &Path,
    log: &mut dyn Log,
) -> Result<Vec<PathBuf>, GetFilesError> {
    // The JavaScript skips the ignore files when they're only the default,
    // which doesn't exist, without saying so.
    let only_missing_default =
        ignore_file_globs == DEFAULT_IGNORE_FILES && !cwd.join(DEFAULT_IGNORE_FILES[0]).exists();
    let ignore_files = load_ignore_files(ignore_file_globs, cwd, |found| {
        if only_missing_default {
            return;
        }
        log.verbose(&|| {
            // fast-glob gives the JavaScript these paths with `/` separators.
            let paths: Vec<String> = found
                .iter()
                .map(|path| normalize_separators(&path.to_string_lossy()))
                .collect();
            Some(format!("Ignore files: {}", js_json_string_list(&paths)))
        });
    })?;
    let includes: Vec<String> = include_globs
        .iter()
        .map(|pattern| expand_folder_pattern(pattern, cwd))
        .collect();
    log.verbose(&|| Some(format!("Include globs: {}", js_json_string_list(&includes))));
    log.verbose(&|| {
        Some(format!(
            "Exclude globs: {}",
            js_json_string_list(exclude_globs)
        ))
    });
    let plan = GlobPlan::try_new(&includes, exclude_globs)?;
    let mut files = plan.find_files(cwd)?;
    files.retain(|file| is_allowed_by_ignore_files(&ignore_files, file, cwd, log));
    log.verbose(&|| {
        // The JavaScript gives each path the platform's separators.
        let paths: Vec<_> = files
            .iter()
            .map(|file| os_separators(&file.to_string_lossy()))
            .collect();
        Some(format!("Discovered paths: {}", js_json_string_list(&paths)))
    });
    Ok(files)
}

/// Turns an include pattern naming a folder into one for everything below it.
///
/// The pattern is relative to `cwd`, the working folder. A pattern without a
/// `*` that names a folder (not a link to one) becomes `folder/**`, so `src`
/// finds every file below `src`, as checksync's JavaScript implementation
/// does, keeping any trailing `/`, so `src/` becomes `src//**` as there.
/// Anything else is returned as it is.
#[must_use]
fn expand_folder_pattern(pattern: &str, cwd: &Path) -> String {
    let names_folder = !pattern.contains('*')
        && std::fs::symlink_metadata(cwd.join(pattern)).is_ok_and(|metadata| metadata.is_dir());
    if names_folder {
        format!("{pattern}/**")
    } else {
        pattern.to_owned()
    }
}

#[cfg(test)]
mod tests;
