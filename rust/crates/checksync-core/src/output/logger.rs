//! Writing checksync's messages to the standard output and standard error.

use std::io::Write;
use std::path::{self, Path, PathBuf};

use super::{Annotation, Format};
use crate::marker_cache::real_path;
use crate::progress::Progress;

/// Somewhere checksync writes its messages.
pub trait Log {
    /// Returns how messages are labeled and colored.
    fn format(&self) -> Format;

    /// Writes a heading, and indents the messages after it until [`Log::group_end`].
    fn group(&mut self, label: &str);

    /// Ends the group the last [`Log::group`] started.
    fn group_end(&mut self);

    /// Writes a message as it is.
    fn log(&mut self, message: &str);

    /// Writes a piece of information, labeled.
    fn info(&mut self, message: &str);

    /// Writes a warning, labeled.
    fn warn(&mut self, message: &str);

    /// Writes an error, labeled.
    fn error(&mut self, message: &str);

    /// Writes the message `build` returns, labeled, when verbose messages are on.
    ///
    /// `build` is only called when they're on, and nothing is written when it
    /// returns `None` or empty text.
    fn verbose(&mut self, build: &dyn Fn() -> Option<String>);

    /// Shows a problem beside the file it's in, when annotations are on.
    ///
    /// This is written as well as the message about the problem, not instead
    /// of it.
    fn annotate(&mut self, annotation: &Annotation<'_>);

    /// Writes a one-line message as it is, as whatever shows progress ends.
    ///
    /// By default, it's written as any other message is.
    fn reveal(&mut self, message: &str) {
        self.log(message);
    }

    /// Shows `progress` until the run ends, if there's somewhere to show it.
    ///
    /// By default, there's nowhere.
    fn show_progress(&mut self, _progress: Progress) {}
}

/// Writes messages to a standard output and a standard error.
///
/// Plain messages and information go to `out`, and warnings and errors to
/// `err`. Each message ends with a line break. A group indents every line of
/// the messages after its heading by two spaces, on both streams. A message
/// that can't be written is dropped, as the console drops it.
#[derive(Debug)]
pub struct Logger<O, E> {
    out: O,
    err: E,
    indent: String,
    format: Format,
    verbose: bool,
    /// The folder annotations give file paths relative to, when they're on.
    workspace: Option<PathBuf>,
}

impl<O: Write, E: Write> Logger<O, E> {
    /// Creates a logger that writes to `out` and `err`.
    ///
    /// Messages are labeled and colored with `format`, and verbose messages
    /// are written only when `verbose` is `true`.
    #[must_use]
    pub fn new(out: O, err: E, format: Format, verbose: bool) -> Self {
        Self {
            out,
            err,
            indent: String::new(),
            format,
            verbose,
            workspace: None,
        }
    }

    /// Returns this logger, writing verbose messages only when `verbose` is `true`.
    #[must_use]
    pub fn with_verbose(self, verbose: bool) -> Self {
        Self { verbose, ..self }
    }

    /// Turns on annotations, as GitHub Actions workflow commands written to standard output.
    ///
    /// `workspace` is the folder the repository is checked out into, which
    /// the annotations give file paths relative to. A relative or empty
    /// `workspace` is taken from the process's working folder. Symlinks in it
    /// are resolved, as they are in the paths of the files checked, so the
    /// two don't differ only by a symlink.
    #[must_use]
    pub fn annotating(self, workspace: PathBuf) -> Self {
        // Joining to `.` takes an empty path as the working folder too.
        let absolute = path::absolute(Path::new(".").join(&workspace)).unwrap_or(workspace);
        let workspace = real_path(&absolute).unwrap_or(absolute);
        Self {
            workspace: Some(workspace),
            ..self
        }
    }

    /// Returns the standard output and standard error the logger writes to.
    #[cfg(test)]
    pub(crate) fn into_streams(self) -> (O, E) {
        (self.out, self.err)
    }

    /// Returns a message indented to the current group, ending with a line break.
    fn line(&self, message: &str) -> String {
        if self.indent.is_empty() {
            return format!("{message}\n");
        }
        let indented = message.replace('\n', &format!("\n{}", self.indent));
        format!("{}{indented}\n", self.indent)
    }

    fn write_out(&mut self, message: &str) {
        let line = self.line(message);
        // The console drops what it can't write.
        let _ = self.out.write_all(line.as_bytes());
    }

    fn write_err(&mut self, message: &str) {
        let line = self.line(message);
        // The console drops what it can't write.
        let _ = self.err.write_all(line.as_bytes());
    }
}

impl<O: Write, E: Write> Log for Logger<O, E> {
    fn format(&self) -> Format {
        self.format
    }

    fn group(&mut self, label: &str) {
        self.write_out(label);
        self.indent.push_str("  ");
    }

    fn group_end(&mut self) {
        let width = self.indent.len().saturating_sub(2);
        self.indent.truncate(width);
    }

    fn log(&mut self, message: &str) {
        self.write_out(message);
    }

    fn info(&mut self, message: &str) {
        self.write_out(&self.format.info(message));
    }

    fn warn(&mut self, message: &str) {
        self.write_err(&self.format.warn(message));
    }

    fn error(&mut self, message: &str) {
        self.write_err(&self.format.error(message));
    }

    fn verbose(&mut self, build: &dyn Fn() -> Option<String>) {
        if !self.verbose {
            return;
        }
        if let Some(message) = build().filter(|message| !message.is_empty()) {
            self.write_out(&self.format.verbose(&message));
        }
    }

    fn annotate(&mut self, annotation: &Annotation<'_>) {
        let Some(workspace) = &self.workspace else {
            return;
        };
        // A workflow command must start its line, so it isn't indented.
        let command = annotation.command(workspace);
        // The console drops what it can't write.
        let _ = self.out.write_all(command.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, Write};

    use std::path::{Path, PathBuf};

    use super::{Log, Logger};
    use crate::marker_cache::real_path;
    use crate::output::{Annotation, Format, Level};

    type TestLogger = Logger<Vec<u8>, Vec<u8>>;

    fn logger(verbose: bool) -> TestLogger {
        Logger::new(Vec::new(), Vec::new(), Format::new(false), verbose)
    }

    fn streams(logger: TestLogger) -> (String, String) {
        let (out, err) = logger.into_streams();
        (
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[expect(clippy::unnecessary_wraps, reason = "it builds a verbose message")]
    fn message() -> Option<String> {
        Some("a".to_owned())
    }

    fn annotation(file: &Path) -> Annotation<'_> {
        Annotation {
            level: Level::Error,
            file,
            line: Some(1),
            title: "t",
            message: "m",
        }
    }

    /// A stream that can't be written to.
    struct Broken;

    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("broken"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn writes_a_message_to_standard_output() {
        // Arrange
        let mut log = logger(false);

        // Act
        log.log("a");

        // Assert
        assert_eq!(streams(log), ("a\n".to_owned(), String::new()));
    }

    #[test]
    fn writes_labeled_information_to_standard_output() {
        // Arrange
        let mut log = logger(false);

        // Act
        log.info("a");

        // Assert
        assert_eq!(streams(log), ("Info     a\n".to_owned(), String::new()));
    }

    #[test]
    fn writes_a_labeled_warning_to_standard_error() {
        // Arrange
        let mut log = logger(false);

        // Act
        log.warn("a");

        // Assert
        assert_eq!(streams(log), (String::new(), "Warning  a\n".to_owned()));
    }

    #[test]
    fn writes_a_labeled_error_to_standard_error() {
        // Arrange
        let mut log = logger(false);

        // Act
        log.error("a");

        // Assert
        assert_eq!(streams(log), (String::new(), "Error    a\n".to_owned()));
    }

    #[test]
    fn indents_every_line_in_a_group_on_both_streams() {
        // Arrange
        let mut log = logger(false);

        // Act
        log.group("heading");
        log.log("a\nb");
        log.log("");
        log.error("c");

        // Assert
        assert_eq!(
            streams(log),
            (
                "heading\n  a\n  b\n  \n".to_owned(),
                "  Error    c\n".to_owned()
            )
        );
    }

    #[test]
    fn indents_nested_groups_further() {
        // Arrange
        let mut log = logger(false);

        // Act
        log.group("a");
        log.group("b");
        log.log("c");

        // Assert
        assert_eq!(streams(log).0, "a\n  b\n    c\n");
    }

    #[test]
    fn stops_indenting_when_a_group_ends() {
        // Arrange
        let mut log = logger(false);
        log.group("a");

        // Act
        log.group_end();
        log.log("b");

        // Assert
        assert_eq!(streams(log).0, "a\nb\n");
    }

    #[test]
    fn ignores_ending_a_group_that_was_never_started() {
        // Arrange
        let mut log = logger(false);

        // Act
        log.group_end();
        log.log("a");

        // Assert
        assert_eq!(streams(log).0, "a\n");
    }

    #[test]
    fn writes_a_labeled_verbose_message_when_verbose() {
        // Arrange
        let mut log = logger(true);

        // Act
        log.verbose(&message);

        // Assert
        assert_eq!(streams(log), ("Verbose  a\n".to_owned(), String::new()));
    }

    #[test]
    fn writes_verbose_messages_once_turned_on() {
        // Arrange
        let mut log = logger(false).with_verbose(true);

        // Act
        log.verbose(&message);

        // Assert
        assert_eq!(streams(log), ("Verbose  a\n".to_owned(), String::new()));
    }

    #[test]
    fn writes_nothing_for_an_empty_verbose_message() {
        // Arrange
        let mut log = logger(true);

        // Act
        log.verbose(&|| Some(String::new()));
        log.verbose(&|| None);

        // Assert
        assert_eq!(streams(log), (String::new(), String::new()));
    }

    #[test]
    fn writes_nothing_for_a_verbose_message_when_not_verbose() {
        // Arrange
        let mut log = logger(false);

        // Act
        log.verbose(&message);

        // Assert
        assert_eq!(streams(log), (String::new(), String::new()));
    }

    #[test]
    fn returns_its_format() {
        // Arrange
        let log = Logger::new(Vec::new(), Vec::new(), Format::new(true), false);

        // Act
        let result = log.format();

        // Assert
        assert_eq!(result, Format::new(true));
    }

    #[test]
    fn drops_messages_it_cannot_write() {
        // Arrange
        let mut log = Logger::new(Broken, Broken, Format::new(false), false);

        // Act
        log.log("a");
        log.error("b");

        // Assert
        let (mut out, _) = log.into_streams();
        assert!(out.flush().is_ok());
    }

    #[test]
    fn writes_nothing_for_an_annotation_when_not_annotating() {
        // Arrange
        let mut log = logger(false);

        // Act
        log.annotate(&annotation(Path::new("/w/a.js")));

        // Assert
        assert_eq!(streams(log), (String::new(), String::new()));
    }

    #[test]
    fn writes_an_annotation_to_standard_output_when_annotating() {
        // Arrange
        let workspace = std::env::current_dir().unwrap();
        let file = workspace.join("a.js");
        let mut log = logger(false).annotating(workspace);

        // Act
        log.annotate(&annotation(&file));

        // Assert
        assert_eq!(
            streams(log),
            (
                "::error file=a.js,line=1,title=t::m\n".to_owned(),
                String::new()
            )
        );
    }

    #[test]
    fn gives_paths_from_a_relative_workspace_as_from_the_working_folder() {
        // Arrange
        let file = std::env::current_dir().unwrap().join("a.js");
        let mut log = logger(false).annotating(PathBuf::from("."));

        // Act
        log.annotate(&annotation(&file));

        // Assert
        assert_eq!(streams(log).0, "::error file=a.js,line=1,title=t::m\n");
    }

    #[test]
    fn gives_paths_from_a_workspace_that_does_not_exist_as_given() {
        // Arrange
        let workspace = std::env::current_dir().unwrap().join("missing");
        let file = workspace.join("a.js");
        let mut log = logger(false).annotating(workspace);

        // Act
        log.annotate(&annotation(&file));

        // Assert
        assert_eq!(streams(log).0, "::error file=a.js,line=1,title=t::m\n");
    }

    #[test]
    fn gives_paths_from_an_empty_workspace_as_from_the_working_folder() {
        // Arrange
        let file = std::env::current_dir().unwrap().join("a.js");
        let mut log = logger(false).annotating(PathBuf::new());

        // Act
        log.annotate(&annotation(&file));

        // Assert
        assert_eq!(streams(log).0, "::error file=a.js,line=1,title=t::m\n");
    }

    #[cfg(unix)]
    #[test]
    fn resolves_links_in_the_workspace() {
        // Arrange
        let dir = tempfile::TempDir::new().unwrap();
        let real = real_path(dir.path()).unwrap().join("real");
        std::fs::create_dir(&real).unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let file = real.join("a.js");
        let mut log = logger(false).annotating(link);

        // Act
        log.annotate(&annotation(&file));

        // Assert
        assert_eq!(streams(log).0, "::error file=a.js,line=1,title=t::m\n");
    }

    #[test]
    fn does_not_indent_an_annotation_in_a_group() {
        // Arrange
        let workspace = std::env::current_dir().unwrap();
        let file = workspace.join("a.js");
        let mut log = logger(false).annotating(workspace);
        log.group("heading");

        // Act
        log.annotate(&annotation(&file));

        // Assert
        assert_eq!(
            streams(log).0,
            "heading\n::error file=a.js,line=1,title=t::m\n"
        );
    }

    #[test]
    fn drops_annotations_it_cannot_write() {
        // Arrange
        let workspace = std::env::current_dir().unwrap();
        let file = workspace.join("a.js");
        let mut log = Logger::new(Broken, Broken, Format::new(false), false).annotating(workspace);

        // Act
        log.annotate(&annotation(&file));

        // Assert
        let (mut out, _) = log.into_streams();
        assert!(out.flush().is_ok());
    }
}
