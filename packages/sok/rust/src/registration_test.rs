use super::*;

fn environment(home: Option<&str>, path: Option<&str>, claude: Option<&str>) -> Environment {
    Environment {
        home: home.map(str::to_string),
        path: path.map(str::to_string),
        claude_config_dir: claude.map(str::to_string),
        variables: std::collections::BTreeMap::new(),
    }
}

// The search of a command reads the folders of the PATH text in order, skips an empty folder and a file without an execute bit,
// and gives the canonical path of the first executable regular file.
// contract: cli.registration.command-search-follows-the-path
#[test]
fn the_search_of_a_command_gives_the_first_executable_file_of_the_path() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let root = dunce::canonicalize(folder.path()).expect("canonical folder");
    let (plain, linked, actual) = (root.join("plain"), root.join("linked"), root.join("actual"));
    for dir in [&plain, &linked, &actual] {
        std::fs::create_dir(dir).expect("folder");
    }
    // A file that is not a program of the system: on Unix a file without an execute bit, on Windows a file without a program
    // extension.
    crate::test_system::program_file(&plain, "claude", false).expect("plain file");
    let program = crate::test_system::program_file(&actual, "claude", true).expect("program");
    let link = linked.join(program.file_name().expect("program name"));
    crate::test_system::symlink(&program, &link).expect("link");
    let path = std::env::join_paths([std::path::Path::new(""), plain.as_path(), linked.as_path()])
        .expect("PATH")
        .into_string()
        .expect("PATH is text");
    assert_eq!(
        find_on_path(&environment(None, Some(&path), None), "claude").expect("search"),
        Some(program)
    );
    let only_plain = plain.display().to_string();
    assert_eq!(
        find_on_path(&environment(None, Some(&only_plain), None), "claude").expect("search"),
        None
    );
}

// The configuration file of the claude command is .claude.json in CLAUDE_CONFIG_DIR when it is set and not empty, and in the
// home otherwise.
// contract: cli.registration.claude-configuration-file-follows-claude-config-dir
#[test]
fn the_claude_configuration_file_follows_claude_config_dir() {
    let cases = [
        (
            environment(Some("/home/probe"), None, Some("/etc/claude")),
            "/etc/claude/.claude.json",
        ),
        (
            environment(Some("/home/probe"), None, Some("")),
            "/home/probe/.claude.json",
        ),
        (
            environment(Some("/home/probe"), None, None),
            "/home/probe/.claude.json",
        ),
    ];
    for (environment, want) in cases {
        assert_eq!(
            config_file(&environment).expect("configuration file"),
            PathBuf::from(want)
        );
    }
    assert_eq!(
        config_file(&environment(None, None, None)).expect_err("no home"),
        format!(
            "{} is not set",
            crate::platform::current()
                .expect("platform")
                .home_variable()
        )
    );
}

// The registration entry is mcpServers.soksak of the configuration file as compact JSON; a missing file, a missing
// mcpServers and a missing entry give none, and a file that is not a JSON object is refused with its path.
// contract: cli.registration.entry-is-read-from-the-configuration-file
#[test]
fn the_registration_entry_is_read_from_the_configuration_file() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let file = folder.path().join(".claude.json");
    let name = file.display().to_string();
    assert!(read_entry(&file).expect("missing file").is_none());
    for text in [
        "{}",
        r#"{"mcpServers":null}"#,
        r#"{"mcpServers":{"other":{}}}"#,
    ] {
        std::fs::write(&file, text).expect("configuration file");
        assert!(read_entry(&file).expect(text).is_none(), "{text}");
    }
    std::fs::write(
        &file,
        "{\"mcpServers\": {\"soksak\": {\n  \"type\": \"stdio\",\n  \"args\": [\"mcp\"]\n}}}",
    )
    .expect("configuration file");
    assert_eq!(
        read_entry(&file).expect("entry").expect("an entry").get(),
        r#"{"type":"stdio","args":["mcp"]}"#
    );
    let cases = [
        (
            r#"{"mcpServers":[1]}"#,
            format!("{name}: mcpServers is not an object"),
        ),
        ("[1]", format!("{name} is not a JSON object")),
        (
            "{\n  \"mcpServers\": ,\n}",
            format!("{name} is not valid JSON at line 2 column 17"),
        ),
    ];
    for (text, want) in cases {
        std::fs::write(&file, text).expect("configuration file");
        match read_entry(&file) {
            Err(error) => assert_eq!(error, want, "{text:?}"),
            Ok(_) => panic!("{text:?} is not refused"),
        }
    }
}

// An entry is current when it is the stdio registration of the registered sok with the argument mcp and no variables.
// contract: cli.registration.current-only-for-the-stdio-entry-of-the-sok
#[test]
fn a_registration_is_current_only_for_the_stdio_entry_of_the_registered_sok() {
    let sok = "/Applications/soksak.app/Contents/MacOS/sok";
    let cases = [
        (
            format!(r#"{{"type":"stdio","command":"{sok}","args":["mcp"]}}"#),
            true,
        ),
        (
            format!(r#"{{"type":"stdio","command":"{sok}","args":["mcp"],"env":{{}}}}"#),
            true,
        ),
        (
            format!(r#"{{"type":"stdio","command":"{sok}","args":["mcp"],"env":{{"A":"1"}}}}"#),
            false,
        ),
        (
            r#"{"type":"stdio","command":"/usr/local/bin/sok","args":["mcp"]}"#.to_string(),
            false,
        ),
        (
            format!(r#"{{"type":"sse","command":"{sok}","args":["mcp"]}}"#),
            false,
        ),
        (
            format!(r#"{{"type":"stdio","command":"{sok}","args":["mcp","--verbose"]}}"#),
            false,
        ),
        (r#""soksak""#.to_string(), false),
    ];
    for (entry, want) in cases {
        let raw = RawValue::from_string(entry.clone()).expect("entry");
        assert_eq!(is_current(&raw, Path::new(sok)), want, "{entry}");
    }
}
