---
"checksync": major
---

checksync is now a program written in Rust, which is much faster. The `checksync` package installs the binary for your computer, from an optional `@checksync/<os>-<cpu>` package, and starts it. There are binaries for Linux, macOS and Windows, each for x64 and arm64. If your install leaves out optional packages, checksync says so and exits with code 5.

The JavaScript API (`checkSync` and `loadConfigurationFile`) is gone. Run the `checksync` command instead, with `--json` for output that a program can read.
