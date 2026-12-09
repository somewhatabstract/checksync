//! Naming the version and platform that's running.

use checksync_core::{VERSION, platform};

/// Returns the line that names the running version and platform.
///
/// It reads like `checksync 12.0.0 (linux-x64)`, with the platform as
/// [`platform`] names it.
pub(crate) fn version_line() -> String {
    format!("checksync {VERSION} ({})", platform())
}

#[cfg(test)]
mod tests {
    use checksync_core::{VERSION, platform};

    use super::version_line;

    #[test]
    fn names_the_version_and_the_platform_built_for() {
        // Arrange
        let expected = format!("checksync {VERSION} ({})", platform());

        // Act
        let line = version_line();

        // Assert
        assert_eq!(line, expected);
    }
}
