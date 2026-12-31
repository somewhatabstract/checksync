use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::{check_sync, run as run_from};
use crate::exit_code::ExitCode;
use crate::marker_cache::real_path;
use crate::options::{AutoFix, Options};
use crate::output::{Format, Logger};

fn options(include_globs: &[&str]) -> Options {
    Options {
        include_globs: include_globs.iter().map(|&glob| glob.to_owned()).collect(),
        exclude_globs: Vec::new(),
        ignore_files: Vec::new(),
        comments: vec!["//".to_owned()],
        allow_empty_tags: false,
        root_marker: None,
        root: None,
        migration: None,
        json: false,
        auto_fix: AutoFix::Off,
        output_cache: None,
        crab: false,
    }
}

/// Creates a folder holding the given files, and returns it with its symlinks resolved.
fn folder(files: &[(&str, &str)]) -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let path = real_path(dir.path()).unwrap();
    for (name, text) in files {
        let file = path.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    (dir, path)
}

/// Checks the files `options` names under `cwd`, and returns what was written and the exit code.
fn run(options: &Options, cwd: &Path) -> ((String, String), ExitCode) {
    let mut log = Logger::new(Vec::new(), Vec::new(), Format::new(false), false);
    let code = check_sync(options, cwd, "checksync", &mut log);
    let (out, err) = log.into_streams();
    (
        (
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        ),
        code,
    )
}

#[test]
fn says_when_no_file_matches() {
    // Arrange
    let (_dir, cwd) = folder(&[]);

    // Act
    let result = run(&options(&["*.js"]), &cwd);

    // Assert
    assert_eq!(
        result,
        (
            (String::new(), "Error    No matching files\n".to_owned()),
            ExitCode::NoFiles
        )
    );
}

#[test]
fn fails_when_finding_the_files_fails() {
    // Arrange
    let (_dir, cwd) = folder(&[]);
    let pattern = "{a,b}".repeat(20);

    // Act
    let result = run(&options(&[&pattern]), &cwd);

    // Assert
    assert_eq!(
        result,
        (
            (
                String::new(),
                "Error    Unexpected catastrophic error\n".to_owned()
            ),
            ExitCode::Catastrophic
        )
    );
}

#[test]
fn succeeds_when_every_tag_is_in_sync() {
    // Arrange
    let (_dir, cwd) = folder(&[("package.json", "{}"), ("a.js", "no tags\n")]);

    // Act
    let result = run(&options(&["*.js"]), &cwd);

    // Assert
    assert_eq!(
        result,
        (
            ("🎉  Everything is in sync!\n".to_owned(), String::new()),
            ExitCode::Success
        )
    );
}

#[test]
fn reports_each_file_in_the_cache_in_order() {
    // Arrange
    let (_dir, cwd) = folder(&[
        ("package.json", "{}"),
        ("a.js", "// sync-start:x b.js\na\n// sync-end:x\n"),
        ("b.js", "// sync-start:x a.js\nb\n// sync-end:x\n"),
    ]);

    // Act
    let ((out, _), code) = run(&options(&["*.js"]), &cwd);

    // Assert
    let reported: Vec<&str> = out
        .lines()
        .filter(|line| line.starts_with("Mismatch"))
        .collect();
    assert_eq!(
        (reported, code),
        (
            vec!["Mismatch a.js:1", "Mismatch b.js:1"],
            ExitCode::DesynchronizedBlocks
        )
    );
}

#[test]
fn fails_when_two_files_have_the_same_path_from_different_roots() {
    // Arrange
    let tagged = "// sync-start:x b.js\na\n// sync-end:x\n";
    let (_dir, cwd) = folder(&[
        ("one/package.json", "{}"),
        ("one/a.js", tagged),
        ("two/package.json", "{}"),
        ("two/a.js", tagged),
    ]);

    // Act
    let ((_, err), code) = run(&options(&["*/a.js"]), &cwd);

    // Assert
    let one = Path::new("one").join("a.js");
    let two = Path::new("two").join("a.js");
    assert_eq!(
        (err.lines().last().unwrap().to_owned(), code),
        (
            format!(
                "Error    Cannot check {} and {} in the same run: they are under different \
                 root folders (the closest folders above them containing package.json). Check \
                 them separately, or set --root-marker (or rootMarker in your configuration) to \
                 a file that only a folder above both of them contains.",
                two.display(),
                one.display()
            ),
            ExitCode::Catastrophic
        )
    );
}

#[test]
fn gives_the_command_that_fixes_tags_relative_to_the_working_folder() {
    // Arrange
    let (_dir, cwd) = folder(&[
        ("package.json", "{}"),
        ("a.js", "// sync-start:x b.js\na\n// sync-end:x\n"),
        ("b.js", "// sync-start:x a.js\na\n// sync-end:x\n"),
    ]);
    let launched_as = cwd.join("bin").join("checksync");
    let mut log = Logger::new(Vec::new(), Vec::new(), Format::new(false), false);

    // Act
    run_from(&options(&["*.js"]), &cwd, &launched_as, &mut log);

    // Assert
    let (out, _) = log.into_streams();
    let out = String::from_utf8(out).unwrap();
    let fix = out.lines().find(|line| line.contains(" -u ")).unwrap();
    let command = Path::new("bin").join("checksync");
    assert_eq!(
        fix,
        format!("  {} -c \"//\" -u a.js b.js", command.display())
    );
}

#[test]
fn writes_only_the_report_for_a_dry_run_with_json() {
    // Arrange
    let (_dir, cwd) = folder(&[
        ("package.json", "{}"),
        ("a.js", "// sync-start:x 1 b.js\na\n// sync-end:x\n"),
        ("b.js", "// sync-start:x 2 a.js\nb\n// sync-end:x\n"),
    ]);
    let options = Options {
        auto_fix: AutoFix::DryRun,
        json: true,
        ..options(&["*.js"])
    };

    // Act
    let ((out, _), _) = run(&options, &cwd);

    // Assert
    assert!(
        serde_json::from_str::<serde_json::Value>(&out).is_ok(),
        "{out}"
    );
}

#[test]
fn says_that_a_dry_run_changes_no_files_before_anything_else() {
    // Arrange
    let (_dir, cwd) = folder(&[("package.json", "{}"), ("a.js", "no tags\n")]);
    let options = Options {
        auto_fix: AutoFix::DryRun,
        ..options(&["*.js"])
    };

    // Act
    let ((out, _), _) = run(&options, &cwd);

    // Assert
    assert_eq!(
        out,
        "Info     DRY-RUN: Files will not be modified\n🎉  Everything is in sync!\n"
    );
}

#[test]
fn fixes_the_tags_of_the_files_checked() {
    // Arrange
    let (_dir, cwd) = folder(&[
        ("package.json", "{}"),
        ("a.js", "// sync-start:x 1 b.js\na\n// sync-end:x\n"),
        ("b.js", "// sync-start:x 2 a.js\nb\n// sync-end:x\n"),
    ]);
    let options = Options {
        auto_fix: AutoFix::On,
        ..options(&["*.js"])
    };
    run(&options, &cwd);

    // Act
    let result = run(&options, &cwd);

    // Assert
    assert_eq!(
        result,
        (
            ("🎉  Everything is in sync!\n".to_owned(), String::new()),
            ExitCode::Success
        )
    );
}

#[test]
fn writes_the_cache_to_the_file_named() {
    // Arrange
    let (_dir, cwd) = folder(&[("package.json", "{}"), ("a.js", "no tags\n")]);
    let options = Options {
        output_cache: Some(PathBuf::from("out").join("..").join("cache.json")),
        ..options(&["*.js"])
    };
    run(&options, &cwd);

    // Act
    let written = fs::read_to_string(cwd.join("cache.json")).unwrap();

    // Assert
    assert!(written.contains("\"readOnly\":false"));
}

#[test]
fn says_where_it_wrote_the_cache() {
    // Arrange
    let (_dir, cwd) = folder(&[("package.json", "{}"), ("a.js", "no tags\n")]);
    let options = Options {
        output_cache: Some(cwd.join("cache.json")),
        ..options(&["*.js"])
    };

    // Act
    let result = run(&options, &cwd);

    // Assert
    assert_eq!(
        result,
        (
            (
                format!(
                    "Info     Cache written to {}\n",
                    cwd.join("cache.json").display()
                ),
                String::new()
            ),
            ExitCode::Success
        )
    );
}

#[test]
fn writes_the_cache_instead_of_checking_tags() {
    // Arrange
    let (_dir, cwd) = folder(&[
        ("package.json", "{}"),
        ("a.js", "// sync-start:x 1 b.js\na\n// sync-end:x\n"),
        ("b.js", "no tags\n"),
    ]);
    let options = Options {
        output_cache: Some(PathBuf::from("cache.json")),
        auto_fix: AutoFix::DryRun,
        ..options(&["a.js"])
    };

    // Act
    let result = run(&options, &cwd);

    // Assert
    assert_eq!(
        result,
        (
            (
                format!(
                    "Info     Cache written to {}\n",
                    cwd.join("cache.json").display()
                ),
                String::new()
            ),
            ExitCode::Success
        )
    );
}

#[test]
fn writes_the_cache_as_a_message_with_json() {
    // Arrange
    let (_dir, cwd) = folder(&[("package.json", "{}"), ("a.js", "no tags\n")]);
    let options = Options {
        output_cache: Some(PathBuf::from("cache.json")),
        json: true,
        ..options(&["*.js"])
    };

    // Act
    let ((out, _), _) = run(&options, &cwd);

    // Assert
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        json[cwd.join("a.js").to_string_lossy().as_ref()]["readOnly"],
        false
    );
}

#[test]
fn fails_when_the_cache_cannot_be_written() {
    // Arrange
    let (_dir, cwd) = folder(&[("package.json", "{}"), ("a.js", "no tags\n")]);
    let options = Options {
        output_cache: Some(PathBuf::from("missing").join("cache.json")),
        ..options(&["*.js"])
    };

    // Act
    let result = run(&options, &cwd);

    // Assert
    assert_eq!(
        result,
        (
            (
                String::new(),
                "Error    Unable to output cache\n".to_owned()
            ),
            ExitCode::Catastrophic
        )
    );
}

#[test]
fn checks_as_usual_when_a_crab_has_nowhere_to_walk() {
    // Arrange
    let tagged = "// sync-start:🦀 1 https://example.com\ncontent\n// sync-end:🦀\n";
    let (_dir, cwd) = folder(&[("package.json", "{}"), ("a.js", tagged)]);
    let options = Options {
        crab: true,
        ..options(&["*.js"])
    };

    // Act
    let (_, code) = run(&options, &cwd);

    // Assert
    assert_eq!(code, ExitCode::DesynchronizedBlocks);
}
