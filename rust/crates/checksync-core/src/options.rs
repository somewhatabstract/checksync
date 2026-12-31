//! The settings for a checksync run.

use std::path::PathBuf;

use crate::migration::MigrationOptions;
use crate::progress::Progress;

mod config_json;
mod root;
mod root_finder;

pub(crate) use root_finder::RootFinder;

/// The file the marker cache is written to when no path is given.
const DEFAULT_CACHE_PATH: &str = "cache.json";

/// The settings for a checksync run that the core logic reads.
///
/// Fields are added here as each part of the run is ported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// The paths and globs of the files to check.
    pub(crate) include_globs: Vec<String>,
    /// The globs of files and folders to leave out.
    pub(crate) exclude_globs: Vec<String>,
    /// The paths and globs of `.gitignore`-style files naming files to leave out.
    pub(crate) ignore_files: Vec<String>,
    /// The strings that can start a tag's line, such as `//` or `#`.
    pub(crate) comments: Vec<String>,
    /// Whether a tagged block may have no content.
    pub(crate) allow_empty_tags: bool,
    /// The name of the file that marks the root folder of sync-tag paths.
    ///
    /// `None` uses the default, [`crate::relative_path::DEFAULT_ROOT_MARKER`].
    pub(crate) root_marker: Option<String>,
    /// The root folder of sync-tag paths, which is absolute and has its
    /// symlinks resolved.
    ///
    /// When it's set, it's used instead of looking for the root marker.
    pub(crate) root: Option<PathBuf>,
    /// The migration to suggest for tags whose targets it matches, if any.
    pub(crate) migration: Option<MigrationOptions>,
    /// Whether to write the problems found as JSON rather than as text.
    pub(crate) json: bool,
    /// Whether to fix the tags of files whose problems can all be fixed.
    pub(crate) auto_fix: AutoFix,
    /// The file to write the marker cache to, instead of checking the tags.
    ///
    /// A relative path is relative to the working folder. With `json`, the
    /// cache is written to the standard output instead.
    pub(crate) output_cache: Option<PathBuf>,
    /// What to show while the run is working.
    ///
    /// With `json`, nothing is shown.
    pub(crate) progress: Progress,
}

/// Whether a run fixes the tags of files whose problems can all be fixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AutoFix {
    /// Problems are reported, and nothing is fixed.
    Off,
    /// Tags are fixed, as `--update-tags` asks.
    On,
    /// The fixes that would be made are reported, but no file is changed,
    /// as `--update-tags --dry-run` asks.
    DryRun,
}

impl Options {
    /// Creates the settings for checking the files that `include_globs` names.
    ///
    /// Every other setting is checksync's default: tags start with `#`, `//`
    /// or `{/*`, `.gitignore` files name the files to leave out, tagged
    /// blocks can't be empty, there's no migration, no tags are fixed, and
    /// progress is shown only while there's work to do.
    /// With no globs, every file below the working folder is checked.
    #[must_use]
    pub fn new(include_globs: Vec<String>) -> Self {
        let include_globs = if include_globs.is_empty() {
            vec!["**".to_owned()]
        } else {
            include_globs
        };
        Self {
            include_globs,
            exclude_globs: Vec::new(),
            ignore_files: vec![".gitignore".to_owned()],
            comments: ["#", "//", "{/*"].map(str::to_owned).to_vec(),
            allow_empty_tags: false,
            root_marker: None,
            root: None,
            migration: None,
            json: false,
            auto_fix: AutoFix::Off,
            output_cache: None,
            progress: Progress::Auto,
        }
    }

    /// Returns these settings, writing the problems found as JSON when `json` is `true`.
    #[must_use]
    pub fn with_json(self, json: bool) -> Self {
        Self { json, ..self }
    }

    /// Returns these settings, writing the marker cache to `path` instead of checking tags.
    ///
    /// An empty path is the default, `cache.json`.
    /// `None` checks tags as usual.
    #[must_use]
    pub fn with_output_cache(self, path: Option<String>) -> Self {
        let output_cache = path.map(|path| {
            PathBuf::from(if path.is_empty() {
                DEFAULT_CACHE_PATH.to_owned()
            } else {
                path
            })
        });
        Self {
            output_cache,
            ..self
        }
    }

    /// Returns these settings, with tags starting with one of `comments`, such as `//`.
    #[must_use]
    pub fn with_comments(self, comments: Vec<String>) -> Self {
        Self { comments, ..self }
    }

    /// Returns these settings, leaving out the files and folders that `exclude_globs` match.
    #[must_use]
    pub fn with_exclude_globs(self, exclude_globs: Vec<String>) -> Self {
        Self {
            exclude_globs,
            ..self
        }
    }

    /// Returns these settings, leaving out the files listed in the
    /// `.gitignore`-style files that `ignore_files` names.
    ///
    /// With none, no ignore files are read.
    #[must_use]
    pub fn with_ignore_files(self, ignore_files: Vec<String>) -> Self {
        Self {
            ignore_files,
            ..self
        }
    }

    /// Returns these settings, with the root folder marked by a file named `root_marker`.
    ///
    /// `None` uses the default marker, `package.json`.
    #[must_use]
    pub fn with_root_marker(self, root_marker: Option<String>) -> Self {
        Self {
            root_marker,
            ..self
        }
    }

    /// Returns these settings, with `root` as the root folder of sync-tag
    /// paths instead of the folder the root marker marks.
    ///
    /// `root` is absolute, with its symlinks resolved. `None` uses the root
    /// marker.
    #[must_use]
    pub(crate) fn with_root(self, root: Option<PathBuf>) -> Self {
        Self { root, ..self }
    }

    /// Returns these settings, allowing tagged blocks with no content when
    /// `allow_empty_tags` is `true`.
    #[must_use]
    pub fn with_allow_empty_tags(self, allow_empty_tags: bool) -> Self {
        Self {
            allow_empty_tags,
            ..self
        }
    }

    /// Returns these settings, showing `progress` while the run is working.
    #[must_use]
    pub fn with_progress(self, progress: Progress) -> Self {
        Self { progress, ..self }
    }

    /// Returns these settings, fixing tags when `update_tags` is `true`.
    ///
    /// With `dry_run` as well, the fixes that would be made are reported but
    /// no file is changed. Without `update_tags`, `dry_run` changes nothing.
    #[must_use]
    pub fn with_update_tags(self, update_tags: bool, dry_run: bool) -> Self {
        let auto_fix = match (update_tags, dry_run) {
            (false, _) => AutoFix::Off,
            (true, false) => AutoFix::On,
            (true, true) => AutoFix::DryRun,
        };
        Self { auto_fix, ..self }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use rstest::rstest;

    use super::{AutoFix, Options, Progress};

    #[test]
    fn checks_the_given_globs() {
        // Arrange
        let globs = vec!["a/**".to_owned(), "b.js".to_owned()];

        // Act
        let options = Options::new(globs.clone());

        // Assert
        assert_eq!(options.include_globs, globs);
    }

    #[test]
    fn checks_everything_without_globs() {
        // Arrange
        let globs = Vec::new();

        // Act
        let options = Options::new(globs);

        // Assert
        assert_eq!(options.include_globs, ["**"]);
    }

    #[test]
    fn uses_the_defaults_for_everything_else() {
        // Arrange
        let globs = vec!["**".to_owned()];

        // Act
        let options = Options::new(globs);

        // Assert
        assert_eq!(
            options,
            Options {
                include_globs: vec!["**".to_owned()],
                exclude_globs: Vec::new(),
                ignore_files: vec![".gitignore".to_owned()],
                comments: vec!["#".to_owned(), "//".to_owned(), "{/*".to_owned()],
                allow_empty_tags: false,
                root_marker: None,
                root: None,
                migration: None,
                json: false,
                auto_fix: AutoFix::Off,
                output_cache: None,
                progress: Progress::Auto,
            }
        );
    }

    #[test]
    fn takes_the_comments_given() {
        // Arrange
        let options = Options::new(Vec::new());

        // Act
        let options = options.with_comments(vec!["--".to_owned()]);

        // Assert
        assert_eq!(options.comments, ["--"]);
    }

    #[test]
    fn takes_the_exclude_globs_given() {
        // Arrange
        let options = Options::new(Vec::new());

        // Act
        let options = options.with_exclude_globs(vec!["a/**".to_owned()]);

        // Assert
        assert_eq!(options.exclude_globs, ["a/**"]);
    }

    #[test]
    fn takes_the_ignore_files_given() {
        // Arrange
        let options = Options::new(Vec::new());

        // Act
        let options = options.with_ignore_files(Vec::new());

        // Assert
        assert!(options.ignore_files.is_empty());
    }

    #[test]
    fn takes_the_root_marker_given() {
        // Arrange
        let options = Options::new(Vec::new());

        // Act
        let options = options.with_root_marker(Some(".git".to_owned()));

        // Assert
        assert_eq!(options.root_marker.as_deref(), Some(".git"));
    }

    #[test]
    fn allows_empty_tags_when_asked() {
        // Arrange
        let options = Options::new(Vec::new());

        // Act
        let options = options.with_allow_empty_tags(true);

        // Assert
        assert!(options.allow_empty_tags);
    }

    #[test]
    fn writes_json_when_asked() {
        // Arrange
        let options = Options::new(Vec::new());

        // Act
        let options = options.with_json(true);

        // Assert
        assert!(options.json);
    }

    #[rstest]
    #[case::alone(false)]
    #[case::with_dry_run(true)]
    fn leaves_tags_as_they_are_without_update_tags(#[case] dry_run: bool) {
        // Arrange
        let options = Options::new(Vec::new());

        // Act
        let options = options.with_update_tags(false, dry_run);

        // Assert
        assert_eq!(options.auto_fix, AutoFix::Off);
    }

    #[test]
    fn fixes_tags_with_update_tags() {
        // Arrange
        let options = Options::new(Vec::new());

        // Act
        let options = options.with_update_tags(true, false);

        // Assert
        assert_eq!(options.auto_fix, AutoFix::On);
    }

    #[test]
    fn only_says_what_it_would_fix_with_update_tags_and_dry_run() {
        // Arrange
        let options = Options::new(Vec::new());

        // Act
        let options = options.with_update_tags(true, true);

        // Assert
        assert_eq!(options.auto_fix, AutoFix::DryRun);
    }

    #[test]
    fn writes_the_cache_to_the_path_given() {
        // Arrange
        let options = Options::new(Vec::new());

        // Act
        let options = options.with_output_cache(Some("out.json".to_owned()));

        // Assert
        assert_eq!(options.output_cache, Some(PathBuf::from("out.json")));
    }

    #[test]
    fn writes_the_cache_to_the_default_path_for_an_empty_path() {
        // Arrange
        let options = Options::new(Vec::new());

        // Act
        let options = options.with_output_cache(Some(String::new()));

        // Assert
        assert_eq!(options.output_cache, Some(PathBuf::from("cache.json")));
    }

    #[test]
    fn checks_tags_without_a_cache_path() {
        // Arrange
        let options = Options::new(Vec::new());

        // Act
        let options = options.with_output_cache(None);

        // Assert
        assert_eq!(options.output_cache, None);
    }
}
