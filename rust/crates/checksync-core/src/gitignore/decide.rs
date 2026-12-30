//! Deciding what an ignore file's patterns say about a path.

use super::ignored_folders::{IgnoredFolders, parent};
use super::pattern::GitignorePattern;
use crate::types::IgnoreDecision;

/// Decides what an ignore file's patterns say about a file inside its folder.
///
/// `patterns` are the ignore file's patterns, in order, and `path` is the file's
/// path relative to the ignore file's folder, with `/` between names. The folders
/// above the file come first: if any of them is ignored, so is the file, whatever
/// the patterns say about the file itself. Otherwise the last pattern matching the
/// file decides. `ignored_folders` remembers what the same patterns said about
/// folders, so that each is matched against them only the first time.
#[must_use]
pub(super) fn decide_path(
    patterns: &[GitignorePattern],
    ignored_folders: &IgnoredFolders,
    path: &[u8],
) -> IgnoreDecision {
    let folder_ignored = parent(path).is_some_and(|folder| {
        ignored_folders.is_ignored(folder, &|folder| {
            last_match(patterns, folder, true) == IgnoreDecision::Ignored
        })
    });
    if folder_ignored {
        return IgnoreDecision::Ignored;
    }
    last_match(patterns, path, false)
}

/// Returns what the last ignore-file pattern matching a path says about it.
///
/// `patterns` are the ignore file's patterns, in order, and `path` is relative to
/// the ignore file's folder, with `/` between names; `is_folder` says whether it's
/// a folder rather than a file. Returns [`IgnoreDecision::Unignored`] if the last
/// matching pattern is negated, [`IgnoreDecision::Ignored`] if it isn't, or
/// [`IgnoreDecision::NoOpinion`] if no pattern matches.
#[must_use]
fn last_match(patterns: &[GitignorePattern], path: &[u8], is_folder: bool) -> IgnoreDecision {
    let name = path.rsplit(|&byte| byte == b'/').next().unwrap_or_default();
    match patterns
        .iter()
        .rev()
        .find(|pattern| pattern.matches(path, name, is_folder))
    {
        Some(pattern) if pattern.negated => IgnoreDecision::Unignored,
        Some(_) => IgnoreDecision::Ignored,
        None => IgnoreDecision::NoOpinion,
    }
}

#[cfg(test)]
mod tests {
    use super::super::ignore_file::parse;
    use super::super::ignored_folders::IgnoredFolders;
    use super::{decide_path, last_match};
    use crate::types::IgnoreDecision;

    #[test]
    fn ignores_a_file_in_an_ignored_folder_even_when_negated() {
        // Arrange
        let patterns = parse(b"logs/\n!logs/keep.log\n");

        // Act
        let result = decide_path(&patterns, &IgnoredFolders::default(), b"logs/keep.log");

        // Assert
        assert_eq!(result, IgnoreDecision::Ignored);
    }

    #[test]
    fn ignores_a_file_in_an_ignored_folder_deeper_down() {
        // Arrange
        let patterns = parse(b"a/b/\n");

        // Act
        let result = decide_path(&patterns, &IgnoredFolders::default(), b"a/b/c/d.js");

        // Assert
        assert_eq!(result, IgnoreDecision::Ignored);
    }

    #[test]
    fn decides_by_the_file_when_its_folder_is_unignored() {
        // Arrange
        let patterns = parse(b"a/*\n!a/b\n");

        // Act
        let result = decide_path(&patterns, &IgnoredFolders::default(), b"a/b/x");

        // Assert
        assert_eq!(result, IgnoreDecision::NoOpinion);
    }

    #[test]
    fn decides_by_the_last_pattern_matching_the_file() {
        // Arrange
        let patterns = parse(b"logs/*\n!logs/keep.log\n");

        // Act
        let result = decide_path(&patterns, &IgnoredFolders::default(), b"logs/keep.log");

        // Assert
        assert_eq!(result, IgnoreDecision::Unignored);
    }

    #[test]
    fn ignores_another_file_in_a_known_ignored_folder() {
        // Arrange
        let patterns = parse(b"logs/\n");
        let ignored_folders = IgnoredFolders::default();
        let _ = decide_path(&patterns, &ignored_folders, b"logs/a.js");

        // Act
        let result = decide_path(&patterns, &ignored_folders, b"logs/b.js");

        // Assert
        assert_eq!(result, IgnoreDecision::Ignored);
    }

    #[test]
    fn decides_by_each_file_in_a_known_folder() {
        // Arrange
        let patterns = parse(b"*.log\n");
        let ignored_folders = IgnoredFolders::default();
        let _ = decide_path(&patterns, &ignored_folders, b"a/x.log");

        // Act
        let result = decide_path(&patterns, &ignored_folders, b"a/x.js");

        // Assert
        assert_eq!(result, IgnoreDecision::NoOpinion);
    }

    #[test]
    fn does_not_ignore_a_file_beside_a_known_ignored_folder() {
        // Arrange
        let patterns = parse(b"a/b/\n");
        let ignored_folders = IgnoredFolders::default();
        let _ = decide_path(&patterns, &ignored_folders, b"a/b/x.js");

        // Act
        let result = decide_path(&patterns, &ignored_folders, b"a/c/x.js");

        // Assert
        assert_eq!(result, IgnoreDecision::NoOpinion);
    }

    #[test]
    fn ignores_a_folder_below_a_known_one_that_is_not_ignored() {
        // Arrange
        let patterns = parse(b"a/b/\n");
        let ignored_folders = IgnoredFolders::default();
        let _ = decide_path(&patterns, &ignored_folders, b"a/x.js");

        // Act
        let result = decide_path(&patterns, &ignored_folders, b"a/b/x.js");

        // Assert
        assert_eq!(result, IgnoreDecision::Ignored);
    }

    #[test]
    fn does_not_ignore_a_file_above_a_known_ignored_folder() {
        // Arrange
        let patterns = parse(b"a/b/\n");
        let ignored_folders = IgnoredFolders::default();
        let _ = decide_path(&patterns, &ignored_folders, b"a/b/x.js");

        // Act
        let result = decide_path(&patterns, &ignored_folders, b"a/x.js");

        // Assert
        assert_eq!(result, IgnoreDecision::NoOpinion);
    }

    #[test]
    fn ignores_a_negated_folder_below_a_known_ignored_one() {
        // Arrange
        let patterns = parse(b"a/\n!a/b/\n");
        let ignored_folders = IgnoredFolders::default();
        let _ = decide_path(&patterns, &ignored_folders, b"a/x.js");

        // Act
        let result = decide_path(&patterns, &ignored_folders, b"a/b/x.js");

        // Assert
        assert_eq!(result, IgnoreDecision::Ignored);
    }

    #[test]
    fn does_not_treat_a_known_folder_as_a_file_of_the_same_name() {
        // Arrange
        let patterns = parse(b"a/\n");
        let ignored_folders = IgnoredFolders::default();
        let _ = decide_path(&patterns, &ignored_folders, b"a/x.js");

        // Act
        let result = decide_path(&patterns, &ignored_folders, b"a");

        // Assert
        assert_eq!(result, IgnoreDecision::NoOpinion);
    }

    #[test]
    fn ignores_a_name_at_the_top_with_an_anchored_leading_double_star() {
        // Arrange
        let patterns = parse(b"/**/b\n");

        // Act
        let result = decide_path(&patterns, &IgnoredFolders::default(), b"b");

        // Assert
        assert_eq!(result, IgnoreDecision::Ignored);
    }

    #[test]
    fn ignores_a_name_deeper_down_with_an_anchored_leading_double_star() {
        // Arrange
        let patterns = parse(b"/**/b\n");

        // Act
        let result = decide_path(&patterns, &IgnoredFolders::default(), b"x/y/b");

        // Assert
        assert_eq!(result, IgnoreDecision::Ignored);
    }

    #[test]
    fn ignores_a_folders_contents_with_an_anchored_leading_double_star() {
        // Arrange
        let patterns = parse(b"/**/b\n");

        // Act
        let result = decide_path(&patterns, &IgnoredFolders::default(), b"b/c");

        // Assert
        assert_eq!(result, IgnoreDecision::Ignored);
    }

    #[test]
    fn needs_a_whole_name_with_an_anchored_leading_double_star() {
        // Arrange
        let patterns = parse(b"/**/b\n");

        // Act
        let result = decide_path(&patterns, &IgnoredFolders::default(), b"ab");

        // Assert
        assert_eq!(result, IgnoreDecision::NoOpinion);
    }

    #[test]
    fn matches_within_the_first_name_with_an_anchored_joined_double_star() {
        // Arrange
        let patterns = parse(b"/a**/b\n");

        // Act
        let result = decide_path(&patterns, &IgnoredFolders::default(), b"ax/b");

        // Assert
        assert_eq!(result, IgnoreDecision::Ignored);
    }

    #[test]
    fn does_not_cross_folders_with_an_anchored_joined_double_star() {
        // Arrange
        let patterns = parse(b"/a**/b\n");

        // Act
        let result = decide_path(&patterns, &IgnoredFolders::default(), b"ax/y/b");

        // Assert
        assert_eq!(result, IgnoreDecision::NoOpinion);
    }

    #[test]
    fn anchors_a_joined_double_star_to_the_folder() {
        // Arrange
        let patterns = parse(b"/a**/b\n");

        // Act
        let result = decide_path(&patterns, &IgnoredFolders::default(), b"x/a/b");

        // Assert
        assert_eq!(result, IgnoreDecision::NoOpinion);
    }

    #[test]
    fn anchors_a_pattern_whose_only_slash_is_leading() {
        // Arrange
        let patterns = parse(b"/**b\n");

        // Act
        let result = decide_path(&patterns, &IgnoredFolders::default(), b"x/xb");

        // Assert
        assert_eq!(result, IgnoreDecision::NoOpinion);
    }

    #[test]
    fn matches_a_name_at_any_depth_without_a_leading_slash() {
        // Arrange
        let patterns = parse(b"**b\n");

        // Act
        let result = decide_path(&patterns, &IgnoredFolders::default(), b"x/xb");

        // Assert
        assert_eq!(result, IgnoreDecision::Ignored);
    }

    #[test]
    fn ignores_a_path_matching_a_plain_pattern() {
        // Arrange
        let patterns = parse(b"*.log\n");

        // Act
        let result = last_match(&patterns, b"a.log", false);

        // Assert
        assert_eq!(result, IgnoreDecision::Ignored);
    }

    #[test]
    fn unignores_a_path_matching_a_negated_pattern() {
        // Arrange
        let patterns = parse(b"!a.log\n");

        // Act
        let result = last_match(&patterns, b"a.log", false);

        // Assert
        assert_eq!(result, IgnoreDecision::Unignored);
    }

    #[test]
    fn lets_the_last_matching_pattern_decide() {
        // Arrange
        let patterns = parse(b"*.log\n!a.log\nb.log\n");

        // Act
        let result = last_match(&patterns, b"a.log", false);

        // Assert
        assert_eq!(result, IgnoreDecision::Unignored);
    }

    #[test]
    fn matches_a_name_pattern_against_the_last_name() {
        // Arrange
        let patterns = parse(b"c.log\n");

        // Act
        let result = last_match(&patterns, b"a/b/c.log", false);

        // Assert
        assert_eq!(result, IgnoreDecision::Ignored);
    }

    #[test]
    fn has_no_opinion_when_nothing_matches() {
        // Arrange
        let patterns = parse(b"*.log\n");

        // Act
        let result = last_match(&patterns, b"a.js", false);

        // Assert
        assert_eq!(result, IgnoreDecision::NoOpinion);
    }
}
