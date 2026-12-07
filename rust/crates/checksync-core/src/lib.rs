//! Core checksync logic: checksums, parsing, and sync verification.
//!
//! This crate performs no network access, and writes its messages only to the
//! streams it's given. Choosing those streams, and exiting the process with
//! the code a run returns, belong to the CLI.

mod calc_checksum;
mod check_sync;
mod errors;
mod exit_code;
mod file_search;
mod get_normalized_path_info;
mod gitignore;
mod glob;
mod js;
mod lines;
mod marker_cache;
mod marker_parser;
mod migration;
mod node_path;
mod options;
mod output;
mod parse_file;
mod relative_path;
mod separators;
mod types;

pub use calc_checksum::calc_checksum;
pub use check_sync::run;
pub use errors::{ErrorCode, ErrorDetails, ErrorLocation, FixAction};
pub use exit_code::ExitCode;
pub use file_search::{GetFilesError, get_files};
pub use get_normalized_path_info::get_normalized_path_info;
pub use gitignore::IgnoreFile;
pub use js::{is_js_whitespace, js_trim};
pub use lines::{decode_utf8, split_lines};
pub use marker_parser::MarkerParser;
pub use options::Options;
pub use output::{Annotation, Format, Level, Log, Logger};
pub use relative_path::{DEFAULT_ROOT_MARKER, closesdir, cwd_relative_path, root_relative_path};
pub use separators::{normalize_separators, os_separators};
pub use types::{
    IgnoreDecision, Line, LineEnding, Marker, Markers, NormalizedPathInfo, ParseEvent,
    ParsedMarker, RootMarkerError, Target, TargetType, Targets,
};
