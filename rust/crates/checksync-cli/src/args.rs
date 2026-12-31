//! Reading checksync's command-line arguments.
//!
//! The rules here, odd corners included, are the ones checksync's command
//! line has always followed, so existing scripts and CI configurations keep
//! behaving the same way.

use std::collections::HashSet;
use std::fmt;
use std::fmt::Write as _;
use std::iter::Peekable;
use std::path::PathBuf;

use checksync_core::{ConfigSource, MigrationMode, Progress};
use indexmap::IndexSet;

use names::{Exclusive, Flag, OUTPUT_CACHE_NAMES, REMOVED_CACHE_NAMES, Text};

mod names;

/// What the message for unknown options ends with when they include one that
/// read a cache.
const REMOVED_CACHE_HINT: &str = "\n--use-cache, --from-cache and -f were removed in \
    checksync 12. A full run is fast enough without a cache.";

/// Why a command line can't be run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ArgsError {
    /// The command line has options that checksync doesn't recognize.
    Unknown {
        /// The options' names, without their dashes, each once, in the order given.
        names: Vec<String>,
    },
    /// Two options that can't be used together were given.
    Conflict {
        /// The name the message gives the first option, such as `outputCache`.
        option: &'static str,
        /// The name the message gives the option it can't be used with, such
        /// as `updateTags`.
        with: &'static str,
    },
    /// `--migrate` was given something other than `all` or `missing`.
    InvalidMigrate {
        /// Each invalid value, in the order given: a string as JSON, and
        /// `--no-migrate` as `false`.
        given: Vec<String>,
    },
    /// `--progress` was given something that isn't a name of [`Progress`].
    InvalidProgress {
        /// Each invalid value, as a JSON string, in the order given.
        given: Vec<String>,
    },
}

impl fmt::Display for ArgsError {
    /// Writes the message checksync shows for the problem.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown { names } => {
                let noun = if names.len() == 1 {
                    "argument"
                } else {
                    "arguments"
                };
                let removed = names
                    .iter()
                    .any(|name| REMOVED_CACHE_NAMES.contains(&name.as_str()));
                let hint = if removed { REMOVED_CACHE_HINT } else { "" };
                write!(f, "Unknown {noun}: {}{hint}", names.join(", "))
            }
            Self::Conflict { option, with } => {
                write!(f, "Arguments {option} and {with} are mutually exclusive")
            }
            Self::InvalidMigrate { given } => write!(
                f,
                "Invalid values:\n  Argument: migrate, Given: {}, \
                 Choices: \"all\", \"missing\"",
                given.join(", ")
            ),
            Self::InvalidProgress { given } => write!(
                f,
                "Invalid values:\n  Argument: progress, Given: {}, Choices: {}",
                given.join(", "),
                Progress::NAMES.map(json_string).join(", ")
            ),
        }
    }
}

impl std::error::Error for ArgsError {}

impl Args {
    /// Sets a boolean option.
    fn set(&mut self, flag: Flag, value: bool) {
        match flag {
            Flag::Json => self.json = Some(value),
            Flag::UpdateTags => self.update_tags = Some(value),
            Flag::DryRun => self.dry_run = Some(value),
            Flag::Help => self.help = value,
            Flag::Version => self.version = value,
            Flag::AllowEmptyTags => self.allow_empty_tags = Some(value),
            Flag::Verbose => self.verbose = value,
            Flag::PrintConfig => self.print_config = value,
        }
    }

    /// Sets a string option, or with `None`, leaves it unset, except
    /// that `--config` then uses no configuration file.
    fn set_text(&mut self, text: Text, value: Option<String>) {
        match text {
            Text::Comments => self.comments = value,
            Text::RootMarker => self.root_marker = value,
            Text::Ignore => self.ignore = value,
            Text::IgnoreFiles => self.ignore_files = value,
            Text::Cwd => self.cwd = value,
            Text::Root => self.root = value,
            Text::Config => {
                self.config = value.map_or(ConfigSource::Skip, |path| {
                    ConfigSource::File(PathBuf::from(path))
                });
            }
        }
    }

    /// Sets a string option as `--no-` before its name asks.
    ///
    /// `--no-ignore-files` uses no ignore files, `--no-config` uses no
    /// configuration file, and the others are left unset.
    fn negate_text(&mut self, text: Text) {
        let value = (text == Text::IgnoreFiles).then(String::new);
        self.set_text(text, value);
    }
}

/// What a command line asks checksync to do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a separate option, set on or off by its own name"
)]
pub(crate) struct Args {
    /// The globs of the files to check, each once, in the order first given.
    pub(crate) globs: Vec<String>,
    /// Whether to write the problems found as JSON, as `--json` or `-j` asks,
    /// or `None` when neither is given.
    pub(crate) json: Option<bool>,
    /// Whether to fix the tags of files whose problems can all be fixed, as
    /// `--update-tags` or `-u` asks, or `None` when neither is given.
    pub(crate) update_tags: Option<bool>,
    /// Whether to only report the fixes that would be made, as `--dry-run`
    /// or `-n` asks, or `None` when neither is given.
    pub(crate) dry_run: Option<bool>,
    /// Whether to write the help text instead of checking, as `--help`, `-h`
    /// or `-?` asks.
    pub(crate) help: bool,
    /// Whether to write the version instead of checking, as `--version` asks.
    pub(crate) version: bool,
    /// Whether a tagged block may have no content, as `--allow-empty-tags`
    /// or `-a` asks, or `None` when neither is given.
    pub(crate) allow_empty_tags: Option<bool>,
    /// Whether to write verbose messages, as `--verbose` asks.
    pub(crate) verbose: bool,
    /// Whether to write the resolved settings as a configuration file
    /// instead of checking, as `--print-config` asks.
    pub(crate) print_config: bool,
    /// The space-separated strings that can start a tag's line, as
    /// `--comments` or `-c` gives them.
    pub(crate) comments: Option<String>,
    /// The name of the file that marks the root folder, as `--root-marker`
    /// or `-m` gives it.
    pub(crate) root_marker: Option<String>,
    /// The semicolon-separated globs of files to leave out, as `--ignore` or
    /// `-i` gives them.
    pub(crate) ignore: Option<String>,
    /// The semicolon-separated paths and globs of ignore files, as
    /// `--ignore-files` gives them, which is empty for `--no-ignore-files`.
    pub(crate) ignore_files: Option<String>,
    /// The file to write the marker cache to, as `--output-cache` or `-o`
    /// asks, which is empty when the option has no value.
    pub(crate) output_cache: Option<String>,
    /// The tags to migrate, as `--migrate` asks.
    ///
    /// A migration needs the mappings that a configuration file gives, so
    /// without them, it changes nothing.
    pub(crate) migrate: Option<MigrationMode>,
    /// What to show while the run is working, as `--progress` or
    /// `--no-progress` asks.
    pub(crate) progress: Option<Progress>,
    /// Where the configuration file comes from, as `--config` or
    /// `--no-config` asks.
    pub(crate) config: ConfigSource,
    /// The folder to work in, as `--cwd` gives it.
    pub(crate) cwd: Option<String>,
    /// The root folder of sync-tag paths, as `--root` gives it.
    pub(crate) root: Option<String>,
}

/// Returns what a command line asks for.
///
/// `args` are the arguments after the program's own path. Every argument that
/// doesn't start with `-` is a glob, as is every argument after `--` and a
/// lone `-`. The options recognized are the booleans `--json` (`-j`),
/// `--update-tags` (`-u`), `--dry-run` (`-n`), `--help` (`-h` or `-?`),
/// `--version`, `--allow-empty-tags` (`-a`), `--verbose` and `--print-config`,
/// and the strings `--comments` (`-c`), `--root-marker` (`-m`), `--ignore`
/// (`-i`), `--ignore-files`, `--config`, `--cwd`, `--root`, `--output-cache`
/// (`-o`), `--migrate` and `--progress`. A boolean option takes `true` or
/// `false`: after `=`, or as the next argument, and `--no-` before its name turns it off. Dashed
/// names also have their camel case alias, such as `--updateTags`, and a letter
/// works as a long name, such as `--u`. A group of letters, such as `-un`,
/// works like this: only the last letter takes the next argument as its value,
/// as in `-un false`, and a letter followed by `=`, a number or a symbol takes
/// the rest of the group, as in `-un=false` or `-u5`. A letter followed by a
/// dot, as in `-u.x`, turns its option on. A negative number, such as `-5`, is
/// a glob. A string option's value is either after `=` or the next argument,
/// unless that's an option rather than a negative number, and is empty
/// otherwise.
///
/// `--no-output-cache` writes the cache to the default path. When
/// `--output-cache` is given more than once, the last path is used, and
/// `-o.x` uses `.x` as the path. Likewise, `-c.x`, `-m.x` and `-i.x` use
/// `.x` as their value.
///
/// When `--comments`, `--root-marker`, `--ignore`, `--ignore-files`,
/// `--config`, `--cwd` or `--root` is given more than once, the last value is
/// used.
/// `--no-ignore-files` uses no ignore files, `--no-config` uses no
/// configuration file, and `--no-` before the others' names leaves the
/// option unset, so the configuration file or the default decides. When
/// `--migrate` or `--progress` is given more than once with valid values, the
/// last one is used. `--no-progress` is `--progress=none`.
///
/// # Errors
///
/// Returns [`ArgsError::Unknown`] naming every other option given, or else
/// [`ArgsError::InvalidMigrate`] naming every value of `--migrate` that
/// isn't `all` or `missing`, with `--no-migrate` as the value `false`, or
/// else [`ArgsError::InvalidProgress`] naming every value of `--progress`
/// that [`Progress::named`] doesn't know, or
/// else [`ArgsError::Conflict`] when `--output-cache` is given with
/// `--update-tags`, `--dry-run`, `--help` or `--version`, or `--migrate`
/// with `--help` or `--version`, on or off. Of `--output-cache` and
/// `--migrate`, the one given first is named, and of the options it
/// conflicts with, the first in that order.
/// It also returns [`ArgsError::Conflict`] when `--root` and
/// `--root-marker` are both given, and neither is empty.
pub(crate) fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, ArgsError> {
    let mut parsed = Args::default();
    let mut globs = IndexSet::new();
    let mut given = Given::default();
    let mut migrate = None;
    let mut invalid_migrate = Vec::new();
    let mut invalid_progress = Vec::new();
    let mut args = args.into_iter().peekable();
    while let Some(arg) = args.next() {
        if arg == "--" {
            globs.extend(args.by_ref());
        } else if let Some((flag, value)) = long_flag(&arg) {
            parsed.set(flag, flag_value(value, &mut args));
            given.flags.insert(flag);
        } else if let Some(flag) = arg.strip_prefix("--no-").and_then(Flag::named) {
            parsed.set(flag, false);
            given.flags.insert(flag);
        } else if let Some((text, value)) = long_text(&arg) {
            parsed.set_text(text, Some(string_value(value, &mut args)));
        } else if let Some(text) = arg.strip_prefix("--no-").and_then(Text::named) {
            parsed.negate_text(text);
        } else if let Some(value) = long_output_cache(&arg, &mut args) {
            parsed.output_cache = Some(value);
            given.exclusive.insert(Exclusive::OutputCache);
        } else if arg == "--migrate" || arg.starts_with("--migrate=") {
            let value = string_value(arg.split_once('=').map(|(_, value)| value), &mut args);
            match value.as_str() {
                "all" => migrate = Some(MigrationMode::All),
                "missing" => migrate = Some(MigrationMode::Missing),
                _ => invalid_migrate.push(json_string(&value)),
            }
            given.exclusive.insert(Exclusive::Migrate);
        } else if arg
            .strip_prefix("--no-")
            .is_some_and(|name| OUTPUT_CACHE_NAMES.contains(&name))
        {
            // Negated, it still writes the cache, to the default path.
            parsed.output_cache = Some(String::new());
            given.exclusive.insert(Exclusive::OutputCache);
        } else if arg == "--no-migrate" {
            invalid_migrate.push("false".to_owned());
        } else if let Some(("progress", value)) = split_long(&arg) {
            let value = string_value(value, &mut args);
            match Progress::named(&value) {
                Some(progress) => parsed.progress = Some(progress),
                None => invalid_progress.push(json_string(&value)),
            }
        } else if arg == "--no-progress" {
            parsed.progress = Some(Progress::None);
        } else if let Some(long) = arg.strip_prefix("--") {
            let name = long.split_once('=').map_or(long, |(name, _)| name);
            given.names.insert(name.to_owned());
            if name.contains('-') {
                given.names.insert(camel_case(name));
            }
        } else if let Some(flag) = dotted_flag(&arg) {
            parsed.set(flag, true);
            given.flags.insert(flag);
        } else if let Some(group) = arg
            .strip_prefix('-')
            .filter(|group| !group.is_empty() && !is_negative_number(&arg))
        {
            short_group(group, &mut args, &mut parsed, &mut given);
        } else {
            globs.insert(arg);
        }
    }
    if !given.names.is_empty() {
        return Err(ArgsError::Unknown {
            names: given.names.into_iter().collect(),
        });
    }
    if !invalid_migrate.is_empty() {
        return Err(ArgsError::InvalidMigrate {
            given: invalid_migrate,
        });
    }
    if !invalid_progress.is_empty() {
        return Err(ArgsError::InvalidProgress {
            given: invalid_progress,
        });
    }
    if let Some((option, with)) = given.exclusive.iter().find_map(|&option| {
        option
            .conflicts()
            .iter()
            .find(|(flag, _)| given.flags.contains(flag))
            .map(|&(_, with)| (option.name(), with))
    }) {
        return Err(ArgsError::Conflict { option, with });
    }
    // An empty root folder or marker isn't given.
    let given = |value: &Option<String>| value.as_deref().is_some_and(|value| !value.is_empty());
    if given(&parsed.root) && given(&parsed.root_marker) {
        return Err(ArgsError::Conflict {
            option: "root",
            with: "rootMarker",
        });
    }
    parsed.globs = globs.into_iter().collect();
    parsed.migrate = migrate;
    Ok(parsed)
}

/// Returns the boolean option whose letter starts a dotted argument, such
/// as `-u.x` or `-u.x=false`, which turns that option on.
fn dotted_flag(arg: &str) -> Option<Flag> {
    let mut chars = arg.strip_prefix('-')?.chars();
    let letter = chars.next()?;
    let path = chars.as_str().strip_prefix('.')?;
    if path.is_empty() || is_negative_number(arg) {
        return None;
    }
    Flag::lettered(letter)
}

/// Reads a group of letters, such as `un` from `-un`.
///
/// Each letter but the last is on, or empty for `-o`, unless what follows
/// it is its value: `=` and the rest, `-` alone, a number after a letter, or
/// the rest after any character other than a letter, digit or `_`. A letter
/// that takes a value ends the group. The last letter takes its value from
/// the next argument, unless it's `-`. Letters that aren't options, `=`
/// among them, are recorded in `given`, as are the options it gives.
fn short_group(
    group: &str,
    args: &mut Peekable<impl Iterator<Item = String>>,
    parsed: &mut Args,
    given: &mut Given,
) {
    let mut set = |letter: char, value: LetterValue<'_>| {
        if letter == 'o' {
            given.exclusive.insert(Exclusive::OutputCache);
            parsed.output_cache = Some(letter_text(value, args));
        } else if let Some(text) = Text::lettered(letter) {
            parsed.set_text(text, Some(letter_text(value, args)));
        } else if let Some(flag) = Flag::lettered(letter) {
            let value = match value {
                LetterValue::Default => true,
                LetterValue::Rest(value) => value == "true",
                LetterValue::Next => flag_value(None, args),
            };
            parsed.set(flag, value);
            given.flags.insert(flag);
        } else {
            given.names.insert(letter.to_string());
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

/// What a command line gives besides the values of its options.
#[derive(Default)]
struct Given {
    /// The names of unknown options, each once, in the order first given.
    names: IndexSet<String>,
    /// The boolean options given, on or off.
    flags: HashSet<Flag>,
    /// The options with conflicts given, in the order first given.
    exclusive: IndexSet<Exclusive>,
}

/// Returns the value of a string option's letter, which is empty by default.
fn letter_text(
    value: LetterValue<'_>,
    args: &mut Peekable<impl Iterator<Item = String>>,
) -> String {
    match value {
        LetterValue::Default => String::new(),
        LetterValue::Rest(value) => value.to_owned(),
        LetterValue::Next => args
            .next_if(|next| !is_short_option(next) || is_negative_number(next))
            .unwrap_or_default(),
    }
}

/// Where a letter in a group gets its value.
#[derive(Clone, Copy)]
enum LetterValue<'a> {
    /// Nowhere: a boolean option is on, and `-o` is empty.
    Default,
    /// From the rest of the group.
    Rest(&'a str),
    /// From the next argument, if it can be a value.
    Next,
}

/// Returns whether an argument can't be the value of the last letter of a
/// group, because it's a dash or two and then a character other than a dash.
fn is_short_option(arg: &str) -> bool {
    let starts_name =
        |rest: Option<&str>| rest.is_some_and(|rest| !rest.is_empty() && !rest.starts_with('-'));
    starts_name(arg.strip_prefix('-')) || starts_name(arg.strip_prefix("--"))
}

/// Returns whether the text after a letter is a number, such as `5`, `-1.5`
/// or `1e3`, which is then the letter's value.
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

/// Returns the value of a boolean option.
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

/// Returns the value of a string option.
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

/// Returns the value of `--output-cache` when a long argument names it, as
/// [`string_value`] takes it.
fn long_output_cache(
    arg: &str,
    args: &mut Peekable<impl Iterator<Item = String>>,
) -> Option<String> {
    let (name, value) = split_long(arg)?;
    OUTPUT_CACHE_NAMES
        .contains(&name)
        .then(|| string_value(value, args))
}

/// Returns the string option a long argument names, and its value after `=`, if it has one.
fn long_text(arg: &str) -> Option<(Text, Option<&str>)> {
    let (name, value) = split_long(arg)?;
    Text::named(name).map(|text| (text, value))
}

/// Returns the boolean option a long argument names, and its value after `=`, if it has one.
fn long_flag(arg: &str) -> Option<(Flag, Option<&str>)> {
    let (name, value) = split_long(arg)?;
    Flag::named(name).map(|flag| (flag, value))
}

/// Returns the name of a long option, and its value after `=`, if it has one.
fn split_long(arg: &str) -> Option<(&str, Option<&str>)> {
    let long = arg.strip_prefix("--")?;
    Some(match long.split_once('=') {
        Some((name, value)) => (name, Some(value)),
        None => (long, None),
    })
}

/// Returns whether an argument is a negative number,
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

/// Returns `value` as a JSON string, escaping only what JSON requires.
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

/// Returns a dashed option name in camel case, the alias every dashed name has.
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
