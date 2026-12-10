//! Reading the migration a configuration file gives, as the JavaScript `loadMigrationConfig` does.
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "configuration files are read in a later change")
)]

use std::fmt;

use indexmap::{IndexMap, IndexSet};

use super::{MigrationMode, MigrationOptions};
use crate::output::Log;

/// The migration a configuration file gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MigrationConfig {
    /// Which tags to migrate, if the file says.
    pub mode: Option<MigrationMode>,
    /// The target prefixes to migrate, each group with what replaces it.
    pub mappings: Vec<MigrationMapping>,
}

/// Target prefixes that a migration replaces with one other prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MigrationMapping {
    /// The prefixes to replace.
    pub from: Vec<String>,
    /// What replaces them.
    pub to: String,
}

/// Why a configuration's migration can't be used: a prefix is mapped to
/// more than one replacement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DuplicatePrefixesError;

impl fmt::Display for DuplicatePrefixesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Duplicate prefixes in migration configuration")
    }
}

impl std::error::Error for DuplicatePrefixesError {}

impl MigrationOptions {
    /// Returns the migration a configuration gives, if it gives any mappings.
    ///
    /// Each prefix maps to its replacement, in the order the prefixes first
    /// appear. A prefix given more than once with the same replacement is
    /// fine. Without a mode, only tags whose target has no tag pointing back
    /// are migrated.
    ///
    /// # Errors
    ///
    /// Returns [`DuplicatePrefixesError`] when any prefix maps to more than
    /// one replacement, after writing an error to `log` for each such prefix
    /// that names its replacements.
    pub(crate) fn from_config(
        config: Option<&MigrationConfig>,
        log: &mut dyn Log,
    ) -> Result<Option<Self>, DuplicatePrefixesError> {
        let Some(config) = config.filter(|config| !config.mappings.is_empty()) else {
            return Ok(None);
        };
        let mut targets_by_prefix: IndexMap<&str, IndexSet<&str>> = IndexMap::new();
        for mapping in &config.mappings {
            for prefix in &mapping.from {
                targets_by_prefix
                    .entry(prefix)
                    .or_default()
                    .insert(&mapping.to);
            }
        }
        let mut duplicated = false;
        let mut mappings = IndexMap::new();
        for (prefix, targets) in targets_by_prefix {
            if targets.len() == 1 {
                mappings.insert(prefix.to_owned(), targets[0].to_owned());
            } else {
                let targets: Vec<&str> = targets.into_iter().collect();
                log.error(&format!(
                    "Prefix {prefix} is mapped to multiple targets: {}",
                    targets.join(", ")
                ));
                duplicated = true;
            }
        }
        if duplicated {
            return Err(DuplicatePrefixesError);
        }
        Ok(Some(Self {
            mode: config.mode.unwrap_or(MigrationMode::Missing),
            mappings,
        }))
    }
}

#[cfg(test)]
mod tests;
