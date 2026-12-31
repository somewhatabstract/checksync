//! Deciding whether checksync is running in CI.

use std::ffi::OsStr;

/// Returns whether checksync is running in CI, such as GitHub Actions.
///
/// `ci` and `github_actions` are the values of the `CI` and `GITHUB_ACTIONS`
/// environment variables, if they're set. Most CI services set `CI`. An empty
/// `CI`, or one that's `false`, means that it isn't CI.
pub(crate) fn is_ci(ci: Option<&OsStr>, github_actions: Option<&OsStr>) -> bool {
    ci.is_some_and(|value| !value.is_empty() && value != "false")
        || github_actions.is_some_and(|value| value == "true")
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use rstest::rstest;

    use super::is_ci;

    #[rstest]
    #[case::ci(Some("true"), None)]
    #[case::another_value(Some("1"), None)]
    #[case::github_actions(None, Some("true"))]
    fn finds_ci(#[case] ci: Option<&str>, #[case] github_actions: Option<&str>) {
        // Arrange
        let ci = ci.map(OsStr::new);
        let github_actions = github_actions.map(OsStr::new);

        // Act
        let result = is_ci(ci, github_actions);

        // Assert
        assert!(result);
    }

    #[rstest]
    #[case::nothing_set(None, None)]
    #[case::an_empty_ci(Some(""), None)]
    #[case::ci_turned_off(Some("false"), None)]
    #[case::github_actions_turned_off(None, Some("false"))]
    fn finds_no_ci(#[case] ci: Option<&str>, #[case] github_actions: Option<&str>) {
        // Arrange
        let ci = ci.map(OsStr::new);
        let github_actions = github_actions.map(OsStr::new);

        // Act
        let result = is_ci(ci, github_actions);

        // Assert
        assert!(!result);
    }
}
