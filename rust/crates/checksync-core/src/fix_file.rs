//! Applying the fixes for a file's tags to the file itself.
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "autofix applies fixes in a later change")
)]

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

use crate::errors::FixAction;
use crate::lines::{decode_utf8, split_lines};

/// A file that can be read, rewritten and shortened.
///
/// It's a trait so that tests can stand in for a file whose reads and writes
/// fail.
trait Rewritable: Read + Write + Seek {
    /// Truncates or extends the file to `len` bytes.
    fn set_len(&mut self, len: u64) -> io::Result<()>;
}

impl Rewritable for File {
    fn set_len(&mut self, len: u64) -> io::Result<()> {
        File::set_len(self, len)
    }
}

/// Applies `fixes` to `file`, and returns the fixes it applied, in line order.
///
/// This is the JavaScript `fixFile`. A fix applies to the line it names, as
/// long as that line's text is still the fix's declaration; when two fixes
/// apply to one line, the first wins. Every line is written back with a `\n`
/// ending, whatever ending it had. With `dry_run`, nothing is written, but
/// the fixes that would apply are still returned.
///
/// The file is opened for writing even for a dry run, as in the JavaScript,
/// so a file that can't be written fails either way. With no fixes, the file
/// isn't opened at all.
///
/// # Errors
///
/// Returns the error from opening, reading or writing the file. A write
/// that fails part way through can leave the file partly rewritten.
pub(crate) fn fix_file<'a>(
    file: &Path,
    fixes: &[&'a FixAction],
    dry_run: bool,
) -> io::Result<Vec<&'a FixAction>> {
    if fixes.is_empty() {
        return Ok(Vec::new());
    }
    let mut handle = OpenOptions::new().read(true).write(true).open(file)?;
    fix_handle(&mut handle, fixes, dry_run)
}

/// Applies `fixes` to the open file `handle`, as [`fix_file`] does.
fn fix_handle<'a>(
    handle: &mut dyn Rewritable,
    fixes: &[&'a FixAction],
    dry_run: bool,
) -> io::Result<Vec<&'a FixAction>> {
    let mut bytes = Vec::new();
    handle.read_to_end(&mut bytes)?;
    let (contents, applied) = fixed_contents(&decode_utf8(&bytes), fixes);
    if !dry_run {
        handle.seek(SeekFrom::Start(0))?;
        handle.write_all(contents.as_bytes())?;
        handle.set_len(contents.len() as u64)?;
    }
    Ok(applied)
}

/// Returns `text` with `fixes` applied, and the fixes that applied, in line order.
fn fixed_contents<'a>(text: &str, fixes: &[&'a FixAction]) -> (String, Vec<&'a FixAction>) {
    let mut contents = String::with_capacity(text.len());
    let mut applied = Vec::new();
    for (index, line) in split_lines(text).iter().enumerate() {
        let number = index + 1;
        let fix = fixes
            .iter()
            .copied()
            .find(|fix| fix.line() == number && fix.declaration() == line.text);
        match fix {
            Some(FixAction::Delete { .. }) => {}
            Some(FixAction::Replace { text, .. }) => {
                contents.push_str(text);
                contents.push('\n');
            }
            None => {
                contents.push_str(&line.text);
                contents.push('\n');
            }
        }
        applied.extend(fix);
    }
    (contents, applied)
}

#[cfg(test)]
mod tests;
