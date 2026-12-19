//! Finding the configuration file a run uses.

mod discovery;

#[expect(
    unused_imports,
    reason = "configuration files are found in a later change"
)]
pub(crate) use discovery::find_config_file;
