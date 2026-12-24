use std::fs;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use tempfile::TempDir;

use super::{ConfigSource, GivenOptions, config_folder, default_include_globs, resolve_options};
use crate::exit_code::ExitCode;
use crate::migration::{MigrationMode, MigrationOptions};
use crate::options::{AutoFix, Options};
use crate::output::{Format, Logger};

/// Creates a folder, with links in its path resolved, holding each file in
/// `files` with its text. A file's folders are created as needed.
fn folder(files: &[(&str, &str)]) -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let path = dir.path().canonicalize().unwrap();
    for (file, text) in files {
        let file = path.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    (dir, path)
}

/// Resolves `given` from `cwd`, and returns the result with the verbose
/// messages written.
fn resolve(given: GivenOptions, cwd: &Path) -> (Result<(Options, PathBuf), ExitCode>, String) {
    let mut log = Logger::new(Vec::new(), Vec::new(), Format::new(false), true);
    let result = resolve_options(given, cwd, &mut log);
    let (out, _) = log.into_streams();
    (result, String::from_utf8(out).unwrap())
}

/// Returns the options a run resolves to from `cwd`, which must succeed.
fn options(given: GivenOptions, cwd: &Path) -> Options {
    resolve(given, cwd).0.unwrap().0
}

/// Returns the options given with only `config` set.
fn given_config(config: ConfigSource) -> GivenOptions {
    GivenOptions {
        config,
        ..GivenOptions::default()
    }
}

/// Returns `items` as owned strings.
fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|&item| item.to_owned()).collect()
}

#[test]
fn uses_the_defaults_without_a_configuration_file() {
    // Arrange
    let (_dir, cwd) = folder(&[]);

    // Act
    let result = resolve(given_config(ConfigSource::Skip), &cwd).0;

    // Assert
    assert_eq!(result, Ok((Options::new(Vec::new()), cwd)));
}

#[test]
fn says_when_it_skips_the_configuration_file() {
    // Arrange
    let (_dir, cwd) = folder(&[]);

    // Act
    let (_, err) = resolve(given_config(ConfigSource::Skip), &cwd);

    // Assert
    assert_eq!(err, "Verbose  Skipping configuration file search\n");
}

#[test]
fn skips_a_configuration_file_that_would_be_found() {
    // Arrange
    let (_dir, cwd) = folder(&[
        ("package.json", "{}"),
        (".checksyncrc", r#"{"json": true}"#),
    ]);

    // Act
    let result = options(given_config(ConfigSource::Skip), &cwd);

    // Assert
    assert!(!result.json);
}

#[test]
fn uses_the_configuration_file_it_finds() {
    // Arrange
    let (_dir, cwd) = folder(&[
        ("package.json", "{}"),
        (".checksyncrc", r#"{"json": true}"#),
    ]);

    // Act
    let result = options(GivenOptions::default(), &cwd);

    // Assert
    assert!(result.json);
}

#[test]
fn runs_in_the_folder_of_the_configuration_file_it_finds() {
    // Arrange
    let (_dir, root) = folder(&[
        ("package.json", "{}"),
        (".checksyncrc", "{}"),
        ("a/b.js", ""),
    ]);

    // Act
    let result = resolve(GivenOptions::default(), &root.join("a")).0;

    // Assert
    assert_eq!(result.map(|(_, folder)| folder), Ok(root));
}

#[test]
fn runs_in_the_working_folder_when_it_finds_no_configuration_file() {
    // Arrange
    let (_dir, cwd) = folder(&[]);

    // Act
    let result = resolve(GivenOptions::default(), &cwd).0;

    // Assert
    assert_eq!(result.map(|(_, folder)| folder), Ok(cwd));
}

#[test]
fn finds_the_configuration_file_beside_the_root_marker_given() {
    // Arrange
    let (_dir, root) = folder(&[
        ("m", ""),
        (".checksyncrc", r#"{"json": true}"#),
        ("a/package.json", "{}"),
    ]);
    let given = GivenOptions {
        root_marker: Some("m".to_owned()),
        ..GivenOptions::default()
    };

    // Act
    let result = options(given, &root.join("a"));

    // Assert
    assert!(result.json);
}

#[test]
fn finds_the_configuration_file_beside_the_default_root_marker_for_an_empty_one() {
    // Arrange
    let (_dir, root) = folder(&[
        ("package.json", "{}"),
        (".checksyncrc", r#"{"json": true}"#),
        ("a/.checksyncrc", "{}"),
    ]);
    let given = GivenOptions {
        root_marker: Some(String::new()),
        ..GivenOptions::default()
    };

    // Act
    let result = options(given, &root.join("a"));

    // Assert
    assert!(result.json);
}

#[test]
fn reads_the_configuration_file_given_relative_to_the_working_folder() {
    // Arrange
    let (_dir, cwd) = folder(&[("c/rc.json", r#"{"json": true}"#)]);
    let given = given_config(ConfigSource::File(PathBuf::from("c/rc.json")));

    // Act
    let result = resolve(given, &cwd).0;

    // Assert
    assert_eq!(
        result.map(|(options, folder)| (options.json, folder)),
        Ok((true, cwd.join("c")))
    );
}

#[test]
fn says_which_configuration_file_was_given() {
    // Arrange
    let (_dir, cwd) = folder(&[("rc.json", "{}")]);
    let given = given_config(ConfigSource::File(PathBuf::from("rc.json")));

    // Act
    let (_, err) = resolve(given, &cwd);

    // Assert
    assert!(
        err.starts_with(
            "Verbose  Using --config file: rc.json\n\
             Verbose  Loading configuration from rc.json\n"
        ),
        "{err}"
    );
}

#[test]
fn says_it_moves_to_the_folder_of_a_configuration_file_named_alone() {
    // Arrange
    let (_dir, cwd) = folder(&[("rc.json", "{}")]);
    let given = given_config(ConfigSource::File(PathBuf::from("rc.json")));

    // Act
    let (_, err) = resolve(given, &cwd);

    // Assert
    assert!(
        err.ends_with("Verbose  Changing working directory to .\n"),
        "{err}"
    );
}

#[test]
fn fails_for_an_empty_configuration_file_path() {
    // Arrange
    let (_dir, cwd) = folder(&[]);
    let given = given_config(ConfigSource::File(PathBuf::new()));

    // Act
    let (result, err) = resolve(given, &cwd);

    // Assert
    assert_eq!(
        (result, err.contains("Using --config file")),
        (Err(ExitCode::BadConfig), false)
    );
}

#[test]
fn fails_for_a_configuration_file_that_cannot_be_used() {
    // Arrange
    let (_dir, cwd) = folder(&[("rc.json", r#"{"nope": 1}"#)]);
    let given = given_config(ConfigSource::File(PathBuf::from("rc.json")));

    // Act
    let result = resolve(given, &cwd).0;

    // Assert
    assert_eq!(result, Err(ExitCode::BadConfig));
}

#[test]
fn uses_each_setting_of_the_configuration_file() {
    // Arrange
    let (_dir, cwd) = folder(&[(
        "rc.json",
        r#"{
            "includeGlobs": ["src/**"],
            "excludeGlobs": ["gen/**"],
            "ignoreFiles": [],
            "comments": ["--"],
            "allowEmptyTags": true,
            "rootMarker": ".root",
            "json": true,
            "autoFix": true,
            "dryRun": true
        }"#,
    )]);
    let given = given_config(ConfigSource::File(PathBuf::from("rc.json")));

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(
        result,
        Options::new(strings(&["src/**"]))
            .with_exclude_globs(strings(&["gen/**"]))
            .with_ignore_files(Vec::new())
            .with_comments(strings(&["--"]))
            .with_allow_empty_tags(true)
            .with_root_marker(Some(".root".to_owned()))
            .with_json(true)
            .with_update_tags(true, true)
    );
}

#[test]
fn prefers_each_option_given_to_the_configuration_file() {
    // Arrange
    let (_dir, cwd) = folder(&[(
        "rc.json",
        r#"{
            "includeGlobs": ["src/**"],
            "excludeGlobs": ["gen/**"],
            "ignoreFiles": [],
            "comments": ["--"],
            "allowEmptyTags": true,
            "rootMarker": ".root",
            "json": true,
            "autoFix": true,
            "dryRun": true
        }"#,
    )]);
    let given = GivenOptions {
        include_globs: strings(&["lib/**"]),
        exclude_globs: Some(strings(&["out/**"])),
        ignore_files: Some(strings(&[".ignore"])),
        comments: Some(strings(&["#"])),
        allow_empty_tags: Some(false),
        root_marker: Some("m".to_owned()),
        json: Some(false),
        update_tags: Some(true),
        dry_run: Some(false),
        ..given_config(ConfigSource::File(PathBuf::from("rc.json")))
    };

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(
        result,
        Options::new(strings(&["lib/**"]))
            .with_exclude_globs(strings(&["out/**"]))
            .with_ignore_files(strings(&[".ignore"]))
            .with_comments(strings(&["#"]))
            .with_root_marker(Some("m".to_owned()))
            .with_update_tags(true, false)
    );
}

#[test]
fn turns_off_fixing_tags_the_configuration_file_turns_on() {
    // Arrange
    let (_dir, cwd) = folder(&[("rc.json", r#"{"autoFix": true}"#)]);
    let given = GivenOptions {
        update_tags: Some(false),
        ..given_config(ConfigSource::File(PathBuf::from("rc.json")))
    };

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(result.auto_fix, AutoFix::Off);
}

#[test]
fn checks_nothing_for_empty_include_globs_in_the_configuration_file() {
    // Arrange
    let (_dir, cwd) = folder(&[("rc.json", r#"{"includeGlobs": []}"#)]);
    let given = given_config(ConfigSource::File(PathBuf::from("rc.json")));

    // Act
    let result = options(given, &cwd);

    // Assert
    assert!(result.include_globs.is_empty());
}

#[test]
fn checks_the_files_below_the_starting_folder_by_default() {
    // Arrange
    let (_dir, root) = folder(&[
        ("package.json", "{}"),
        (".checksyncrc", "{}"),
        ("a/b/c.js", ""),
    ]);

    // Act
    let result = options(GivenOptions::default(), &root.join("a/b"));

    // Assert
    assert_eq!(result.include_globs, ["a/b/**"]);
}

#[test]
fn uses_the_migration_of_the_configuration_file() {
    // Arrange
    let (_dir, cwd) = folder(&[(
        "rc.json",
        r#"{"migration": {"mappings": [{"from": ["a/"], "to": "https://x/"}]}}"#,
    )]);
    let given = given_config(ConfigSource::File(PathBuf::from("rc.json")));

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(
        result.migration,
        Some(MigrationOptions {
            mode: MigrationMode::Missing,
            mappings: IndexMap::from([("a/".to_owned(), "https://x/".to_owned())]),
        })
    );
}

#[test]
fn applies_the_migration_to_the_tags_given() {
    // Arrange
    let (_dir, cwd) = folder(&[(
        "rc.json",
        r#"{"migration": {"mode": "missing", "mappings": [{"from": ["a/"], "to": "https://x/"}]}}"#,
    )]);
    let given = GivenOptions {
        migrate: Some(MigrationMode::All),
        ..given_config(ConfigSource::File(PathBuf::from("rc.json")))
    };

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(
        result.migration.map(|migration| migration.mode),
        Some(MigrationMode::All)
    );
}

#[test]
fn migrates_nothing_without_the_mappings_of_a_configuration_file() {
    // Arrange
    let (_dir, cwd) = folder(&[]);
    let given = GivenOptions {
        migrate: Some(MigrationMode::All),
        ..given_config(ConfigSource::Skip)
    };

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(result.migration, None);
}

#[test]
fn writes_the_cache_to_the_file_given() {
    // Arrange
    let (_dir, cwd) = folder(&[]);
    let given = GivenOptions {
        output_cache: Some("c.json".to_owned()),
        ..given_config(ConfigSource::Skip)
    };

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(result.output_cache, Some(PathBuf::from("c.json")));
}

#[test]
fn uses_a_configuration_folder_that_cannot_be_resolved_as_written() {
    // Arrange
    let (_dir, cwd) = folder(&[]);
    let mut log = Logger::new(Vec::new(), Vec::new(), Format::new(false), false);

    // Act
    let result = config_folder(Path::new("missing/../gone/rc.json"), &cwd, &mut log);

    // Assert
    assert_eq!(result, cwd.join("gone"));
}

#[cfg(unix)]
#[test]
fn runs_in_the_folder_a_link_to_the_configuration_folder_leads_to() {
    // Arrange
    let (_dir, cwd) = folder(&[("real/rc.json", "{}")]);
    std::os::unix::fs::symlink(cwd.join("real"), cwd.join("link")).unwrap();
    let given = given_config(ConfigSource::File(PathBuf::from("link/rc.json")));

    // Act
    let result = resolve(given, &cwd).0;

    // Assert
    assert_eq!(result.map(|(_, folder)| folder), Ok(cwd.join("real")));
}

#[test]
fn matches_everything_when_starting_in_the_run_folder() {
    // Arrange
    let folder = Path::new("/r");

    // Act
    let result = default_include_globs(folder, folder);

    // Assert
    assert_eq!(result, ["**"]);
}

#[test]
fn matches_everything_when_starting_outside_the_run_folder() {
    // Arrange
    let start = Path::new("/elsewhere");

    // Act
    let result = default_include_globs(start, Path::new("/r"));

    // Assert
    assert_eq!(result, ["**"]);
}

#[test]
fn matches_everything_when_starting_above_the_run_folder() {
    // Arrange
    let start = Path::new("/r");

    // Act
    let result = default_include_globs(start, Path::new("/r/a"));

    // Assert
    assert_eq!(result, ["**"]);
}

#[test]
fn matches_the_files_below_a_starting_folder_whose_name_starts_with_dots() {
    // Arrange
    let start = Path::new("/r/..a");

    // Act
    let result = default_include_globs(start, Path::new("/r"));

    // Assert
    assert_eq!(result, ["..a/**"]);
}

#[cfg(not(windows))]
#[test]
fn escapes_glob_characters_in_the_starting_folder() {
    // Arrange
    let start = Path::new("/r/a[1]");

    // Act
    let result = default_include_globs(start, Path::new("/r"));

    // Assert
    assert_eq!(result, [r"a\[1\]/**"]);
}

#[test]
fn uses_the_root_folder_given_relative_to_the_working_folder() {
    // Arrange
    let (_dir, cwd) = folder(&[("lib/a.js", "")]);
    let given = GivenOptions {
        root: Some(PathBuf::from("lib")),
        ..given_config(ConfigSource::Skip)
    };

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(result.root, Some(cwd.join("lib")));
}

#[test]
fn finds_the_configuration_file_in_the_root_folder_given() {
    // Arrange
    let (_dir, cwd) = folder(&[
        ("lib/.checksyncrc", r#"{"json": true}"#),
        ("lib/a/b.js", ""),
    ]);
    let given = GivenOptions {
        root: Some(PathBuf::from("..")),
        ..GivenOptions::default()
    };

    // Act
    let result = options(given, &cwd.join("lib/a"));

    // Assert
    assert!(result.json);
}

#[test]
fn fails_for_a_root_folder_that_does_not_exist() {
    // Arrange
    let (_dir, cwd) = folder(&[]);
    let given = GivenOptions {
        root: Some(PathBuf::from("missing")),
        ..given_config(ConfigSource::Skip)
    };

    // Act
    let result = resolve(given, &cwd).0;

    // Assert
    assert_eq!(result, Err(ExitCode::Catastrophic));
}

#[test]
fn fails_for_a_root_folder_that_is_a_file() {
    // Arrange
    let (_dir, cwd) = folder(&[("a.js", "")]);
    let given = GivenOptions {
        root: Some(PathBuf::from("a.js")),
        ..given_config(ConfigSource::Skip)
    };

    // Act
    let result = resolve(given, &cwd).0;

    // Assert
    assert_eq!(result, Err(ExitCode::Catastrophic));
}

#[test]
fn says_why_the_root_folder_cannot_be_used() {
    // Arrange
    let (_dir, cwd) = folder(&[("a.js", "")]);
    let mut log = Logger::new(Vec::new(), Vec::new(), Format::new(false), false);
    let given = GivenOptions {
        root: Some(PathBuf::from("a.js")),
        ..given_config(ConfigSource::Skip)
    };

    // Act
    let _ = resolve_options(given, &cwd, &mut log);

    // Assert
    let (_, err) = log.into_streams();
    assert!(
        String::from_utf8(err)
            .unwrap()
            .contains("Unable to use the root folder a.js: not a folder"),
    );
}

#[test]
fn replaces_the_root_marker_of_the_configuration_file_with_the_root_folder() {
    // Arrange
    let (_dir, cwd) = folder(&[("rc.json", r#"{"rootMarker": ".git"}"#)]);
    let given = GivenOptions {
        root: Some(PathBuf::from(".")),
        ..given_config(ConfigSource::File(PathBuf::from("rc.json")))
    };

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!((result.root, result.root_marker), (Some(cwd), None));
}

#[test]
fn uses_the_root_marker_for_an_empty_root_folder() {
    // Arrange
    let (_dir, cwd) = folder(&[]);
    let given = GivenOptions {
        root: Some(PathBuf::new()),
        ..given_config(ConfigSource::Skip)
    };

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(result.root, None);
}
