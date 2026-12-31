//! Reading a configuration file.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Map, Value};

use super::schema::check_config;
use crate::migration::{MigrationConfig, MigrationOptions};
use crate::output::Log;
use crate::progress::Progress;

/// The settings a configuration file gives, each `None` when it isn't given.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct ConfigFile {
    /// The paths and globs of the files to check.
    pub include_globs: Option<Vec<String>>,
    /// The globs of files and folders to leave out.
    pub exclude_globs: Option<Vec<String>>,
    /// The paths and globs of `.gitignore`-style files naming files to leave out.
    pub ignore_files: Option<Vec<String>>,
    /// The strings that can start a tag's line.
    pub comments: Option<Vec<String>>,
    /// Whether a tagged block may have no content.
    pub allow_empty_tags: Option<bool>,
    /// The name of the file that marks the root folder.
    pub root_marker: Option<String>,
    /// The root folder of sync-tag paths, relative to the file's folder.
    pub root: Option<String>,
    /// Whether to write the problems found as JSON.
    pub json: Option<bool>,
    /// Whether to fix tags.
    pub auto_fix: Option<bool>,
    /// Whether to only report the fixes that would be made.
    pub dry_run: Option<bool>,
    /// The migration to suggest for tags whose targets it matches.
    pub migration: Option<MigrationOptions>,
    /// What to show while a run is working.
    pub progress: Option<Progress>,
}

/// A configuration file's settings as its JSON gives them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawConfig {
    include_globs: Option<Vec<String>>,
    exclude_globs: Option<Vec<String>>,
    ignore_files: Option<Vec<String>>,
    comments: Option<Vec<String>>,
    allow_empty_tags: Option<bool>,
    root_marker: Option<String>,
    root: Option<String>,
    json: Option<bool>,
    auto_fix: Option<bool>,
    dry_run: Option<bool>,
    migration: Option<MigrationConfig>,
    progress: Option<Progress>,
}

/// Why a configuration file couldn't be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConfigError {
    /// The configuration file.
    path: PathBuf,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Unable to load rc file: {}", self.path.display())
    }
}

impl std::error::Error for ConfigError {}

impl ConfigFile {
    /// Reads the configuration file at `path`.
    ///
    /// A relative `path` is relative to `cwd`, the working folder. The file
    /// must hold a JSON object that follows checksync's configuration
    /// schema, give at most one of a root folder and a root marker, and a
    /// migration it gives must map each prefix to one replacement. Each
    /// problem is written to `log` as an error that names the file. Each
    /// step is also written as a verbose message.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] when the file can't be read, isn't JSON, isn't
    /// an object, fails the schema, gives both a root folder and a root
    /// marker, or maps a migration prefix to more than one replacement.
    pub(crate) fn load(path: &Path, cwd: &Path, log: &mut dyn Log) -> Result<Self, ConfigError> {
        log.verbose(&|| Some(format!("Loading configuration from {}", path.display())));
        let read = |log: &mut dyn Log| -> Result<Self, Vec<String>> {
            let text = fs::read_to_string(cwd.join(path))
                .map_err(|error| vec![format!("Could not read the file: {error}")])?;
            let json: Value = serde_json::from_str(&text)
                .map_err(|error| vec![format!("Could not parse the JSON: {error}")])?;
            let Value::Object(settings) = json else {
                return Err(vec!["The configuration must be a JSON object".to_owned()]);
            };
            log.verbose(&|| Some("Validating configuration".to_owned()));
            let json = Value::Object(without_empty_schema_details(settings));
            check_config(&json).map_err(|failure| vec![failure.to_string()])?;
            let raw: RawConfig =
                serde_json::from_value(json).expect("a configuration that follows the schema");
            if raw.root.is_some() && raw.root_marker.is_some() {
                return Err(vec![
                    "The options root and rootMarker are mutually exclusive".to_owned(),
                ]);
            }
            let migration = MigrationOptions::from_config(raw.migration.as_ref())
                .map_err(|error| [error.problems.clone(), vec![error.to_string()]].concat())?;
            log.verbose(&|| Some("Configuration is valid".to_owned()));
            Ok(Self {
                include_globs: raw.include_globs,
                exclude_globs: raw.exclude_globs,
                ignore_files: raw.ignore_files,
                comments: raw.comments,
                allow_empty_tags: raw.allow_empty_tags,
                root_marker: raw.root_marker,
                root: raw.root,
                json: raw.json,
                auto_fix: raw.auto_fix,
                dry_run: raw.dry_run,
                migration,
                progress: raw.progress,
            })
        };
        read(log).map_err(|problems| {
            let file = log.format().cwd_file_path(cwd, path);
            for problem in problems {
                let lines = problem.split(". ").collect::<Vec<_>>().join("\n");
                log.error(&format!("{file}\n{lines}\n"));
            }
            ConfigError {
                path: path.to_path_buf(),
            }
        })
    }
}

/// Returns a configuration's settings without a `$schema` or `$schemaVersion` that's
/// `null`, `false`, `0` or empty, since an empty value of either means it
/// isn't given.
fn without_empty_schema_details(mut settings: Map<String, Value>) -> Map<String, Value> {
    settings.retain(|key, value| {
        !(matches!(key.as_str(), "$schema" | "$schemaVersion") && is_empty(value))
    });
    settings
}

/// Returns whether a JSON value is `null`, `false`, zero or an empty string.
fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Bool(flag) => !flag,
        Value::Number(number) => number.as_f64() == Some(0.0),
        Value::String(text) => text.is_empty(),
        Value::Array(_) | Value::Object(_) => false,
    }
}

#[cfg(test)]
mod tests;
