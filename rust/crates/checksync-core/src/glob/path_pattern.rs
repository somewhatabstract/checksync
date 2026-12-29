//! Turning relative file-system paths into glob patterns that match them literally.

/// The characters that always get a `\` before them.
#[cfg(not(windows))]
const ALWAYS_ESCAPED: &[char] = &['(', ')', '*', '?', '[', ']', '{', '|', '}'];

/// The characters that always get a `\` before them.
///
/// Windows paths use `\` to separate folders, so `*`, `?` and `|`, which can't
/// appear in Windows file names, are left alone, and so is `\`.
#[cfg(windows)]
const ALWAYS_ESCAPED: &[char] = &['(', ')', '[', ']', '{', '}'];

/// The characters that a `\` before them already escapes.
///
/// A `\` before anything else is a literal `\`, so it gets a `\` of its own.
#[cfg(not(windows))]
const ESCAPABLE: &[char] = &['!', '(', ')', '*', '+', '?', '@', '[', ']', '{', '|', '}'];

/// The characters that a `\` before them already escapes.
///
/// A `\` before anything else separates folders, so it becomes `/`.
#[cfg(windows)]
const ESCAPABLE: &[char] = &['!', '(', ')', '+', '@', '[', ']', '{', '}'];

/// The prefixes of verbatim and device paths, each with the form it takes in a pattern.
#[cfg(windows)]
const WINDOWS_PREFIXES: &[(&str, &str)] = &[(r"\\?\", "//?/"), (r"\\.\", "//./")];

/// Turns a relative file-system path into a glob pattern that matches it literally.
///
/// Characters with a special meaning in a glob get a `\` before them: `(`, `)`,
/// `[`, `]`, `{` and `}`, a `!` that starts the path, and a `!`, `+` or `@` just
/// before a `(`. Outside Windows, `*`, `?` and `|` get one too, and so does a `\`
/// that doesn't come before one of those characters or `!`, `+` or `@`. A
/// character that already has a `\` before it keeps that one `\` rather than
/// getting a second, so `a\*b` stays `a\*b` while `a*b` becomes `a\*b`. Everything
/// else is copied unchanged.
///
/// On Windows, a `\\?\` or `\\.\` prefix of the result then becomes `//?/` or
/// `//./`, and every other `\` becomes `/` unless one of `!`, `(`, `)`, `+`, `@`,
/// `[`, `]`, `{` or `}` comes right after it, because that `\` is an escape. So
/// `C:\work\Program Files (x86)` becomes `C:/work/Program Files \(x86\)`.
///
/// Appending `/**` to the result gives a pattern that matches everything below
/// the folder `path`.
#[must_use]
pub(crate) fn path_to_pattern(path: &str) -> String {
    let chars: Vec<char> = path.chars().collect();
    let mut pattern = String::with_capacity(path.len());
    let mut index = 0;
    while let Some(&current) = chars.get(index) {
        if current == '\\' && needs_escape(&chars, index + 1) {
            // The `\` already escapes the next character, so both are kept as
            // they are.
            pattern.push(current);
            pattern.push(chars[index + 1]);
            index += 2;
        } else {
            if needs_escape(&chars, index) {
                pattern.push('\\');
            }
            pattern.push(current);
            index += 1;
        }
    }
    #[cfg(windows)]
    let pattern = separators_to_slashes(&pattern);
    pattern
}

/// Turns the folder separators in an escaped Windows path into `/`.
///
/// A `\\?\` or `\\.\` prefix becomes `//?/` or `//./`, and every other `\`
/// becomes `/` unless it escapes the character after it.
#[cfg(windows)]
fn separators_to_slashes(escaped: &str) -> String {
    let mut result = String::with_capacity(escaped.len());
    let mut rest = escaped;
    if let Some((prefix, replacement)) = WINDOWS_PREFIXES
        .iter()
        .find(|(prefix, _)| escaped.starts_with(prefix))
    {
        result.push_str(replacement);
        rest = &escaped[prefix.len()..];
    }
    let mut chars = rest.chars().peekable();
    while let Some(current) = chars.next() {
        let escapes_next = chars.peek().is_some_and(|next| ESCAPABLE.contains(next));
        if current == '\\' && !escapes_next {
            result.push('/');
        } else {
            result.push(current);
        }
    }
    result
}

/// Checks whether the character at `index` in a path needs a `\` before it.
///
/// Returns `false` when `index` is past the end of the path.
fn needs_escape(chars: &[char], index: usize) -> bool {
    let Some(&current) = chars.get(index) else {
        return false;
    };
    let next = chars.get(index + 1).copied();
    ALWAYS_ESCAPED.contains(&current)
        || (current == '!' && index == 0)
        || (matches!(current, '!' | '+' | '@') && next == Some('('))
        || is_literal_backslash(current, next)
}

/// Checks whether a character is a `\` that escapes nothing after it.
#[cfg(not(windows))]
fn is_literal_backslash(current: char, next: Option<char>) -> bool {
    current == '\\' && !next.is_some_and(|next| ESCAPABLE.contains(&next))
}

/// Checks whether a character is a `\` that escapes nothing after it.
///
/// On Windows a `\` separates folders, so it never counts as one.
#[cfg(windows)]
fn is_literal_backslash(_current: char, _next: Option<char>) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::path_to_pattern;

    #[test]
    fn copies_a_path_without_special_characters() {
        // Arrange
        let path = "src/some-folder/file.name_1";

        // Act
        let result = path_to_pattern(path);

        // Assert
        assert_eq!(result, "src/some-folder/file.name_1");
    }

    #[test]
    fn keeps_an_empty_path_empty() {
        // Arrange
        let path = "";

        // Act
        let result = path_to_pattern(path);

        // Assert
        assert_eq!(result, "");
    }

    #[test]
    fn keeps_an_exclamation_mark_after_the_start() {
        // Arrange
        let path = "a!b";

        // Act
        let result = path_to_pattern(path);

        // Assert
        assert_eq!(result, "a!b");
    }

    #[test]
    fn keeps_plus_and_at_signs_not_before_a_parenthesis() {
        // Arrange
        let path = "a+b@c";

        // Act
        let result = path_to_pattern(path);

        // Assert
        assert_eq!(result, "a+b@c");
    }

    #[test]
    fn keeps_non_ascii_characters() {
        // Arrange
        let path = "dossier/été/日本";

        // Act
        let result = path_to_pattern(path);

        // Assert
        assert_eq!(result, "dossier/été/日本");
    }

    #[cfg(not(windows))]
    mod not_windows {
        use super::super::super::TEST_UNICODE_OPTIONS;
        use super::super::super::test_support::matches;
        use super::path_to_pattern;

        #[test]
        fn escapes_brackets_and_parentheses() {
            // Arrange
            let path = "a(b)c[d]e{f}g";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, r"a\(b\)c\[d\]e\{f\}g");
        }

        #[test]
        fn escapes_a_leading_exclamation_mark() {
            // Arrange
            let path = "!a";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, r"\!a");
        }

        #[test]
        fn escapes_extglob_markers_before_a_parenthesis() {
            // Arrange
            let path = "a!(b)+(c)@(d)";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, r"a\!\(b\)\+\(c\)\@\(d\)");
        }

        #[test]
        fn escapes_wildcards_and_bars() {
            // Arrange
            let path = "a*b?c|d";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, r"a\*b\?c\|d");
        }

        #[test]
        fn keeps_a_single_backslash_before_an_already_escaped_character() {
            // Arrange
            let path = r"a\*b\(c\[d";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, r"a\*b\(c\[d");
        }

        #[test]
        fn keeps_a_backslash_before_a_plus_sign() {
            // Arrange
            let path = r"a\+b";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, r"a\+b");
        }

        #[test]
        fn escapes_a_backslash_before_an_ordinary_character() {
            // Arrange
            let path = r"a\b";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, r"a\\b");
        }

        #[test]
        fn escapes_a_trailing_backslash() {
            // Arrange
            let path = r"a\";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, r"a\\");
        }

        #[test]
        fn keeps_a_pair_of_backslashes_before_an_ordinary_character() {
            // Arrange
            let path = r"a\\b";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, r"a\\b");
        }

        #[test]
        fn matches_a_file_below_a_folder_with_special_characters() {
            // Arrange
            let pattern = format!("{}/**", path_to_pattern(r"!a(b)[c]{d,e}*?|+(f)\g"));

            // Act
            let result = matches(
                pattern.as_bytes(),
                br"!a(b)[c]{d,e}*?|+(f)\g/sub/file.txt",
                TEST_UNICODE_OPTIONS,
            );

            // Assert
            assert!(result);
        }

        #[test]
        fn does_not_match_a_file_below_a_folder_the_wildcards_would_match() {
            // Arrange
            let pattern = format!("{}/**", path_to_pattern("a*[bc]?"));

            // Act
            let result = matches(pattern.as_bytes(), b"axyzbq/file.txt", TEST_UNICODE_OPTIONS);

            // Assert
            assert!(!result);
        }
    }

    #[cfg(windows)]
    mod windows {
        use super::path_to_pattern;

        #[test]
        fn turns_backslashes_into_slashes() {
            // Arrange
            let path = r"a\b\c";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, "a/b/c");
        }

        #[test]
        fn turns_a_backslash_between_two_names_into_a_slash() {
            // Arrange
            let path = r"a\b";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, "a/b");
        }

        #[test]
        fn keeps_wildcards_and_bars() {
            // Arrange
            let path = "a*b?c|d";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, "a*b?c|d");
        }

        #[test]
        fn escapes_parentheses() {
            // Arrange
            let path = "a(b)";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, r"a\(b\)");
        }

        #[test]
        fn escapes_brackets_and_braces() {
            // Arrange
            let path = "a[b]c{d}";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, r"a\[b\]c\{d\}");
        }

        #[test]
        fn escapes_a_leading_exclamation_mark_and_extglob_markers() {
            // Arrange
            let path = "!a+(b)";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, r"\!a\+\(b\)");
        }

        #[test]
        fn escapes_only_special_characters_in_a_path_with_separators() {
            // Arrange
            let path = r"C:\work\Program Files (x86)\p";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, r"C:/work/Program Files \(x86\)/p");
        }

        #[test]
        fn keeps_a_single_backslash_before_an_already_escaped_character() {
            // Arrange
            let path = r"a\(b";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, r"a\(b");
        }

        #[test]
        fn turns_a_separator_before_an_escaping_backslash_into_a_slash() {
            // Arrange
            let path = r"a\\(b";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, r"a/\(b");
        }

        #[test]
        fn turns_a_verbatim_prefix_into_slashes() {
            // Arrange
            let path = r"\\?\C:\x";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, "//?/C:/x");
        }

        #[test]
        fn turns_a_device_prefix_into_slashes() {
            // Arrange
            let path = r"\\.\pipe\x";

            // Act
            let result = path_to_pattern(path);

            // Assert
            assert_eq!(result, "//./pipe/x");
        }
    }
}
