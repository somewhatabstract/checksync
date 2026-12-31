//! Showing that a run is under way.

use serde::{Deserialize, Serialize};

/// What a run shows while it's working.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Progress {
    /// A crab, but only for as long as there's work to do.
    #[default]
    Auto,
    /// A crab that takes its time, even once the work is done.
    ///
    /// It can also be written `crab`, since a crab is hard to type.
    #[serde(rename = "🦀", alias = "crab")]
    Crab,
    /// Nothing.
    None,
}

impl Progress {
    /// The names of what can be shown, leaving out other ways to write them.
    pub const NAMES: [&'static str; 3] = ["auto", "🦀", "none"];

    /// Returns what's shown for a name that the user gives, if it's a known one.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "auto" => Some(Self::Auto),
            "🦀" | "crab" => Some(Self::Crab),
            "none" => Some(Self::None),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::json;

    use super::Progress;

    #[rstest]
    #[case::auto("auto", Progress::Auto)]
    #[case::crab("🦀", Progress::Crab)]
    #[case::crab_in_letters("crab", Progress::Crab)]
    #[case::none("none", Progress::None)]
    fn knows_each_name(#[case] name: &str, #[case] expected: Progress) {
        // Act
        let result = Progress::named(name);

        // Assert
        assert_eq!(result, Some(expected));
    }

    #[test]
    fn does_not_know_other_names() {
        // Act
        let result = Progress::named("bar");

        // Assert
        assert_eq!(result, None);
    }

    #[test]
    fn is_written_with_its_names() {
        // Act
        let result = json!([Progress::Auto, Progress::Crab, Progress::None]);

        // Assert
        assert_eq!(result, json!(Progress::NAMES));
    }
}
