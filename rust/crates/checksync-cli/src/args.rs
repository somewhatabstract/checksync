//! Reading checksync's command-line arguments.

use std::fmt;
use std::fmt::Write as _;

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

/// What a command line asks checksync to do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Args {
    /// The globs of the files to check, each once, in the order first given.
    pub(crate) globs: Vec<String>,
    /// Whether to write the problems found as JSON, as `--json` or `-j` asks.
    pub(crate) json: bool,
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
/// and a lone `-`. The only options recognized so far are `--json`, or
/// `-j`, and `--migrate`. `--json` takes `true` or `false` as yargs takes a
/// boolean: after `=`, or as the next argument, and `--no-json` turns it
/// off. The value of `--migrate` is either after `=` or the next argument,
/// unless that's an option rather than a negative number.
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
    let mut globs = IndexSet::new();
    let mut names = IndexSet::new();
    let mut json = false;
    let mut migrate = None;
    let mut invalid_migrate = Vec::new();
    let mut args = args.into_iter().peekable();
    while let Some(arg) = args.next() {
        if arg == "--" {
            globs.extend(args.by_ref());
        } else if arg == "--json" {
            json = args
                .next_if(|next| next == "true" || next == "false")
                .is_none_or(|value| value == "true");
        } else if let Some(value) = arg.strip_prefix("--json=") {
            json = value != "false";
        } else if arg == "--no-json" {
            json = false;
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
            for letter in short.chars() {
                if letter == 'j' {
                    json = true;
                } else {
                    names.insert(letter.to_string());
                }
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
    Ok(Args {
        globs: globs.into_iter().collect(),
        json,
        migrate,
    })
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
