//! Fixing the tags of each file whose problems can all be fixed.

use std::fmt;
use std::path::{Path, PathBuf};

use super::OutputSink;
use crate::errors::{ErrorDetails, FixAction};
use crate::fix_file::fix_file;
use crate::options::AutoFix;

/// Why a file's tags couldn't be fixed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FixFileError {
    /// The file, relative to the working folder.
    file: PathBuf,
    /// The operating system's message for the failure.
    detail: String,
}

impl fmt::Display for FixFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Unable to fix {}: {}", self.file.display(), self.detail)
    }
}

impl std::error::Error for FixFileError {}

impl OutputSink<'_> {
    /// Fixes the tags of `file`, whose problems are `errors`, and writes each fix made.
    ///
    /// This is the fixing half of the JavaScript `OutputSink.endFile`. A file
    /// is only fixed when the options ask to fix tags and every one of its
    /// problems can be fixed. For a dry run, the fixes that would be made are
    /// written, but the file isn't changed.
    ///
    /// When the options ask for JSON, nothing is written, since the JSON
    /// report goes to the same stream. The JavaScript writes the fixes there
    /// anyway, which breaks the JSON; leaving them out is a deliberate
    /// difference, recorded in #2617.
    ///
    /// # Errors
    ///
    /// Returns a [`FixFileError`] when the file can't be read or written.
    pub(super) fn fix(&mut self, file: &Path, errors: &[ErrorDetails]) -> Result<(), FixFileError> {
        if errors.is_empty()
            || self.options.auto_fix == AutoFix::Off
            || self.unfixable_files.contains(file)
        {
            return Ok(());
        }
        let json = self.options.json;
        if !json {
            // The JavaScript writes this as it starts fixing a file.
            let message = self.file_message(file, "File has errors; skipping auto-fix", None);
            self.log.verbose(&|| Some(message.clone()));
        }
        let fixes: Vec<&FixAction> = errors
            .iter()
            .filter_map(|error| error.fix.as_ref())
            .collect();
        let applied = fix_file(
            &self.cwd.join(file),
            &fixes,
            self.options.auto_fix == AutoFix::DryRun,
        )
        .map_err(|error| FixFileError {
            file: self.cwd_relative(file),
            detail: error.to_string(),
        })?;
        let format = self.log.format();
        for fix in applied.into_iter().filter(|_| !json) {
            let message = self.file_message(file, fix.description(), Some(fix.line()));
            self.log.log(&format.fix(&message));
        }
        Ok(())
    }
}
