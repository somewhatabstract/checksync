//! Naming the version and platform that's running.

/// Returns the line that names the running version and platform.
///
/// It reads like `checksync 12.0.0 (linux-x64)`. The platform is the one the
/// binary was built for, as the name of the `@checksync/<os>-<cpu>` package
/// that ships it, so that a stale or wrong-platform binary is plain to see.
pub(crate) fn version_line() -> String {
    format!(
        "checksync {} ({})",
        env!("CARGO_PKG_VERSION"),
        platform(std::env::consts::OS, std::env::consts::ARCH)
    )
}

/// Returns the name Node.js gives a platform, as `<os>-<cpu>`, from Rust's names for its parts.
///
/// `os` and `arch` are Rust's names for the operating system and processor,
/// as [`std::env::consts`] gives them. Where Node.js has no other name for
/// one, Rust's is used.
fn platform(os: &str, arch: &str) -> String {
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
    use super::{platform, version_line};

    #[test]
    fn names_the_crate_version_and_the_platform_built_for() {
        // Arrange
        let expected = format!(
            "checksync {} ({})",
            env!("CARGO_PKG_VERSION"),
            platform(std::env::consts::OS, std::env::consts::ARCH)
        );

        // Act
        let line = version_line();

        // Assert
        assert_eq!(line, expected);
    }

    #[test]
    fn names_linux_as_node_does() {
        // Arrange
        let (os, arch) = ("linux", "x86_64");

        // Act
        let name = platform(os, arch);

        // Assert
        assert_eq!(name, "linux-x64");
    }

    #[test]
    fn names_macos_as_node_does() {
        // Arrange
        let (os, arch) = ("macos", "aarch64");

        // Act
        let name = platform(os, arch);

        // Assert
        assert_eq!(name, "darwin-arm64");
    }

    #[test]
    fn names_windows_as_node_does() {
        // Arrange
        let (os, arch) = ("windows", "x86");

        // Act
        let name = platform(os, arch);

        // Assert
        assert_eq!(name, "win32-ia32");
    }

    #[test]
    fn names_solaris_and_powerpc_as_node_does() {
        // Arrange
        let (os, arch) = ("illumos", "powerpc64");

        // Act
        let name = platform(os, arch);

        // Assert
        assert_eq!(name, "sunos-ppc64");
    }

    #[test]
    fn names_loongarch_as_node_does() {
        // Arrange
        let (os, arch) = ("solaris", "loongarch64");

        // Act
        let name = platform(os, arch);

        // Assert
        assert_eq!(name, "sunos-loong64");
    }

    #[test]
    fn names_32_bit_powerpc_as_node_does() {
        // Arrange
        let (os, arch) = ("linux", "powerpc");

        // Act
        let name = platform(os, arch);

        // Assert
        assert_eq!(name, "linux-ppc");
    }

    #[test]
    fn keeps_rust_names_that_node_does_not_rename() {
        // Arrange
        let (os, arch) = ("freebsd", "riscv64");

        // Act
        let name = platform(os, arch);

        // Assert
        assert_eq!(name, "freebsd-riscv64");
    }
}
