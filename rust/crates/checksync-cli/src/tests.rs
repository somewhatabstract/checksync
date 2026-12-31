use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{MAIN_SEPARATOR_STR, Path, PathBuf};

use checksync_core::{ExitCode, Format, VERSION};
use rstest::rstest;
use tempfile::TempDir;

use super::crab::tests::Shared;
use super::help::help_text;
use super::launch::PackageManagerEnv;
use super::platform::version_line;
use super::run;

/// Creates a checksync root holding `files`, and returns it with its symlinks resolved.
fn root(files: &[(&str, &str)]) -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let path = fs::canonicalize(dir.path()).unwrap();
    fs::write(path.join("package.json"), "{}").unwrap();
    for (name, text) in files {
        fs::write(path.join(name), text).unwrap();
    }
    (dir, path)
}

/// Returns `text` with each `/` in it as the platform's path separator, as
/// paths in messages are written.
fn native(text: &str) -> String {
    text.replace('/', MAIN_SEPARATOR_STR)
}

/// Runs the command line `args` in `cwd`, and returns what was written and the exit code.
fn run_in(args: &[&str], cwd: io::Result<PathBuf>) -> (String, String, ExitCode) {
    run_annotating(args, cwd, None)
}

/// Runs the command line `args` in `cwd`, annotating from `annotate_from`, and returns the result.
fn run_annotating(
    args: &[&str],
    cwd: io::Result<PathBuf>,
    annotate_from: Option<PathBuf>,
) -> (String, String, ExitCode) {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = run(
        args.iter().map(OsString::from),
        &PackageManagerEnv::default(),
        cwd,
        false,
        annotate_from,
        false,
        None,
        &mut out,
        &mut err,
    );
    (
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
        code,
    )
}

/// A file whose sync tag points at [`B`] with the right checksum.
const IN_SYNC: (&str, &str) = (
    "a.js",
    "// sync-start:x 102760893 b.js\nline\n// sync-end:x\n",
);

/// A file whose sync tag points at [`B`] with the wrong checksum.
const OUT_OF_SYNC: (&str, &str) = ("a.js", "// sync-start:x 1 b.js\nline\n// sync-end:x\n");

/// A file whose sync tag points back at `a.js` with the right checksum.
const B: (&str, &str) = (
    "b.js",
    "// sync-start:x 102760893 a.js\nline\n// sync-end:x\n",
);

#[test]
fn checks_the_given_files() {
    // Arrange
    let (_dir, cwd) = root(&[IN_SYNC, B]);

    // Act
    let result = run_in(&["checksync", "a.js"], Ok(cwd));

    // Assert
    assert_eq!(
        result,
        (
            "🎉  Everything is in sync!\n".to_owned(),
            format!("{}\n", version_line()),
            ExitCode::Success
        )
    );
}

#[test]
fn checks_everything_without_globs() {
    // Arrange
    let (_dir, cwd) = root(&[OUT_OF_SYNC, B]);

    // Act
    let (_, _, code) = run_in(&["checksync"], Ok(cwd));

    // Assert
    assert_eq!(code, ExitCode::DesynchronizedBlocks);
}

#[test]
fn gives_the_launch_path_relative_to_the_working_folder() {
    // Arrange
    let (_dir, cwd) = root(&[OUT_OF_SYNC, B]);
    let launched_as = cwd.join("bin").join("checksync");

    // Act
    let (out, _, _) = run_in(&[launched_as.to_str().unwrap(), "a.js"], Ok(cwd));

    // Assert
    assert!(out.ends_with(&format!(
        "\n  {} -u a.js\n",
        Path::new("bin").join("checksync").display()
    )));
}

#[test]
fn gives_the_package_manager_command_when_installed_as_a_package() {
    // Arrange
    let (_dir, cwd) = root(&[OUT_OF_SYNC, B]);
    let launched_as = cwd.join("node_modules").join("checksync");

    // Act
    let (out, _, _) = run_in(&[launched_as.to_str().unwrap(), "a.js"], Ok(cwd));

    // Assert
    assert!(out.ends_with("\n  npx checksync -u a.js\n"));
}

#[test]
fn names_the_tool_checksync_without_a_launch_path() {
    // Arrange
    let (_dir, cwd) = root(&[OUT_OF_SYNC, B]);

    // Act
    let (out, _, _) = run_in(&[], Ok(cwd));

    // Assert
    assert!(out.ends_with("\n  checksync -u a.js\n"));
}

#[test]
fn reports_unknown_options() {
    // Arrange
    let (_dir, cwd) = root(&[IN_SYNC, B]);

    // Act
    let result = run_in(&["checksync", "--bogus", "a.js"], Ok(cwd));

    // Assert
    assert_eq!(
        result,
        (
            String::new(),
            format!("{}\nError    Unknown argument: bogus\n", version_line()),
            ExitCode::UnknownArgs
        )
    );
}

#[test]
fn reports_an_unreadable_working_folder() {
    // Arrange
    let cwd = Err(io::Error::other("gone"));

    // Act
    let result = run_in(&["checksync", "a.js"], cwd);

    // Assert
    assert_eq!(
        result,
        (
            String::new(),
            format!(
                "{}\nError    Could not read the working folder: gone\n",
                version_line()
            ),
            ExitCode::Catastrophic
        )
    );
}

#[test]
fn annotates_problems_when_given_a_workspace() {
    // Arrange
    let (_dir, cwd) = root(&[OUT_OF_SYNC, B]);

    // Act
    let (out, _, _) = run_annotating(&["checksync", "a.js"], Ok(cwd.clone()), Some(cwd));

    // Assert
    assert!(out.contains("::error file=a.js,line=1,title=checksync%3A mismatched-checksum::"));
}

#[test]
fn does_not_annotate_without_a_workspace() {
    // Arrange
    let (_dir, cwd) = root(&[OUT_OF_SYNC, B]);

    // Act
    let (out, _, _) = run_in(&["checksync", "a.js"], Ok(cwd));

    // Assert
    assert!(!out.contains("::"));
}

#[test]
fn names_the_running_version_and_platform_first() {
    // Arrange
    let (_dir, cwd) = root(&[OUT_OF_SYNC, B]);

    // Act
    let (_, err, _) = run_in(&["checksync", "a.js"], Ok(cwd));

    // Assert
    assert_eq!(err.lines().next(), Some(version_line().as_str()));
}

#[test]
fn writes_json_when_asked() {
    // Arrange
    let (_dir, cwd) = root(&[OUT_OF_SYNC, B]);

    // Act
    let (out, _, _) = run_in(&["checksync", "--json", "a.js"], Ok(cwd));

    // Assert
    assert!(out.starts_with("{\n    \"version\": "));
}

#[test]
fn does_not_annotate_json() {
    // Arrange
    let (_dir, cwd) = root(&[OUT_OF_SYNC, B]);

    // Act
    let (out, _, _) = run_annotating(&["checksync", "--json", "a.js"], Ok(cwd.clone()), Some(cwd));

    // Assert
    assert!(!out.contains("::"));
}

#[test]
fn reports_an_invalid_migrate_value() {
    // Arrange
    let (_dir, cwd) = root(&[IN_SYNC, B]);

    // Act
    let (_, _, code) = run_in(&["checksync", "--migrate", "bogus", "a.js"], Ok(cwd));

    // Assert
    assert_eq!(code, ExitCode::UnknownArgs);
}

#[test]
fn checks_as_usual_with_a_migrate_mode_but_no_mappings() {
    // Arrange
    let (_dir, cwd) = root(&[IN_SYNC, B]);

    // Act
    let (_, _, code) = run_in(&["checksync", "--migrate", "all", "a.js"], Ok(cwd));

    // Assert
    assert_eq!(code, ExitCode::Success);
}

#[test]
fn writes_only_the_version_when_asked() {
    // Arrange
    let (_dir, cwd) = root(&[OUT_OF_SYNC, B]);

    // Act
    let result = run_in(&["checksync", "--version", "--help"], Ok(cwd));

    // Assert
    assert_eq!(
        result,
        (
            format!("{VERSION}\n"),
            format!("{}\n", version_line()),
            ExitCode::Success
        )
    );
}

#[test]
fn writes_only_the_help_text_when_asked() {
    // Arrange
    let (_dir, cwd) = root(&[OUT_OF_SYNC, B]);

    // Act
    let (out, _, code) = run_in(&["checksync", "-?"], Ok(cwd));

    // Assert
    assert_eq!(
        (out, code),
        (
            format!("{}\n", help_text(Format::new(false))),
            ExitCode::Success
        )
    );
}

#[test]
fn starts_tags_with_the_comments_given() {
    // Arrange
    let (_dir, cwd) = root(&[
        ("a.js", "-- sync-start:x 1 b.js\nline\n-- sync-end:x\n"),
        (
            "b.js",
            "-- sync-start:x 102760893 a.js\nline\n-- sync-end:x\n",
        ),
    ]);

    // Act
    let (out, _, code) = run_in(&["checksync", "--comments=-- ;", "a.js"], Ok(cwd));

    // Assert
    assert_eq!(
        (out.ends_with("\n  checksync -c \"-- ;\" -u a.js\n"), code),
        (true, ExitCode::DesynchronizedBlocks)
    );
}

#[test]
fn finds_the_root_by_the_root_marker_given() {
    // Arrange
    let (_dir, cwd) = root(&[]);
    fs::create_dir(cwd.join("sub")).unwrap();
    for (name, text) in [IN_SYNC, B, ("marker", "")] {
        fs::write(cwd.join("sub").join(name), text).unwrap();
    }

    // Act
    let (_, _, code) = run_in(&["checksync", "-m", "marker", "sub/a.js"], Ok(cwd));

    // Assert
    assert_eq!(code, ExitCode::Success);
}

#[test]
fn uses_the_default_root_marker_for_an_empty_one() {
    // Arrange
    let (_dir, cwd) = root(&[]);
    fs::create_dir(cwd.join("sub")).unwrap();
    let a = "// sync-start:x 102760893 sub/b.js\nline\n// sync-end:x\n";
    let b = "// sync-start:x 102760893 sub/a.js\nline\n// sync-end:x\n";
    for (name, text) in [("a.js", a), ("b.js", b)] {
        fs::write(cwd.join("sub").join(name), text).unwrap();
    }

    // Act
    let (_, _, code) = run_in(&["checksync", "-m", "", "sub/a.js"], Ok(cwd));

    // Assert
    assert_eq!(code, ExitCode::Success);
}

#[test]
fn allows_empty_tags_when_asked() {
    // Arrange
    let (_dir, cwd) = root(&[
        ("a.js", "// sync-start:x 0 b.js\n// sync-end:x\n"),
        ("b.js", "// sync-start:x 0 a.js\n// sync-end:x\n"),
    ]);

    // Act
    let (_, err, _) = run_in(&["checksync", "--allow-empty-tags", "a.js"], Ok(cwd));

    // Assert
    assert!(!err.contains("has no content"));
}

#[test]
fn refuses_empty_tags_by_default() {
    // Arrange
    let (_dir, cwd) = root(&[
        ("a.js", "// sync-start:x 0 b.js\n// sync-end:x\n"),
        ("b.js", "// sync-start:x 0 a.js\n// sync-end:x\n"),
    ]);

    // Act
    let (_, err, _) = run_in(&["checksync", "a.js"], Ok(cwd));

    // Assert
    assert!(err.contains("has no content"));
}

#[test]
fn writes_the_exit_code_last_when_verbose() {
    // Arrange
    let (_dir, cwd) = root(&[OUT_OF_SYNC, B]);

    // Act
    let (out, _, _) = run_in(&["checksync", "--verbose", "a.js"], Ok(cwd));

    // Assert
    assert!(out.ends_with("Verbose  Exiting with code 3: DESYNCHRONIZED_BLOCKS\n"));
}

#[test]
fn writes_the_exit_code_after_the_version_when_verbose() {
    // Arrange
    let (_dir, cwd) = root(&[]);

    // Act
    let (out, _, _) = run_in(&["checksync", "--version", "--verbose"], Ok(cwd));

    // Assert
    assert_eq!(
        out,
        format!("{VERSION}\nVerbose  Exiting with code 0: SUCCESS\n")
    );
}

/// A file whose tag is broken, wherever it is.
const BROKEN: &str = "// sync-start:x 1 missing.js\nline\n// sync-end:x\n";

#[test]
fn uses_the_last_ignore_globs_given() {
    // Arrange
    let (_dir, cwd) = root(&[("a.js", BROKEN), ("b.js", BROKEN)]);

    // Act
    let (_, _, code) = run_in(
        &["checksync", "-i", "a.js;b.js", "*.js", "-i", "a.js"],
        Ok(cwd),
    );

    // Assert
    assert_eq!(code, ExitCode::ParseErrors);
}

#[test]
fn leaves_out_every_file_the_ignore_globs_match() {
    // Arrange
    let (_dir, cwd) = root(&[("a.js", BROKEN), ("b.js", BROKEN)]);

    // Act
    let (_, _, code) = run_in(&["checksync", "-i", "a.js;;b.js", "*.js"], Ok(cwd));

    // Assert
    assert_eq!(code, ExitCode::NoFiles);
}

#[test]
fn reads_the_ignore_files_given() {
    // Arrange
    let (_dir, cwd) = root(&[("a.js", BROKEN), ("b.js", BROKEN), ("my.ignore", "*.js\n")]);

    // Act
    let (_, _, code) = run_in(
        &["checksync", "--ignore-files", "my.ignore;", "*.js"],
        Ok(cwd),
    );

    // Assert
    assert_eq!(code, ExitCode::NoFiles);
}

#[test]
fn reads_no_ignore_files_for_the_negated_option() {
    // Arrange
    let (_dir, cwd) = root(&[("a.js", BROKEN), (".gitignore", "a.js\n")]);

    // Act
    let (_, _, code) = run_in(&["checksync", "--no-ignore-files", "a.js"], Ok(cwd));

    // Assert
    assert_eq!(code, ExitCode::ParseErrors);
}

/// Creates a checksync root with a configuration file holding `config`, and
/// a folder, `sub`, holding two files whose tags point at each other, one of
/// them with the wrong checksum. Returns the root with its symlinks resolved.
fn configured_root(config: &str) -> (TempDir, PathBuf) {
    let (dir, path) = root(&[(".checksyncrc", config)]);
    fs::create_dir(path.join("sub")).unwrap();
    fs::write(
        path.join("sub/a.js"),
        "// sync-start:x 1 sub/b.js\nline\n// sync-end:x\n",
    )
    .unwrap();
    fs::write(
        path.join("sub/b.js"),
        "// sync-start:x 102760893 sub/a.js\nline\n// sync-end:x\n",
    )
    .unwrap();
    (dir, path)
}

#[test]
fn checks_the_files_below_the_starting_folder_from_the_configuration_folder() {
    // Arrange
    let (_dir, root) = configured_root("{}");

    // Act
    let (out, _, _) = run_in(&["checksync"], Ok(root.join("sub")));

    // Assert
    assert!(out.starts_with(&native("Mismatch sub/a.js:1\n")), "{out}");
}

#[test]
fn names_the_launch_path_relative_to_the_configuration_folder() {
    // Arrange
    let (_dir, root) = configured_root("{}");

    // Act
    let (out, _, _) = run_in(&["./cs"], Ok(root.join("sub")));

    // Assert
    assert!(out.contains(&native("  sub/cs -u sub/a.js\n")), "{out}");
}

#[test]
fn keeps_a_bare_launch_command_as_it_is() {
    // Arrange
    let (_dir, root) = configured_root("{}");

    // Act
    let (out, _, _) = run_in(&["checksync"], Ok(root.join("sub")));

    // Assert
    assert!(out.contains(&native("  checksync -u sub/a.js\n")), "{out}");
}

#[test]
fn uses_the_settings_of_the_configuration_file() {
    // Arrange
    let (_dir, root) = configured_root(r#"{"json": true}"#);

    // Act
    let (out, _, _) = run_in(&["checksync"], Ok(root));

    // Assert
    assert!(out.starts_with("{\n    \"version\": "), "{out}");
}

#[test]
fn does_not_annotate_json_the_configuration_file_asks_for() {
    // Arrange
    let (_dir, root) = configured_root(r#"{"json": true}"#);

    // Act
    let (out, _, _) = run_annotating(&["checksync"], Ok(root.clone()), Some(root));

    // Assert
    assert!(!out.contains("::"), "{out}");
}

#[test]
fn ignores_the_configuration_file_for_no_config() {
    // Arrange
    let (_dir, root) = configured_root(r#"{"json": true}"#);

    // Act
    let (out, _, _) = run_in(&["checksync", "--no-config"], Ok(root));

    // Assert
    assert!(out.starts_with(&native("Mismatch sub/a.js:1\n")), "{out}");
}

#[test]
fn uses_the_configuration_file_given() {
    // Arrange
    let (_dir, root) = configured_root("{}");
    fs::write(root.join("sub/rc.json"), r#"{"json": true}"#).unwrap();

    // Act
    let (out, _, _) = run_in(&["checksync", "--config", "sub/rc.json"], Ok(root));

    // Assert
    assert!(out.starts_with("{\n    \"version\": "), "{out}");
}

#[test]
fn reports_a_configuration_file_that_cannot_be_used() {
    // Arrange
    let (_dir, root) = configured_root(r#"{"nope": true}"#);

    // Act
    let (_, _, code) = run_in(&["checksync"], Ok(root));

    // Assert
    assert_eq!(code, ExitCode::BadConfig);
}

#[test]
fn works_in_the_folder_given() {
    // Arrange
    let (_dir, root) = configured_root("{}");

    // Act
    let (out, _, _) = run_in(&["checksync", "--cwd", "sub", "--no-config"], Ok(root));

    // Assert
    assert!(out.starts_with("Mismatch a.js:1\n"), "{out}");
}

#[test]
fn finds_the_configuration_file_from_the_folder_given() {
    // Arrange
    let (_dir, root) = configured_root("{}");

    // Act
    let (out, _, _) = run_in(&["checksync", "--cwd", "sub"], Ok(root));

    // Assert
    assert!(out.starts_with(&native("Mismatch sub/a.js:1\n")), "{out}");
}

#[test]
fn names_the_launch_path_relative_to_the_folder_given() {
    // Arrange
    let (_dir, root) = configured_root("{}");

    // Act
    let (out, _, _) = run_in(&["./cs", "--cwd", "sub", "--no-config"], Ok(root));

    // Assert
    assert!(out.contains(&native("  ../cs -u a.js\n")), "{out}");
}

#[test]
fn fails_for_a_folder_that_does_not_exist() {
    // Arrange
    let (_dir, root) = configured_root("{}");

    // Act
    let (_, _, code) = run_in(&["checksync", "--cwd", "missing"], Ok(root));

    // Assert
    assert_eq!(code, ExitCode::Catastrophic);
}

#[test]
fn makes_tag_paths_relative_to_the_root_folder_given() {
    // Arrange
    let (_dir, root) = root(&[]);
    fs::create_dir(root.join("lib")).unwrap();
    for (name, text) in [IN_SYNC, B] {
        fs::write(root.join("lib").join(name), text).unwrap();
    }

    // Act
    let (out, _, _) = run_in(&["checksync", "--root", "lib", "lib/*.js"], Ok(root));

    // Assert
    assert_eq!(out, "🎉  Everything is in sync!\n");
}

#[test]
fn refuses_a_root_folder_with_a_root_marker() {
    // Arrange
    let (_dir, root) = root(&[]);

    // Act
    let (_, _, code) = run_in(&["checksync", "--root", ".", "-m", ".git"], Ok(root));

    // Assert
    assert_eq!(code, ExitCode::UnknownArgs);
}

#[test]
fn prints_the_settings_of_the_configuration_file_when_asked() {
    // Arrange
    let (_dir, root) = configured_root(r#"{"comments": ["--"]}"#);

    // Act
    let (out, _, _) = run_in(&["checksync", "--print-config"], Ok(root));

    // Assert
    assert!(
        out.contains("\n    \"comments\": [\n        \"--\"\n    ],\n"),
        "{out}"
    );
}

#[test]
fn prints_the_settings_the_command_line_gives_over_the_configuration_file() {
    // Arrange
    let (_dir, root) = configured_root(r#"{"json": false}"#);

    // Act
    let (out, _, _) = run_in(&["checksync", "--print-config", "--json"], Ok(root));

    // Assert
    assert!(out.contains("\n    \"json\": true,\n"), "{out}");
}

#[test]
fn does_not_check_when_printing_the_settings() {
    // Arrange
    let (_dir, root) = configured_root("{}");

    // Act
    let (out, _, _) = run_in(&["checksync", "--print-config"], Ok(root));

    // Assert
    assert!(!out.contains("Mismatch"), "{out}");
}

#[test]
fn succeeds_when_printing_the_settings() {
    // Arrange
    let (_dir, root) = configured_root("{}");

    // Act
    let (_, _, code) = run_in(&["checksync", "--print-config"], Ok(root));

    // Assert
    assert_eq!(code, ExitCode::Success);
}

#[test]
fn prints_only_the_settings_when_verbose() {
    // Arrange
    let (_dir, root) = configured_root("{}");

    // Act
    let (out, _, _) = run_in(&["checksync", "--print-config", "--verbose"], Ok(root));

    // Assert
    assert!(out.starts_with('{') && out.ends_with("}\n"), "{out}");
}

#[test]
fn prints_the_root_folder_given_relative_to_the_run_folder() {
    // Arrange
    let (_dir, root) = configured_root("{}");

    // Act
    let (out, _, _) = run_in(&["checksync", "--print-config", "--root", "sub"], Ok(root));

    // Assert
    assert!(out.contains("\n    \"root\": \"sub\",\n"), "{out}");
}

#[test]
fn prints_the_migration_mode_given_over_the_configuration_file() {
    // Arrange
    let mapping = r#"{"to": "https://x.test/", "from": ["sub/"]}"#;
    let (_dir, root) = configured_root(&format!(
        r#"{{"migration": {{"mode": "missing", "mappings": [{mapping}]}}}}"#
    ));

    // Act
    let (out, _, _) = run_in(
        &["checksync", "--print-config", "--migrate", "all"],
        Ok(root),
    );

    // Assert
    assert!(out.contains("\"mode\": \"all\""), "{out}");
}

#[test]
fn reports_a_configuration_file_that_cannot_be_used_when_printing_the_settings() {
    // Arrange
    let (_dir, root) = configured_root(r#"{"nope": true}"#);

    // Act
    let (_, _, code) = run_in(&["checksync", "--print-config"], Ok(root));

    // Assert
    assert_eq!(code, ExitCode::BadConfig);
}

#[test]
fn makes_tag_paths_relative_to_the_root_folder_of_the_configuration_file() {
    // Arrange
    let (_dir, root) = root(&[(".checksyncrc", r#"{"root": "lib"}"#)]);
    fs::create_dir(root.join("lib")).unwrap();
    for (name, text) in [IN_SYNC, B] {
        fs::write(root.join("lib").join(name), text).unwrap();
    }

    // Act
    let (out, _, _) = run_in(&["checksync", "lib/*.js"], Ok(root));

    // Assert
    assert_eq!(out, "🎉  Everything is in sync!\n");
}

/// Runs the command line `args` in `cwd` with room for a crab, and returns what's drawn there.
fn crab_line(args: &[&str], cwd: PathBuf) -> String {
    crab_line_in(false, args, cwd)
}

/// Does what [`crab_line`] does, in CI when `in_ci` is `true`.
fn crab_line_in(in_ci: bool, args: &[&str], cwd: PathBuf) -> String {
    let sand = Shared::default();
    run(
        args.iter().map(OsString::from),
        &PackageManagerEnv::default(),
        Ok(cwd),
        false,
        None,
        in_ci,
        Some(sand.beach()),
        io::sink(),
        io::sink(),
    );
    sand.text()
}

#[test]
fn walks_the_crab_asked_for() {
    // Arrange
    let (_dir, cwd) = root(&[IN_SYNC, B]);

    // Act
    let drawn = crab_line(&["checksync", "--progress=🦀"], cwd);

    // Assert
    assert!(drawn.contains('🦀'));
}

#[test]
fn walks_the_crab_the_configuration_asks_for() {
    // Arrange
    let config = (".checksyncrc.json", r#"{"progress": "crab"}"#);
    let (_dir, cwd) = root(&[config, IN_SYNC, B]);

    // Act
    let drawn = crab_line(&["checksync"], cwd);

    // Assert
    assert!(drawn.contains('🦀'));
}

#[rstest]
#[case::json(&["checksync", "--progress=🦀", "--json"])]
#[case::json_cache(&["checksync", "--progress=🦀", "--json", "--output-cache"])]
#[case::print_config(&["checksync", "--progress=🦀", "--print-config"])]
#[case::no_progress(&["checksync", "--progress=none"])]
fn keeps_the_crab_in_with(#[case] args: &[&str]) {
    // Arrange
    let (_dir, cwd) = root(&[IN_SYNC, B]);

    // Act
    let drawn = crab_line(args, cwd);

    // Assert
    assert_eq!(drawn, "");
}

#[test]
fn keeps_the_crab_in_when_the_configuration_asks_for_json() {
    // Arrange
    let config = (".checksyncrc.json", r#"{"progress": "🦀", "json": true}"#);
    let (_dir, cwd) = root(&[config, IN_SYNC, B]);

    // Act
    let drawn = crab_line(&["checksync"], cwd);

    // Assert
    assert_eq!(drawn, "");
}

#[test]
fn keeps_the_crab_in_when_in_ci() {
    // Arrange
    let (_dir, cwd) = root(&[IN_SYNC, B]);

    // Act
    let drawn = crab_line_in(true, &["checksync", "--progress=🦀"], cwd);

    // Assert
    assert_eq!(drawn, "");
}

#[test]
fn prints_the_progress_asked_for_when_in_ci() {
    // Arrange
    let (_dir, cwd) = root(&[]);
    let mut out = Vec::new();
    let args = ["checksync", "--print-config", "--progress=🦀"];

    // Act
    run(
        args.map(OsString::from),
        &PackageManagerEnv::default(),
        Ok(cwd),
        false,
        None,
        true,
        None,
        &mut out,
        io::sink(),
    );

    // Assert
    let out = String::from_utf8(out).unwrap();
    assert!(out.contains(r#""progress": "🦀""#), "{out}");
}
