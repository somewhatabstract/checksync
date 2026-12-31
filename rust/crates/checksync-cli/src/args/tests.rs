use std::path::PathBuf;

use checksync_core::{ConfigSource, MigrationMode, Progress};
use rstest::rstest;

use super::{Args, ArgsError, is_negative_number, is_number, parse_args};

/// Parses `args` as given after the program's path.
fn parse(args: &[&str]) -> Result<Args, ArgsError> {
    parse_args(args.iter().map(|&arg| arg.to_owned()))
}

/// Returns the globs `args` give.
fn globs(args: &[&str]) -> Vec<String> {
    parse(args).unwrap().globs
}

/// Returns the message for the unknown options in `args`.
fn message(args: &[&str]) -> String {
    parse(args).unwrap_err().to_string()
}

#[test]
fn gives_the_globs_in_order() {
    // Arrange
    let args = ["b/**", "a.js"];

    // Act
    let result = globs(&args);

    // Assert
    assert_eq!(result, vec!["b/**".to_owned(), "a.js".to_owned()]);
}

#[test]
fn gives_a_repeated_glob_once() {
    // Arrange
    let args = ["a.js", "b.js", "a.js"];

    // Act
    let result = globs(&args);

    // Assert
    assert_eq!(result, vec!["a.js".to_owned(), "b.js".to_owned()]);
}

#[test]
fn gives_no_globs_for_no_arguments() {
    // Arrange
    let args = [];

    // Act
    let result = globs(&args);

    // Assert
    assert_eq!(result, Vec::<String>::new());
}

#[test]
fn takes_a_lone_dash_as_a_glob() {
    // Arrange
    let args = ["-"];

    // Act
    let result = globs(&args);

    // Assert
    assert_eq!(result, vec!["-".to_owned()]);
}

#[test]
fn takes_everything_after_a_double_dash_as_globs() {
    // Arrange
    let args = ["a.js", "--", "--json", "-u"];

    // Act
    let result = globs(&args);

    // Assert
    assert_eq!(
        result,
        vec!["a.js".to_owned(), "--json".to_owned(), "-u".to_owned()]
    );
}

#[test]
fn names_one_unknown_option() {
    // Arrange
    let args = ["--bogus", "a.js"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown argument: bogus");
}

#[test]
fn names_a_dashed_option_with_its_camel_case_alias() {
    // Arrange
    let args = ["--not-an-option", "a.js"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown arguments: not-an-option, notAnOption");
}

#[test]
fn names_an_option_without_its_value() {
    // Arrange
    let args = ["--bogus=sub"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown argument: bogus");
}

#[rstest]
#[case::use_cache(&["--use-cache"], "Unknown arguments: use-cache, useCache")]
#[case::use_cache_camel_case(&["--useCache=c.json"], "Unknown argument: useCache")]
#[case::from_cache(&["--from-cache"], "Unknown arguments: from-cache, fromCache")]
#[case::from_cache_camel_case(&["--fromCache"], "Unknown argument: fromCache")]
#[case::letter(&["-f", "c.json"], "Unknown argument: f")]
#[case::beside_another(&["--bogus", "-f"], "Unknown arguments: bogus, f")]
fn says_that_reading_a_cache_was_removed(#[case] args: &[&str], #[case] names: &str) {
    // Arrange
    let expected = format!(
        "{names}\n--use-cache, --from-cache and -f were removed in checksync 12. \
         A full run is fast enough without a cache."
    );

    // Act
    let result = message(args);

    // Assert
    assert_eq!(result, expected);
}

#[test]
fn names_each_letter_of_short_options() {
    // Arrange
    let args = ["-xv"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown arguments: x, v");
}

#[test]
fn names_every_unknown_option_in_order() {
    // Arrange
    let args = ["--bogus", "a.js", "-x"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown arguments: bogus, x");
}

#[test]
fn names_a_repeated_option_once() {
    // Arrange
    let args = ["--foo", "--foo=1", "-xx"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown arguments: foo, x");
}

#[test]
fn camel_cases_past_repeated_dashes() {
    // Arrange
    let args = ["--a--b-"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown arguments: a--b-, aB");
}

#[test]
fn checks_without_json_by_default() {
    // Arrange
    let args = ["a.js"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(result.map(|args| args.json.unwrap_or_default()), Ok(false));
}

#[test]
fn writes_json_for_the_long_option() {
    // Arrange
    let args = ["--json", "a.js"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result,
        Ok(Args {
            globs: vec!["a.js".to_owned()],
            json: Some(true),
            migrate: None,
            ..Args::default()
        })
    );
}

#[test]
fn writes_json_for_the_short_option() {
    // Arrange
    let args = ["-j"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(result.map(|args| args.json.unwrap_or_default()), Ok(true));
}

#[test]
fn names_the_other_letters_beside_the_short_json_option() {
    // Arrange
    let args = ["-jx"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown argument: x");
}

#[test]
fn migrates_nothing_by_default() {
    // Arrange
    let args = ["a.js"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(result.map(|args| args.migrate), Ok(None));
}

#[test]
fn migrates_all_tags_with_the_next_argument() {
    // Arrange
    let args = ["--migrate", "all", "a.js"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result,
        Ok(Args {
            globs: vec!["a.js".to_owned()],
            migrate: Some(MigrationMode::All),
            ..Args::default()
        })
    );
}

#[test]
fn migrates_missing_tags_with_a_value_after_an_equals_sign() {
    // Arrange
    let args = ["--migrate=missing"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result.map(|args| args.migrate),
        Ok(Some(MigrationMode::Missing))
    );
}

#[test]
fn uses_the_last_migrate_value() {
    // Arrange
    let args = ["--migrate=all", "--migrate", "missing"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result.map(|args| args.migrate),
        Ok(Some(MigrationMode::Missing))
    );
}

#[test]
fn names_an_invalid_migrate_value_and_the_choices() {
    // Arrange
    let args = ["--migrate", "bogus", "a.js"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(
        result,
        "Invalid values:\n  Argument: migrate, Given: \"bogus\", Choices: \"all\", \"missing\""
    );
}

#[test]
fn gives_migrate_no_value_when_an_option_follows() {
    // Arrange
    let args = ["--migrate", "--json"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result,
        Err(ArgsError::InvalidMigrate {
            given: vec!["\"\"".to_owned()]
        })
    );
}

#[test]
fn gives_migrate_no_value_at_the_end() {
    // Arrange
    let args = ["--migrate"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result,
        Err(ArgsError::InvalidMigrate {
            given: vec!["\"\"".to_owned()]
        })
    );
}

#[test]
fn names_every_invalid_migrate_value() {
    // Arrange
    let args = ["--migrate=one", "--migrate=all", "--migrate=two"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(
        result,
        "Invalid values:\n  Argument: migrate, Given: \"one\", \"two\", Choices: \"all\", \"missing\""
    );
}

#[test]
fn names_a_negated_migrate_as_false() {
    // Arrange
    let args = ["--no-migrate"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result,
        Err(ArgsError::InvalidMigrate {
            given: vec!["false".to_owned()]
        })
    );
}

#[test]
fn takes_a_negative_number_as_the_migrate_value() {
    // Arrange
    let args = ["--migrate", "-1.5"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result,
        Err(ArgsError::InvalidMigrate {
            given: vec!["\"-1.5\"".to_owned()]
        })
    );
}

#[test]
fn does_not_take_a_dash_and_digits_that_are_not_a_number_as_the_migrate_value() {
    // Arrange
    let args = ["--migrate", "-1x"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown arguments: 1, x");
}

#[test]
fn writes_an_invalid_migrate_value_as_a_json_string() {
    // Arrange
    let args = ["--migrate=\"\\\n\r\t\u{8}\u{c}\u{1}é"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result,
        Err(ArgsError::InvalidMigrate {
            given: vec!["\"\\\"\\\\\\n\\r\\t\\b\\f\\u0001é\"".to_owned()]
        })
    );
}

#[test]
fn reports_unknown_options_before_an_invalid_migrate_value() {
    // Arrange
    let args = ["--migrate=bogus", "-x"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown argument: x");
}

#[test]
fn writes_json_when_the_long_option_is_true() {
    // Arrange
    let args = ["--json=true"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(result.map(|args| args.json.unwrap_or_default()), Ok(true));
}

#[test]
fn checks_without_json_when_the_long_option_is_false() {
    // Arrange
    let args = ["--json=false"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(result.map(|args| args.json.unwrap_or_default()), Ok(false));
}

#[test]
fn takes_a_following_false_as_the_json_value() {
    // Arrange
    let args = ["--json", "false", "a.js"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result.map(|args| (args.globs, args.json.unwrap_or_default())),
        Ok((vec!["a.js".to_owned()], false))
    );
}

#[test]
fn takes_a_following_true_as_the_json_value() {
    // Arrange
    let args = ["--json", "true"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result.map(|args| (args.globs, args.json.unwrap_or_default())),
        Ok((Vec::new(), true))
    );
}

#[test]
fn checks_without_json_for_the_negated_option() {
    // Arrange
    let args = ["--json", "--no-json"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(result.map(|args| args.json.unwrap_or_default()), Ok(false));
}

#[test]
fn checks_without_updating_tags_by_default() {
    // Arrange
    let args = ["a.js"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result.map(|args| (
            args.update_tags.unwrap_or_default(),
            args.dry_run.unwrap_or_default()
        )),
        Ok((false, false))
    );
}

#[rstest]
#[case::kebab_case("--update-tags")]
#[case::camel_case("--updateTags")]
#[case::letter("-u")]
fn updates_tags_for_each_name_of_the_option(#[case] arg: &str) {
    // Arrange
    let args = [arg, "a.js"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result.map(|args| args.update_tags.unwrap_or_default()),
        Ok(true)
    );
}

#[rstest]
#[case::kebab_case("--dry-run")]
#[case::camel_case("--dryRun")]
#[case::letter("-n")]
fn does_a_dry_run_for_each_name_of_the_option(#[case] arg: &str) {
    // Arrange
    let args = [arg, "a.js"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result.map(|args| args.dry_run.unwrap_or_default()),
        Ok(true)
    );
}

#[rstest]
#[case::inline(&["--update-tags=false"])]
#[case::following(&["--update-tags", "false"])]
fn turns_off_a_boolean_option_given_false(#[case] args: &[&str]) {
    // Act
    let result = parse(args);

    // Assert
    assert_eq!(
        result.map(|args| args.update_tags.unwrap_or_default()),
        Ok(false)
    );
}

#[rstest]
#[case::kebab_case(&["-u", "--no-update-tags"])]
#[case::camel_case(&["-u", "--no-updateTags"])]
fn turns_off_an_option_negated_after_it_is_given(#[case] args: &[&str]) {
    // Act
    let result = parse(args);

    // Assert
    assert_eq!(
        result.map(|args| args.update_tags.unwrap_or_default()),
        Ok(false)
    );
}

#[test]
fn turns_on_a_boolean_option_given_true() {
    // Arrange
    let args = ["--update-tags=true"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result.map(|args| args.update_tags.unwrap_or_default()),
        Ok(true)
    );
}

#[test]
fn takes_combined_short_options() {
    // Arrange
    let args = ["-un"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result.map(|args| (
            args.update_tags.unwrap_or_default(),
            args.dry_run.unwrap_or_default()
        )),
        Ok((true, true))
    );
}

#[rstest]
#[case::number("--update-tags=1")]
#[case::empty("--update-tags=")]
#[case::word("--json=yes")]
fn turns_off_a_boolean_option_given_an_inline_value_other_than_true(#[case] arg: &str) {
    // Act
    let result = parse(&[arg]);

    // Assert
    assert_eq!(
        result.map(|args| args.update_tags.unwrap_or_default() || args.json.unwrap_or_default()),
        Ok(false)
    );
}

#[test]
fn takes_a_following_value_for_a_short_boolean_option() {
    // Arrange
    let args = ["-u", "false", "a.js"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result.map(|args| (args.update_tags.unwrap_or_default(), args.globs)),
        Ok((false, vec!["a.js".to_owned()]))
    );
}

#[test]
fn gives_a_following_value_to_the_last_of_a_group_of_letters() {
    // Arrange
    let args = ["-un", "false"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result.map(|args| (
            args.update_tags.unwrap_or_default(),
            args.dry_run.unwrap_or_default()
        )),
        Ok((true, false))
    );
}

#[rstest]
#[case::alone("-u=false")]
#[case::last_of_a_group("-nu=false")]
fn turns_off_a_short_boolean_option_given_false(#[case] arg: &str) {
    // Act
    let result = parse(&[arg]);

    // Assert
    assert_eq!(
        result.map(|args| args.update_tags.unwrap_or_default()),
        Ok(false)
    );
}

#[rstest]
#[case::alone("-u=true")]
#[case::last_of_a_group("-nu=true")]
fn turns_on_a_short_boolean_option_given_true(#[case] arg: &str) {
    // Act
    let result = parse(&[arg]);

    // Assert
    assert_eq!(
        result.map(|args| args.update_tags.unwrap_or_default()),
        Ok(true)
    );
}

#[test]
fn names_an_unknown_letter_with_an_inline_value() {
    // Arrange
    let args = ["-x=1"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown argument: x");
}

#[test]
fn takes_a_letter_as_a_long_name() {
    // Arrange
    let args = ["--u"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result.map(|args| args.update_tags.unwrap_or_default()),
        Ok(true)
    );
}

#[test]
fn takes_a_letter_as_a_negated_long_name() {
    // Arrange
    let args = ["-u", "--no-u"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result.map(|args| args.update_tags.unwrap_or_default()),
        Ok(false)
    );
}

#[rstest]
#[case::digit("-u5")]
#[case::dash("-u-")]
#[case::dash_and_letter("-u-x")]
#[case::negative_number("-u-5")]
#[case::exponent("-u1e3")]
#[case::digit_after_a_repeated_letter("-uu5")]
#[case::two_equals_signs("-u=5=6")]
fn gives_a_letter_the_rest_of_the_group_as_its_value(#[case] arg: &str) {
    // Act
    let result = parse(&[arg]);

    // Assert
    assert_eq!(
        result.map(|args| args.update_tags.unwrap_or_default()),
        Ok(false)
    );
}

#[test]
fn turns_on_a_letter_before_the_one_given_the_rest_of_the_group() {
    // Arrange
    let args = ["-un5"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result.map(|args| args.update_tags.unwrap_or_default()),
        Ok(true)
    );
}

#[rstest]
#[case::equals_sign_after_a_known_letter("-u=", "Unknown argument: =")]
#[case::equals_sign_alone("-=", "Unknown argument: =")]
#[case::equals_sign_first("-=xz", "Unknown arguments: =, x, z")]
#[case::digit_after_a_known_letter("-u1.5x", "Unknown argument: 1")]
#[case::digit_first("-1e3", "Unknown arguments: 1, e")]
fn names_the_unknown_letters_of_a_group(#[case] arg: &str, #[case] expected: &str) {
    // Act
    let result = message(&[arg]);

    // Assert
    assert_eq!(result, expected);
}

#[test]
fn takes_a_negative_number_as_a_glob() {
    // Arrange
    let args = ["-5", "-.5", "-1.5"];

    // Act
    let result = globs(&args);

    // Assert
    assert_eq!(result, vec!["-5", "-.5", "-1.5"]);
}

#[rstest]
#[case::integer("5")]
#[case::negative_integer("-15")]
#[case::trailing_dot("1.")]
#[case::decimal("1.5")]
#[case::exponent("1e3")]
#[case::negative_exponent("1.5e-3")]
fn spots_numbers_after_a_letter(#[case] text: &str) {
    // Act
    let result = is_number(text);

    // Assert
    assert!(result);
}

#[rstest]
#[case::empty("")]
#[case::dash_alone("-")]
#[case::leading_dot(".5")]
#[case::letter_after_an_integer("1x")]
#[case::letter_after_a_decimal("1.5x")]
#[case::exponent_without_digits("1e")]
#[case::negative_exponent_without_digits("1e-")]
#[case::letter_after_an_exponent("1e3x")]
fn rejects_other_text_after_a_letter(#[case] text: &str) {
    // Act
    let result = is_number(text);

    // Assert
    assert!(!result);
}

#[rstest]
#[case::integer("-5")]
#[case::decimal("-1.5")]
#[case::leading_dot("-.5")]
fn spots_negative_numbers(#[case] arg: &str) {
    // Act
    let result = is_negative_number(arg);

    // Assert
    assert!(result);
}

#[rstest]
#[case::positive("5")]
#[case::dash_alone("-")]
#[case::dash_and_dot("-.")]
#[case::trailing_dot("-1.")]
#[case::exponent("-1e3")]
#[case::letter("-x")]
#[case::two_dots("-1.5.5")]
fn rejects_arguments_that_are_not_negative_numbers(#[case] arg: &str) {
    // Act
    let result = is_negative_number(arg);

    // Assert
    assert!(!result);
}

#[rstest]
#[case::letter("-u.x")]
#[case::digit("-u.5")]
#[case::inline_value("-u.x=false")]
fn turns_on_an_option_whose_letter_starts_a_dotted_argument(#[case] arg: &str) {
    // Act
    let result = parse(&[arg]);

    // Assert
    assert_eq!(
        result.map(|args| args.update_tags.unwrap_or_default()),
        Ok(true)
    );
}

#[test]
fn names_the_letter_of_another_dotted_argument() {
    // Arrange
    let args = ["-z.b"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown argument: z");
}

#[test]
fn refuses_a_letter_and_a_dot_with_nothing_after() {
    // Arrange
    let args = ["-u."];

    // Act
    let result = parse(&args);

    // Assert
    assert!(result.is_err());
}

#[test]
fn writes_no_cache_by_default() {
    // Arrange
    let args = ["a.js"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(result.map(|args| args.output_cache), Ok(None));
}

#[rstest]
#[case::kebab_case(&["--output-cache", "c.json"])]
#[case::camel_case_inline(&["--outputCache=c.json"])]
#[case::letter_as_a_long_name(&["--o", "c.json"])]
#[case::letter(&["-o", "c.json"])]
#[case::letter_inline(&["-o=c.json"])]
#[case::last_of_a_group(&["-jo", "c.json"])]
fn takes_the_cache_path_for_each_name_of_the_option(#[case] args: &[&str]) {
    // Act
    let result = parse(args);

    // Assert
    assert_eq!(
        result.map(|args| args.output_cache),
        Ok(Some("c.json".to_owned()))
    );
}

#[rstest]
#[case::option_follows(&["-o", "--json"])]
#[case::nothing_follows(&["--output-cache"])]
#[case::letter_follows_in_the_group(&["-oj"])]
fn gives_the_cache_path_no_value_when_an_option_or_nothing_follows(#[case] args: &[&str]) {
    // Act
    let result = parse(args);

    // Assert
    assert_eq!(
        result.map(|args| args.output_cache),
        Ok(Some(String::new()))
    );
}

#[rstest]
#[case::update_after(&["-o", "c.json", "-u"], "updateTags")]
#[case::update_before(&["-u", "--output-cache=c.json"], "updateTags")]
#[case::dry_run_and_update(&["-o", "c.json", "-n", "-u"], "updateTags")]
#[case::dry_run(&["-o", "c.json", "-n"], "dryRun")]
#[case::negated_update(&["-o", "c.json", "--no-update-tags"], "updateTags")]
#[case::dry_run_given_false(&["-o", "c.json", "--dry-run=false"], "dryRun")]
fn refuses_the_cache_path_with_a_tag_update(#[case] args: &[&str], #[case] with: &str) {
    // Act
    let result = message(args);

    // Assert
    assert_eq!(
        result,
        format!("Arguments outputCache and {with} are mutually exclusive")
    );
}

#[test]
fn reports_unknown_options_before_a_conflict() {
    // Arrange
    let args = ["-o", "c.json", "--bogus", "-u"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown argument: bogus");
}

#[test]
fn reports_an_invalid_migrate_value_before_a_conflict() {
    // Arrange
    let args = ["-o", "c.json", "--migrate", "bogus", "-u"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result,
        Err(ArgsError::InvalidMigrate {
            given: vec!["\"bogus\"".to_owned()]
        })
    );
}

#[rstest]
#[case::kebab_case("--no-output-cache")]
#[case::camel_case("--no-outputCache")]
#[case::letter("--no-o")]
fn writes_the_cache_to_the_default_path_for_the_negated_option(#[case] arg: &str) {
    // Act
    let result = parse(&[arg, "a.js"]);

    // Assert
    assert_eq!(
        result.map(|args| (args.output_cache, args.globs)),
        Ok((Some(String::new()), vec!["a.js".to_owned()]))
    );
}

#[test]
fn refuses_the_negated_cache_path_with_a_tag_update() {
    // Arrange
    let args = ["--no-output-cache", "-u"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(
        result,
        "Arguments outputCache and updateTags are mutually exclusive"
    );
}

#[test]
fn allows_the_cache_path_with_json() {
    // Arrange
    let args = ["-o", "c.json", "-j"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result.map(|args| (args.output_cache, args.json.unwrap_or_default())),
        Ok((Some("c.json".to_owned()), true))
    );
}

#[rstest]
#[case::dash(&["-o", "-"], "-")]
#[case::two_dashes(&["-o", "--", "a.js"], "--")]
#[case::three_dashes(&["-o", "---x"], "---x")]
#[case::negative_number(&["-o", "-5"], "-5")]
#[case::digit_in_the_group(&["-o5"], "5")]
#[case::dash_in_the_group(&["-o-"], "-")]
fn takes_the_cache_path_after_a_letter(#[case] args: &[&str], #[case] expected: &str) {
    // Act
    let result = parse(args);

    // Assert
    assert_eq!(
        result.map(|args| args.output_cache),
        Ok(Some(expected.to_owned()))
    );
}

#[rstest]
#[case::update_first("-uo", "updateTags")]
#[case::update_last("-ou", "updateTags")]
#[case::dry_run("-no", "dryRun")]
fn refuses_the_cache_path_with_a_tag_update_in_the_same_group(
    #[case] arg: &str,
    #[case] with: &str,
) {
    // Act
    let result = message(&[arg, "c.json"]);

    // Assert
    assert_eq!(
        result,
        format!("Arguments outputCache and {with} are mutually exclusive")
    );
}

#[test]
fn refuses_the_cache_path_with_a_dotted_tag_update() {
    // Arrange
    let args = ["-o", "c.json", "-u.x"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(
        result,
        "Arguments outputCache and updateTags are mutually exclusive"
    );
}

#[test]
fn writes_neither_help_nor_the_version_by_default() {
    // Act
    let result = parse(&[]).map(|args| (args.help, args.version));

    // Assert
    assert_eq!(result, Ok((false, false)));
}

#[rstest]
#[case::long(&["--help"])]
#[case::letter(&["-h"])]
#[case::question_mark(&["-?"])]
#[case::letter_as_a_long_name(&["--h"])]
#[case::question_mark_as_a_long_name(&["--?"])]
#[case::last_of_a_group(&["-j?"])]
fn writes_help_for_each_name_of_the_option(#[case] args: &[&str]) {
    // Act
    let result = parse(args).map(|args| args.help);

    // Assert
    assert_eq!(result, Ok(true));
}

#[test]
fn writes_the_version_for_the_long_option() {
    // Act
    let result = parse(&["--version"]).map(|args| args.version);

    // Assert
    assert_eq!(result, Ok(true));
}

#[test]
fn names_a_v_as_unknown() {
    // Act
    let result = message(&["-v"]);

    // Assert
    assert_eq!(result, "Unknown argument: v");
}

#[rstest]
#[case::help(&["-o", "c.json", "--help"], "help")]
#[case::help_first(&["-?", "--output-cache"], "help")]
#[case::negated_version(&["-o", "c.json", "--no-version"], "version")]
#[case::version_and_help(&["-o", "c.json", "--version", "--help"], "help")]
fn refuses_the_cache_path_with_help_or_the_version(#[case] args: &[&str], #[case] with: &str) {
    // Act
    let result = message(args);

    // Assert
    assert_eq!(
        result,
        format!("Arguments outputCache and {with} are mutually exclusive")
    );
}

#[rstest]
#[case::help(&["--migrate", "all", "-h"], "help")]
#[case::version(&["--version", "--migrate=missing"], "version")]
fn refuses_a_migration_with_help_or_the_version(#[case] args: &[&str], #[case] with: &str) {
    // Act
    let result = message(args);

    // Assert
    assert_eq!(
        result,
        format!("Arguments migrate and {with} are mutually exclusive")
    );
}

#[rstest]
#[case::migration(&["--migrate", "all", "-o", "c.json", "--help"], "migrate")]
#[case::cache_path(&["-o", "c.json", "--migrate", "all", "--help"], "outputCache")]
#[case::negated_cache_path(&["--no-output-cache", "--migrate", "all", "-h"], "outputCache")]
fn names_the_first_given_of_the_options_with_conflicts(
    #[case] args: &[&str],
    #[case] option: &str,
) {
    // Act
    let result = message(args);

    // Assert
    assert_eq!(
        result,
        format!("Arguments {option} and help are mutually exclusive")
    );
}

#[test]
fn leaves_the_tag_options_to_their_defaults() {
    // Act
    let result = parse(&[]).map(|args| {
        (
            args.comments,
            args.root_marker,
            args.allow_empty_tags.unwrap_or_default(),
            args.verbose,
        )
    });

    // Assert
    assert_eq!(result, Ok((None, None, false, false)));
}

#[rstest]
#[case::long(&["--comments", "# //"])]
#[case::long_inline(&["--comments=# //"])]
#[case::letter_as_a_long_name(&["--c", "# //"])]
#[case::letter(&["-c", "# //"])]
#[case::letter_inline(&["-c=# //"])]
fn takes_the_comments_for_each_name_of_the_option(#[case] args: &[&str]) {
    // Act
    let result = parse(args).map(|args| args.comments);

    // Assert
    assert_eq!(result, Ok(Some("# //".to_owned())));
}

#[rstest]
#[case::kebab_case(&["--root-marker", ".git"])]
#[case::camel_case_inline(&["--rootMarker=.git"])]
#[case::letter_as_a_long_name(&["--m", ".git"])]
#[case::letter(&["-m", ".git"])]
#[case::letter_and_value_together(&["-m.git"])]
fn takes_the_root_marker_for_each_name_of_the_option(#[case] args: &[&str]) {
    // Act
    let result = parse(args).map(|args| args.root_marker);

    // Assert
    assert_eq!(result, Ok(Some(".git".to_owned())));
}

#[rstest]
#[case::nothing_follows(&["-c"])]
#[case::option_follows(&["-c", "-u"])]
#[case::option_follows_the_long_name(&["--comments", "-u"])]
#[case::letter_follows_in_the_group(&["-cu"])]
fn gives_a_string_option_no_value_when_an_option_or_nothing_follows(#[case] args: &[&str]) {
    // Act
    let result = parse(args).map(|args| args.comments);

    // Assert
    assert_eq!(result, Ok(Some(String::new())));
}

#[test]
fn uses_the_last_value_of_a_repeated_string_option() {
    // Act
    let result = parse(&["-m", "a", "--root-marker", "b"]).map(|args| args.root_marker);

    // Assert
    assert_eq!(result, Ok(Some("b".to_owned())));
}

#[test]
fn leaves_a_negated_string_option_to_its_default() {
    // Act
    let result = parse(&["-c", "--", "-m", "a", "--no-comments", "--no-root-marker"])
        .map(|args| (args.comments, args.root_marker));

    // Assert
    assert_eq!(result, Ok((None, None)));
}

#[rstest]
#[case::kebab_case(&["--allow-empty-tags"])]
#[case::camel_case(&["--allowEmptyTags"])]
#[case::letter(&["-a"])]
#[case::letter_after_a_group(&["-ju", "-a"])]
fn allows_empty_tags_for_each_name_of_the_option(#[case] args: &[&str]) {
    // Act
    let result = parse(args).map(|args| args.allow_empty_tags.unwrap_or_default());

    // Assert
    assert_eq!(result, Ok(true));
}

#[test]
fn writes_verbose_messages_for_the_long_option() {
    // Act
    let result = parse(&["--verbose"]).map(|args| args.verbose);

    // Assert
    assert_eq!(result, Ok(true));
}

#[rstest]
#[case::kebab_case("--print-config")]
#[case::camel_case("--printConfig")]
fn prints_the_settings_for_each_name_of_the_option(#[case] arg: &str) {
    // Act
    let result = parse(&[arg]).map(|args| args.print_config);

    // Assert
    assert_eq!(result, Ok(true));
}

#[test]
fn does_not_print_the_settings_by_default() {
    // Act
    let result = parse(&[]).map(|args| args.print_config);

    // Assert
    assert_eq!(result, Ok(false));
}

#[test]
fn leaves_the_ignore_options_to_their_defaults() {
    // Act
    let result = parse(&[]).map(|args| (args.ignore, args.ignore_files));

    // Assert
    assert_eq!(result, Ok((None, None)));
}

#[rstest]
#[case::long(&["--ignore", "a/**;b"])]
#[case::long_inline(&["--ignore=a/**;b"])]
#[case::letter_as_a_long_name(&["--i", "a/**;b"])]
#[case::letter(&["-i", "a/**;b"])]
#[case::letter_inline(&["-i=a/**;b"])]
fn takes_the_ignore_globs_for_each_name_of_the_option(#[case] args: &[&str]) {
    // Act
    let result = parse(args).map(|args| args.ignore);

    // Assert
    assert_eq!(result, Ok(Some("a/**;b".to_owned())));
}

#[rstest]
#[case::kebab_case(&["--ignore-files", "a;b"])]
#[case::camel_case_inline(&["--ignoreFiles=a;b"])]
fn takes_the_ignore_files_for_each_name_of_the_option(#[case] args: &[&str]) {
    // Act
    let result = parse(args).map(|args| args.ignore_files);

    // Assert
    assert_eq!(result, Ok(Some("a;b".to_owned())));
}

#[test]
fn uses_no_ignore_files_for_the_negated_option() {
    // Act
    let result = parse(&["--ignore-files", "a", "--no-ignore-files"]).map(|args| args.ignore_files);

    // Assert
    assert_eq!(result, Ok(Some(String::new())));
}

#[test]
fn leaves_the_negated_ignore_option_to_its_default() {
    // Act
    let result = parse(&["-i", "a", "--no-ignore"]).map(|args| args.ignore);

    // Assert
    assert_eq!(result, Ok(None));
}

#[test]
fn leaves_each_boolean_option_unset_when_not_given() {
    // Act
    let result = parse(&[]).map(|args| {
        (
            args.json,
            args.update_tags,
            args.dry_run,
            args.allow_empty_tags,
        )
    });

    // Assert
    assert_eq!(result, Ok((None, None, None, None)));
}

#[test]
fn turns_off_a_negated_boolean_option() {
    // Act
    let result = parse(&["--no-json"]).map(|args| args.json);

    // Assert
    assert_eq!(result, Ok(Some(false)));
}

#[test]
fn finds_the_configuration_file_by_default() {
    // Act
    let result = parse(&[]).map(|args| args.config);

    // Assert
    assert_eq!(result, Ok(ConfigSource::Find));
}

#[rstest]
#[case::following(&["--config", "rc.json"])]
#[case::inline(&["--config=rc.json"])]
fn uses_the_configuration_file_given(#[case] args: &[&str]) {
    // Act
    let result = parse(args).map(|args| args.config);

    // Assert
    assert_eq!(result, Ok(ConfigSource::File(PathBuf::from("rc.json"))));
}

#[test]
fn uses_an_empty_configuration_file_path_without_a_value() {
    // Act
    let result = parse(&["--config", "-j"]).map(|args| args.config);

    // Assert
    assert_eq!(result, Ok(ConfigSource::File(PathBuf::new())));
}

#[test]
fn skips_the_configuration_file_for_the_negated_option() {
    // Act
    let result = parse(&["--config", "rc.json", "--no-config"]).map(|args| args.config);

    // Assert
    assert_eq!(result, Ok(ConfigSource::Skip));
}

#[test]
fn uses_the_configuration_file_given_after_the_negated_option() {
    // Act
    let result = parse(&["--no-config", "--config", "rc.json"]).map(|args| args.config);

    // Assert
    assert_eq!(result, Ok(ConfigSource::File(PathBuf::from("rc.json"))));
}

#[test]
fn works_in_the_folder_given() {
    // Act
    let result = parse(&["--cwd", "sub"]).map(|args| args.cwd);

    // Assert
    assert_eq!(result, Ok(Some("sub".to_owned())));
}

#[test]
fn works_in_the_current_folder_for_the_negated_folder_option() {
    // Act
    let result = parse(&["--cwd", "sub", "--no-cwd"]).map(|args| args.cwd);

    // Assert
    assert_eq!(result, Ok(None));
}

#[test]
fn takes_the_root_folder_given() {
    // Act
    let result = parse(&["--root", "src"]).map(|args| args.root);

    // Assert
    assert_eq!(result, Ok(Some("src".to_owned())));
}

#[test]
fn refuses_a_root_folder_with_a_root_marker() {
    // Act
    let result = message(&["--root", "src", "-m", ".git"]);

    // Assert
    assert_eq!(
        result,
        "Arguments root and rootMarker are mutually exclusive"
    );
}

#[test]
fn allows_a_root_folder_with_a_negated_root_marker() {
    // Act
    let result = parse(&["--root", "src", "-m", ".git", "--no-root-marker"]).map(|args| args.root);

    // Assert
    assert_eq!(result, Ok(Some("src".to_owned())));
}

#[test]
fn allows_a_root_folder_with_an_empty_root_marker() {
    // Act
    let result = parse(&["--root", "src", "--root-marker="]).map(|args| args.root);

    // Assert
    assert_eq!(result, Ok(Some("src".to_owned())));
}

#[rstest]
#[case::with_the_next_argument(&["--progress", "🦀"], Progress::Crab)]
#[case::after_an_equals_sign(&["--progress=🦀"], Progress::Crab)]
#[case::in_letters(&["--progress=crab"], Progress::Crab)]
#[case::last(&["--progress=none", "--progress=auto"], Progress::Auto)]
#[case::negated(&["--no-progress"], Progress::None)]
fn shows_the_progress_given(#[case] args: &[&str], #[case] expected: Progress) {
    // Act
    let result = parse(args);

    // Assert
    assert_eq!(result.map(|args| args.progress), Ok(Some(expected)));
}

#[rstest]
#[case::one(&["--progress=bar"], r#""bar""#)]
#[case::several(&["--progress=bar", "--progress=none", "--progress", "x"], r#""bar", "x""#)]
#[case::missing(&["--progress"], r#""""#)]
fn names_each_invalid_progress_value_and_the_choices(#[case] args: &[&str], #[case] given: &str) {
    // Arrange
    let choices = r#""auto", "🦀", "none""#;

    // Act
    let result = message(args);

    // Assert
    assert_eq!(
        result,
        format!("Invalid values:\n  Argument: progress, Given: {given}, Choices: {choices}")
    );
}
