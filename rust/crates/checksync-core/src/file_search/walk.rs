//! Walking a folder to collect the files its include patterns match.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rayon::prelude::*;

use crate::node_path::node_normalize;

use super::excludes::ExcludeGlobs;
use super::glob_text::glob_text;
use super::pattern_set::PatternSet;
use super::walk_limits::{pattern_name_limit, pattern_names_hidden, should_walk_folder};
use super::{GetFilesError, INCLUDE_GLOB_OPTIONS};

/// Walks a folder and collects the files any of its include patterns match.
///
/// The folder may be reached through a symlink, but symlinks found while
/// walking are neither followed nor listed, so only regular files are found. A
/// file is listed when an include pattern matches its path relative to the
/// working folder, as a glob or by its text, and no exclude pattern does.
/// Nothing is found if an exclude pattern prunes the folder or one above it, or
/// if the folder doesn't exist or isn't a folder. An entry that can't be read
/// is skipped.
///
/// `base` is relative to `cwd`, the absolute working folder, with `/` between
/// names, and is `.` for the working folder itself. The patterns are those
/// whose files are below `base`, and the absolute paths of matching files are
/// added to `found`.
///
/// Folders at the same depth are read in parallel.
///
/// # Errors
///
/// Returns [`GetFilesError::Io`] for any error reading a folder, other than
/// its not existing or not being a folder.
pub(super) fn walk_glob_folder(
    base: &str,
    patterns: &[&str],
    excludes: &ExcludeGlobs,
    cwd: &Path,
    found: &mut Vec<PathBuf>,
) -> Result<(), GetFilesError> {
    if excludes.is_base_excluded(base) {
        return Ok(());
    }
    let walk = Walk::new(patterns, excludes);
    let base_text = if base == "." { "" } else { base };
    let mut folders = vec![Folder {
        path: cwd.join(base),
        text: base_text.as_bytes().to_vec(),
    }];
    while !folders.is_empty() {
        let contents: Vec<_> = folders
            .par_iter()
            .map(|folder| walk.read_folder(folder))
            .collect();
        folders.clear();
        for contents in contents {
            let contents = contents?;
            found.extend(contents.files);
            folders.extend(contents.folders);
        }
    }
    Ok(())
}

/// A folder to walk.
struct Folder {
    /// The folder's path.
    path: PathBuf,
    /// The folder's glob text, relative to the working folder.
    text: Vec<u8>,
}

/// What a walk needs from one folder.
#[derive(Default)]
struct FolderContents {
    /// The absolute paths of the files the walk lists.
    files: Vec<PathBuf>,
    /// The folders to walk next.
    folders: Vec<Folder>,
}

/// What a walk looks for.
struct Walk<'a> {
    includes: PatternSet,
    excludes: &'a ExcludeGlobs,
    /// The most names a path can have and still match, or `None` for no limit.
    name_limit: Option<usize>,
    /// Whether to walk folders whose names start with `.`.
    enter_hidden: bool,
}

impl<'a> Walk<'a> {
    /// Creates a walk for the files that any of its patterns match.
    #[must_use]
    fn new(patterns: &[&str], excludes: &'a ExcludeGlobs) -> Self {
        let limits: Option<Vec<usize>> = patterns
            .iter()
            .map(|pattern| pattern_name_limit(pattern))
            .collect();
        Self {
            includes: PatternSet::new(patterns.iter().copied(), INCLUDE_GLOB_OPTIONS),
            excludes,
            name_limit: limits.and_then(|limits| limits.into_iter().max()),
            enter_hidden: patterns.iter().any(|pattern| pattern_names_hidden(pattern)),
        }
    }

    /// Reads one folder, without going into those inside it.
    ///
    /// A folder that doesn't exist, or that isn't a folder, has nothing in it.
    ///
    /// # Errors
    ///
    /// Returns [`GetFilesError::Io`] for any other error reading the folder.
    fn read_folder(&self, folder: &Folder) -> Result<FolderContents, GetFilesError> {
        let mut contents = FolderContents::default();
        let entries = match fs::read_dir(&folder.path) {
            Ok(entries) => entries,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                return Ok(contents);
            }
            Err(error) => {
                return Err(GetFilesError::Io {
                    path: folder.path.clone(),
                    error,
                });
            }
        };
        let readable = entries
            .flatten()
            .filter_map(|entry| entry.file_type().ok().map(|file_type| (entry, file_type)));
        for (entry, file_type) in readable {
            let name = entry.file_name();
            let name = glob_text(&name);
            let text = join_glob_text(&folder.text, &name);
            if file_type.is_dir() {
                if should_walk_folder(
                    &text,
                    &name,
                    self.excludes,
                    self.name_limit,
                    self.enter_hidden,
                ) {
                    contents.folders.push(Folder {
                        path: entry.path(),
                        text,
                    });
                }
            } else if file_type.is_file()
                && self.includes.matches(&text)
                && !self.excludes.is_excluded(&text, false)
            {
                contents.files.push(node_normalize(&entry.path()));
            }
        }
        Ok(contents)
    }
}

/// Adds a name to a folder's glob text, with a `/` between them.
///
/// The folder's text is relative to the working folder, whose own text is
/// empty, so names in it have no folder part. A folder whose text already
/// ends in `/`, such as the root, gets no second one.
#[must_use]
fn join_glob_text(folder: &[u8], name: &[u8]) -> Vec<u8> {
    let mut text = Vec::with_capacity(folder.len() + 1 + name.len());
    text.extend_from_slice(folder);
    if !folder.is_empty() && !folder.ends_with(b"/") {
        text.push(b'/');
    }
    text.extend_from_slice(name);
    text
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use tempfile::TempDir;

    use super::{join_glob_text, walk_glob_folder};
    use crate::file_search::excludes::ExcludeGlobs;

    fn excludes(patterns: &[&str]) -> ExcludeGlobs {
        let patterns: Vec<String> = patterns.iter().map(|&pattern| pattern.to_owned()).collect();
        ExcludeGlobs::new(&patterns, Path::new("/repo"))
    }

    fn write(root: &Path, file: &str) {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
    }

    fn walk(base: &str, patterns: &[&str], excludes: &ExcludeGlobs, cwd: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        walk_glob_folder(base, patterns, excludes, cwd, &mut found).unwrap();
        found.sort();
        found
    }

    #[test]
    fn finds_files_a_pattern_matches() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), "src/a.js");
        write(cwd.path(), "src/b.ts");

        // Act
        let result = walk("src", &["src/*.js"], &excludes(&[]), cwd.path());

        // Assert
        assert_eq!(result, vec![cwd.path().join("src/a.js")]);
    }

    #[test]
    fn finds_files_any_of_its_patterns_match() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), "src/a.js");
        write(cwd.path(), "src/b.ts");
        write(cwd.path(), "src/c.log");

        // Act
        let result = walk("src", &["src/*.js", "src/*.ts"], &excludes(&[]), cwd.path());

        // Assert
        assert_eq!(
            result,
            vec![cwd.path().join("src/a.js"), cwd.path().join("src/b.ts")]
        );
    }

    #[test]
    fn walks_as_deep_as_the_deepest_pattern_allows() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), "src/a.js");
        write(cwd.path(), "src/n/b.js");

        // Act
        let result = walk(
            "src",
            &["src/*.js", "src/*/*.js"],
            &excludes(&[]),
            cwd.path(),
        );

        // Assert
        assert_eq!(
            result,
            vec![cwd.path().join("src/a.js"), cwd.path().join("src/n/b.js")]
        );
    }

    #[test]
    fn finds_files_in_nested_folders() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), "a/b/c.js");

        // Act
        let result = walk(".", &["**/*.js"], &excludes(&[]), cwd.path());

        // Assert
        assert_eq!(result, vec![cwd.path().join("a/b/c.js")]);
    }

    #[test]
    fn finds_files_in_every_folder_at_the_same_depth() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), "a/x/1.js");
        write(cwd.path(), "a/y/2.js");
        write(cwd.path(), "b/x/3.js");

        // Act
        let result = walk(".", &["**/*.js"], &excludes(&[]), cwd.path());

        // Assert
        assert_eq!(
            result,
            vec![
                cwd.path().join("a/x/1.js"),
                cwd.path().join("a/y/2.js"),
                cwd.path().join("b/x/3.js")
            ]
        );
    }

    #[test]
    fn finds_a_file_named_exactly_by_a_pattern() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), "app/[slug]/page.tsx");

        // Act
        let result = walk("app", &["app/[slug]/page.tsx"], &excludes(&[]), cwd.path());

        // Assert
        assert_eq!(result, vec![cwd.path().join("app/[slug]/page.tsx")]);
    }

    #[test]
    fn does_not_list_excluded_files() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), "a.js");
        write(cwd.path(), "b.js");

        // Act
        let result = walk(".", &["*.js"], &excludes(&["b.js"]), cwd.path());

        // Assert
        assert_eq!(result, vec![cwd.path().join("a.js")]);
    }

    #[test]
    fn does_not_walk_excluded_folders() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), "node_modules/x.js");

        // Act
        let result = walk(
            ".",
            &["**/*.js"],
            &excludes(&["node_modules/**"]),
            cwd.path(),
        );

        // Assert
        assert!(result.is_empty());
    }

    #[test]
    fn finds_nothing_in_a_folder_a_wildcard_exclude_prunes() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), "lib/a.js");

        // Act
        let result = walk(".", &["**"], &excludes(&["l*b"]), cwd.path());

        // Assert
        assert!(result.is_empty());
    }

    #[test]
    fn finds_nothing_when_an_exclude_prunes_the_folder() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), "lib/a.js");

        // Act
        let result = walk("lib", &["lib/**"], &excludes(&["lib"]), cwd.path());

        // Assert
        assert!(result.is_empty());
    }

    #[test]
    fn does_not_walk_hidden_folders_for_wildcards() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), ".git/x.js");

        // Act
        let result = walk(".", &["**/*.js"], &excludes(&[]), cwd.path());

        // Assert
        assert!(result.is_empty());
    }

    #[test]
    fn walks_a_hidden_folder_a_pattern_names() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), ".dotdir/x.js");

        // Act
        let result = walk(".dotdir", &[".dotdir/**"], &excludes(&[]), cwd.path());

        // Assert
        assert_eq!(result, vec![cwd.path().join(".dotdir/x.js")]);
    }

    #[test]
    fn does_not_list_files_deeper_than_the_patterns() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), "src/nested/a.js");

        // Act
        let result = walk("src", &["src/*.js"], &excludes(&[]), cwd.path());

        // Assert
        assert!(result.is_empty());
    }

    #[test]
    fn does_not_match_a_file_itself_with_a_trailing_double_star() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), "a.js");

        // Act
        let result = walk(".", &["*.js/**"], &excludes(&[]), cwd.path());

        // Assert
        assert!(result.is_empty());
    }

    #[test]
    fn gives_normalized_paths_outside_the_working_folder() {
        // Arrange
        let root = TempDir::new().unwrap();
        write(root.path(), "a.js");
        fs::create_dir(root.path().join("src")).unwrap();

        // Act
        let result = walk("..", &["../a.js"], &excludes(&[]), &root.path().join("src"));

        // Assert
        assert_eq!(result, vec![root.path().join("a.js")]);
    }

    #[test]
    fn finds_nothing_for_a_folder_that_does_not_exist() {
        // Arrange
        let cwd = TempDir::new().unwrap();

        // Act
        let result = walk("missing", &["missing/**"], &excludes(&[]), cwd.path());

        // Assert
        assert!(result.is_empty());
    }

    #[test]
    fn finds_nothing_when_the_folder_is_a_file() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), "a.js");

        // Act
        let result = walk("a.js", &["a.js/*"], &excludes(&[]), cwd.path());

        // Assert
        assert!(result.is_empty());
    }

    #[test]
    fn fails_with_the_folder_that_cannot_be_read() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        let mut found = Vec::new();

        // Act
        let result = walk_glob_folder("a\0b", &["a\0b/*"], &excludes(&[]), cwd.path(), &mut found);

        // Assert
        assert!(result.unwrap_err().to_string().starts_with("cannot read "));
    }

    #[cfg(unix)]
    #[test]
    fn does_not_list_or_follow_links_found_while_walking() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), "src/a.js");
        fs::create_dir(cwd.path().join("links")).unwrap();
        std::os::unix::fs::symlink("../src", cwd.path().join("links/dir")).unwrap();
        std::os::unix::fs::symlink("../src/a.js", cwd.path().join("links/a.js")).unwrap();

        // Act
        let result = walk("links", &["links/**"], &excludes(&[]), cwd.path());

        // Assert
        assert!(result.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn walks_a_folder_reached_through_a_link() {
        // Arrange
        let cwd = TempDir::new().unwrap();
        write(cwd.path(), "src/a.js");
        std::os::unix::fs::symlink("src", cwd.path().join("link")).unwrap();

        // Act
        let result = walk("link", &["link/**"], &excludes(&[]), cwd.path());

        // Assert
        assert_eq!(result, vec![cwd.path().join("link/a.js")]);
    }

    #[test]
    fn puts_a_slash_between_folder_and_name() {
        // Arrange
        let folder = b"src";

        // Act
        let result = join_glob_text(folder, b"a.js");

        // Assert
        assert_eq!(result, b"src/a.js");
    }

    #[test]
    fn uses_the_name_alone_in_the_working_folder() {
        // Arrange
        let folder = b"";

        // Act
        let result = join_glob_text(folder, b"a.js");

        // Assert
        assert_eq!(result, b"a.js");
    }

    #[test]
    fn adds_no_second_slash_after_the_root() {
        // Arrange
        let folder = b"/";

        // Act
        let result = join_glob_text(folder, b"a.js");

        // Assert
        assert_eq!(result, b"/a.js");
    }
}
