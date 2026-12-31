//! Core checksync logic: checksums, parsing, and sync verification.
//!
//! This crate performs no network access, and writes its messages only to the
//! streams it's given. Choosing those streams, and exiting the process with
//! the code a run returns, belong to the CLI.

mod calc_checksum;
mod check_sync;
mod config;
mod errors;
mod exit_code;
mod file_search;
mod file_threads;
mod fix_file;
mod get_normalized_path_info;
mod gitignore;
mod glob;
mod js;
mod json_text;
mod lines;
mod marker_cache;
mod marker_parser;
mod migration;
mod node_path;
mod options;
mod output;
mod parse_file;
mod progress;
mod real_names;
mod relative_path;
mod release;
mod separators;
#[cfg(test)]
mod tests;
mod types;
mod working_folder;

pub use check_sync::run;
pub use config::{ConfigSource, GivenOptions, resolve_options};
pub use exit_code::ExitCode;
pub use migration::MigrationMode;
pub use options::Options;
pub use output::{Annotation, Format, Level, Log, Logger};
pub use progress::Progress;
pub use release::{VERSION, platform};
pub use working_folder::enter_folder;
