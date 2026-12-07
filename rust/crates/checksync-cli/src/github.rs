//! Deciding whether checksync annotates files for GitHub Actions.

use std::ffi::OsStr;
use std::path::PathBuf;

/// Returns the folder to give annotated file paths relative to, when running in GitHub Actions.
///
/// `github_actions` and `github_workspace` are the values of the
/// `GITHUB_ACTIONS` and `GITHUB_WORKSPACE` environment variables, if they're
/// set. GitHub Actions sets `GITHUB_ACTIONS` to `true` in every step, and
/// `GITHUB_WORKSPACE` to the folder the repository is checked out into.
/// Without a workspace, the result is empty, which stands for the working
/// folder. Anywhere else, the result is `None`, and nothing is annotated.
pub(crate) fn annotation_workspace(
    github_actions: Option<&OsStr>,
    github_workspace: Option<&OsStr>,
) -> Option<PathBuf> {
    if github_actions != Some(OsStr::new("true")) {
        return None;
    }
    Some(github_workspace.map(PathBuf::from).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::PathBuf;

    use super::annotation_workspace;

    #[test]
    fn annotates_from_the_workspace_in_github_actions() {
        // Arrange
        let github_actions = Some(OsStr::new("true"));

        // Act
        let result = annotation_workspace(github_actions, Some(OsStr::new("/w")));

        // Assert
        assert_eq!(result, Some(PathBuf::from("/w")));
    }

    #[test]
    fn annotates_from_the_working_folder_without_a_workspace() {
        // Arrange
        let github_workspace = None;

        // Act
        let result = annotation_workspace(Some(OsStr::new("true")), github_workspace);

        // Assert
        assert_eq!(result, Some(PathBuf::new()));
    }

    #[test]
    fn does_not_annotate_outside_github_actions() {
        // Arrange
        let github_actions = None;

        // Act
        let result = annotation_workspace(github_actions, Some(OsStr::new("/w")));

        // Assert
        assert_eq!(result, None);
    }

    #[test]
    fn does_not_annotate_when_github_actions_is_not_true() {
        // Arrange
        let github_actions = Some(OsStr::new("false"));

        // Act
        let result = annotation_workspace(github_actions, Some(OsStr::new("/w")));

        // Assert
        assert_eq!(result, None);
    }
}
