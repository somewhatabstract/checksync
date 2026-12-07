use super::{UnknownArgsError, parse_args};

/// Parses `args` as given after the program's path.
fn parse(args: &[&str]) -> Result<Vec<String>, UnknownArgsError> {
    parse_args(args.iter().map(|&arg| arg.to_owned()))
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
    let result = parse(&args);

    // Assert
    assert_eq!(result, Ok(vec!["b/**".to_owned(), "a.js".to_owned()]));
}

#[test]
fn gives_a_repeated_glob_once() {
    // Arrange
    let args = ["a.js", "b.js", "a.js"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(result, Ok(vec!["a.js".to_owned(), "b.js".to_owned()]));
}

#[test]
fn gives_no_globs_for_no_arguments() {
    // Arrange
    let args = [];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(result, Ok(Vec::new()));
}

#[test]
fn takes_a_lone_dash_as_a_glob() {
    // Arrange
    let args = ["-"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(result, Ok(vec!["-".to_owned()]));
}

#[test]
fn takes_everything_after_a_double_dash_as_globs() {
    // Arrange
    let args = ["a.js", "--", "--json", "-u"];

    // Act
    let result = parse(&args);

    // Assert
    assert_eq!(
        result,
        Ok(vec![
            "a.js".to_owned(),
            "--json".to_owned(),
            "-u".to_owned()
        ])
    );
}

#[test]
fn names_one_unknown_option() {
    // Arrange
    let args = ["--json", "a.js"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown argument: json");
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
    let args = ["--cwd=sub"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown argument: cwd");
}

#[test]
fn names_each_letter_of_short_options() {
    // Arrange
    let args = ["-uv"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown arguments: u, v");
}

#[test]
fn names_every_unknown_option_in_order() {
    // Arrange
    let args = ["--json", "a.js", "-u"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown arguments: json, u");
}

#[test]
fn names_a_repeated_option_once() {
    // Arrange
    let args = ["--foo", "--foo=1", "-uu"];

    // Act
    let result = message(&args);

    // Assert
    assert_eq!(result, "Unknown arguments: foo, u");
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
