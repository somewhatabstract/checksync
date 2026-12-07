//! Deciding whether checksync's messages are colored.

use std::ffi::OsStr;

/// Returns whether to color messages, as the JavaScript's chalk decides.
///
/// `no_color`, `force_color` and `term` are the values of the `NO_COLOR`,
/// `FORCE_COLOR` and `TERM` environment variables, if they're set, and
/// `is_terminal` says whether the standard output is a terminal. A
/// non-empty `NO_COLOR` turns color off. Otherwise a `FORCE_COLOR` of `0` or
/// `false` turns it off and any other value turns it on. Without either,
/// color is on only for a terminal whose `TERM` isn't `dumb`.
///
/// This covers what chalk reads from the environment. It doesn't read the
/// `--color` and `--no-color` options that chalk also looks for.
pub(crate) fn use_color(
    no_color: Option<&OsStr>,
    force_color: Option<&OsStr>,
    term: Option<&OsStr>,
    is_terminal: bool,
) -> bool {
    if no_color.is_some_and(|value| !value.is_empty()) {
        return false;
    }
    match force_color {
        Some(value) => value != "0" && value != "false",
        None => is_terminal && term.is_none_or(|term| term != "dumb"),
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::use_color;

    #[test]
    fn colors_a_terminal() {
        // Arrange
        let is_terminal = true;

        // Act
        let result = use_color(None, None, None, is_terminal);

        // Assert
        assert!(result);
    }

    #[test]
    fn does_not_color_other_output() {
        // Arrange
        let is_terminal = false;

        // Act
        let result = use_color(None, None, None, is_terminal);

        // Assert
        assert!(!result);
    }

    #[test]
    fn does_not_color_with_no_color_set() {
        // Arrange
        let no_color = Some(OsStr::new("1"));

        // Act
        let result = use_color(no_color, Some(OsStr::new("1")), None, true);

        // Assert
        assert!(!result);
    }

    #[test]
    fn ignores_an_empty_no_color() {
        // Arrange
        let no_color = Some(OsStr::new(""));

        // Act
        let result = use_color(no_color, None, None, true);

        // Assert
        assert!(result);
    }

    #[test]
    fn does_not_color_with_force_color_zero() {
        // Arrange
        let force_color = Some(OsStr::new("0"));

        // Act
        let result = use_color(None, force_color, None, true);

        // Assert
        assert!(!result);
    }

    #[test]
    fn does_not_color_with_force_color_false() {
        // Arrange
        let force_color = Some(OsStr::new("false"));

        // Act
        let result = use_color(None, force_color, None, true);

        // Assert
        assert!(!result);
    }

    #[test]
    fn colors_other_output_with_force_color_set() {
        // Arrange
        let force_color = Some(OsStr::new("1"));

        // Act
        let result = use_color(None, force_color, None, false);

        // Assert
        assert!(result);
    }

    #[test]
    fn does_not_color_a_dumb_terminal() {
        // Arrange
        let term = Some(OsStr::new("dumb"));

        // Act
        let result = use_color(None, None, term, true);

        // Assert
        assert!(!result);
    }

    #[test]
    fn colors_other_terminals() {
        // Arrange
        let term = Some(OsStr::new("xterm-256color"));

        // Act
        let result = use_color(None, None, term, true);

        // Assert
        assert!(result);
    }

    #[test]
    fn colors_a_dumb_terminal_with_force_color_set() {
        // Arrange
        let term = Some(OsStr::new("dumb"));

        // Act
        let result = use_color(None, Some(OsStr::new("1")), term, true);

        // Assert
        assert!(result);
    }
}
