//! Applying the fixes for a file's tags to the file itself.
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "autofix applies fixes in a later change")
)]

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

use crate::errors::FixAction;
use crate::lines::{decode_utf8, split_line_bytes};
use crate::types::LineEnding;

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
/// apply to one line, the first wins. With `dry_run`, nothing is written,
/// but the fixes that would apply are still returned.
///
/// Unlike the JavaScript, which writes every line back with a `\n` ending,
/// line endings are kept: every line no fix applies to is written back
/// byte for byte, a replaced line keeps its ending, and a file without a
/// final line break still has none afterwards (#665).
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
    let (contents, applied) = fixed_contents(&bytes, fixes);
    if !dry_run {
        handle.seek(SeekFrom::Start(0))?;
        handle.write_all(&contents)?;
        handle.set_len(contents.len() as u64)?;
    }
    Ok(applied)
}

/// Returns `bytes` with `fixes` applied, and the fixes that applied, in line order.
///
/// Lines end at `\r\n`, `\n` or a lone `\r`, as checksync reads them. A
/// line no fix applies to is copied byte for byte, with its own ending. A
/// replaced line keeps the ending of the line it replaces, and a deleted line
/// takes its ending with it. When the deleted line is the last one and has
/// no ending, the line before it loses its ending instead, so a file that
/// didn't end with a line break still doesn't.
fn fixed_contents<'a>(bytes: &[u8], fixes: &[&'a FixAction]) -> (Vec<u8>, Vec<&'a FixAction>) {
    let mut contents = Vec::with_capacity(bytes.len());
    let mut applied = Vec::new();
    // The length of the last ending written, to remove when the last line
    // goes and had none.
    let mut last_ending = 0;
    for (index, (line, ending)) in split_line_bytes(bytes).into_iter().enumerate() {
        let number = index + 1;
        let text = line_text(line, ending);
        let fix = fixes
            .iter()
            .copied()
            .find(|fix| fix.line() == number && fix.declaration() == text);
        let kept = match fix {
            Some(FixAction::Delete { .. }) => {
                if ending == LineEnding::None {
                    contents.truncate(contents.len() - last_ending);
                }
                None
            }
            Some(FixAction::Replace { text, .. }) => Some(text.as_bytes()),
            None => Some(line),
        };
        if let Some(kept) = kept {
            contents.extend_from_slice(kept);
            contents.extend_from_slice(ending.as_str().as_bytes());
            last_ending = ending.as_str().len();
        }
        applied.extend(fix);
    }
    (contents, applied)
}

/// Returns a line's text as checksync reads it, decoded as UTF-8.
///
/// Decoding each line on its own gives the same text as decoding the whole
/// file, as checksync's parser does, since no line ending can be part of a
/// UTF-8 sequence. Only the last line, the one without an ending, drops an
/// incomplete sequence at its end rather than replacing it.
fn line_text(line: &[u8], ending: LineEnding) -> String {
    if ending == LineEnding::None {
        decode_utf8(line)
    } else {
        String::from_utf8_lossy(line).into_owned()
    }
}

#[cfg(test)]
mod tests;
