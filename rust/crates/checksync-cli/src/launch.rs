//! Working out the command that a user runs checksync with.

use std::ffi::OsStr;
use std::path::Path;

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
/// `pnpm dlx` and `yarn dlx` run a package without installing it in the
/// project, so `pnpm checksync` and `yarn checksync` might not work after
/// them, and the result is the `dlx` command instead. They're recognized by
/// the folder they install the package in: pnpm's is in one named `dlx`, and
/// the name of Yarn's starts with `dlx-`. npm needs none of this, since `npx`
/// works both ways.
///
/// For a path outside `node_modules`, the result is `None`.
pub(crate) fn package_command(
    launched_as: &Path,
    user_agent: Option<&OsStr>,
) -> Option<&'static str> {
    let node_modules = launched_as.iter().position(|name| name == "node_modules")?;
    let one_off = launched_as.iter().take(node_modules).any(|name| {
        let name = name.to_string_lossy();
        name == "dlx" || name.starts_with("dlx-")
    });
    let user_agent = user_agent.unwrap_or_default().to_string_lossy();
    Some(if user_agent.starts_with("pnpm/") {
        if one_off {
            "pnpm dlx checksync"
        } else {
            "pnpm checksync"
        }
    } else if user_agent.starts_with("yarn/") {
        if one_off {
            "yarn dlx checksync"
        } else {
            "yarn checksync"
        }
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

    #[rstest]
    #[case::pnpm(
        "/home/me/.cache/pnpm/dlx/df8f/myat-gvb/node_modules/.pnpm/x/node_modules/x/checksync",
        "pnpm/12.31.0 npm/? node/? linux x64",
        "pnpm dlx checksync"
    )]
    #[case::yarn_with_node_modules(
        "/tmp/xfs-1167bf48/dlx-21800/node_modules/@checksync/linux-x64/checksync",
        "yarn/4.19.0 npm/? node/v24.0.0 linux x64",
        "yarn dlx checksync"
    )]
    #[case::yarn_plug_n_play(
        "/tmp/xfs-1b7aff2c/dlx-21741/.yarn/unplugged/x/node_modules/@checksync/linux-x64/checksync",
        "yarn/4.19.0 npm/? node/v24.0.0 linux x64",
        "yarn dlx checksync"
    )]
    fn repeats_a_command_that_ran_checksync_without_installing_it(
        #[case] launched_as: &str,
        #[case] user_agent: &str,
        #[case] expected: &str,
    ) {
        // Arrange
        let user_agent = Some(OsStr::new(user_agent));

        // Act
        let result = package_command(Path::new(launched_as), user_agent);

        // Assert
        assert_eq!(result, Some(expected));
    }

    #[test]
    fn ignores_a_folder_named_dlx_inside_the_installed_packages() {
        // Arrange
        let launched_as = Path::new("/repo/node_modules/dlx/node_modules/x/checksync");

        // Act
        let result = package_command(launched_as, Some(OsStr::new("pnpm/12.31.0")));

        // Assert
        assert_eq!(result, Some("pnpm checksync"));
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
