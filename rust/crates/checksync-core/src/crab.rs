//! Spotting crabs.

/// Returns whether there's a crab in the text.
#[must_use]
pub(crate) fn has_crab(text: &str) -> bool {
    text.contains('🦀')
}
