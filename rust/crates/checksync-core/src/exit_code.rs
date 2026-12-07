//! The codes checksync exits with.

/// A code checksync exits with, as its JavaScript `ExitCode` numbers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitCode {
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

impl From<ExitCode> for std::process::ExitCode {
    /// Returns the process exit code for a checksync exit code.
    fn from(code: ExitCode) -> Self {
        Self::from(code as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::ExitCode;

    #[test]
    fn converts_to_the_process_exit_code_with_the_same_number() {
        // Arrange
        let code = ExitCode::BadConfig;

        // Act
        let result = std::process::ExitCode::from(code);

        // Assert
        assert_eq!(result, std::process::ExitCode::from(6));
    }
}
