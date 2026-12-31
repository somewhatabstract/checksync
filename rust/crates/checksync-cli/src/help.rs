//! The help text that `--help` writes.

use checksync_core::{Format, VERSION};

/// The help text, in Markdown: `#` starts a heading, backticks surround code,
/// and `{version}` stands for the running version.
const HELP: &str = r##"# checksync {version} ✅ 🔗

Checksync uses tags in your files to identify blocks that need to remain
synchronised. It works on any text file as long as it can find the tags.

## Tag Format

Each tagged block is identified by one or more sync-start tags and a single
sync-end tag.

The sync-start tags take the form:

    `<comment> sync-start:<marker_id> <?checksum> <target_file>`

The sync-end tags take the form:

    `<comment> sync-end:<marker_id>`

Each `marker_id` can have multiple `sync-start` tags, each with a different
target file, but there must be only one corresponding `sync-end` tag.

Where:

    `<comment>`       is one of the comment tokens provided by the `--comments`
                    argument

    `<marker_id>`     is the unique identifier for this marker

    `<checksum>`      is the expected checksum of the corresponding block in
                    the target file

    `<target_file>`   is the path from your package root to the target file
                    with a corresponding sync block with the same `marker_id`

## Usage

`checksync <arguments> <include_paths>`

Where:

    `<arguments>`        are the arguments you provide (see below).

    `<include_paths>`    are space-separated paths and glob patterns
                       for identifying files to check.
                       Defaults to all files below the current working
                       directory (or the `--cwd` folder). If a configuration
                       file is used and that folder is not inside the
                       configuration file's folder, defaults to all files
                       below the configuration file's folder instead. Note
                       that files and folders that start with a period are
                       not automatically parsed; they must be explicitly
                       included in the `<include_paths>` argument or
                       corresponding `includeGlobs` configuration value.

## Arguments

    `--allowEmptyTags,-a`
                       By default, empty tags are not allowed. Use this
                       to allow empty tags.

    `--comments,-c`      A string containing space-separated tokens that
                       indicate the start of lines where tags appear.
                       Defaults to `"// # {/*"`.

    `--config`           Path to a JSON file containing configuration options.
                       When not specified, checksync will look for a config
                       file; use `--no-config` to disable this search.

                       The search starts relative to the current working
                       directory, first by looking adjacent to a marker file
                       match, otherwise, by looking for a configuration file in
                       or above the current working directory. Filenames that
                       are considered:
                           `.checksyncrc`
                           `.checksyncrc.json`
                           `checksync.json`

                       If `--root` is given, that folder is searched first.

                       Paths within the config file are resolved relative to
                       the location of the config file.

    `--cwd`              The current working directory to use when searching
                       for a configuration file, and resolving relative paths
                       and globs.

                       The `--config` path takes precedence over this
                       argument. If there is no `--config` argument, this
                       location is used to find a config file. If a config file
                       is found, the working directory will then change to
                       the location of that file, otherwise this argument's
                       value is used when resolving the remainder of the given
                       arguments.

    `--dry-run,-n`       Ignored unless supplied with `--update-tags`.

    `--help,-h`          Outputs this help text.

    `--ignore,-i`        A string containing semi-colon-separated globs that
                       identify files that should not be checked.

    `--ignore-files`     A semi-colon-separated list of paths and globs that
                       identify .gitignore-format files defining patterns for
                       paths to be ignored. These will be combined with the
                       explicit `--ignore` globs.
                       Ignored if `--no-ignore-files` is present.
                       Defaults to `.gitignore`.

    `--json,-j`          Output errors and violations as JSON.

    `--no-config`        Prevents searching for a configuration file.
                       Ignored if `--config` is supplied.

    `--no-ignore-files`  When `true`, does not use any ignore file. This is
                       useful when the default value for `--ignore-files`
                       is not wanted.

    `--print-config`     Outputs the fully resolved configuration as JSON,
                       using the configuration file's keys, and exits
                       without checking any files. The output can be saved
                       as a configuration file.

    `--progress`         What to show while checksync is working:
                           `auto` shows a crab for as long as there is work
                                to do
                           `🦀`   shows a crab that takes its time
                           `none` shows nothing
                       Only shown in a terminal, and never with `--json` or in
                       GitHub Actions. Defaults to `auto`.

    `--root`             The root directory used to interpret and generate
                       target paths for sync-start tags. Relative to the
                       current working directory (or the `--cwd` folder).
                       When given, it is also the first place a
                       configuration file is looked for. Cannot be used
                       with `--root-marker`.

    `--root-marker,-m`   By default, the root directory (used to interpret
                       and generate target paths for sync-start tags)
                       for your project is determined by the nearest
                       ancestor directory to the processed files that
                       contains a `package.json` file. If you want to
                       use a different file or directory to identify your
                       root directory, specify that using this argument.
                       For example, `--root-marker .gitignore` would mean
                       the first ancestor directory containing a
                       `.gitignore` file.

    `--update-tags,-u`   Updates tags with incorrect target checksums. This
                       modifies files in place; run with `--dry-run` to see
                       what files will change without modifying them.

    `--verbose`          More details will be added to the output when this
                       option is provided. This is useful when determining if
                       provided glob patterns are applying as expected, for
                       example.

    `--version`          Outputs the version and exits.

## Configuration Format
A configuration file is a JSON file containing configuration options. All
of the values are optional (defaults apply per the corresponding CLI arguments).
Arguments supplied along with a configuration file will override the
configuration file.

`--root` and `--root-marker` each override both `root` and `rootMarker`.

    `allowEmptyTags`      Equivalent to using the `--allow-empty-tags` option.

    `autoFix`             Equivalent to using the `--update-tags` option.

    `dryRun`              Equivalent to using the `--dry-run` option.

    `comments`            Equivalent to using the `--comments` option,
                        except an array instead of space-separated string.

    `ignoreFiles`         Equivalent to using the `--ignore-files` option,
                        except an array instead of semi-colon-separated string.
                        An empty array is equivalent to `--no-ignore-files`.

    `excludeGlobs`        Equivalent to using the `--ignore` option, except
                        an array instead of semi-colon-separated string.

    `includeGlobs`        Equivalent to the `include_paths` passed at the
                        end of the command line.

    `progress`            Equivalent to using the `--progress` option.

    `rootMarker`          Equivalent to using the `--root-marker` option.

    `root`                Equivalent to using the `--root` option, except
                        relative to the configuration file. Cannot be used
                        with `rootMarker`.

Example:
    `{
        "autoFix": true,
        "dryRun": false,
        "comments": ["//", "#"],
        "ignoreFiles": [".gitignore"],
        "includeGlobs": ["**/*.js"],
        "excludeGlobs": ["**/node_modules/**"],
        "rootMarker": ".gitignore",
        "json": false,
        "allowEmptyTags": false
    }`
"##;

/// Returns the help text, with its headings and code styled by `format`.
///
/// A heading's `#` marks, and the backticks around code, are left out.
pub(crate) fn help_text(format: Format) -> String {
    let markdown = HELP.replace("{version}", VERSION);
    let headed: Vec<String> = markdown
        .split('\n')
        .map(|line| {
            if line.starts_with('#') {
                format.heading(line.trim_start_matches('#').trim_start())
            } else {
                line.to_owned()
            }
        })
        .collect();
    headed
        .join("\n")
        .split('`')
        .enumerate()
        .map(|(index, part)| {
            if index % 2 == 1 {
                format.code(part)
            } else {
                part.to_owned()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use checksync_core::{Format, VERSION};

    use super::help_text;

    #[test]
    fn starts_with_the_version() {
        // Act
        let text = help_text(Format::new(false));

        // Assert
        assert!(text.starts_with(&format!("checksync {VERSION} ✅ 🔗\n")));
    }

    #[test]
    fn leaves_out_the_heading_marks() {
        // Act
        let text = help_text(Format::new(false));

        // Assert
        assert!(text.contains("\nTag Format\n"));
    }

    #[test]
    fn leaves_out_the_backticks_around_code() {
        // Act
        let text = help_text(Format::new(false));

        // Assert
        assert!(text.contains("\n    --json,-j          Output errors"));
    }

    #[test]
    fn styles_headings() {
        // Arrange
        let format = Format::new(true);

        // Act
        let text = help_text(format);

        // Assert
        assert!(text.contains(&format!("\n{}\n", format.heading("Tag Format"))));
    }

    #[test]
    fn styles_code() {
        // Arrange
        let format = Format::new(true);

        // Act
        let text = help_text(format);

        // Assert
        assert!(text.contains(&format!("    {} ", format.code("--json,-j"))));
    }

    #[test]
    fn ends_with_a_line_break_after_the_example() {
        // Act
        let text = help_text(Format::new(false));

        // Assert
        assert!(text.ends_with("}\n"));
    }
}
