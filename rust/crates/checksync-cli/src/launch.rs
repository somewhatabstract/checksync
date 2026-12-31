//! Working out the command that a user runs checksync with.

use std::ffi::{OsStr, OsString};
use std::path::Path;

/// What a package manager tells the commands it runs, in environment variables.
#[derive(Default)]
pub(crate) struct PackageManagerEnv {
    /// The value of `npm_config_user_agent`, if it's set.
    ///
    /// It starts with the package manager's name and version, such as
    /// `pnpm/12.31.0`.
    pub(crate) user_agent: Option<OsString>,
    /// The value of `PATH`, if it's set.
    pub(crate) path: Option<OsString>,
}

/// Returns the command that runs checksync through a package manager, when it's installed by one.
///
/// `launched_as` is the path checksync was started from. When it's inside a
/// `node_modules` folder, checksync was installed as a package, and its path
/// there isn't one that anybody types. `env` then tells which package manager
/// ran it. When it's neither pnpm nor Yarn, or `env` doesn't say, the command
/// is npm's.
///
/// `pnpm dlx` and `yarn dlx` run a package without installing it in the
/// project, so `pnpm checksync` and `yarn checksync` might not work after
/// them, and the result is the `dlx` command instead. npm needs none of this,
/// since `npx` works both ways.
///
/// For a path outside `node_modules`, the result is `None`.
pub(crate) fn package_command(launched_as: &Path, env: &PackageManagerEnv) -> Option<&'static str> {
    let node_modules = launched_as.iter().position(|name| name == "node_modules")?;
    let user_agent = env
        .user_agent
        .as_deref()
        .unwrap_or_default()
        .to_string_lossy();
    Some(if user_agent.starts_with("pnpm/") {
        if is_pnpm_dlx(env.path.as_deref().unwrap_or_default()) {
            "pnpm dlx checksync"
        } else {
            "pnpm checksync"
        }
    } else if user_agent.starts_with("yarn/") {
        if launched_as
            .iter()
            .take(node_modules)
            .any(is_yarn_dlx_folder)
        {
            "yarn dlx checksync"
        } else {
            "yarn checksync"
        }
    } else {
        "npx checksync"
    })
}

/// Checks whether `pnpm dlx` ran this command, given the value of `PATH`.
///
/// pnpm puts the folder with the commands it can run first in `PATH`. For
/// `pnpm dlx`, that's `dlx/<key>/<id>/node_modules/.bin` in its cache. The
/// path of the package itself doesn't always tell, since pnpm 11 runs it from
/// a store that installed packages can be in too.
fn is_pnpm_dlx(path: &OsStr) -> bool {
    std::env::split_paths(path)
        .next()
        .and_then(|commands| {
            commands
                .ancestors()
                .nth(4)?
                .file_name()
                .map(|name| name == "dlx")
        })
        .unwrap_or_default()
}

/// Checks whether a folder has the kind of name that `yarn dlx` gives the
/// temporary project it installs a package in, such as `dlx-21800`.
fn is_yarn_dlx_folder(name: &OsStr) -> bool {
    name.to_string_lossy()
        .strip_prefix("dlx-")
        .is_some_and(|id| id.parse::<u32>().is_ok())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use rstest::rstest;

    use super::{PackageManagerEnv, package_command};

    const INSTALLED: &str = "/repo/node_modules/@checksync/linux-x64/checksync";

    /// Returns what a package manager sets, with `commands` first in `PATH`.
    fn env(user_agent: &str, commands: &str) -> PackageManagerEnv {
        let path = std::env::join_paths([commands, "/usr/bin"]).unwrap();
        PackageManagerEnv {
            user_agent: Some(user_agent.into()),
            path: Some(path),
        }
    }

    #[rstest]
    #[case::pnpm("pnpm/12.31.0 npm/? node/? linux x64", "pnpm checksync")]
    #[case::yarn("yarn/1.22.22 npm/? node/v24.0.0 linux x64", "yarn checksync")]
    #[case::npm("npm/12.2.3 node/v24.0.0 linux x64", "npx checksync")]
    fn names_the_package_manager_that_ran_checksync(
        #[case] user_agent: &str,
        #[case] expected: &str,
    ) {
        // Arrange
        let env = env(user_agent, "/repo/node_modules/.bin");

        // Act
        let result = package_command(Path::new(INSTALLED), &env);

        // Assert
        assert_eq!(result, Some(expected));
    }

    #[rstest]
    #[case::from_its_own_folder(
        "/home/me/.cache/pnpm/dlx/df8f/myat-gvb/node_modules/.pnpm/x/node_modules/x/checksync"
    )]
    #[case::from_the_store("/home/me/.local/share/pnpm/store/v11/links/x/node_modules/x/checksync")]
    fn repeats_pnpm_dlx(#[case] launched_as: &str) {
        // Arrange
        let env = env(
            "pnpm/11.29.2 npm/? node/v24.0.0 linux x64",
            "/home/me/.cache/pnpm/dlx/df8f/myat-gvb/node_modules/.bin",
        );

        // Act
        let result = package_command(Path::new(launched_as), &env);

        // Assert
        assert_eq!(result, Some("pnpm dlx checksync"));
    }

    #[test]
    fn suggests_the_installed_command_when_the_project_is_in_a_folder_named_dlx() {
        // Arrange
        let launched_as = "/home/me/dlx/repo/node_modules/@checksync/linux-x64/checksync";
        let env = env(
            "pnpm/12.31.0 npm/? node/?",
            "/home/me/dlx/repo/node_modules/.bin",
        );

        // Act
        let result = package_command(Path::new(launched_as), &env);

        // Assert
        assert_eq!(result, Some("pnpm checksync"));
    }

    #[test]
    fn suggests_the_installed_command_when_pnpm_installed_checksync_in_its_store() {
        // Arrange
        let launched_as = "/home/me/.local/share/pnpm/store/v11/links/x/node_modules/x/checksync";
        let env = env("pnpm/11.29.2 npm/? node/v24.0.0", "./node_modules/.bin");

        // Act
        let result = package_command(Path::new(launched_as), &env);

        // Assert
        assert_eq!(result, Some("pnpm checksync"));
    }

    #[rstest]
    #[case::with_node_modules(
        "/tmp/xfs-1167bf48/dlx-21800/node_modules/@checksync/linux-x64/checksync"
    )]
    #[case::with_plug_n_play(
        "/tmp/xfs-1b7aff2c/dlx-21741/.yarn/unplugged/x/node_modules/@checksync/linux-x64/checksync"
    )]
    fn repeats_yarn_dlx(#[case] launched_as: &str) {
        // Arrange
        let env = env("yarn/4.19.0 npm/? node/v24.0.0 linux x64", "/tmp/xfs-2c1d");

        // Act
        let result = package_command(Path::new(launched_as), &env);

        // Assert
        assert_eq!(result, Some("yarn dlx checksync"));
    }

    #[rstest]
    #[case::project("/home/me/dlx-tools/node_modules/@checksync/linux-x64/checksync")]
    #[case::installed_package("/repo/node_modules/dlx-1/node_modules/x/checksync")]
    fn suggests_the_installed_command_when_another_folder_is_named_like_those_of_yarn_dlx(
        #[case] launched_as: &str,
    ) {
        // Arrange
        let env = env("yarn/4.19.0 npm/? node/v24.0.0 linux x64", "/tmp/xfs-2c1d");

        // Act
        let result = package_command(Path::new(launched_as), &env);

        // Assert
        assert_eq!(result, Some("yarn checksync"));
    }

    #[test]
    fn suggests_npx_when_no_package_manager_ran_checksync() {
        // Arrange
        let env = PackageManagerEnv::default();

        // Act
        let result = package_command(Path::new(INSTALLED), &env);

        // Assert
        assert_eq!(result, Some("npx checksync"));
    }

    #[test]
    fn has_no_command_for_a_binary_that_is_not_an_installed_package() {
        // Arrange
        let launched_as = Path::new("/repo/rust/target/release/checksync");
        let env = env("pnpm/12.31.0", "/repo/node_modules/.bin");

        // Act
        let result = package_command(launched_as, &env);

        // Assert
        assert_eq!(result, None);
    }
}
