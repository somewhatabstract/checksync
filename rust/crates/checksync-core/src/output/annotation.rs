//! Annotating files with checksync's problems, through GitHub Actions workflow commands.
//!
//! A workflow step that writes `::error file=a.js,line=3::Message` to its
//! standard output shows the message beside line 3 of `a.js` in the run's
//! summary and in a pull request's changed files.

use std::path::Path;

use crate::node_path::node_relative;
use crate::separators::normalize_separators;

/// How serious a problem an annotation shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Level {
    /// A problem shown as an error.
    Error,
    /// A problem shown as a warning.
    Warning,
}

impl Level {
    /// Returns the workflow command that writes an annotation at this level.
    fn command(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
        }
    }
}

/// A problem to show beside a file, or a line of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Annotation<'a> {
    /// How serious the problem is.
    pub(crate) level: Level,
    /// The file the problem is in.
    pub(crate) file: &'a Path,
    /// The line the problem is on, counted from 1. `None` or 0 annotates the whole file.
    pub(crate) line: Option<usize>,
    /// A short name for the problem, shown above the message.
    pub(crate) title: &'a str,
    /// What the problem is.
    pub(crate) message: &'a str,
}

impl Annotation<'_> {
    /// Returns the workflow command that writes this annotation, ending with a line break.
    ///
    /// `workspace` is the folder the repository is checked out into, which
    /// GitHub expects file paths to be relative to. Paths use `/` on every
    /// platform. Characters that would end a value early, or the command
    /// itself, are escaped as GitHub's own toolkit escapes them.
    #[must_use]
    pub(crate) fn command(&self, workspace: &Path) -> String {
        let file = node_relative(workspace, workspace, self.file);
        let file = normalize_separators(&file.to_string_lossy());
        let mut properties = vec![format!("file={}", escape_property(&file))];
        if let Some(line) = self.line.filter(|&line| line != 0) {
            properties.push(format!("line={line}"));
        }
        properties.push(format!("title={}", escape_property(self.title)));
        let properties = properties.join(",");
        format!(
            "::{} {properties}::{}\n",
            self.level.command(),
            escape_data(self.message)
        )
    }
}

/// Escapes a command's message, so that a line break doesn't end the command.
fn escape_data(text: &str) -> String {
    text.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// Escapes a command's property value, so that it doesn't end the value or the properties.
fn escape_property(text: &str) -> String {
    escape_data(text).replace(':', "%3A").replace(',', "%2C")
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{Annotation, Level};

    fn workspace() -> PathBuf {
        std::env::current_dir().unwrap()
    }

    fn annotation(file: &Path) -> Annotation<'_> {
        Annotation {
            level: Level::Error,
            file,
            line: Some(3),
            title: "checksync",
            message: "Bad tag",
        }
    }

    #[test]
    fn writes_an_error_at_a_line_of_a_file() {
        // Arrange
        let file = workspace().join("a.js");

        // Act
        let result = annotation(&file).command(&workspace());

        // Assert
        assert_eq!(
            result,
            "::error file=a.js,line=3,title=checksync::Bad tag\n"
        );
    }

    #[test]
    fn writes_a_warning() {
        // Arrange
        let file = workspace().join("a.js");
        let warning = Annotation {
            level: Level::Warning,
            ..annotation(&file)
        };

        // Act
        let result = warning.command(&workspace());

        // Assert
        assert_eq!(
            result,
            "::warning file=a.js,line=3,title=checksync::Bad tag\n"
        );
    }

    #[test]
    fn annotates_the_whole_file_without_a_line() {
        // Arrange
        let file = workspace().join("a.js");
        let whole_file = Annotation {
            line: None,
            ..annotation(&file)
        };

        // Act
        let result = whole_file.command(&workspace());

        // Assert
        assert_eq!(result, "::error file=a.js,title=checksync::Bad tag\n");
    }

    #[test]
    fn annotates_the_whole_file_for_line_zero() {
        // Arrange
        let file = workspace().join("a.js");
        let whole_file = Annotation {
            line: Some(0),
            ..annotation(&file)
        };

        // Act
        let result = whole_file.command(&workspace());

        // Assert
        assert_eq!(result, "::error file=a.js,title=checksync::Bad tag\n");
    }

    #[test]
    fn gives_the_path_from_the_workspace_with_forward_slashes() {
        // Arrange
        let file = workspace().join("src").join("a.js");

        // Act
        let result = annotation(&file).command(&workspace());

        // Assert
        assert_eq!(
            result,
            "::error file=src/a.js,line=3,title=checksync::Bad tag\n"
        );
    }

    #[test]
    fn escapes_line_breaks_and_percent_signs_in_the_message() {
        // Arrange
        let file = workspace().join("a.js");
        let multiline = Annotation {
            message: "100% bad:\r\nfix it, now",
            ..annotation(&file)
        };

        // Act
        let result = multiline.command(&workspace());

        // Assert
        assert_eq!(
            result,
            "::error file=a.js,line=3,title=checksync::100%25 bad:%0D%0Afix it, now\n"
        );
    }

    #[test]
    fn escapes_colons_and_commas_in_properties() {
        // Arrange
        let file = workspace().join("a,b:c%.js");
        let titled = Annotation {
            title: "x, y: z",
            ..annotation(&file)
        };

        // Act
        let result = titled.command(&workspace());

        // Assert
        assert_eq!(
            result,
            "::error file=a%2Cb%3Ac%25.js,line=3,title=x%2C y%3A z::Bad tag\n"
        );
    }
}
