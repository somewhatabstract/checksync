//! Deciding whether checksync's messages are colored.

use std::ffi::OsStr;

/// Returns whether to color messages, as the JavaScript's chalk decides.
///
/// `no_color` and `force_color` are the values of the `NO_COLOR` and
/// `FORCE_COLOR` environment variables, if they're set, and `is_terminal`
/// says whether the standard output is a terminal. A non-empty `NO_COLOR`
/// turns color off. Otherwise a `FORCE_COLOR` of `0` or `false` turns it
/// off and any other value turns it on, and without either, color is on
/// only for a terminal.
pub(crate) fn use_color(
    no_color: Option<&OsStr>,
    force_color: Option<&OsStr>,
    is_terminal: bool,
) -> bool {
    if no_color.is_some_and(|value| !value.is_empty()) {
        return false;
    }
    match force_color {
        Some(value) => value != "0" && value != "false",
        None => is_terminal,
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
        let result = use_color(None, None, is_terminal);

        // Assert
        assert!(result);
    }

    #[test]
    fn does_not_color_other_output() {
        // Arrange
        let is_terminal = false;

        // Act
        let result = use_color(None, None, is_terminal);

        // Assert
        assert!(!result);
    }

    #[test]
    fn does_not_color_with_no_color_set() {
        // Arrange
        let no_color = Some(OsStr::new("1"));

        // Act
        let result = use_color(no_color, Some(OsStr::new("1")), true);

        // Assert
        assert!(!result);
    }

    #[test]
    fn ignores_an_empty_no_color() {
        // Arrange
        let no_color = Some(OsStr::new(""));

        // Act
        let result = use_color(no_color, None, true);

        // Assert
        assert!(result);
    }

    #[test]
    fn does_not_color_with_force_color_zero() {
        // Arrange
        let force_color = Some(OsStr::new("0"));

        // Act
        let result = use_color(None, force_color, true);

        // Assert
        assert!(!result);
    }

    #[test]
    fn does_not_color_with_force_color_false() {
        // Arrange
        let force_color = Some(OsStr::new("false"));

        // Act
        let result = use_color(None, force_color, true);

        // Assert
        assert!(!result);
    }

    #[test]
    fn colors_other_output_with_force_color_set() {
        // Arrange
        let force_color = Some(OsStr::new("1"));

        // Act
        let result = use_color(None, force_color, false);

        // Assert
        assert!(result);
    }
}
