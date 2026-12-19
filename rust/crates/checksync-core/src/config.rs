//! Finding and reading the configuration file a run uses.

mod discovery;
mod file;
mod schema;

#[expect(
    unused_imports,
    reason = "configuration files are found and read in a later change"
)]
pub(crate) use discovery::find_config_file;
#[expect(
    unused_imports,
    reason = "configuration files are found and read in a later change"
)]
pub(crate) use file::{ConfigError, ConfigFile};
