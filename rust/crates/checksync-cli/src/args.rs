//! Reading checksync's command-line arguments.

use std::collections::HashSet;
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
    /// `--output-cache` was given with an option it can't be used with.
    Conflict {
        /// The yargs name of the option it can't be used with, such as `updateTags`.
        with: &'static str,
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
            Self::Conflict { with } => {
                write!(f, "Arguments outputCache and {with} are mutually exclusive")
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
    /// The file to write the marker cache to, as `--output-cache` or `-o`
    /// asks, which is empty when the option has no value.
    pub(crate) output_cache: Option<String>,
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
/// `--json` (`-j`), `--update-tags` (`-u`) and `--dry-run` (`-n`), and the
/// strings `--output-cache` (`-o`) and `--migrate`. A boolean option takes
/// `true` or `false` as yargs takes it: after `=`, or as the next argument,
/// and `--no-` before its name turns it off. Dashed names also have their camel case alias, such as
/// `--updateTags`, and a letter works as a long name, such as `--u`. A
/// group of letters, such as `-un`, is read as yargs reads it: only the last
/// letter takes the next argument as its value, as in `-un false`, and a
/// letter followed by `=`, a number or a symbol takes the rest of the group,
/// as in `-un=false` or `-u5`. A letter followed by a dot, as in `-u.x`,
/// turns its option on, as yargs makes it an object, which the JavaScript
/// takes as on. A negative number, such as `-5`, is a glob.
/// A string option's value is either after `=` or the next argument, unless
/// that's an option rather than a negative number, and is empty otherwise.
///
/// `--no-output-cache` writes the cache to the default path, as the
/// JavaScript does with yargs' `false`. When `--output-cache` is given more
/// than once, the last path is used; yargs passes the JavaScript all of
/// them, which it can't use as a path. `-o.x` uses `.x` as the path, where
/// yargs makes an object of it.
///
/// When `--migrate` is given more than once with valid values, the last one
/// is used. yargs passes the JavaScript all of them, which it can't use as a
/// mode; that only matters once configuration files give mappings.
///
/// # Errors
///
/// Returns [`ArgsError::Unknown`] naming every other option given, or else
/// [`ArgsError::InvalidMigrate`] naming every value of `--migrate` that
/// isn't `all` or `missing`, with `--no-migrate` as the value `false`, or
/// else [`ArgsError::Conflict`] when `--output-cache` is given with
/// `--update-tags` or `--dry-run`, on or off, naming `--update-tags` when
/// both are, as yargs checks them in that order.
pub(crate) fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, ArgsError> {
    let mut parsed = Args::default();
    let mut globs = IndexSet::new();
    let mut names = IndexSet::new();
    let mut migrate = None;
    let mut invalid_migrate = Vec::new();
    // Every boolean option given, on or off.
    let mut flags_given = HashSet::new();
    let mut args = args.into_iter().peekable();
    while let Some(arg) = args.next() {
        if arg == "--" {
            globs.extend(args.by_ref());
        } else if let Some((flag, value)) = long_flag(&arg) {
            parsed.set(flag, flag_value(value, &mut args));
            flags_given.insert(flag);
        } else if let Some(flag) = arg.strip_prefix("--no-").and_then(Flag::named) {
            parsed.set(flag, false);
            flags_given.insert(flag);
        } else if let Some(value) = long_output_cache(&arg, &mut args) {
            parsed.output_cache = Some(value);
        } else if arg == "--migrate" || arg.starts_with("--migrate=") {
            let given = string_value(arg.split_once('=').map(|(_, value)| value), &mut args);
            match given.as_str() {
                "all" => migrate = Some(Migrate::All),
                "missing" => migrate = Some(Migrate::Missing),
                _ => invalid_migrate.push(json_string(&given)),
            }
        } else if arg
            .strip_prefix("--no-")
            .is_some_and(|name| OUTPUT_CACHE_NAMES.contains(&name))
        {
            // yargs makes it `false`, which the JavaScript takes as no path.
            parsed.output_cache = Some(String::new());
        } else if arg == "--no-migrate" {
            invalid_migrate.push("false".to_owned());
        } else if let Some(long) = arg.strip_prefix("--") {
            let name = long.split_once('=').map_or(long, |(name, _)| name);
            names.insert(name.to_owned());
            if name.contains('-') {
                names.insert(camel_case(name));
            }
        } else if let Some(flag) = dotted_flag(&arg) {
            // yargs makes the option an object, which the JavaScript takes as on.
            parsed.set(flag, true);
            flags_given.insert(flag);
        } else if let Some(group) = arg
            .strip_prefix('-')
            .filter(|group| !group.is_empty() && !is_negative_number(&arg))
        {
            short_group(group, &mut args, &mut parsed, &mut names, &mut flags_given);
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
    // yargs checks `--output-cache`'s conflicts in the order it declares them.
    if parsed.output_cache.is_some()
        && let Some(with) = [(Flag::UpdateTags, "updateTags"), (Flag::DryRun, "dryRun")]
            .into_iter()
            .find_map(|(flag, name)| flags_given.contains(&flag).then_some(name))
    {
        return Err(ArgsError::Conflict { with });
    }
    parsed.globs = globs.into_iter().collect();
    parsed.migrate = migrate;
    Ok(parsed)
}

/// Returns the boolean option whose letter starts a dotted argument, such
/// as `-u.x` or `-u.x=false`, which yargs reads as a path into an object.
fn dotted_flag(arg: &str) -> Option<Flag> {
    let mut chars = arg.strip_prefix('-')?.chars();
    let letter = chars.next()?;
    let path = chars.as_str().strip_prefix('.')?;
    if path.is_empty() || is_negative_number(arg) {
        return None;
    }
    Flag::lettered(letter)
}

/// Reads a group of letters, such as `un` from `-un`, as yargs reads it.
///
/// Each letter but the last is on, or empty for `-o`, unless what follows
/// it is its value: `=` and the rest, `-` alone, a number after a letter, or
/// the rest after any character other than a letter, digit or `_`. A letter
/// that takes a value ends the group. The last letter takes its value from
/// the next argument, unless it's `-`. Letters that aren't options, `=`
/// among them, go in `names`, and boolean options in `flags_given`.
fn short_group(
    group: &str,
    args: &mut Peekable<impl Iterator<Item = String>>,
    parsed: &mut Args,
    names: &mut IndexSet<String>,
    flags_given: &mut HashSet<Flag>,
) {
    let mut set = |letter: char, value: LetterValue<'_>| {
        if letter == 'o' {
            parsed.output_cache = Some(match value {
                LetterValue::Default => String::new(),
                LetterValue::Rest(value) => value.to_owned(),
                LetterValue::Next => args
                    .next_if(|next| !is_short_option(next) || is_negative_number(next))
                    .unwrap_or_default(),
            });
        } else if let Some(flag) = Flag::lettered(letter) {
            let value = match value {
                LetterValue::Default => true,
                LetterValue::Rest(value) => value == "true",
                LetterValue::Next => flag_value(None, args),
            };
            parsed.set(flag, value);
            flags_given.insert(flag);
        } else {
            names.insert(letter.to_string());
        }
    };
    let letters: Vec<char> = group.chars().collect();
    // An empty group reads as a lone `-` after the letters, which sets nothing.
    let (&last, init) = letters.split_last().unwrap_or((&'-', &[]));
    for (index, &letter) in init.iter().enumerate() {
        let following = init.get(index + 1).copied();
        let rest: String = letters[index + 1..].iter().collect();
        if following == Some('=') {
            let value: String = letters[index + 2..].iter().collect();
            set(letter, LetterValue::Rest(&value));
            return;
        }
        if rest == "-" {
            set(letter, LetterValue::Rest(&rest));
            continue;
        }
        let takes_rest = (letter.is_ascii_alphabetic() && is_number(&rest))
            || following.is_some_and(|c| !c.is_ascii_alphanumeric() && c != '_');
        if takes_rest {
            set(letter, LetterValue::Rest(&rest));
            return;
        }
        set(letter, LetterValue::Default);
    }
    if last != '-' {
        set(last, LetterValue::Next);
    }
}

/// Where a letter in a group gets its value.
enum LetterValue<'a> {
    /// Nowhere: a boolean option is on, and `-o` is empty.
    Default,
    /// From the rest of the group.
    Rest(&'a str),
    /// From the next argument, if it can be a value.
    Next,
}

/// Returns whether an argument is an option that yargs won't take as the
/// value of the last letter of a group: a dash or two and then a character
/// other than a dash.
fn is_short_option(arg: &str) -> bool {
    let starts_name =
        |rest: Option<&str>| rest.is_some_and(|rest| !rest.is_empty() && !rest.starts_with('-'));
    starts_name(arg.strip_prefix('-')) || starts_name(arg.strip_prefix("--"))
}

/// Returns whether text is a number as yargs spots one after a letter,
/// such as `5`, `-1.5` or `1e3`.
fn is_number(text: &str) -> bool {
    let digits =
        |text: &str| text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let text = text.strip_prefix('-').unwrap_or(text);
    let whole = digits(text);
    if whole == 0 {
        return false;
    }
    let mut rest = &text[whole..];
    if let Some(fraction) = rest.strip_prefix('.') {
        rest = &fraction[digits(fraction)..];
    }
    if let Some(exponent) = rest.strip_prefix('e') {
        let exponent = exponent.strip_prefix('-').unwrap_or(exponent);
        let count = digits(exponent);
        return count > 0 && count == exponent.len();
    }
    rest.is_empty()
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

/// Returns the value of a string option, as yargs takes it.
///
/// `inline` is the value after `=`, if there is one. Without one, the next
/// argument is the value, unless it's an option rather than a negative
/// number, and otherwise the value is empty.
fn string_value(inline: Option<&str>, args: &mut Peekable<impl Iterator<Item = String>>) -> String {
    match inline {
        Some(value) => value.to_owned(),
        None => args
            .next_if(|next| !next.starts_with('-') || is_negative_number(next))
            .unwrap_or_default(),
    }
}

/// The long names of `--output-cache`.
const OUTPUT_CACHE_NAMES: [&str; 3] = ["output-cache", "outputCache", "o"];

/// Returns the value of `--output-cache` when a long argument names it, as
/// [`string_value`] takes it.
fn long_output_cache(
    arg: &str,
    args: &mut Peekable<impl Iterator<Item = String>>,
) -> Option<String> {
    let long = arg.strip_prefix("--")?;
    let (name, value) = match long.split_once('=') {
        Some((name, value)) => (name, Some(value)),
        None => (long, None),
    };
    OUTPUT_CACHE_NAMES
        .contains(&name)
        .then(|| string_value(value, args))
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

/// Returns whether an argument is a negative number as yargs spots one,
/// such as `-5`, `-1.5` or `-.5`, which it doesn't take as an option.
fn is_negative_number(arg: &str) -> bool {
    let is_digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    arg.strip_prefix('-')
        .is_some_and(|number| match number.split_once('.') {
            Some((whole, fraction)) => {
                (whole.is_empty() || is_digits(whole)) && is_digits(fraction)
            }
            None => is_digits(number),
        })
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
