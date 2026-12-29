use std::fs;
use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

use rstest::rstest;
use tempfile::TempDir;

use super::{Rewritable, fix_file, fix_handle};
use crate::errors::FixAction;

fn replace(line: usize, declaration: &str, text: &str) -> FixAction {
    FixAction::Replace {
        line,
        text: text.to_owned(),
        description: format!("Replace line {line}"),
        declaration: declaration.to_owned(),
    }
}

fn delete(line: usize, declaration: &str) -> FixAction {
    FixAction::Delete {
        line,
        description: format!("Delete line {line}"),
        declaration: declaration.to_owned(),
    }
}

fn file_with(contents: &str) -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("a.txt");
    fs::write(&file, contents).unwrap();
    (dir, file)
}

/// The step at which a [`FailingFile`] fails.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Read,
    Seek,
    Write,
    SetLen,
}

/// A file in memory whose given step fails.
struct FailingFile {
    contents: Cursor<Vec<u8>>,
    fails: Step,
}

impl FailingFile {
    fn new(fails: Step) -> Self {
        Self {
            contents: Cursor::new(b"a\n".to_vec()),
            fails,
        }
    }

    fn check(&self, step: Step) -> io::Result<()> {
        if self.fails == step {
            Err(io::Error::other("failed"))
        } else {
            Ok(())
        }
    }
}

impl Read for FailingFile {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.check(Step::Read)?;
        self.contents.read(buf)
    }
}

impl Write for FailingFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.check(Step::Write)?;
        self.contents.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Seek for FailingFile {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.check(Step::Seek)?;
        self.contents.seek(pos)
    }
}

impl Rewritable for FailingFile {
    fn set_len(&mut self, _: u64) -> io::Result<()> {
        self.check(Step::SetLen)
    }
}

#[test]
fn replaces_a_fixed_line() {
    // Arrange
    let (_dir, file) = file_with("a\n// old\nb\n");
    let fix = replace(2, "// old", "// new");

    // Act
    fix_file(&file, &[&fix], false).unwrap();

    // Assert
    assert_eq!(fs::read_to_string(&file).unwrap(), "a\n// new\nb\n");
}

#[test]
fn deletes_a_deleted_line() {
    // Arrange
    let (_dir, file) = file_with("a\n// old\nb\n");
    let fix = delete(2, "// old");

    // Act
    fix_file(&file, &[&fix], false).unwrap();

    // Assert
    assert_eq!(fs::read_to_string(&file).unwrap(), "a\nb\n");
}

#[test]
fn keeps_the_ending_of_each_line_left_alone() {
    // Arrange
    let (_dir, file) = file_with("a\r\nb\rc\n// old\n");
    let fix = replace(4, "// old", "// new");

    // Act
    fix_file(&file, &[&fix], false).unwrap();

    // Assert
    assert_eq!(fs::read(&file).unwrap(), b"a\r\nb\rc\n// new\n");
}

#[test]
fn keeps_the_ending_of_a_replaced_line() {
    // Arrange
    let (_dir, file) = file_with("// old\r\nb\n");
    let fix = replace(1, "// old", "// new");

    // Act
    fix_file(&file, &[&fix], false).unwrap();

    // Assert
    assert_eq!(fs::read(&file).unwrap(), b"// new\r\nb\n");
}

#[test]
fn removes_the_ending_of_a_deleted_line() {
    // Arrange
    let (_dir, file) = file_with("a\n// old\r\nb\n");
    let fix = delete(2, "// old");

    // Act
    fix_file(&file, &[&fix], false).unwrap();

    // Assert
    assert_eq!(fs::read(&file).unwrap(), b"a\nb\n");
}

#[test]
fn keeps_a_missing_final_line_break() {
    // Arrange
    let (_dir, file) = file_with("// old\nb");
    let fix = replace(1, "// old", "// new");

    // Act
    fix_file(&file, &[&fix], false).unwrap();

    // Assert
    assert_eq!(fs::read(&file).unwrap(), b"// new\nb");
}

#[test]
fn keeps_a_missing_final_line_break_on_a_replaced_line() {
    // Arrange
    let (_dir, file) = file_with("a\n// old");
    let fix = replace(2, "// old", "// new");

    // Act
    fix_file(&file, &[&fix], false).unwrap();

    // Assert
    assert_eq!(fs::read(&file).unwrap(), b"a\n// new");
}

#[test]
fn leaves_the_line_before_a_deleted_last_line_as_it_was() {
    // Arrange
    let (_dir, file) = file_with("a\n\n// old");
    let fix = delete(3, "// old");

    // Act
    fix_file(&file, &[&fix], false).unwrap();

    // Assert
    assert_eq!(fs::read(&file).unwrap(), b"a\n\n");
}

#[test]
fn keeps_an_empty_line_after_a_lone_carriage_return_apart() {
    // Arrange
    let (_dir, file) = file_with("a\r// old\n\nb");
    let fix = delete(2, "// old");

    // Act
    fix_file(&file, &[&fix], false).unwrap();

    // Assert
    assert_eq!(fs::read(&file).unwrap(), b"a\r\n\nb");
}

#[test]
fn keeps_an_empty_replacement_after_a_lone_carriage_return_apart() {
    // Arrange
    let (_dir, file) = file_with("a\r// x\n// old\n");
    let delete_fix = delete(2, "// x");
    let replace_fix = replace(3, "// old", "");

    // Act
    fix_file(&file, &[&delete_fix, &replace_fix], false).unwrap();

    // Assert
    assert_eq!(fs::read(&file).unwrap(), b"a\r\n\n");
}

#[test]
fn leaves_a_line_after_a_lone_carriage_return_as_it_was() {
    // Arrange
    let (_dir, file) = file_with("a\r// old\nb\n");
    let fix = delete(2, "// old");

    // Act
    fix_file(&file, &[&fix], false).unwrap();

    // Assert
    assert_eq!(fs::read(&file).unwrap(), b"a\rb\n");
}

#[test]
fn copies_bytes_that_are_not_utf8_as_they_are() {
    // Arrange
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("a.txt");
    fs::write(&file, b"\xff\n// old\n\xe2\x82").unwrap();
    let fix = replace(2, "// old", "// new");

    // Act
    fix_file(&file, &[&fix], false).unwrap();

    // Assert
    assert_eq!(fs::read(&file).unwrap(), b"\xff\n// new\n\xe2\x82");
}

#[test]
fn matches_a_declaration_as_checksync_decodes_it() {
    // Arrange
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("a.txt");
    fs::write(&file, b"// old \xe2\x82\n").unwrap();
    let fix = replace(1, "// old \u{fffd}", "// new");

    // Act
    fix_file(&file, &[&fix], false).unwrap();

    // Assert
    assert_eq!(fs::read(&file).unwrap(), b"// new\n");
}

#[test]
fn matches_a_last_line_as_checksync_decodes_it() {
    // Arrange
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("a.txt");
    fs::write(&file, b"// old \xe2\x82").unwrap();
    let fix = replace(1, "// old ", "// new");

    // Act
    fix_file(&file, &[&fix], false).unwrap();

    // Assert
    assert_eq!(fs::read(&file).unwrap(), b"// new");
}

#[test]
fn leaves_a_line_whose_text_is_not_the_declaration() {
    // Arrange
    let (_dir, file) = file_with("a\n// changed\n");
    let fix = replace(2, "// old", "// new");

    // Act
    let applied = fix_file(&file, &[&fix], false).unwrap();

    // Assert
    assert!(applied.is_empty());
}

#[test]
fn leaves_a_matching_line_with_another_number() {
    // Arrange
    let (_dir, file) = file_with("// old\n// old\n");
    let fix = replace(2, "// old", "// new");

    // Act
    fix_file(&file, &[&fix], false).unwrap();

    // Assert
    assert_eq!(fs::read_to_string(&file).unwrap(), "// old\n// new\n");
}

#[test]
fn applies_the_first_of_two_fixes_for_one_line() {
    // Arrange
    let (_dir, file) = file_with("// old\n");
    let first = replace(1, "// old", "// first");
    let second = replace(1, "// old", "// second");

    // Act
    fix_file(&file, &[&first, &second], false).unwrap();

    // Assert
    assert_eq!(fs::read_to_string(&file).unwrap(), "// first\n");
}

#[test]
fn returns_the_fixes_applied_in_line_order() {
    // Arrange
    let (_dir, file) = file_with("// one\n// two\n// three\n");
    let third = delete(3, "// three");
    let first = replace(1, "// one", "// 1");

    // Act
    let applied = fix_file(&file, &[&third, &first], false).unwrap();

    // Assert
    assert_eq!(applied, [&first, &third]);
}

#[test]
fn writes_nothing_for_a_dry_run() {
    // Arrange
    let (_dir, file) = file_with("// old\r\n");
    let fix = replace(1, "// old", "// new");

    // Act
    fix_file(&file, &[&fix], true).unwrap();

    // Assert
    assert_eq!(fs::read_to_string(&file).unwrap(), "// old\r\n");
}

#[test]
fn returns_the_fixes_a_dry_run_would_apply() {
    // Arrange
    let (_dir, file) = file_with("// old\n");
    let fix = replace(1, "// old", "// new");

    // Act
    let applied = fix_file(&file, &[&fix], true).unwrap();

    // Assert
    assert_eq!(applied, [&fix]);
}

#[test]
fn does_not_open_the_file_without_fixes() {
    // Arrange
    let dir = TempDir::new().unwrap();
    let missing = dir.path().join("missing.txt");

    // Act
    let result = fix_file(&missing, &[], false);

    // Assert
    assert!(result.unwrap().is_empty());
}

#[test]
fn fails_for_a_file_that_cannot_be_opened() {
    // Arrange
    let dir = TempDir::new().unwrap();
    let missing = dir.path().join("missing.txt");
    let fix = replace(1, "// old", "// new");

    // Act
    let result = fix_file(&missing, &[&fix], true);

    // Assert
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotFound);
}

#[rstest]
#[case::read(Step::Read)]
#[case::seek(Step::Seek)]
#[case::write(Step::Write)]
#[case::set_len(Step::SetLen)]
fn fails_when_a_step_fails(#[case] step: Step) {
    // Arrange
    let mut handle = FailingFile::new(step);
    let fix = replace(1, "a", "b");

    // Act
    let result = fix_handle(&mut handle, &[&fix], false);

    // Assert
    assert_eq!(result.unwrap_err().to_string(), "failed");
}
