//! The checksync command-line tool.

mod args;
mod color;

use std::ffi::OsString;
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;

use checksync_core::{ExitCode, Format, Log, Logger, Options};

use args::parse_args;
use color::use_color;

fn main() -> std::process::ExitCode {
    let color = use_color(
        std::env::var_os("NO_COLOR").as_deref(),
        std::env::var_os("FORCE_COLOR").as_deref(),
        std::env::var_os("TERM").as_deref(),
        io::stdout().is_terminal(),
    );
    run(
        std::env::args_os(),
        std::env::current_dir(),
        color,
        io::stdout().lock(),
        io::stderr().lock(),
    )
    .into()
}

/// Runs checksync with the given command line, and returns the exit code.
///
/// `args` starts with the path checksync was started from, as the operating
/// system gives it. `cwd` is the working folder, or the error from reading
/// it. Messages go to `out`, the standard output, and `err`, the standard
/// error, and they're colored when `color` is `true`.
fn run(
    args: impl IntoIterator<Item = OsString>,
    cwd: io::Result<PathBuf>,
    color: bool,
    out: impl Write,
    err: impl Write,
) -> ExitCode {
    let mut log = Logger::new(out, err, Format::new(color), false);
    let mut args = args.into_iter();
    let launched_as = PathBuf::from(args.next().unwrap_or_else(|| "checksync".into()));
    let include_globs = match parse_args(args.map(|arg| arg.to_string_lossy().into_owned())) {
        Ok(globs) => globs,
        Err(error) => {
            log.error(&error.to_string());
            return ExitCode::UnknownArgs;
        }
    };
    let cwd = match cwd {
        Ok(cwd) => cwd,
        Err(error) => {
            log.error(&format!("Could not read the working folder: {error}"));
            return ExitCode::Catastrophic;
        }
    };
    checksync_core::run(&Options::new(include_globs), &cwd, &launched_as, &mut log)
}

#[cfg(test)]
mod tests;
