use std::path::PathBuf;

use checksync_core::{ConfigSource, MigrationMode};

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

#[test]
fn updates_tags_for_each_name_of_the_option() {
    for arg in ["--update-tags", "--updateTags", "-u"] {
        // Arrange
        let args = [arg, "a.js"];

        // Act
        let result = parse(&args);

        // Assert
        assert_eq!(
            result.map(|args| args.update_tags.unwrap_or_default()),
            Ok(true),
            "{arg}"
        );
    }
}

#[test]
fn does_a_dry_run_for_each_name_of_the_option() {
    for arg in ["--dry-run", "--dryRun", "-n"] {
        // Arrange
        let args = [arg, "a.js"];

        // Act
        let result = parse(&args);

        // Assert
        assert_eq!(
            result.map(|args| args.dry_run.unwrap_or_default()),
            Ok(true),
            "{arg}"
        );
    }
}

#[test]
fn takes_the_values_of_boolean_options() {
    for (args, expected) in [
        (&["--update-tags=false"][..], false),
        (&["--update-tags", "false"][..], false),
        (&["-u", "--no-update-tags"][..], false),
        (&["-u", "--no-updateTags"][..], false),
        (&["--update-tags=true"][..], true),
    ] {
        // Act
        let result = parse(args);

        // Assert
        assert_eq!(
            result.map(|args| args.update_tags.unwrap_or_default()),
            Ok(expected),
            "{args:?}"
        );
    }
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

#[test]
fn takes_only_true_as_an_inline_value_of_a_boolean_option() {
    for (arg, expected) in [
        ("--update-tags=true", true),
        ("--update-tags=1", false),
        ("--update-tags=", false),
        ("--json=yes", false),
    ] {
        // Act
        let result = parse(&[arg]);

        // Assert
        assert_eq!(
            result
                .map(|args| args.update_tags.unwrap_or_default() || args.json.unwrap_or_default()),
            Ok(expected),
            "{arg}"
        );
    }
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

#[test]
fn takes_an_inline_value_for_a_short_boolean_option() {
    for (arg, expected) in [("-u=false", false), ("-u=true", true), ("-nu=false", false)] {
        // Act
        let result = parse(&[arg]);

        // Assert
        assert_eq!(
            result.map(|args| args.update_tags.unwrap_or_default()),
            Ok(expected),
            "{arg}"
        );
    }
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
    for (args, expected) in [(&["--u"][..], true), (&["-u", "--no-u"][..], false)] {
        // Act
        let result = parse(args);

        // Assert
        assert_eq!(
            result.map(|args| args.update_tags.unwrap_or_default()),
            Ok(expected),
            "{args:?}"
        );
    }
}

#[test]
fn gives_a_letter_the_rest_of_the_group_as_its_value() {
    for (arg, expected) in [
        ("-u5", false),
        ("-u-", false),
        ("-u-x", false),
        ("-u-5", false),
        ("-u1e3", false),
        ("-uu5", false),
        ("-u=5=6", false),
        ("-nu=true", true),
        ("-un5", true),
    ] {
        // Act
        let result = parse(&[arg]);

        // Assert
        assert_eq!(
            result.map(|args| args.update_tags.unwrap_or_default()),
            Ok(expected),
            "{arg}"
        );
    }
}

#[test]
fn names_the_unknown_letters_of_a_group() {
    for (arg, expected) in [
        ("-u=", "Unknown argument: ="),
        ("-=", "Unknown argument: ="),
        ("-=xz", "Unknown arguments: =, x, z"),
        ("-u1.5x", "Unknown argument: 1"),
        ("-1e3", "Unknown arguments: 1, e"),
    ] {
        // Act
        let result = message(&[arg]);

        // Assert
        assert_eq!(result, expected, "{arg}");
    }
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

#[test]
fn spots_numbers_after_a_letter() {
    for (text, expected) in [
        ("5", true),
        ("-15", true),
        ("1.", true),
        ("1.5", true),
        ("1e3", true),
        ("1.5e-3", true),
        ("", false),
        ("-", false),
        (".5", false),
        ("1x", false),
        ("1.5x", false),
        ("1e", false),
        ("1e-", false),
        ("1e3x", false),
    ] {
        // Act
        let result = is_number(text);

        // Assert
        assert_eq!(result, expected, "{text:?}");
    }
}

#[test]
fn spots_negative_numbers() {
    for (arg, expected) in [
        ("-5", true),
        ("-1.5", true),
        ("-.5", true),
        ("5", false),
        ("-", false),
        ("-.", false),
        ("-1.", false),
        ("-1e3", false),
        ("-x", false),
        ("-1.5.5", false),
    ] {
        // Act
        let result = is_negative_number(arg);

        // Assert
        assert_eq!(result, expected, "{arg:?}");
    }
}

#[test]
fn turns_on_an_option_whose_letter_starts_a_dotted_argument() {
    for arg in ["-u.x", "-u.5", "-u.x=false"] {
        // Act
        let result = parse(&[arg]);

        // Assert
        assert_eq!(
            result.map(|args| args.update_tags.unwrap_or_default()),
            Ok(true),
            "{arg}"
        );
    }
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

#[test]
fn takes_the_cache_path_for_each_name_of_the_option() {
    for args in [
        &["--output-cache", "c.json"][..],
        &["--outputCache=c.json"][..],
        &["--o", "c.json"][..],
        &["-o", "c.json"][..],
        &["-o=c.json"][..],
        &["-jo", "c.json"][..],
    ] {
        // Act
        let result = parse(args);

        // Assert
        assert_eq!(
            result.map(|args| args.output_cache),
            Ok(Some("c.json".to_owned())),
            "{args:?}"
        );
    }
}

#[test]
fn gives_the_cache_path_no_value_when_an_option_or_nothing_follows() {
    for args in [&["-o", "--json"][..], &["--output-cache"][..], &["-oj"][..]] {
        // Act
        let result = parse(args);

        // Assert
        assert_eq!(
            result.map(|args| args.output_cache),
            Ok(Some(String::new())),
            "{args:?}"
        );
    }
}

#[test]
fn refuses_the_cache_path_with_a_tag_update() {
    for (args, with) in [
        (&["-o", "c.json", "-u"][..], "updateTags"),
        (&["-u", "--output-cache=c.json"][..], "updateTags"),
        (&["-o", "c.json", "-n", "-u"][..], "updateTags"),
        (&["-o", "c.json", "-n"][..], "dryRun"),
        (&["-o", "c.json", "--no-update-tags"][..], "updateTags"),
        (&["-o", "c.json", "--dry-run=false"][..], "dryRun"),
    ] {
        // Act
        let result = message(args);

        // Assert
        assert_eq!(
            result,
            format!("Arguments outputCache and {with} are mutually exclusive"),
            "{args:?}"
        );
    }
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

#[test]
fn writes_the_cache_to_the_default_path_for_the_negated_option() {
    for arg in ["--no-output-cache", "--no-outputCache", "--no-o"] {
        // Act
        let result = parse(&[arg, "a.js"]);

        // Assert
        assert_eq!(
            result.map(|args| (args.output_cache, args.globs)),
            Ok((Some(String::new()), vec!["a.js".to_owned()])),
            "{arg}"
        );
    }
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

#[test]
fn takes_the_cache_path_after_a_letter() {
    for (args, expected) in [
        (&["-o", "-"][..], "-"),
        (&["-o", "--", "a.js"][..], "--"),
        (&["-o", "---x"][..], "---x"),
        (&["-o", "-5"][..], "-5"),
        (&["-o5"][..], "5"),
        (&["-o-"][..], "-"),
    ] {
        // Act
        let result = parse(args);

        // Assert
        assert_eq!(
            result.map(|args| args.output_cache),
            Ok(Some(expected.to_owned())),
            "{args:?}"
        );
    }
}

#[test]
fn refuses_the_cache_path_with_a_tag_update_in_the_same_group() {
    for (arg, with) in [
        ("-uo", "updateTags"),
        ("-ou", "updateTags"),
        ("-no", "dryRun"),
    ] {
        // Act
        let result = message(&[arg, "c.json"]);

        // Assert
        assert_eq!(
            result,
            format!("Arguments outputCache and {with} are mutually exclusive"),
            "{arg}"
        );
    }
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

#[test]
fn writes_help_for_each_name_of_the_option() {
    for args in [
        &["--help"][..],
        &["-h"][..],
        &["-?"][..],
        &["--h"][..],
        &["--?"][..],
        &["-j?"][..],
    ] {
        // Act
        let result = parse(args).map(|args| args.help);

        // Assert
        assert_eq!(result, Ok(true), "{args:?}");
    }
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

#[test]
fn refuses_the_cache_path_with_help_or_the_version() {
    for (args, with) in [
        (&["-o", "c.json", "--help"][..], "help"),
        (&["-?", "--output-cache"][..], "help"),
        (&["-o", "c.json", "--no-version"][..], "version"),
        (&["-o", "c.json", "--version", "--help"][..], "help"),
    ] {
        // Act
        let result = message(args);

        // Assert
        assert_eq!(
            result,
            format!("Arguments outputCache and {with} are mutually exclusive"),
            "{args:?}"
        );
    }
}

#[test]
fn refuses_a_migration_with_help_or_the_version() {
    for (args, with) in [
        (&["--migrate", "all", "-h"][..], "help"),
        (&["--version", "--migrate=missing"][..], "version"),
    ] {
        // Act
        let result = message(args);

        // Assert
        assert_eq!(
            result,
            format!("Arguments migrate and {with} are mutually exclusive"),
            "{args:?}"
        );
    }
}

#[test]
fn names_the_first_given_of_the_options_with_conflicts() {
    for (args, option) in [
        (
            &["--migrate", "all", "-o", "c.json", "--help"][..],
            "migrate",
        ),
        (
            &["-o", "c.json", "--migrate", "all", "--help"][..],
            "outputCache",
        ),
        (
            &["--no-output-cache", "--migrate", "all", "-h"][..],
            "outputCache",
        ),
    ] {
        // Act
        let result = message(args);

        // Assert
        assert_eq!(
            result,
            format!("Arguments {option} and help are mutually exclusive"),
            "{args:?}"
        );
    }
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

#[test]
fn takes_the_comments_for_each_name_of_the_option() {
    for args in [
        &["--comments", "# //"][..],
        &["--comments=# //"][..],
        &["--c", "# //"][..],
        &["-c", "# //"][..],
        &["-c=# //"][..],
    ] {
        // Act
        let result = parse(args).map(|args| args.comments);

        // Assert
        assert_eq!(result, Ok(Some("# //".to_owned())), "{args:?}");
    }
}

#[test]
fn takes_the_root_marker_for_each_name_of_the_option() {
    for args in [
        &["--root-marker", ".git"][..],
        &["--rootMarker=.git"][..],
        &["--m", ".git"][..],
        &["-m", ".git"][..],
        &["-m.git"][..],
    ] {
        // Act
        let result = parse(args).map(|args| args.root_marker);

        // Assert
        assert_eq!(result, Ok(Some(".git".to_owned())), "{args:?}");
    }
}

#[test]
fn gives_a_string_option_no_value_when_an_option_or_nothing_follows() {
    for args in [
        &["-c"][..],
        &["-c", "-u"][..],
        &["--comments", "-u"][..],
        &["-cu"][..],
    ] {
        // Act
        let result = parse(args).map(|args| args.comments);

        // Assert
        assert_eq!(result, Ok(Some(String::new())), "{args:?}");
    }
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

#[test]
fn allows_empty_tags_for_each_name_of_the_option() {
    for args in [
        &["--allow-empty-tags"][..],
        &["--allowEmptyTags"][..],
        &["-a"][..],
        &["-ju", "-a"][..],
    ] {
        // Act
        let result = parse(args).map(|args| args.allow_empty_tags.unwrap_or_default());

        // Assert
        assert_eq!(result, Ok(true), "{args:?}");
    }
}

#[test]
fn writes_verbose_messages_for_the_long_option() {
    // Act
    let result = parse(&["--verbose"]).map(|args| args.verbose);

    // Assert
    assert_eq!(result, Ok(true));
}

#[test]
fn prints_the_settings_for_each_name_of_the_option() {
    for args in [&["--print-config"][..], &["--printConfig"][..]] {
        // Act
        let result = parse(args).map(|args| args.print_config);

        // Assert
        assert_eq!(result, Ok(true), "{args:?}");
    }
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

#[test]
fn takes_the_ignore_globs_for_each_name_of_the_option() {
    for args in [
        &["--ignore", "a/**;b"][..],
        &["--ignore=a/**;b"][..],
        &["--i", "a/**;b"][..],
        &["-i", "a/**;b"][..],
        &["-i=a/**;b"][..],
    ] {
        // Act
        let result = parse(args).map(|args| args.ignore);

        // Assert
        assert_eq!(result, Ok(Some("a/**;b".to_owned())), "{args:?}");
    }
}

#[test]
fn takes_the_ignore_files_for_each_name_of_the_option() {
    for args in [&["--ignore-files", "a;b"][..], &["--ignoreFiles=a;b"][..]] {
        // Act
        let result = parse(args).map(|args| args.ignore_files);

        // Assert
        assert_eq!(result, Ok(Some("a;b".to_owned())), "{args:?}");
    }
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

#[test]
fn uses_the_configuration_file_given() {
    for args in [&["--config", "rc.json"][..], &["--config=rc.json"]] {
        // Act
        let result = parse(args).map(|args| args.config);

        // Assert
        assert_eq!(
            result,
            Ok(ConfigSource::File(PathBuf::from("rc.json"))),
            "{args:?}"
        );
    }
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
