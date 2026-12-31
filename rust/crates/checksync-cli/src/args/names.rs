//! The options the command line recognizes, and their names.

/// A boolean option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Flag {
    Json,
    UpdateTags,
    DryRun,
    Help,
    Version,
    AllowEmptyTags,
    Verbose,
    PrintConfig,
}

impl Flag {
    /// Each boolean option, with its long names and its letters.
    const ALL: [(Self, &'static [&'static str], &'static [char]); 8] = [
        (Self::Json, &["json"], &['j']),
        (Self::UpdateTags, &["update-tags", "updateTags"], &['u']),
        (Self::DryRun, &["dry-run", "dryRun"], &['n']),
        (Self::Help, &["help"], &['h', '?']),
        (Self::Version, &["version"], &[]),
        (
            Self::AllowEmptyTags,
            &["allow-empty-tags", "allowEmptyTags"],
            &['a'],
        ),
        (Self::Verbose, &["verbose"], &[]),
        (Self::PrintConfig, &["print-config", "printConfig"], &[]),
    ];

    /// Returns the option with a long name, if one has it.
    ///
    /// An option's letter is a long name too, so `--u` is `--update-tags`.
    pub(super) fn named(name: &str) -> Option<Self> {
        let mut letters = name.chars();
        match (letters.next(), letters.next()) {
            (Some(letter), None) => Self::lettered(letter),
            _ => Self::ALL
                .iter()
                .find(|(_, names, _)| names.contains(&name))
                .map(|&(flag, _, _)| flag),
        }
    }

    /// Returns the option with a letter, if one has it.
    pub(super) fn lettered(letter: char) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|(_, _, letters)| letters.contains(&letter))
            .map(|&(flag, _, _)| flag)
    }
}

/// A string option whose value is passed on as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Text {
    Comments,
    RootMarker,
    Ignore,
    IgnoreFiles,
    Config,
    Cwd,
    Root,
}

impl Text {
    /// Each such option, with its long names and its letters.
    const ALL: [(Self, &'static [&'static str], &'static [char]); 7] = [
        (Self::Comments, &["comments", "c"], &['c']),
        (
            Self::RootMarker,
            &["root-marker", "rootMarker", "m"],
            &['m'],
        ),
        (Self::Ignore, &["ignore", "i"], &['i']),
        (Self::IgnoreFiles, &["ignore-files", "ignoreFiles"], &[]),
        (Self::Config, &["config"], &[]),
        (Self::Cwd, &["cwd"], &[]),
        (Self::Root, &["root"], &[]),
    ];

    /// Returns the option with a long name, if one has it.
    pub(super) fn named(name: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|(_, names, _)| names.contains(&name))
            .map(|&(text, _, _)| text)
    }

    /// Returns the option with a letter, if one has it.
    pub(super) fn lettered(letter: char) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|(_, _, letters)| letters.contains(&letter))
            .map(|&(text, _, _)| text)
    }
}

/// A string option that can't be used with certain boolean options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Exclusive {
    OutputCache,
    Migrate,
}

impl Exclusive {
    /// Returns the name messages give the option.
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::OutputCache => "outputCache",
            Self::Migrate => "migrate",
        }
    }

    /// Returns the options this can't be used with, and the names messages
    /// give them, in the order they're checked.
    pub(super) fn conflicts(self) -> &'static [(Flag, &'static str)] {
        match self {
            Self::OutputCache => &[
                (Flag::UpdateTags, "updateTags"),
                (Flag::DryRun, "dryRun"),
                (Flag::Help, "help"),
                (Flag::Version, "version"),
            ],
            Self::Migrate => &[(Flag::Help, "help"), (Flag::Version, "version")],
        }
    }
}

/// The names of the option that read a cache, which checksync 12 removed.
pub(super) const REMOVED_CACHE_NAMES: [&str; 5] =
    ["use-cache", "useCache", "from-cache", "fromCache", "f"];

/// The long names of `--output-cache`.
pub(super) const OUTPUT_CACHE_NAMES: [&str; 3] = ["output-cache", "outputCache", "o"];
