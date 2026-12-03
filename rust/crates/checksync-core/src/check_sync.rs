//! Checking the sync tags of a run's files and reporting what's wrong with them.
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the command-line tool checks a run in a later change"
    )
)]

use std::path::Path;

use crate::exit_code::ExitCode;
use crate::marker_cache::{BuildCacheError, MarkerCache};
use crate::options::Options;
use crate::output::{DifferentRootsError, Log, OutputSink};

/// Checks the files the options name, writes what's wrong to `log`, and returns the exit code.
///
/// This is the JavaScript `checkSync` for a run that neither reads nor writes
/// a cache file and doesn't fix tags. It doesn't yet write the verbose
/// messages that the JavaScript `getFiles` writes. The include, exclude and ignore-file
/// globs are relative to `cwd`, the working folder, and so are the paths in
/// messages. `launch_string` is the command that ran checksync.
///
/// When no file matches, it writes `No matching files` and returns
/// [`ExitCode::NoFiles`]. When finding the files fails, or two files have the
/// same path from different roots, it writes an error and returns
/// [`ExitCode::Catastrophic`].
pub(crate) fn check_sync(
    options: &Options,
    cwd: &Path,
    launch_string: &str,
    log: &mut dyn Log,
) -> ExitCode {
    let cache = match MarkerCache::build(options, cwd) {
        Ok(cache) => cache,
        Err(BuildCacheError::NoFiles) => {
            log.error("No matching files");
            return ExitCode::NoFiles;
        }
        Err(BuildCacheError::Files(_)) => {
            log.error("Unexpected catastrophic error");
            return ExitCode::Catastrophic;
        }
    };
    // The JavaScript doesn't catch an error from processing the cache, so
    // the command line writes it, with a stack trace.
    process_cache(options, cwd, launch_string, &cache, log).unwrap_or_else(|error| {
        log.error(&error.to_string());
        ExitCode::Catastrophic
    })
}

/// Reports the problems with each file in the cache, in order, and returns the code to exit with.
///
/// This is the JavaScript `processCache`. Paths in messages are relative to
/// `cwd`, the working folder.
///
/// # Errors
///
/// Returns a [`DifferentRootsError`] when two files have the same path from
/// different roots. The files before them have been reported, but the
/// summary hasn't been written.
fn process_cache(
    options: &Options,
    cwd: &Path,
    launch_string: &str,
    cache: &MarkerCache,
    log: &mut dyn Log,
) -> Result<ExitCode, DifferentRootsError> {
    let mut sink = OutputSink::new(options, cwd, launch_string, log);
    for (file, _) in cache.iter() {
        let found = cache.errors_for_file(options, cwd, file);
        sink.add_file(file, &found.errors, found.failure.as_ref())?;
    }
    Ok(sink.end())
}

#[cfg(test)]
mod tests;
