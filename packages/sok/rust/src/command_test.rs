use super::*;

fn arguments(args: &[&str]) -> Vec<String> {
    args.iter().map(|arg| arg.to_string()).collect()
}

fn usage_of<T>(result: Result<T, Error>) -> String {
    match result {
        Err(Error::Usage(message)) => message,
        Err(Error::Failed(message)) => panic!("failed with {message:?}, want a usage error"),
        Err(Error::Refused(code, message)) => {
            panic!("refused with {code} {message:?}, want a usage error")
        }
        Ok(_) => panic!("succeeded, want a usage error"),
    }
}

// The command word is the first positional argument; the value of a common option is no positional argument.
// contract: cli.command.command-word-skips-option-values
#[test]
fn the_command_word_skips_the_values_of_common_options() {
    let cases: [(&[&str], Option<&str>); 4] = [
        (
            &["--window", "main", "core.tab.open", "--path", "a"],
            Some("core.tab.open"),
        ),
        (&["--window=main", "core.tab.open"], Some("core.tab.open")),
        (&["--verbose", "core.tab.open"], Some("core.tab.open")),
        (&["--config-dir", "/tmp/x"], None),
    ];
    for (args, want) in cases {
        assert_eq!(command_word(&arguments(args)), want, "{args:?}");
    }
}

// The arguments of a command are its name, the common options and the parameter flags with the values that follow them.
// contract: cli.command.arguments-separate-options-and-flags
#[test]
fn the_arguments_of_a_command_separate_common_options_from_parameter_flags() {
    let parsed = match parse_command(&arguments(&[
        "core.tab.open",
        "--window",
        "main",
        "--path",
        "a.txt",
        "--pinned",
        "--surface=left",
    ])) {
        Ok(parsed) => parsed,
        Err(_) => panic!("the arguments are refused"),
    };
    assert_eq!(parsed.name, "core.tab.open");
    assert_eq!(
        parsed.common,
        HashMap::from([
            ("window".to_string(), "main".to_string()),
            ("surface".to_string(), "left".to_string()),
        ])
    );
    assert_eq!(parsed.flags, arguments(&["--path", "a.txt", "--pinned"]));
    let cases: [(&[&str], &str); 3] = [
        (&["core.tab.open", "extra"], "unexpected argument extra"),
        (
            &["core.tab.open", "--window", "a", "--window=b"],
            "--window is given twice",
        ),
        (&["core.tab.open", "--project"], "--project needs a value"),
    ];
    for (args, want) in cases {
        assert_eq!(usage_of(parse_command(&arguments(args))), want, "{args:?}");
    }
}

fn properties(text: &str) -> Map<String, Value> {
    serde_json::from_str(text).expect("properties")
}

// The parameter flags are converted to the types of the schema: a boolean flag without a value is true, null is null when the
// type list holds it, and an enum keeps the declared value.
// contract: cli.command.flags-take-the-schema-types
#[test]
fn the_parameter_flags_are_converted_to_the_types_of_the_schema() {
    let declared = properties(
        r#"{
            "path": {"type": "string"},
            "count": {"type": "integer"},
            "ratio": {"type": "number"},
            "pinned": {"type": "boolean"},
            "limit": {"type": ["integer", "null"]},
            "side": {"enum": ["left", "right", 3]},
            "rect": {"type": "object"},
            "ids": {"type": "array"}
        }"#,
    );
    let flags = arguments(&[
        "--path",
        "a b",
        "--count=7",
        "--ratio",
        "1.5",
        "--pinned",
        "--limit",
        "null",
        "--side",
        "3",
        "--rect",
        r#"{"x":1}"#,
        "--ids=[1,2]",
    ]);
    let params = match parameters("probe.run", &declared, &flags) {
        Ok(params) => params,
        Err(_) => panic!("the flags are refused"),
    };
    assert_eq!(
        Value::Object(params),
        serde_json::json!({
            "count": 7, "ids": [1, 2], "limit": null, "path": "a b", "pinned": true, "ratio": 1.5,
            "rect": {"x": 1}, "side": 3
        })
    );
}

// A flag that the schema does not declare, a value of another type, a repeated flag and a flag without its value are usage
// errors that name the flag.
// contract: cli.command.flag-outside-the-schema-is-a-usage-error
#[test]
fn a_parameter_flag_that_does_not_match_the_schema_is_a_usage_error() {
    let declared = properties(
        r#"{
            "path": {"type": "string"},
            "count": {"type": "integer"},
            "limit": {"type": ["integer", "boolean"]},
            "side": {"enum": ["left", "right"]}
        }"#,
    );
    let cases: [(&[&str], &str); 7] = [
        (
            &["--width", "3"],
            "--width is not a parameter of probe.run; its parameters are count, limit, path, side",
        ),
        (&["--count", "seven"], "--count must be integer"),
        (&["--limit", "1.5"], "--limit must be integer or boolean"),
        (&["--side", "top"], "--side must be one of left, right"),
        (&["--path", "a", "--path", "b"], "--path is given twice"),
        (&["--path"], "--path needs a value"),
        (&["value"], "unexpected argument value"),
    ];
    for (flags, want) in cases {
        assert_eq!(
            usage_of(parameters("probe.run", &declared, &arguments(flags))),
            want,
            "{flags:?}"
        );
    }
    match parameters(
        "probe.run",
        &properties(r#"{"when": {"type": "date"}}"#),
        &arguments(&["--when", "today"]),
    ) {
        Err(Error::Failed(message)) => {
            assert_eq!(message, "parameter --when has the unknown type date")
        }
        _ => panic!("an unknown type is not refused as a failure"),
    }
}
