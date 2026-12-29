//! Combining the command line's options with a configuration file's.

use std::io;
use std::path::{Path, PathBuf};

use super::{ConfigFile, find_config_file};
use crate::exit_code::ExitCode;
use crate::glob::path_to_pattern;
use crate::migration::{MigrationMode, MigrationOptions};
use crate::node_path::{node_normalize, node_relative};
use crate::options::Options;
use crate::output::Log;

/// Where a run's configuration file comes from.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ConfigSource {
    /// The configuration file that applies to the working folder is looked
    /// for, and none is used if there isn't one.
    #[default]
    Find,
    /// The configuration file at this path is used. A relative path is
    /// relative to the working folder.
    File(PathBuf),
    /// No configuration file is used.
    Skip,
}

/// The options given on the command line, each `None` when it isn't given.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GivenOptions {
    /// The paths and globs of the files to check, which is empty when none
    /// are given.
    pub include_globs: Vec<String>,
    /// The globs of files and folders to leave out.
    pub exclude_globs: Option<Vec<String>>,
    /// The paths and globs of `.gitignore`-style files naming files to leave
    /// out.
    pub ignore_files: Option<Vec<String>>,
    /// The strings that can start a tag's line.
    pub comments: Option<Vec<String>>,
    /// Whether a tagged block may have no content.
    pub allow_empty_tags: Option<bool>,
    /// The name of the file that marks the root folder. An empty name means
    /// the default.
    pub root_marker: Option<String>,
    /// Whether to write the problems found as JSON.
    pub json: Option<bool>,
    /// Whether to fix tags.
    pub update_tags: Option<bool>,
    /// Whether to only report the fixes that would be made.
    pub dry_run: Option<bool>,
    /// Which tags the configuration file's migration applies to.
    pub migrate: Option<MigrationMode>,
    /// The file to write the marker cache to, which is empty for the default.
    pub output_cache: Option<String>,
    /// Where the configuration file comes from.
    pub config: ConfigSource,
}

/// Returns the settings for a run, and the folder it runs in.
///
/// `cwd` is the absolute path of the working folder. The configuration file
/// is found or read as `given.config` says, and when there is one, the run
/// happens in its folder, with links in that folder's path resolved, so
/// the paths it gives work wherever checksync starts. Each option comes
/// from `given` when it's there, then from the configuration file, and
/// otherwise is the default. With no include globs from either, every file
/// below `cwd` is checked, or every file below the configuration file's
/// folder when `cwd` isn't inside it. A migration needs the configuration
/// file's mappings, and `given.migrate` only changes which tags it applies
/// to. Each step is written to `log` as a verbose message.
///
/// # Errors
///
/// Returns [`ExitCode::BadConfig`] when the configuration file can't be
/// used, after writing its problems to `log`.
pub fn resolve_options(
    given: GivenOptions,
    cwd: &Path,
    log: &mut dyn Log,
) -> Result<(Options, PathBuf), ExitCode> {
    // An empty marker would name every folder, so it means the default.
    let root_marker = given.root_marker.filter(|marker| !marker.is_empty());
    let config_path = match given.config {
        ConfigSource::Find => find_config_file(cwd, root_marker.as_deref(), log),
        ConfigSource::File(path) => {
            if !path.as_os_str().is_empty() {
                log.verbose(&|| Some(format!("Using --config file: {}", path.display())));
            }
            Some(path)
        }
        ConfigSource::Skip => {
            log.verbose(&|| Some("Skipping configuration file search".to_owned()));
            None
        }
    };
    let (config, run_folder) = match config_path {
        Some(path) => {
            let config = ConfigFile::load(&path, cwd, log).map_err(|_| ExitCode::BadConfig)?;
            (config, config_folder(&path, cwd, log))
        }
        None => (ConfigFile::default(), cwd.to_path_buf()),
    };
    let include_globs = match (given.include_globs, config.include_globs) {
        (globs, _) if !globs.is_empty() => globs,
        (_, Some(globs)) => globs,
        (_, None) => default_include_globs(cwd, &run_folder),
    };
    let migration = config.migration.map(|migration| MigrationOptions {
        mode: given.migrate.unwrap_or(migration.mode),
        ..migration
    });
    let mut options = Options::new(Vec::new())
        .with_json(given.json.or(config.json).unwrap_or(false))
        .with_root_marker(root_marker.or(config.root_marker))
        .with_allow_empty_tags(
            given
                .allow_empty_tags
                .or(config.allow_empty_tags)
                .unwrap_or(false),
        )
        .with_update_tags(
            given.update_tags.or(config.auto_fix).unwrap_or(false),
            given.dry_run.or(config.dry_run).unwrap_or(false),
        )
        .with_output_cache(given.output_cache);
    if let Some(comments) = given.comments.or(config.comments) {
        options = options.with_comments(comments);
    }
    if let Some(exclude_globs) = given.exclude_globs.or(config.exclude_globs) {
        options = options.with_exclude_globs(exclude_globs);
    }
    if let Some(ignore_files) = given.ignore_files.or(config.ignore_files) {
        options = options.with_ignore_files(ignore_files);
    }
    let options = Options {
        include_globs,
        migration,
        ..options
    };
    Ok((options, run_folder))
}

/// Returns the absolute path of the folder holding the configuration file
/// at `path`, with its links resolved.
///
/// A relative `path` is relative to `cwd`. The file has just been read, so
/// its folder exists, but if its links still can't be resolved, the folder
/// is used as it's written.
fn config_folder(path: &Path, cwd: &Path, log: &mut dyn Log) -> PathBuf {
    let folder = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    log.verbose(&|| {
        Some(format!(
            "Changing working directory to {}",
            folder.display()
        ))
    });
    let folder = cwd.join(folder);
    resolved_folder(&folder).unwrap_or_else(|_| node_normalize(&folder))
}

/// Returns an absolute folder as the working folder reads once it's moved
/// there, which resolves its links.
#[cfg(not(windows))]
fn resolved_folder(folder: &Path) -> io::Result<PathBuf> {
    folder.canonicalize()
}

/// Returns an absolute folder as the working folder reads once it's moved
/// there, which on Windows keeps its links.
#[cfg(windows)]
fn resolved_folder(folder: &Path) -> io::Result<PathBuf> {
    std::fs::metadata(folder)?;
    Ok(node_normalize(folder))
}

/// Returns the include globs that match every file below `start`, relative
/// to `run_folder`.
///
/// When `start` isn't inside `run_folder`, a glob for it would start with
/// `..`, which exclude globs can't match, so every file below `run_folder`
/// is matched instead.
fn default_include_globs(start: &Path, run_folder: &Path) -> Vec<String> {
    let relative = node_relative(run_folder, run_folder, start);
    let outside = relative.starts_with("..") || relative.is_absolute();
    vec![if relative.as_os_str().is_empty() || outside {
        "**".to_owned()
    } else {
        format!("{}/**", path_to_pattern(&relative.to_string_lossy()))
    }]
}

#[cfg(test)]
mod tests;
