//! Writing checksync's messages, as its JavaScript `Logger` writes them to Node.js's console.

use std::io::Write;

use super::Format;

/// Somewhere checksync writes its messages.
pub(crate) trait Log {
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
}

/// Writes messages as Node.js's console does, to a standard output and a standard error.
///
/// Plain messages and information go to `out`, and warnings and errors to
/// `err`. Each message ends with a line break. A group indents every line of
/// the messages after its heading by two spaces, on both streams. A message
/// that can't be written is dropped, as the console drops it.
#[derive(Debug)]
pub(crate) struct Logger<O, E> {
    out: O,
    err: E,
    indent: String,
    format: Format,
    verbose: bool,
}

impl<O: Write, E: Write> Logger<O, E> {
    /// Creates a logger that writes to `out` and `err`.
    ///
    /// Messages are labeled and colored with `format`, and verbose messages
    /// are written only when `verbose` is `true`.
    #[must_use]
    pub(crate) fn new(out: O, err: E, format: Format, verbose: bool) -> Self {
        Self {
            out,
            err,
            indent: String::new(),
            format,
            verbose,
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
}

#[cfg(test)]
mod tests {
    use std::io::{self, Write};

    use super::{Log, Logger};
    use crate::output::Format;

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
}
