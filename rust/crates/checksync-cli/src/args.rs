//! Reading checksync's command-line arguments.

use std::fmt;
use std::fmt::Write as _;
use std::iter::Peekable;

use indexmap::IndexSet;

/// Why a command line can't be run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ArgsError {
    /// The command line has options that checksync doesn't recognize.
    Unknown {
        /// The options' names, without their dashes, each once, as yargs lists them.
        names: Vec<String>,
    },
    /// `--migrate` was given something other than `all` or `missing`.
    InvalidMigrate {
        /// Each invalid value, in the order given, written as yargs shows
        /// it: a string as JSON, and `--no-migrate` as `false`.
        given: Vec<String>,
    },
}

impl fmt::Display for ArgsError {
    /// Writes the message the JavaScript's argument parser, yargs, gives.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown { names } => {
                let noun = if names.len() == 1 {
                    "argument"
                } else {
                    "arguments"
                };
                write!(f, "Unknown {noun}: {}", names.join(", "))
            }
            Self::InvalidMigrate { given } => write!(
                f,
                "Invalid values:\n  Argument: migrate, Given: {}, \
                 Choices: \"all\", \"missing\"",
                given.join(", ")
            ),
        }
    }
}

impl std::error::Error for ArgsError {}

/// The tags a migration applies to, as `--migrate` chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Migrate {
    /// Every tag whose target a mapping matches, for `--migrate all`.
    All,
    /// Only tags whose target has no tag pointing back, for `--migrate missing`.
    Missing,
}

/// A boolean option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flag {
    Json,
    UpdateTags,
    DryRun,
}

impl Flag {
    /// Each boolean option, with its long names and its letter.
    const ALL: [(Self, &'static [&'static str], char); 3] = [
        (Self::Json, &["json"], 'j'),
        (Self::UpdateTags, &["update-tags", "updateTags"], 'u'),
        (Self::DryRun, &["dry-run", "dryRun"], 'n'),
    ];

    /// Returns the option with a long name, if one has it.
    ///
    /// As in yargs, an option's letter is a long name too, so `--u` is
    /// `--update-tags`.
    fn named(name: &str) -> Option<Self> {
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
    fn lettered(letter: char) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|&&(_, _, short)| short == letter)
            .map(|&(flag, _, _)| flag)
    }
}

impl Args {
    /// Sets a boolean option.
    fn set(&mut self, flag: Flag, value: bool) {
        match flag {
            Flag::Json => self.json = value,
            Flag::UpdateTags => self.update_tags = value,
            Flag::DryRun => self.dry_run = value,
        }
    }
}

/// What a command line asks checksync to do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Args {
    /// The globs of the files to check, each once, in the order first given.
    pub(crate) globs: Vec<String>,
    /// Whether to write the problems found as JSON, as `--json` or `-j` asks.
    pub(crate) json: bool,
    /// Whether to fix the tags of files whose problems can all be fixed, as
    /// `--update-tags` or `-u` asks.
    pub(crate) update_tags: bool,
    /// Whether to only report the fixes that would be made, as `--dry-run`
    /// or `-n` asks.
    pub(crate) dry_run: bool,
    /// The tags to migrate, as `--migrate` asks.
    ///
    /// A migration needs the mappings that a configuration file gives, so
    /// until configuration files are read, it changes nothing, as in the
    /// JavaScript when no configuration file has mappings.
    pub(crate) migrate: Option<Migrate>,
}

/// Returns what a command line asks for.
///
/// `args` are the arguments after the program's own path. Every argument
/// that doesn't start with `-` is a glob, as is every argument after `--`
/// and a lone `-`. The only options recognized so far are the booleans
/// `--json` (`-j`), `--update-tags` (`-u`) and `--dry-run` (`-n`), and
/// `--migrate`. A boolean option takes `true` or `false` as yargs takes it:
/// after `=`, or as the next argument, and `--no-` before its name turns it
/// off. Dashed names also have their camel case alias, such as
/// `--updateTags`, and a letter works as a long name, such as `--u`. Of a
/// group of letters, such as `-un`, only the last can take a value, as in
/// `-un false` or `-un=false`. The value of `--migrate` is either after `=` or the next
/// argument, unless that's an option rather than a negative number.
///
/// When `--migrate` is given more than once with valid values, the last one
/// is used. yargs passes the JavaScript all of them, which it can't use as a
/// mode; that only matters once configuration files give mappings.
///
/// # Errors
///
/// Returns [`ArgsError::Unknown`] naming every other option given, or else
/// [`ArgsError::InvalidMigrate`] naming every value of `--migrate` that
/// isn't `all` or `missing`, with `--no-migrate` as the value `false`.
pub(crate) fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, ArgsError> {
    let mut parsed = Args::default();
    let mut globs = IndexSet::new();
    let mut names = IndexSet::new();
    let mut migrate = None;
    let mut invalid_migrate = Vec::new();
    let mut args = args.into_iter().peekable();
    while let Some(arg) = args.next() {
        if arg == "--" {
            globs.extend(args.by_ref());
        } else if let Some((flag, value)) = long_flag(&arg) {
            parsed.set(flag, flag_value(value, &mut args));
        } else if let Some(flag) = arg.strip_prefix("--no-").and_then(Flag::named) {
            parsed.set(flag, false);
        } else if arg == "--migrate" || arg.starts_with("--migrate=") {
            let given = match arg.split_once('=') {
                Some((_, value)) => value.to_owned(),
                None => args
                    .next_if(|next| !next.starts_with('-') || is_negative_number(next))
                    .unwrap_or_default(),
            };
            match given.as_str() {
                "all" => migrate = Some(Migrate::All),
                "missing" => migrate = Some(Migrate::Missing),
                _ => invalid_migrate.push(json_string(&given)),
            }
        } else if arg == "--no-migrate" {
            invalid_migrate.push("false".to_owned());
        } else if let Some(long) = arg.strip_prefix("--") {
            let name = long.split_once('=').map_or(long, |(name, _)| name);
            names.insert(name.to_owned());
            if name.contains('-') {
                names.insert(camel_case(name));
            }
        } else if let Some(short) = arg.strip_prefix('-').filter(|short| !short.is_empty()) {
            let (letters, value) = match short.split_once('=') {
                Some((letters, value)) => (letters, Some(value)),
                None => (short, None),
            };
            let mut letters = letters.chars().peekable();
            while let Some(letter) = letters.next() {
                let Some(flag) = Flag::lettered(letter) else {
                    names.insert(letter.to_string());
                    continue;
                };
                // Only the last letter takes a value.
                let value = letters.peek().is_some() || flag_value(value, &mut args);
                parsed.set(flag, value);
            }
        } else {
            globs.insert(arg);
        }
    }
    if !names.is_empty() {
        return Err(ArgsError::Unknown {
            names: names.into_iter().collect(),
        });
    }
    if !invalid_migrate.is_empty() {
        return Err(ArgsError::InvalidMigrate {
            given: invalid_migrate,
        });
    }
    parsed.globs = globs.into_iter().collect();
    parsed.migrate = migrate;
    Ok(parsed)
}

/// Returns the value of a boolean option, as yargs takes it.
///
/// `inline` is the value after `=`, if there is one, which is `true` only
/// when it's exactly `true`. Without one, the next argument is the value
/// when it's `true` or `false`, and otherwise the option is on.
fn flag_value(inline: Option<&str>, args: &mut Peekable<impl Iterator<Item = String>>) -> bool {
    match inline {
        Some(value) => value == "true",
        None => args
            .next_if(|next| next == "true" || next == "false")
            .is_none_or(|value| value == "true"),
    }
}

/// Returns the boolean option a long argument names, and its value after `=`, if it has one.
fn long_flag(arg: &str) -> Option<(Flag, Option<&str>)> {
    let long = arg.strip_prefix("--")?;
    let (name, value) = match long.split_once('=') {
        Some((name, value)) => (name, Some(value)),
        None => (long, None),
    };
    Flag::named(name).map(|flag| (flag, value))
}

/// Returns whether an argument is a negative number, which yargs takes as an option's value.
fn is_negative_number(arg: &str) -> bool {
    arg.strip_prefix('-')
        .is_some_and(|number| number.starts_with(|c: char| c.is_ascii_digit()))
        && arg.parse::<f64>().is_ok()
}

/// Returns `value` as a JSON string, as JavaScript's `JSON.stringify` writes it.
fn json_string(value: &str) -> String {
    let mut json = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => json.push_str("\\\""),
            '\\' => json.push_str("\\\\"),
            '\n' => json.push_str("\\n"),
            '\r' => json.push_str("\\r"),
            '\t' => json.push_str("\\t"),
            '\u{8}' => json.push_str("\\b"),
            '\u{c}' => json.push_str("\\f"),
            c if c < ' ' => {
                // Writing to a `String` can't fail.
                let _ = write!(json, "\\u{:04x}", u32::from(c));
            }
            c => json.push(c),
        }
    }
    json.push('"');
    json
}

/// Returns a dashed option name in camel case, as yargs gives its alias.
///
/// `not-an-option` gives `notAnOption`.
fn camel_case(name: &str) -> String {
    let mut words = name.split('-').filter(|word| !word.is_empty());
    let mut camel = words.next().map(str::to_owned).unwrap_or_default();
    for word in words {
        let mut chars = word.chars();
        camel.extend(chars.next().map(|first| first.to_ascii_uppercase()));
        camel.extend(chars);
    }
    camel
}

#[cfg(test)]
mod tests;
