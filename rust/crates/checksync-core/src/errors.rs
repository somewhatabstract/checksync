//! The errors checksync reports, and constructors for each kind of problem.

mod tag_errors;
mod target_errors;

use serde::{Serialize, Serializer};

pub(crate) use target_errors::ChecksumUpdate;

/// A kind of problem checksync reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ErrorCode {
    /// The file couldn't be read or parsed.
    CouldNotParse,
    /// A sync-start tag couldn't be decoded.
    MalformedStartTag,
    /// A sync-end tag couldn't be decoded.
    MalformedEndTag,
    /// A sync-end tag has no matching sync-start tag.
    EndTagWithoutStartTag,
    /// A tagged block has no content.
    EmptyMarker,
    /// A file has more than one block with the same marker id.
    DuplicateMarker,
    /// A sync-start tag has no matching sync-end tag.
    StartTagWithoutEndTag,
    /// A tag's checksum doesn't match its target.
    MismatchedChecksum,
    /// A marker names the same target more than once.
    DuplicateTarget,
    /// A sync-start tag comes after the block's content has begun.
    StartTagAfterContent,
    /// A tag's target file doesn't exist.
    FileDoesNotExist,
    /// A tag's target file has no tag pointing back.
    NoReturnTag,
    /// A tag names the file it's in.
    SelfTargeting,
    /// A marker's tags use different comment syntax.
    DifferentCommentSyntax,
    /// A tag's target would be changed by the configured migration.
    PendingMigration,
}

impl ErrorCode {
    /// Returns the code as it appears in checksync's output.
    #[must_use]
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::CouldNotParse => "could-not-parse",
            Self::MalformedStartTag => "malformed-start-tag",
            Self::MalformedEndTag => "malformed-end-tag",
            Self::EndTagWithoutStartTag => "end-tag-without-start-tag",
            Self::EmptyMarker => "empty-marker",
            Self::DuplicateMarker => "duplicate-marker",
            // The misspelling is in checksync's published output, so it stays.
            Self::StartTagWithoutEndTag => "start-tag-witout-end-tag",
            Self::MismatchedChecksum => "mismatched-checksum",
            Self::DuplicateTarget => "duplicate-target",
            Self::StartTagAfterContent => "start-tag-after-content",
            Self::FileDoesNotExist => "file-does-not-exist",
            Self::NoReturnTag => "no-return-tag",
            Self::SelfTargeting => "self-targeting",
            Self::DifferentCommentSyntax => "different-comment-syntax",
            Self::PendingMigration => "pending-migration",
        }
    }
}

impl Serialize for ErrorCode {
    /// Writes the code as it appears in checksync's output.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// Where in a file an error was found.
///
/// In JSON, the columns that aren't known are left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ErrorLocation {
    /// The 1-based line.
    pub line: usize,
    /// The column the problem starts at, if known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_column: Option<usize>,
    /// The column the problem ends at, if known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_column: Option<usize>,
}

impl ErrorLocation {
    /// Creates a location covering a whole line.
    #[must_use]
    pub(crate) fn at_line(line: usize) -> Self {
        Self {
            line,
            start_column: None,
            end_column: None,
        }
    }
}

/// A change to one line of a file that fixes an error.
///
/// In JSON, its kind is written as `type`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub(crate) enum FixAction {
    /// A fix that deletes the line.
    Delete {
        /// The 1-based line to delete.
        line: usize,
        /// What the fix does, for showing to the user.
        description: String,
        /// The line's current text, the tag declaration being deleted.
        declaration: String,
    },
    /// A fix that replaces the line with new text.
    Replace {
        /// The 1-based line to replace.
        line: usize,
        /// The text to put in its place.
        text: String,
        /// What the fix does, for showing to the user.
        description: String,
        /// The line's current text, the tag declaration being replaced.
        declaration: String,
    },
}

impl FixAction {
    /// Returns the 1-based line the fix changes.
    #[must_use]
    pub(crate) fn line(&self) -> usize {
        match self {
            Self::Delete { line, .. } | Self::Replace { line, .. } => *line,
        }
    }

    /// Returns what the fix does, for showing to the user.
    #[must_use]
    pub(crate) fn description(&self) -> &str {
        match self {
            Self::Delete { description, .. } | Self::Replace { description, .. } => description,
        }
    }

    /// Returns the tag declaration the fix changes, the line's current text.
    #[must_use]
    pub(crate) fn declaration(&self) -> &str {
        match self {
            Self::Delete { declaration, .. } | Self::Replace { declaration, .. } => declaration,
        }
    }
}

/// A problem checksync found, with where it is and how to fix it.
///
/// In JSON, a missing marker id is `null`, and a missing location or fix is
/// left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ErrorDetails {
    /// The id of the marker the error belongs to.
    ///
    /// `None` if it doesn't belong to one, such as a malformed tag.
    #[serde(rename = "markerID")]
    pub marker_id: Option<String>,
    /// The message shown to the user.
    pub reason: String,
    /// The kind of error.
    pub code: ErrorCode,
    /// Where the error is, if it has a location.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<ErrorLocation>,
    /// How to fix the error, if it can be fixed automatically.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<FixAction>,
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::ErrorCode;

    // Tools that read checksync's JSON depend on these.
    #[rstest]
    #[case::could_not_parse(ErrorCode::CouldNotParse, "could-not-parse")]
    #[case::malformed_start_tag(ErrorCode::MalformedStartTag, "malformed-start-tag")]
    #[case::malformed_end_tag(ErrorCode::MalformedEndTag, "malformed-end-tag")]
    #[case::end_tag_without_start_tag(
        ErrorCode::EndTagWithoutStartTag,
        "end-tag-without-start-tag"
    )]
    #[case::empty_marker(ErrorCode::EmptyMarker, "empty-marker")]
    #[case::duplicate_marker(ErrorCode::DuplicateMarker, "duplicate-marker")]
    #[case::start_tag_without_end_tag(ErrorCode::StartTagWithoutEndTag, "start-tag-witout-end-tag")]
    #[case::mismatched_checksum(ErrorCode::MismatchedChecksum, "mismatched-checksum")]
    #[case::duplicate_target(ErrorCode::DuplicateTarget, "duplicate-target")]
    #[case::start_tag_after_content(ErrorCode::StartTagAfterContent, "start-tag-after-content")]
    #[case::file_does_not_exist(ErrorCode::FileDoesNotExist, "file-does-not-exist")]
    #[case::no_return_tag(ErrorCode::NoReturnTag, "no-return-tag")]
    #[case::self_targeting(ErrorCode::SelfTargeting, "self-targeting")]
    #[case::different_comment_syntax(ErrorCode::DifferentCommentSyntax, "different-comment-syntax")]
    #[case::pending_migration(ErrorCode::PendingMigration, "pending-migration")]
    fn writes_each_code_as_published(#[case] code: ErrorCode, #[case] expected: &str) {
        // Act
        let result = code.as_str();

        // Assert
        assert_eq!(result, expected);
    }
}
