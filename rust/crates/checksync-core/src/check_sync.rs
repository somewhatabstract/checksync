//! Checking the sync tags of a run's files and reporting what's wrong with them.

use std::fs;
use std::path::Path;

use crate::exit_code::ExitCode;
use crate::marker_cache::{BuildCacheError, MarkerCache};
use crate::node_path::{node_normalize, node_relative};
use crate::options::{AutoFix, Options};
use crate::output::{Log, OutputSink, SinkError};

/// Checks the files the options name, writes what's wrong to `log`, and returns the exit code.
///
/// Globs and the paths in messages are relative to `cwd`, the working
/// folder. `launched_as` is the path checksync was started from, which the
/// messages give, relative to `cwd`, as the command that fixes tags. It can
/// also be a command, such as `npx checksync`, which they give as it is.
///
/// See [`ExitCode`] for what each result means.
pub fn run(options: &Options, cwd: &Path, launched_as: &Path, log: &mut dyn Log) -> ExitCode {
    let launch_string = node_relative(cwd, cwd, launched_as);
    check_sync(options, cwd, &launch_string.to_string_lossy(), log)
}

/// Checks the files the options name, writes what's wrong to `log`, and returns the exit code.
///
/// The include, exclude and ignore-file globs are relative to `cwd`, the
/// working folder, and so are the paths in messages. When the options
/// name a cache file to write, the cache is written there instead of the
/// tags being checked.
/// `launch_string` is the command that ran checksync. When the options ask
/// to fix tags, the files whose problems can all be fixed are fixed; a dry
/// run first says that no file will be changed, unless the options ask for
/// JSON.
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
    // With JSON, the report is all that goes to the output.
    if options.auto_fix == AutoFix::DryRun && options.output_cache.is_none() && !options.json {
        log.info("DRY-RUN: Files will not be modified");
    }
    if options.crab && !options.json {
        log.release_crab();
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
    if !options.json && cache.has_crab() {
        log.release_crab();
    }
    if let Some(path) = &options.output_cache {
        return output_cache(options, cwd, path, &cache, log);
    }
    // An error from processing the cache ends the run as a catastrophic failure.
    process_cache(options, cwd, launch_string, &cache, log).unwrap_or_else(|error| {
        log.error(&error.to_string());
        ExitCode::Catastrophic
    })
}

/// Writes the marker cache to `path`, or to the log with `--json`, and returns the exit code.
///
/// A relative `path` is relative to `cwd`, the working folder. Once the file is written, it says where.
///
/// When the file can't be written, it writes `Unable to output cache` and
/// returns [`ExitCode::Catastrophic`].
fn output_cache(
    options: &Options,
    cwd: &Path,
    path: &Path,
    cache: &MarkerCache,
    log: &mut dyn Log,
) -> ExitCode {
    let json = cache.to_json();
    if options.json {
        log.log(&json);
        return ExitCode::Success;
    }
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        node_normalize(&cwd.join(path))
    };
    if fs::write(&path, json).is_err() {
        log.error("Unable to output cache");
        return ExitCode::Catastrophic;
    }
    log.info(&format!("Cache written to {}", path.display()));
    ExitCode::Success
}

/// Reports the problems with each file in the cache, in order, and returns the code to exit with.
///
/// Paths in messages are relative to `cwd`, the working folder.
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
