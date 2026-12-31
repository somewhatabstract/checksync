//! The checksync command-line tool.

mod args;
mod ci;
mod color;
mod crab;
mod github;
mod help;
mod launch;
mod platform;

use std::ffi::OsString;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

use checksync_core::{
    ExitCode, Format, GivenOptions, Log, Logger, Progress, VERSION, enter_folder, resolve_options,
};
use terminal_size::terminal_size_of;

use args::{Args, parse_args};
use ci::is_ci;
use color::use_color;
use crab::{Beach, CrabLog};
use github::annotation_workspace;
use help::help_text;
use launch::{PackageManagerEnv, package_command};
use platform::version_line;

/// The memory allocator of the static Linux build.
///
/// musl's own allocator makes threads wait for each other, which makes a
/// run over a large repository several times slower.
#[cfg(target_env = "musl")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> std::process::ExitCode {
    let color = use_color(
        std::env::var_os("NO_COLOR").as_deref(),
        std::env::var_os("FORCE_COLOR").as_deref(),
        std::env::var_os("TERM").as_deref(),
        io::stdout().is_terminal(),
    );
    let annotate_from = annotation_workspace(
        std::env::var_os("GITHUB_ACTIONS").as_deref(),
        std::env::var_os("GITHUB_WORKSPACE").as_deref(),
    );
    let beach = Beach::find(
        io::stderr(),
        || terminal_size_of(io::stderr()),
        io::stdout().is_terminal(),
        std::env::var_os("TERM").as_deref(),
    );
    let in_ci = is_ci(
        std::env::var_os("CI").as_deref(),
        std::env::var_os("GITHUB_ACTIONS").as_deref(),
    );
    run(
        std::env::args_os(),
        &PackageManagerEnv {
            user_agent: std::env::var_os("npm_config_user_agent"),
            path: std::env::var_os("PATH"),
        },
        std::env::current_dir(),
        color,
        annotate_from,
        in_ci,
        beach,
        io::stdout().lock(),
        // Not locked, since the crab writes to it too.
        io::stderr(),
    )
    .into()
}

/// Runs checksync with the given command line, and returns the exit code.
///
/// `args` starts with the path checksync was started from, as the operating
/// system gives it. `env` tells which package manager ran checksync, if
/// one did, as [`package_command`] takes it. `cwd` is the working folder,
/// or the error from reading it. Messages go to `out`, the standard output,
/// and `err`, the standard error, and they're colored when `color` is `true`.
/// When `annotate_from` is a folder, each problem is also annotated for GitHub
/// Actions, with its file's path relative to that folder. A relative or empty
/// folder is taken from the process's working folder, not from `cwd`. With
/// JSON output, whether `--json` or the configuration file asks for it,
/// nothing is annotated, since annotations would break the JSON. With
/// `--version` or `--help`, only the version or the help text is written, to
/// `out`, and nothing is checked. Likewise, with `--print-config`, only the
/// resolved settings are written, as the JSON of a configuration file, and
/// `--verbose` is ignored. Otherwise, with `--verbose`, the exit code is
/// written last. Progress is shown on `beach`, if there is one, and it's gone
/// by the time this returns. When `in_ci` is `true`, no progress is shown,
/// whatever the settings ask for, since a CI log would keep every drawing.
///
/// The running version and platform are written to `err` before anything
/// else, even when the command line is wrong, since a stale binary that
/// doesn't know a newer option is when they matter most.
#[expect(
    clippy::too_many_arguments,
    reason = "one argument for each part of the process that a run uses"
)]
fn run(
    args: impl IntoIterator<Item = OsString>,
    env: &PackageManagerEnv,
    cwd: io::Result<PathBuf>,
    color: bool,
    annotate_from: Option<PathBuf>,
    in_ci: bool,
    beach: Option<Beach>,
    out: impl Write,
    mut err: impl Write,
) -> ExitCode {
    let mut args = args.into_iter();
    let launched_as = PathBuf::from(args.next().unwrap_or_else(|| "checksync".into()));
    let launched_as = match package_command(&launched_as, env) {
        Some(command) => PathBuf::from(command),
        None => launched_as,
    };
    // Like the logger, a line that can't be written is dropped.
    let _ = writeln!(err, "{}", version_line());
    let mut log = Logger::new(out, err, Format::new(color), false);
    let parsed = match parse_args(args.map(|arg| arg.to_string_lossy().into_owned())) {
        Ok(parsed) => parsed,
        Err(error) => {
            log.error(&error.to_string());
            return ExitCode::UnknownArgs;
        }
    };
    // Verbose messages go to the standard output, where they'd break the
    // printed settings.
    log = log.with_verbose(parsed.verbose && !parsed.print_config);
    if let Some(workspace) = annotate_from {
        log = log.annotating(workspace);
    }
    let mut log = CrabLog::new(log, beach);
    let code = run_parsed(parsed, cwd, &launched_as, in_ci, &mut log);
    log.verbose(&|| Some(format!("Exiting with code {}: {}", code as u8, code.name())));
    log.finish();
    code
}

/// Does what a command line that was read without problems asks, and
/// returns the exit code.
///
/// `cwd` is the working folder, or the error from reading it, and
/// `launched_as` is the path checksync was started from, or the command that a
/// package manager runs it with. With `--cwd`, the run starts in the folder it
/// names instead, relative to `cwd`. When `in_ci` is `true`, no progress is
/// shown, though printed settings still give the progress they ask for.
fn run_parsed(
    parsed: Args,
    cwd: io::Result<PathBuf>,
    launched_as: &Path,
    in_ci: bool,
    log: &mut dyn Log,
) -> ExitCode {
    if parsed.version {
        log.log(VERSION);
        return ExitCode::Success;
    }
    if parsed.help {
        let help = help_text(log.format());
        log.log(&help);
        return ExitCode::Success;
    }
    let cwd = match cwd {
        Ok(cwd) => cwd,
        Err(error) => {
            log.error(&format!("Could not read the working folder: {error}"));
            return ExitCode::Catastrophic;
        }
    };
    let given = GivenOptions {
        include_globs: parsed.globs,
        exclude_globs: parsed.ignore.map(|ignore| split_list(&ignore, ';')),
        ignore_files: parsed.ignore_files.map(|files| split_list(&files, ';')),
        comments: parsed.comments.map(|comments| split_list(&comments, ' ')),
        allow_empty_tags: parsed.allow_empty_tags,
        root_marker: parsed.root_marker,
        json: parsed.json,
        update_tags: parsed.update_tags,
        dry_run: parsed.dry_run,
        migrate: parsed.migrate,
        progress: parsed.progress,
        output_cache: parsed.output_cache,
        config: parsed.config,
        root: parsed.root.map(PathBuf::from),
    };
    let start = match parsed.cwd {
        Some(folder) => match enter_folder(&cwd, Path::new(&folder), log) {
            Ok(start) => start,
            Err(code) => return code,
        },
        None => cwd.clone(),
    };
    let (options, run_folder) = match resolve_options(given, &start, log) {
        Ok(resolved) => resolved,
        Err(code) => return code,
    };
    if parsed.print_config {
        log.log(&options.to_config_json(&run_folder));
        return ExitCode::Success;
    }
    let options = if in_ci {
        options.with_progress(Progress::None)
    } else {
        options
    };
    // A path that checksync was started from is relative to the folder it
    // started in, which the run may not be in. A command isn't a path, so it
    // stays as it is.
    let launched_as = if launched_as.components().count() > 1 {
        cwd.join(launched_as)
    } else {
        launched_as.to_path_buf()
    };
    checksync_core::run(&options, &run_folder, &launched_as, log)
}

/// Returns the items of a list given as one argument, split at `separator`,
/// leaving out empty ones.
fn split_list(list: &str, separator: char) -> Vec<String> {
    list.split(separator)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests;
