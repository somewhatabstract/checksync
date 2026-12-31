//! Reporting each file's problems and a summary.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use indexmap::{IndexMap, IndexSet};

use super::{Annotation, Level, Log};
use crate::errors::{ErrorCode, ErrorDetails};
use crate::exit_code::ExitCode;
use crate::node_path::node_relative;
use crate::options::{AutoFix, Options, RootFinder};
use crate::relative_path::DEFAULT_ROOT_MARKER;
use crate::types::RootMarkerError;
use autofix::FixFileError;
use report::JsonReport;

/// The comment styles checksync recognizes when none are configured.
const DEFAULT_COMMENTS: [&str; 3] = ["#", "//", "{/*"];

/// Why two files can't be checked in the same run.
///
/// Files are told apart by their paths from their root, so two files under
/// different roots can have the same path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DifferentRootsError {
    /// The file being reported, relative to the working folder.
    file: PathBuf,
    /// The file already reported with the same path from its root, relative
    /// to the working folder.
    other_file: PathBuf,
    /// The name of the root marker.
    root_marker: String,
}

impl fmt::Display for DifferentRootsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Cannot check {} and {} in the same run: they are under different root folders \
             (the closest folders above them containing {}). Check them separately, or set \
             --root-marker (or rootMarker in your configuration) to a file that only a folder \
             above both of them contains.",
            self.file.display(),
            self.other_file.display(),
            self.root_marker
        )
    }
}

impl std::error::Error for DifferentRootsError {}

/// Why reporting a file stopped the run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SinkError {
    /// The file has the same path from its root as a file already reported.
    DifferentRoots(DifferentRootsError),
    /// The file's tags couldn't be fixed.
    Fix(FixFileError),
}

impl fmt::Display for SinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DifferentRoots(error) => error.fmt(f),
            Self::Fix(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for SinkError {}

/// Reports the problems found in each file, then sums them up.
///
/// Problems that can't be fixed automatically are written as errors as
/// they're reported. Fixable ones are written as mismatches, migrations or
/// warnings. Paths are shown relative to the working folder.
///
/// When the options ask for JSON, nothing is written for each problem.
/// Instead, the summary is a JSON report of every problem, by file.
///
/// When the options ask to fix tags, fixable problems aren't written either.
/// Instead, each file whose problems can all be fixed is fixed once its
/// problems are reported, and each fix is written as it's made.
pub(crate) struct OutputSink<'a> {
    options: &'a Options,
    roots: RootFinder<'a>,
    cwd: &'a Path,
    launch_string: &'a str,
    log: &'a mut dyn Log,
    /// The files reported with problems, by their paths from their root.
    files_by_key: HashMap<PathBuf, PathBuf>,
    fixable_files: IndexSet<PathBuf>,
    unfixable_files: IndexSet<PathBuf>,
    /// The problems in each file that has any, by its path from its root,
    /// kept only for a JSON report.
    errors_by_file: IndexMap<String, Vec<ErrorDetails>>,
    /// The files rewritten, by their paths from their root, in the order
    /// fixed, kept only for a JSON report.
    fixed_files: Vec<String>,
}

impl<'a> OutputSink<'a> {
    /// Creates a sink that writes to `log`.
    ///
    /// `cwd` is the working folder, and `launch_string` is the command that
    /// ran checksync, which the summary shows in the command that fixes the
    /// problems found.
    #[must_use]
    pub(crate) fn new(
        options: &'a Options,
        cwd: &'a Path,
        launch_string: &'a str,
        log: &'a mut dyn Log,
    ) -> Self {
        Self {
            options,
            roots: RootFinder::new(options),
            cwd,
            launch_string,
            log,
            files_by_key: HashMap::new(),
            fixable_files: IndexSet::new(),
            unfixable_files: IndexSet::new(),
            errors_by_file: IndexMap::new(),
            fixed_files: Vec::new(),
        }
    }

    /// Reports one file's problems, and the root that stopped checking it, if one did.
    ///
    /// The problems are reported in order. A `failure` is written as an error
    /// after them, without a stack trace, and annotated unless the options
    /// ask for JSON.
    ///
    /// When the options ask to fix tags, and every problem can be fixed, the
    /// file is fixed after that.
    ///
    /// # Errors
    ///
    /// Returns [`SinkError::DifferentRoots`], reporting nothing, when `file`
    /// has the same path from its root as a file already reported with
    /// problems. The same file is never added twice, since the cache has one
    /// entry for each path, so this is always a different file under another
    /// root.
    ///
    /// Returns [`SinkError::Fix`] when the file's tags can't be fixed, after
    /// its problems have been reported.
    pub(crate) fn add_file(
        &mut self,
        file: &Path,
        errors: &[ErrorDetails],
        failure: Option<&RootMarkerError>,
    ) -> Result<(), SinkError> {
        let key = self
            .roots
            .root_relative(file)
            .unwrap_or_else(|_| file.to_path_buf());
        if let Some(other_file) = self.files_by_key.get(&key) {
            return Err(SinkError::DifferentRoots(DifferentRootsError {
                file: self.cwd_relative(file),
                other_file: self.cwd_relative(other_file),
                root_marker: self
                    .options
                    .root_marker
                    .clone()
                    .unwrap_or_else(|| DEFAULT_ROOT_MARKER.to_owned()),
            }));
        }
        for error in errors {
            self.add_error(file, error);
        }
        if let Some(failure) = failure {
            let message = format!(
                "{} update encountered error: Error: {failure}",
                self.cwd_relative(file).display()
            );
            self.log.error(&message);
            // Annotations are written to the standard output, where they'd
            // break the JSON.
            if !self.options.json {
                let message = failure.to_string();
                self.log.annotate(&Annotation {
                    level: Level::Error,
                    file: &self.cwd.join(file),
                    line: None,
                    title: "checksync",
                    message: &message,
                });
            }
        }
        let fixed = self.fix(file, errors).map_err(SinkError::Fix)?;
        // A file without problems isn't remembered, so a file with the same
        // path from another root can still be reported.
        if !errors.is_empty() {
            if self.options.json {
                let name = key.to_string_lossy().into_owned();
                if fixed {
                    self.fixed_files.push(name.clone());
                }
                self.errors_by_file.insert(name, errors.to_vec());
            }
            self.files_by_key.insert(key, file.to_path_buf());
        }
        Ok(())
    }

    /// Writes the summary of the problems reported, and returns the code to exit with.
    ///
    /// The summary gives the command that updates the tags of the files with
    /// fixable problems, and lists the files with problems that can't be
    /// fixed. Problems that can't be fixed exit with
    /// [`ExitCode::ParseErrors`], and fixable ones with
    /// [`ExitCode::DesynchronizedBlocks`].
    ///
    /// When the options ask to fix tags, the summary says how many files were
    /// fixed instead, or for a dry run, how many would have been and the
    /// command that fixes them. Fixed problems don't change the exit code.
    ///
    /// When the options ask for JSON, the summary is the JSON report instead,
    /// written as a message, after an error if any problem can't be fixed.
    /// When fixing, but not for a dry run, the report lists the files fixed.
    #[must_use]
    pub(crate) fn end(mut self) -> ExitCode {
        if self.options.json {
            return self.end_json();
        }
        if !self.fixable_files.is_empty() {
            self.end_fixable();
        }
        if !self.unfixable_files.is_empty() {
            let files: Vec<String> = self
                .unfixable_files
                .iter()
                .map(|file| self.cwd_relative(file).to_string_lossy().into_owned())
                .collect();
            let heading = if self.options.auto_fix == AutoFix::Off {
                "🛑  Unfixable errors found. Fix the errors in these files and try again."
            } else {
                "🛑  Could not update all tags due to unfixable errors. Fix the errors in these \
                 files and try again."
            };
            self.log.log("");
            self.log.group(heading);
            self.log.log(&files.join("\n"));
            self.log.group_end();
        }
        let code = self.exit_code();
        if code == ExitCode::Success {
            self.log.reveal("🎉  Everything is in sync!");
        }
        code
    }

    /// Writes how to update the tags of the files with fixable problems, or that they were fixed.
    fn end_fixable(&mut self) {
        let launch_string = self.full_launch_string();
        let count = self.fixable_files.len();
        match self.options.auto_fix {
            AutoFix::Off => {
                let heading = if self.unfixable_files.is_empty() {
                    "🛠  Desynchronized blocks detected. Check them and update as required \
                     before resynchronizing:"
                } else {
                    "🛑  Desynchronized blocks detected and parsing errors were found. Fix the \
                     errors, update the blocks, then update the sync-start tags using:"
                };
                self.log.log("");
                self.log.group(heading);
                self.log.log("");
                self.log.log(&launch_string);
                self.log.group_end();
            }
            AutoFix::DryRun => {
                let heading = format!("{count} file(s) would have been fixed.\nTo fix, run:");
                self.log.log("");
                self.log.group(&heading);
                self.log.log(&launch_string);
                self.log.group_end();
            }
            AutoFix::On => self.log.info(&format!("Fixed issues in {count} file(s)")),
        }
    }

    /// Writes the JSON report of the problems reported, and returns the code to exit with.
    fn end_json(self) -> ExitCode {
        if !self.unfixable_files.is_empty() {
            self.log.error(if self.options.auto_fix == AutoFix::Off {
                "🛑  Unfixable errors found. Fix the errors and try again."
            } else {
                "🛑  Could not update all tags due to unfixable errors. Fix the errors and try \
                 again."
            });
        }
        // Only files that were rewritten, so it's left out when nothing could be.
        let fixed = (self.options.auto_fix == AutoFix::On).then_some(&self.fixed_files[..]);
        let report = JsonReport::new(self.full_launch_string(), &self.errors_by_file, fixed);
        self.log.log(&report.to_json());
        self.exit_code()
    }

    /// Returns the code to exit with for the problems reported.
    fn exit_code(&self) -> ExitCode {
        if !self.unfixable_files.is_empty() {
            ExitCode::ParseErrors
        } else if !self.fixable_files.is_empty() && self.options.auto_fix == AutoFix::Off {
            ExitCode::DesynchronizedBlocks
        } else {
            ExitCode::Success
        }
    }

    /// Records one problem in `file`, and writes it unless the options ask for JSON.
    ///
    /// It's annotated as well, at the level its message is written at, with
    /// mismatched checksums as errors. A fixable problem isn't written or
    /// annotated when the options ask to fix tags, since it's about to be
    /// fixed, and the fix is reported instead.
    fn add_error(&mut self, file: &Path, error: &ErrorDetails) {
        if error.fix.is_some() {
            self.fixable_files.insert(file.to_path_buf());
        } else {
            self.unfixable_files.insert(file.to_path_buf());
        }
        // Fixable problems aren't written when they're being fixed.
        if self.options.json || (error.fix.is_some() && self.options.auto_fix != AutoFix::Off) {
            return;
        }
        let format = self.log.format();
        let (level, line) = if let Some(fix) = &error.fix {
            let line = Some(fix.line());
            let message = self.file_message(file, &error.reason, line);
            match error.code {
                ErrorCode::MismatchedChecksum => {
                    self.log.log(&format.mismatch(&message));
                    (Level::Error, line)
                }
                ErrorCode::PendingMigration => {
                    self.log.log(&format.migrate(&message));
                    (Level::Warning, line)
                }
                _ => {
                    self.log.warn(&message);
                    (Level::Warning, line)
                }
            }
        } else {
            let line = error.location.map(|location| location.line);
            let message = self.file_message(file, &error.reason, line);
            self.log.error(&message);
            (Level::Error, line)
        };
        let title = format!("checksync: {}", error.code.as_str());
        self.log.annotate(&Annotation {
            level,
            file: &self.cwd.join(file),
            line,
            title: &title,
            message: &error.reason,
        });
    }

    /// Returns a message about a line of a file.
    ///
    /// The file and line come first, then each sentence of the message on a
    /// line of its own, and then an empty line. A line of `None` or 0 isn't
    /// shown.
    fn file_message(&self, file: &Path, message: &str, line: Option<usize>) -> String {
        let mut reference = OsString::from(file);
        if let Some(line) = line.filter(|&line| line != 0) {
            reference.push(format!(":{line}"));
        }
        let reference = self
            .log
            .format()
            .cwd_file_path(self.cwd, Path::new(&reference));
        format!(
            "{reference}\n{}\n",
            message.split(". ").collect::<Vec<_>>().join("\n")
        )
    }

    /// Returns the command that updates the tags of the files with fixable problems.
    ///
    /// It has the comment styles when they aren't the default ones, and the
    /// root folder, relative to the working folder, or else the root marker
    /// when one is configured, so that it finds the same tags.
    fn full_launch_string(&self) -> String {
        let mut parts = vec![self.launch_string.to_owned()];
        let comments = js_sorted(&self.options.comments).join(" ");
        if comments != js_sorted(&DEFAULT_COMMENTS).join(" ") {
            parts.push("-c".to_owned());
            parts.push(format!("\"{comments}\""));
        }
        if let Some(root) = &self.options.root {
            let relative = self.cwd_relative(root);
            let relative = if relative.as_os_str().is_empty() {
                ".".into()
            } else {
                relative.to_string_lossy().into_owned()
            };
            parts.push("--root".to_owned());
            parts.push(format!("\"{relative}\""));
        } else if let Some(root_marker) = &self.options.root_marker {
            parts.push("-m".to_owned());
            parts.push(format!("\"{root_marker}\""));
        }
        parts.push("-u".to_owned());
        let files: Vec<String> = self
            .fixable_files
            .iter()
            .map(|file| self.cwd_relative(file).to_string_lossy().into_owned())
            .collect();
        parts.push(files.join(" "));
        parts.join(" ")
    }

    fn cwd_relative(&self, file: &Path) -> PathBuf {
        node_relative(self.cwd, self.cwd, file)
    }
}

/// Sorts strings by UTF-16 code unit.
fn js_sorted<S: AsRef<str>>(values: &[S]) -> Vec<&str> {
    let mut sorted: Vec<&str> = values.iter().map(AsRef::as_ref).collect();
    sorted.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    sorted
}

mod autofix;
mod report;
#[cfg(test)]
mod tests;
