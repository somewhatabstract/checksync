//! Checking the sync tags of a run's files and reporting what's wrong with them.

use std::path::Path;

use crate::exit_code::ExitCode;
use crate::marker_cache::{BuildCacheError, MarkerCache};
use crate::node_path::node_relative;
use crate::options::{AutoFix, Options};
use crate::output::{Log, OutputSink, SinkError};

/// Checks the files the options name, writes what's wrong to `log`, and returns the exit code.
///
/// Globs and the paths in messages are relative to `cwd`, the working
/// folder. `launched_as` is the path checksync was started from, which the
/// messages give, relative to `cwd`, as the command that fixes tags.
///
/// See [`ExitCode`] for what each result means.
pub fn run(options: &Options, cwd: &Path, launched_as: &Path, log: &mut dyn Log) -> ExitCode {
    let launch_string = node_relative(cwd, cwd, launched_as);
    check_sync(options, cwd, &launch_string.to_string_lossy(), log)
}

/// Checks the files the options name, writes what's wrong to `log`, and returns the exit code.
///
/// This is the JavaScript `checkSync` for a run that neither reads nor writes
/// a cache file. The include, exclude and ignore-file globs are relative to
/// `cwd`, the working folder, and so are the paths in messages.
/// `launch_string` is the command that ran checksync. When the options ask
/// to fix tags, the files whose problems can all be fixed are fixed; a dry
/// run first says that no file will be changed.
///
/// When no file matches, it writes `No matching files` and returns
/// [`ExitCode::NoFiles`]. When finding the files fails, two files have the
/// same path from different roots, or a file can't be fixed, it writes an
/// error and returns [`ExitCode::Catastrophic`].
pub(crate) fn check_sync(
    options: &Options,
    cwd: &Path,
    launch_string: &str,
    log: &mut dyn Log,
) -> ExitCode {
    if options.auto_fix == AutoFix::DryRun {
        log.info("DRY-RUN: Files will not be modified");
    }
    let cache = match MarkerCache::build(options, cwd, log) {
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
/// Returns a [`SinkError`] when two files have the same path from different
/// roots, or a file's tags can't be fixed. The files before then have been
/// reported, but the summary hasn't been written.
fn process_cache(
    options: &Options,
    cwd: &Path,
    launch_string: &str,
    cache: &MarkerCache,
    log: &mut dyn Log,
) -> Result<ExitCode, SinkError> {
    let mut sink = OutputSink::new(options, cwd, launch_string, log);
    for (file, _) in cache.iter() {
        let found = cache.errors_for_file(options, cwd, file);
        sink.add_file(file, &found.errors, found.failure.as_ref())?;
    }
    Ok(sink.end())
}

#[cfg(test)]
mod tests;
