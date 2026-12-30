//! Gives the crate the version that checksync is released with on npm.

use std::{env, fs, path::Path};

/// The manifest of the npm package, relative to this crate.
const MANIFEST: &str = "../../../packages/checksync/package.json";

fn main() {
    let crate_folder = env::var("CARGO_MANIFEST_DIR").expect("cargo sets this for build scripts");
    let path = Path::new(&crate_folder).join(MANIFEST);
    println!("cargo::rerun-if-changed={}", path.display());

    let text = fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("can't read {}: {error}", path.display()));
    let manifest: serde_json::Value = serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("can't parse {}: {error}", path.display()));
    let version = manifest["version"]
        .as_str()
        .unwrap_or_else(|| panic!("{} has no version", path.display()));
    println!("cargo::rustc-env=CHECKSYNC_VERSION={version}");
}
