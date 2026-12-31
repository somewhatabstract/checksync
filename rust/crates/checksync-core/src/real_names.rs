//! Finding the names that files and folders really have on disk.
//!
//! Where the disk ignores case, `A.JS` names a file called `a.js`. Tags and
//! messages need the file's real name, so typed paths are changed to it.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf, is_separator};

/// Finds the real names in typed paths, remembering what's in each folder.
///
/// Whether case matters depends on the disk, or even the folder, not on the
/// operating system. So the file system is asked whether a typed path exists,
/// and only then is its real name looked for.
#[derive(Debug)]
pub(crate) struct RealNames<'a> {
    /// The absolute folder that typed paths are relative to.
    cwd: &'a Path,
    /// The names in each folder read so far.
    listings: HashMap<PathBuf, HashSet<String>>,
}

impl<'a> RealNames<'a> {
    /// Creates a finder for paths typed relative to `cwd`, an absolute folder.
    #[must_use]
    pub(crate) fn new(cwd: &'a Path) -> Self {
        Self {
            cwd,
            listings: HashMap::new(),
        }
    }

    /// Returns a typed glob with each name in it that exists spelled as it is
    /// on disk.
    ///
    /// A `!` before the glob is kept, and symlinks keep their own names.
    /// Anything that doesn't exist, such as a name with a wildcard, a brace
    /// group or an escape, stays as it is, and so do the separators.
    #[must_use]
    pub(crate) fn in_glob(&mut self, typed: &str) -> String {
        match typed.strip_prefix('!') {
            Some(glob) => format!("!{}", self.in_text(glob)),
            None => self.in_text(typed),
        }
    }

    /// Returns typed text with each name in it that exists spelled as it is
    /// on disk.
    fn in_text(&mut self, typed: &str) -> String {
        let mut real = String::with_capacity(typed.len());
        let mut start = 0;
        for part in typed.split_inclusive(is_separator) {
            let name = part.trim_end_matches(is_separator);
            let folder = &typed[..start];
            let path = &typed[..start + name.len()];
            match self.real_name(folder, path, name) {
                Some(found) => real.push_str(found),
                None => real.push_str(name),
            }
            real.push_str(&part[name.len()..]);
            start += part.len();
        }
        real
    }

    /// Returns a typed path with each name in it that exists spelled as it is
    /// on disk.
    ///
    /// Symlinks keep their own names, and names that don't exist stay as they
    /// are. A path that isn't valid Unicode is returned as it is.
    #[must_use]
    pub(crate) fn in_path(&mut self, typed: &Path) -> PathBuf {
        match typed.to_str() {
            Some(text) => PathBuf::from(self.in_text(text)),
            None => typed.to_path_buf(),
        }
    }

    /// Returns the real name of the file or folder at `path`, called `name` in
    /// `folder`, or `None` when it doesn't exist or its name can't be found.
    fn real_name(&mut self, folder: &str, path: &str, name: &str) -> Option<&str> {
        if matches!(name, "" | "." | "..") {
            return None;
        }
        fs::symlink_metadata(self.cwd.join(path)).ok()?;
        let folder = self.cwd.join(folder);
        let names = self
            .listings
            .entry(folder)
            .or_insert_with_key(|folder| names_in(folder));
        find_name(names, name)
    }
}

/// Returns the names in a folder, leaving out any that aren't valid Unicode.
///
/// A folder that can't be read has none.
fn names_in(folder: &Path) -> HashSet<String> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect()
}

/// Returns the one of `names` that `typed` stands for.
///
/// An exact match comes first, since a disk where case matters can have names
/// that differ only by case. Otherwise it's the name that differs only by case.
fn find_name<'a>(names: &'a HashSet<String>, typed: &str) -> Option<&'a str> {
    names
        .get(typed)
        .or_else(|| {
            let typed = typed.to_lowercase();
            names.iter().find(|name| name.to_lowercase() == typed)
        })
        .map(String::as_str)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use rstest::rstest;
    use tempfile::TempDir;

    use super::{RealNames, find_name};

    /// Creates a folder with `sub/a.js` in it, and `src/[slug]/b.js`.
    fn folder() -> TempDir {
        let dir = TempDir::new().unwrap();
        for file in ["sub/a.js", "src/[slug]/b.js"] {
            let path = dir.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        dir
    }

    /// Whether names in `folder` that differ only by case are the same file.
    fn ignores_case(folder: &Path) -> bool {
        folder.join("SUB").exists()
    }

    #[rstest]
    #[case::a_file("sub/a.js")]
    #[case::a_folder("sub")]
    #[case::a_folder_with_a_separator("sub/")]
    #[case::repeated_separators(".//sub//a.js")]
    #[case::dots("./sub/../sub/a.js")]
    #[case::brackets("src/[slug]/b.js")]
    #[case::a_glob("sub/*.js")]
    #[case::a_missing_file("sub/missing.js")]
    #[case::braces("{sub/a,src/b}.js")]
    #[case::an_exclusion("!sub/a.js")]
    #[case::nothing("")]
    fn keeps_text(#[case] typed: &str) {
        // Arrange
        let dir = folder();

        // Act
        let result = RealNames::new(dir.path()).in_glob(typed);

        // Assert
        assert_eq!(result, typed);
    }

    #[rstest]
    #[case::a_file("SUB/A.JS", "sub/a.js")]
    #[case::a_folder("Sub", "sub")]
    #[case::a_folder_before_a_glob("SUB/*.JS", "sub/*.JS")]
    #[case::dots("./SUB/../Sub/A.js", "./sub/../sub/a.js")]
    #[case::brackets("SRC/[SLUG]/B.JS", "src/[slug]/b.js")]
    #[case::an_exclusion("!SUB/*.js", "!sub/*.js")]
    fn uses_the_real_names_only_where_case_is_ignored(#[case] typed: &str, #[case] real: &str) {
        // Arrange
        let dir = folder();
        let expected = if ignores_case(dir.path()) {
            real
        } else {
            typed
        };

        // Act
        let result = RealNames::new(dir.path()).in_glob(typed);

        // Assert
        assert_eq!(result, expected);
    }

    #[test]
    fn keeps_an_absolute_path() {
        // Arrange
        let dir = folder();
        let typed = dir.path().join("sub").join("a.js");

        // Act
        let result = RealNames::new(dir.path()).in_path(&typed);

        // Assert
        assert_eq!(result, typed);
    }

    #[cfg(windows)]
    #[test]
    fn keeps_the_separators_of_a_windows_path() {
        // Arrange
        let dir = folder();

        // Act
        let result = RealNames::new(dir.path()).in_glob(r"SUB\A.JS");

        // Assert
        assert_eq!(result, r"sub\a.js");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn keeps_a_path_that_is_not_valid_unicode() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        // Arrange
        let dir = folder();
        let typed = Path::new(OsStr::from_bytes(b"sub/\xff.js"));

        // Act
        let result = RealNames::new(dir.path()).in_path(typed);

        // Assert
        assert_eq!(result, typed);
    }

    #[rstest]
    #[case::the_exact_name(&["A.js", "a.js"], "a.js", Some("a.js"))]
    #[case::a_name_that_differs_by_case(&["b.js", "a.js"], "A.JS", Some("a.js"))]
    #[case::a_name_with_accents(&["é.js"], "É.js", Some("é.js"))]
    #[case::nothing_for_another_name(&["b.js"], "a.js", None)]
    fn finds(#[case] names: &[&str], #[case] typed: &str, #[case] expected: Option<&str>) {
        // Arrange
        let names = names.iter().map(|&name| name.to_owned()).collect();

        // Act
        let result = find_name(&names, typed);

        // Assert
        assert_eq!(result, expected);
    }
}
