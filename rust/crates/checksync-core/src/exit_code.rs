//! The codes checksync exits with.
#![expect(
    dead_code,
    reason = "the command-line tool exits with them in later changes"
)]

/// A code checksync exits with, as its JavaScript `ExitCode` numbers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExitCode {
    /// Every tag is in sync, or every fixable problem was fixed.
    Success = 0,
    /// No file matched the include globs.
    NoFiles = 1,
    /// A problem that can't be fixed automatically was found.
    ParseErrors = 2,
    /// A tag is out of sync, and it wasn't fixed.
    DesynchronizedBlocks = 3,
    /// An argument wasn't recognized.
    UnknownArgs = 4,
    /// Something unexpected went wrong.
    Catastrophic = 5,
    /// The configuration couldn't be loaded.
    BadConfig = 6,
    /// The cache file couldn't be loaded.
    BadCache = 7,
}
