//! Reading checksync's command-line arguments.

use std::fmt;

use indexmap::IndexSet;

/// The options on a command line that checksync doesn't recognize.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UnknownArgsError {
    /// The options' names, without their dashes, each once, as yargs lists them.
    names: Vec<String>,
}

impl fmt::Display for UnknownArgsError {
    /// Writes the message the JavaScript's argument parser, yargs, gives.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let noun = if self.names.len() == 1 {
            "argument"
        } else {
            "arguments"
        };
        write!(f, "Unknown {noun}: {}", self.names.join(", "))
    }
}

impl std::error::Error for UnknownArgsError {}

/// What a command line asks checksync to do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Args {
    /// The globs of the files to check, each once, in the order first given.
    pub(crate) globs: Vec<String>,
    /// Whether to write the problems found as JSON, as `--json` or `-j` asks.
    pub(crate) json: bool,
}

/// Returns what a command line asks for.
///
/// `args` are the arguments after the program's own path. Every argument
/// that doesn't start with `-` is a glob, as is every argument after `--`
/// and a lone `-`. The only option recognized so far is `--json`, or `-j`,
/// which takes `true` or `false` as yargs takes a boolean: after `=`, or as
/// the next argument. `--no-json` turns it off.
///
/// # Errors
///
/// Returns an [`UnknownArgsError`] naming every other option given.
pub(crate) fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, UnknownArgsError> {
    let mut globs = IndexSet::new();
    let mut names = IndexSet::new();
    let mut json = false;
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
    if names.is_empty() {
        Ok(Args {
            globs: globs.into_iter().collect(),
            json,
        })
    } else {
        Err(UnknownArgsError {
            names: names.into_iter().collect(),
        })
    }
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
