//! Naming the release and platform that's running.

/// The version of checksync that's running, which is the npm package's version.
pub const VERSION: &str = env!("CHECKSYNC_VERSION");

/// Returns the platform checksync was built for, such as `linux-x64`.
///
/// It's the name of the `@checksync/<os>-<cpu>` package that ships the
/// binary, so that a stale or wrong-platform binary is plain to see.
#[must_use]
pub fn platform() -> String {
    node_platform(std::env::consts::OS, std::env::consts::ARCH)
}

/// Returns the name Node.js gives a platform, as `<os>-<cpu>`, from Rust's names for its parts.
///
/// `os` and `arch` are Rust's names for the operating system and processor,
/// as [`std::env::consts`] gives them. Where Node.js has no other name for
/// one, Rust's is used.
fn node_platform(os: &str, arch: &str) -> String {
    let os = match os {
        "macos" => "darwin",
        "windows" => "win32",
        "illumos" | "solaris" => "sunos",
        other => other,
    };
    let cpu = match arch {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        "x86" => "ia32",
        "powerpc" => "ppc",
        "powerpc64" => "ppc64",
        "loongarch64" => "loong64",
        other => other,
    };
    format!("{os}-{cpu}")
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::{VERSION, node_platform, platform};

    #[test]
    fn has_the_version_of_the_npm_package() {
        // Arrange
        let manifest = include_str!("../../../../packages/checksync/package.json");
        let manifest: Value = serde_json::from_str(manifest).unwrap();
        let expected = manifest["version"].as_str().unwrap();

        // Act
        let version = VERSION;

        // Assert
        assert_eq!(version, expected);
    }

    #[test]
    fn names_the_platform_built_for() {
        // Arrange
        let expected = node_platform(std::env::consts::OS, std::env::consts::ARCH);

        // Act
        let name = platform();

        // Assert
        assert_eq!(name, expected);
    }

    #[test]
    fn names_linux_as_node_does() {
        // Arrange
        let (os, arch) = ("linux", "x86_64");

        // Act
        let name = node_platform(os, arch);

        // Assert
        assert_eq!(name, "linux-x64");
    }

    #[test]
    fn names_macos_as_node_does() {
        // Arrange
        let (os, arch) = ("macos", "aarch64");

        // Act
        let name = node_platform(os, arch);

        // Assert
        assert_eq!(name, "darwin-arm64");
    }

    #[test]
    fn names_windows_as_node_does() {
        // Arrange
        let (os, arch) = ("windows", "x86");

        // Act
        let name = node_platform(os, arch);

        // Assert
        assert_eq!(name, "win32-ia32");
    }

    #[test]
    fn names_solaris_and_powerpc_as_node_does() {
        // Arrange
        let (os, arch) = ("illumos", "powerpc64");

        // Act
        let name = node_platform(os, arch);

        // Assert
        assert_eq!(name, "sunos-ppc64");
    }

    #[test]
    fn names_loongarch_as_node_does() {
        // Arrange
        let (os, arch) = ("solaris", "loongarch64");

        // Act
        let name = node_platform(os, arch);

        // Assert
        assert_eq!(name, "sunos-loong64");
    }

    #[test]
    fn names_32_bit_powerpc_as_node_does() {
        // Arrange
        let (os, arch) = ("linux", "powerpc");

        // Act
        let name = node_platform(os, arch);

        // Assert
        assert_eq!(name, "linux-ppc");
    }

    #[test]
    fn keeps_rust_names_that_node_does_not_rename() {
        // Arrange
        let (os, arch) = ("freebsd", "riscv64");

        // Act
        let name = node_platform(os, arch);

        // Assert
        assert_eq!(name, "freebsd-riscv64");
    }
}
