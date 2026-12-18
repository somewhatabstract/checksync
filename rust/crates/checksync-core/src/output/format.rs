//! Labels and colors for checksync's messages.

use std::path::Path;

use crate::node_path::node_relative;

/// The width every label is padded to: the length of the longest, `Mismatch`.
const LABEL_WIDTH: usize = 8;

/// The escape codes that turn one text style on and off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Code {
    open: &'static str,
    close: &'static str,
}

const BOLD: Code = Code {
    open: "\u{1b}[1m",
    close: "\u{1b}[22m",
};
const DIM: Code = Code {
    open: "\u{1b}[2m",
    close: "\u{1b}[22m",
};
const RED: Code = Code {
    open: "\u{1b}[31m",
    close: "\u{1b}[39m",
};
const YELLOW: Code = Code {
    open: "\u{1b}[33m",
    close: "\u{1b}[39m",
};
const GREEN: Code = Code {
    open: "\u{1b}[32m",
    close: "\u{1b}[39m",
};
const BLUE: Code = Code {
    open: "\u{1b}[34m",
    close: "\u{1b}[39m",
};
const GRAY: Code = Code {
    open: "\u{1b}[90m",
    close: "\u{1b}[39m",
};
const GREEN_BRIGHT: Code = Code {
    open: "\u{1b}[92m",
    close: "\u{1b}[39m",
};
const YELLOW_BRIGHT: Code = Code {
    open: "\u{1b}[93m",
    close: "\u{1b}[39m",
};

/// Adds labels, and colors when they're on, to checksync's messages.
///
/// The colors use the standard 16-color terminal codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    color: bool,
}

impl Format {
    /// Creates a format that colors text when `color` is `true`.
    #[must_use]
    pub fn new(color: bool) -> Self {
        Self { color }
    }

    /// Labels a message that's only shown with `--verbose`.
    #[must_use]
    pub(crate) fn verbose(self, text: &str) -> String {
        format!(
            "{} {}",
            self.paint(&[GRAY], &label("Verbose")),
            self.paint(&[DIM], text)
        )
    }

    /// Labels an error, leaving out an `Error: ` that starts it.
    #[must_use]
    pub(crate) fn error(self, text: &str) -> String {
        let text = text.strip_prefix("Error: ").unwrap_or(text);
        format!("{} {text}", self.paint(&[RED], &label("Error")))
    }

    /// Labels a piece of information.
    #[must_use]
    pub(crate) fn info(self, text: &str) -> String {
        format!("{} {text}", self.paint(&[BLUE], &label("Info")))
    }

    /// Labels a warning.
    #[must_use]
    pub(crate) fn warn(self, text: &str) -> String {
        format!("{} {text}", self.paint(&[YELLOW], &label("Warning")))
    }

    /// Labels a tag whose checksum doesn't match.
    #[must_use]
    pub(crate) fn mismatch(self, text: &str) -> String {
        format!(
            "{} {text}",
            self.paint(&[BOLD, YELLOW_BRIGHT], &label("Mismatch"))
        )
    }

    /// Labels a tag that the migration would change.
    #[must_use]
    pub(crate) fn migrate(self, text: &str) -> String {
        format!(
            "{} {text}",
            self.paint(&[BOLD, YELLOW_BRIGHT], &label("Migrate"))
        )
    }

    /// Labels a fix that was made, or would be made by a dry run.
    #[must_use]
    pub(crate) fn fix(self, text: &str) -> String {
        format!(
            "{} {text}",
            self.paint(&[BOLD, GREEN_BRIGHT], &label("Fix"))
        )
    }

    /// Styles a heading, such as one in the help text.
    #[must_use]
    pub fn heading(self, text: &str) -> String {
        self.paint(&[BOLD, GREEN], text)
    }

    /// Styles code, such as an option's name in the help text.
    #[must_use]
    pub fn code(self, text: &str) -> String {
        self.paint(&[BOLD, YELLOW], text)
    }

    /// Shows a path relative to `cwd`, the working folder, as Node.js's `path.relative` would.
    ///
    /// The path can end with a line number, such as `a.js:3`.
    #[must_use]
    pub(crate) fn cwd_file_path(self, cwd: &Path, file_path: &Path) -> String {
        let relative = node_relative(cwd, cwd, file_path);
        self.paint(&[GRAY], &relative.to_string_lossy())
    }

    /// Applies styles to text, outermost first.
    ///
    /// Within the text, each style's closing code is followed by its opening
    /// code again, so text that's already styled doesn't end this style early.
    /// Each line break, and the carriage return before it, is wrapped in
    /// closing and opening codes, so no style runs on across lines. Empty text
    /// and text without colors on are returned as they are.
    fn paint(self, codes: &[Code], text: &str) -> String {
        if !self.color || text.is_empty() {
            return text.to_owned();
        }
        let open_all: String = codes.iter().map(|code| code.open).collect();
        let close_all: String = codes.iter().rev().map(|code| code.close).collect();
        let mut text = text.to_owned();
        if text.contains('\u{1b}') {
            for code in codes.iter().rev() {
                text = text.replace(code.close, &format!("{}{}", code.close, code.open));
            }
        }
        let mut painted = open_all.clone();
        let mut lines = text.split('\n').peekable();
        while let Some(line) = lines.next() {
            if lines.peek().is_none() {
                painted.push_str(line);
                break;
            }
            let (body, ending) = line
                .strip_suffix('\r')
                .map_or((line, "\n"), |body| (body, "\r\n"));
            painted.push_str(body);
            painted.push_str(&close_all);
            painted.push_str(ending);
            painted.push_str(&open_all);
        }
        painted.push_str(&close_all);
        painted
    }
}

/// Pads a label to [`LABEL_WIDTH`], so the messages after labels line up.
fn label(name: &str) -> String {
    format!("{name:<LABEL_WIDTH$}")
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::Format;

    const PLAIN: Format = Format { color: false };
    const COLOR: Format = Format { color: true };

    #[test]
    fn leaves_a_heading_plain_without_color() {
        // Act
        let result = PLAIN.heading("text");

        // Assert
        assert_eq!(result, "text");
    }

    #[test]
    fn colors_a_heading() {
        // Act
        let result = COLOR.heading("text");

        // Assert
        assert_eq!(result, "\u{1b}[1m\u{1b}[32mtext\u{1b}[39m\u{1b}[22m");
    }

    #[test]
    fn leaves_code_plain_without_color() {
        // Act
        let result = PLAIN.code("text");

        // Assert
        assert_eq!(result, "text");
    }

    #[test]
    fn colors_code() {
        // Act
        let result = COLOR.code("text");

        // Assert
        assert_eq!(result, "\u{1b}[1m\u{1b}[33mtext\u{1b}[39m\u{1b}[22m");
    }

    #[test]
    fn labels_a_verbose_message() {
        // Act
        let result = PLAIN.verbose("text");

        // Assert
        assert_eq!(result, "Verbose  text");
    }

    #[test]
    fn colors_a_verbose_message() {
        // Act
        let result = COLOR.verbose("text");

        // Assert
        assert_eq!(
            result,
            "\u{1b}[90mVerbose \u{1b}[39m \u{1b}[2mtext\u{1b}[22m"
        );
    }

    #[test]
    fn labels_an_error() {
        // Act
        let result = PLAIN.error("text");

        // Assert
        assert_eq!(result, "Error    text");
    }

    #[test]
    fn leaves_out_the_error_prefix_of_an_error() {
        // Act
        let result = PLAIN.error("Error: text");

        // Assert
        assert_eq!(result, "Error    text");
    }

    #[test]
    fn colors_an_error() {
        // Act
        let result = COLOR.error("text");

        // Assert
        assert_eq!(result, "\u{1b}[31mError   \u{1b}[39m text");
    }

    #[test]
    fn labels_information() {
        // Act
        let result = PLAIN.info("text");

        // Assert
        assert_eq!(result, "Info     text");
    }

    #[test]
    fn colors_information() {
        // Act
        let result = COLOR.info("text");

        // Assert
        assert_eq!(result, "\u{1b}[34mInfo    \u{1b}[39m text");
    }

    #[test]
    fn labels_a_warning() {
        // Act
        let result = PLAIN.warn("text");

        // Assert
        assert_eq!(result, "Warning  text");
    }

    #[test]
    fn colors_a_warning() {
        // Act
        let result = COLOR.warn("text");

        // Assert
        assert_eq!(result, "\u{1b}[33mWarning \u{1b}[39m text");
    }

    #[test]
    fn labels_a_mismatch() {
        // Act
        let result = PLAIN.mismatch("text");

        // Assert
        assert_eq!(result, "Mismatch text");
    }

    #[test]
    fn colors_a_mismatch() {
        // Act
        let result = COLOR.mismatch("text");

        // Assert
        assert_eq!(
            result,
            "\u{1b}[1m\u{1b}[93mMismatch\u{1b}[39m\u{1b}[22m text"
        );
    }

    #[test]
    fn labels_a_migration() {
        // Act
        let result = PLAIN.migrate("text");

        // Assert
        assert_eq!(result, "Migrate  text");
    }

    #[test]
    fn colors_a_migration() {
        // Act
        let result = COLOR.migrate("text");

        // Assert
        assert_eq!(
            result,
            "\u{1b}[1m\u{1b}[93mMigrate \u{1b}[39m\u{1b}[22m text"
        );
    }

    #[test]
    fn labels_a_fix() {
        // Act
        let result = PLAIN.fix("text");

        // Assert
        assert_eq!(result, "Fix      text");
    }

    #[test]
    fn colors_a_fix() {
        // Act
        let result = COLOR.fix("text");

        // Assert
        assert_eq!(
            result,
            "\u{1b}[1m\u{1b}[92mFix     \u{1b}[39m\u{1b}[22m text"
        );
    }

    #[test]
    fn shows_a_path_relative_to_the_working_folder() {
        // Arrange
        let cwd = std::env::current_dir().unwrap();

        // Act
        let result = PLAIN.cwd_file_path(&cwd, &cwd.join("a").join("b.js:3"));

        // Assert
        assert_eq!(result, Path::new("a").join("b.js:3").to_string_lossy());
    }

    #[test]
    fn colors_a_path() {
        // Arrange
        let cwd = std::env::current_dir().unwrap();

        // Act
        let result = COLOR.cwd_file_path(&cwd, &cwd.join("a.js"));

        // Assert
        assert_eq!(result, "\u{1b}[90ma.js\u{1b}[39m");
    }

    #[test]
    fn leaves_empty_text_uncolored() {
        // Act
        let result = COLOR.verbose("");

        // Assert
        assert_eq!(result, "\u{1b}[90mVerbose \u{1b}[39m ");
    }

    #[test]
    fn closes_and_reopens_styles_around_each_line_break() {
        // Act
        let result = COLOR.verbose("a\nb\r\nc");

        // Assert
        assert_eq!(
            result,
            "\u{1b}[90mVerbose \u{1b}[39m \u{1b}[2ma\u{1b}[22m\n\u{1b}[2mb\u{1b}[22m\r\n\
             \u{1b}[2mc\u{1b}[22m"
        );
    }

    #[test]
    fn reopens_a_style_that_styled_text_closes() {
        // Arrange
        let styled = COLOR.verbose("a");

        // Act
        let result = COLOR.verbose(&styled);

        // Assert
        assert_eq!(
            result,
            "\u{1b}[90mVerbose \u{1b}[39m \u{1b}[2m\u{1b}[90mVerbose \u{1b}[39m \
             \u{1b}[2ma\u{1b}[22m\u{1b}[2m\u{1b}[22m"
        );
    }
}
