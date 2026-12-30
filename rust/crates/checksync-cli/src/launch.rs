//! Working out the command that a user runs checksync with.

use std::ffi::OsStr;
use std::path::{Component, Path};

/// Returns the command that runs checksync through a package manager, when it's installed by one.
///
/// `launched_as` is the path checksync was started from. When it's inside a
/// `node_modules` folder, checksync was installed as a package, and its path
/// there isn't one that anybody types. `user_agent` is the value of the
/// `npm_config_user_agent` environment variable, if it's set. Package
/// managers set it to their name and version, such as `pnpm/12.31.0`, for
/// the commands they run. When it names neither pnpm nor Yarn, or isn't set,
/// the command is npm's.
///
/// Anywhere else, the result is `None`.
pub(crate) fn package_command(
    launched_as: &Path,
    user_agent: Option<&OsStr>,
) -> Option<&'static str> {
    let node_modules = Component::Normal(OsStr::new("node_modules"));
    if !launched_as.components().any(|part| part == node_modules) {
        return None;
    }
    let user_agent = user_agent.unwrap_or_default().to_string_lossy();
    Some(if user_agent.starts_with("pnpm/") {
        "pnpm checksync"
    } else if user_agent.starts_with("yarn/") {
        "yarn checksync"
    } else {
        "npx checksync"
    })
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::Path;

    use rstest::rstest;

    use super::package_command;

    const INSTALLED: &str = "/repo/node_modules/@checksync/linux-x64/checksync";

    #[rstest]
    #[case::pnpm("pnpm/12.31.0 npm/? node/? linux x64", "pnpm checksync")]
    #[case::yarn("yarn/1.22.22 npm/? node/v24.0.0 linux x64", "yarn checksync")]
    #[case::npm("npm/12.2.3 node/v24.0.0 linux x64", "npx checksync")]
    fn names_the_package_manager_that_ran_checksync(
        #[case] user_agent: &str,
        #[case] expected: &str,
    ) {
        // Arrange
        let user_agent = Some(OsStr::new(user_agent));

        // Act
        let result = package_command(Path::new(INSTALLED), user_agent);

        // Assert
        assert_eq!(result, Some(expected));
    }

    #[test]
    fn suggests_npx_when_no_package_manager_ran_checksync() {
        // Arrange
        let user_agent = None;

        // Act
        let result = package_command(Path::new(INSTALLED), user_agent);

        // Assert
        assert_eq!(result, Some("npx checksync"));
    }

    #[test]
    fn has_no_command_for_a_binary_that_is_not_an_installed_package() {
        // Arrange
        let launched_as = Path::new("/repo/rust/target/release/checksync");

        // Act
        let result = package_command(launched_as, Some(OsStr::new("pnpm/12.31.0")));

        // Assert
        assert_eq!(result, None);
    }
}
