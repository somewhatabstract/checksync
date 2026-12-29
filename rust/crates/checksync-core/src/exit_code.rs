//! The codes checksync exits with.

/// A code checksync exits with.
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

impl ExitCode {
    /// Returns the code's name in capitals, such as `PARSE_ERRORS`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Success => "SUCCESS",
            Self::NoFiles => "NO_FILES",
            Self::ParseErrors => "PARSE_ERRORS",
            Self::DesynchronizedBlocks => "DESYNCHRONIZED_BLOCKS",
            Self::UnknownArgs => "UNKNOWN_ARGS",
            Self::Catastrophic => "CATASTROPHIC",
            Self::BadConfig => "BAD_CONFIG",
            Self::BadCache => "BAD_CACHE",
        }
    }
}

impl From<ExitCode> for std::process::ExitCode {
    /// Returns the process exit code for a checksync exit code.
    fn from(code: ExitCode) -> Self {
        Self::from(code as u8)
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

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

    #[rstest]
    #[case::success(ExitCode::Success, "SUCCESS")]
    #[case::no_files(ExitCode::NoFiles, "NO_FILES")]
    #[case::parse_errors(ExitCode::ParseErrors, "PARSE_ERRORS")]
    #[case::desynchronized_blocks(ExitCode::DesynchronizedBlocks, "DESYNCHRONIZED_BLOCKS")]
    #[case::unknown_args(ExitCode::UnknownArgs, "UNKNOWN_ARGS")]
    #[case::catastrophic(ExitCode::Catastrophic, "CATASTROPHIC")]
    #[case::bad_config(ExitCode::BadConfig, "BAD_CONFIG")]
    #[case::bad_cache(ExitCode::BadCache, "BAD_CACHE")]
    fn names_each_code_in_capitals(#[case] code: ExitCode, #[case] expected: &str) {
        // Act
        let name = code.name();

        // Assert
        assert_eq!(name, expected);
    }
}
