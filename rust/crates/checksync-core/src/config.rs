//! Finding and reading the configuration file a run uses, and combining it
//! with the command line's options.

mod discovery;
mod file;
mod resolve;
mod schema;

use discovery::find_config_file;
use file::ConfigFile;
pub use resolve::{ConfigSource, GivenOptions, resolve_options};
