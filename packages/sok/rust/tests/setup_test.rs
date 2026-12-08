//! Checks the MCP registration and the setup parts (docs/spec/cli.md#mcp-registration, docs/spec/cli.md#setup-parts) with the
//! fixture program docs/spec/cases/setup/fixture.go built and copied as the claude and sudo commands. Each test runs the built sok from an
//! application bundle folder of a disposable home, with an environment that holds only the variables that the test sets.

use std::path::{Path, PathBuf};

use serde_json::Value;

#[path = "support/agents.rs"]
mod agents;
#[path = "support/folder.rs"]
mod folder;
#[path = "support/signal_end.rs"]
mod signal_end;
#[path = "support/platform/system.rs"]
mod system;

use agents::{Machine, add_call, calls, entry, path_of, run_sok, skill_text};

// contract: cli.mcp.install-requires-the-claude-command
#[test]
fn mcp_install_requires_the_claude_command() {
    let machine = Machine::new("mcp-no-claude");
    let sok = machine.bundle_sok("Test.app");
    let file = machine.home.join(".claude.json");
    std::fs::write(&file, b"{\"numStartups\":2}\n").expect("config");
    let run = run_sok(
        &sok,
        &["mcp", "install"],
        &[("HOME", &machine.home_text()), ("PATH", "/usr/bin:/bin")],
    );
    assert_eq!(
        (run.code, run.stdout.as_str(), run.stderr.as_str()),
        (
            1,
            "",
            format!("sok: the claude command is not on PATH; register the MCP server \"{} mcp\" (standard input and output) with the agent\n", sok.display()).as_str()
        )
    );
    assert_eq!(
        std::fs::read(&file).expect("config"),
        b"{\"numStartups\":2}\n"
    );
}

// contract: cli.mcp.install-registers-once
#[test]
fn mcp_install_registers_once() {
    let machine = Machine::new("mcp-once");
    let sok = machine.bundle_sok("Test.app");
    let path = machine.claude_path();
    let variables = [("HOME", machine.home_text()), ("PATH", path)];
    let variables: Vec<(&str, &str)> = variables.iter().map(|(n, v)| (*n, v.as_str())).collect();
    let first = run_sok(&sok, &["mcp", "install"], &variables);
    assert_eq!(
        (first.code, first.stderr.as_str()),
        (0, ""),
        "{}",
        first.stdout
    );
    assert_eq!(
        first.json(),
        serde_json::json!({"registration": entry(&sok), "state": "registered"})
    );
    assert_eq!(calls(&machine), vec![add_call(&sok)]);
    let second = run_sok(&sok, &["mcp", "install"], &variables);
    assert_eq!(second.code, 0, "{}", second.stderr);
    assert_eq!(
        second.json(),
        serde_json::json!({"registration": entry(&sok), "state": "current"})
    );
    assert_eq!(calls(&machine), vec![add_call(&sok)]);
}

// contract: cli.mcp.install-registers-the-running-sok
#[test]
fn mcp_install_registers_the_running_sok() {
    let machine = Machine::new("mcp-running");
    let first = machine.bundle_sok("First.app");
    let second = machine.bundle_sok("Second.app");
    let path = path_of(&[
        first.parent().expect("first folder"),
        second.parent().expect("second folder"),
        &machine.tools(&["claude"]),
        Path::new("/usr/bin"),
        Path::new("/bin"),
    ]);
    let home = machine.home_text();
    let variables = [("HOME", home.as_str()), ("PATH", path.as_str())];
    let run_install = run_sok(&second, &["mcp", "install"], &variables);
    assert_eq!(run_install.code, 0, "{}", run_install.stderr);
    assert_eq!(
        run_install.json(),
        serde_json::json!({"registration": entry(&second), "state": "registered"})
    );
    assert_eq!(calls(&machine), vec![add_call(&second)]);
    let check = run_sok(&second, &["setup", "check"], &variables);
    let parts = check.json()["parts"].clone();
    let mcp = parts
        .as_array()
        .expect("parts")
        .iter()
        .find(|part| part["part"] == "mcp")
        .expect("mcp part")
        .clone();
    assert_eq!(mcp["state"], "ok", "{mcp}");
    // A second install from the same bundle with the current registration changes nothing.
    let again = run_sok(&second, &["mcp", "install"], &variables);
    assert_eq!(
        again.json(),
        serde_json::json!({"registration": entry(&second), "state": "current"})
    );
    assert_eq!(calls(&machine), vec![add_call(&second)]);
    // An install from the first bundle replaces the registration of the second one.
    let from_first = run_sok(&first, &["mcp", "install"], &variables);
    assert_eq!(
        from_first.json(),
        serde_json::json!({"registration": entry(&first), "state": "registered"})
    );
    assert_eq!(
        calls(&machine),
        vec![
            add_call(&second),
            "claude mcp remove --scope user soksak".to_string(),
            add_call(&first),
        ]
    );
}

// contract: cli.mcp.install-registers-a-moved-executable-again
#[test]
fn mcp_install_registers_a_moved_executable_again() {
    let earlier = [
        serde_json::json!({"type": "stdio", "command": "/Volumes/Old/Old.app/Contents/MacOS/sok", "args": ["mcp"]}),
        serde_json::json!({"type": "stdio", "command": "<sok>", "args": ["mcp", "--window", "main"]}),
        serde_json::json!({"type": "stdio", "command": "<sok>", "args": ["mcp"], "env": {"A": "1"}}),
    ];
    for registration in earlier {
        let machine = Machine::new("mcp-moved");
        let sok = machine.bundle_sok("Test.app");
        let mut registration = registration;
        if registration["command"] == "<sok>" {
            registration["command"] = Value::from(sok.display().to_string());
        }
        std::fs::write(
            machine.home.join(".claude.json"),
            serde_json::json!({"mcpServers": {"soksak": registration}}).to_string(),
        )
        .expect("config");
        let path = machine.claude_path();
        let run = run_sok(
            &sok,
            &["mcp", "install"],
            &[("HOME", &machine.home_text()), ("PATH", &path)],
        );
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert_eq!(
            run.json(),
            serde_json::json!({"registration": entry(&sok), "state": "registered"})
        );
        assert_eq!(
            calls(&machine),
            vec![
                "claude mcp remove --scope user soksak".to_string(),
                add_call(&sok)
            ]
        );
    }
}

// contract: cli.mcp.install-reads-the-claude-config-dir
#[test]
fn mcp_install_reads_the_claude_config_dir() {
    let machine = Machine::new("mcp-config-dir");
    let sok = machine.bundle_sok("Test.app");
    let config = machine.root.path().join("claude-config");
    std::fs::create_dir(&config).expect("config");
    let path = machine.claude_path();
    let config_text = config.display().to_string();
    let variables = [
        ("HOME", machine.home_text()),
        ("PATH", path),
        ("CLAUDE_CONFIG_DIR", config_text.clone()),
    ];
    let variables: Vec<(&str, &str)> = variables.iter().map(|(n, v)| (*n, v.as_str())).collect();
    let install = run_sok(&sok, &["mcp", "install"], &variables);
    assert_eq!(install.code, 0, "{}", install.stderr);
    assert!(config.join(".claude.json").is_file());
    assert!(!machine.home.join(".claude.json").exists());
    let check = run_sok(&sok, &["setup", "check"], &variables);
    let parts = check.json()["parts"].clone();
    let mcp = parts
        .as_array()
        .expect("parts")
        .iter()
        .find(|part| part["part"] == "mcp")
        .expect("mcp part")
        .clone();
    assert_eq!(
        (mcp["file"].clone(), mcp["state"].clone()),
        (
            Value::from(config.join(".claude.json").display().to_string()),
            Value::from("ok")
        )
    );
}

// contract: cli.mcp.install-reports-claude-failures
#[test]
fn mcp_install_reports_claude_failures() {
    let old = serde_json::json!({"mcpServers": {"soksak": {"type": "stdio", "command": "/Old.app/Contents/MacOS/sok", "args": ["mcp"]}}}).to_string();
    // (earlier file, fault variable of the fixture, expected error without the sok: prefix)
    let cases: [(Option<&str>, (&str, &str), &str); 4] = [
        (
            None,
            ("SETUP_FIXTURE_FAIL", "add"),
            "claude mcp add failed with status 7: fixture add refused",
        ),
        (
            Some(&old),
            ("SETUP_FIXTURE_FAIL", "add"),
            "claude mcp add failed with status 7: fixture add refused; the earlier registration /Old.app/Contents/MacOS/sok was removed",
        ),
        (
            Some(&old),
            ("SETUP_FIXTURE_FAIL", "remove"),
            "claude mcp remove failed with status 7: fixture remove refused",
        ),
        (
            None,
            ("SETUP_FIXTURE_SKIP_WRITE", "1"),
            "claude mcp add did not write the registration to <file>",
        ),
    ];
    for (earlier, (fault, value), expected) in cases {
        let machine = Machine::new("mcp-failure");
        let sok = machine.bundle_sok("Test.app");
        let file = machine.home.join(".claude.json");
        if let Some(earlier) = earlier {
            std::fs::write(&file, earlier).expect("config");
        }
        let path = machine.claude_path();
        let run = run_sok(
            &sok,
            &["mcp", "install"],
            &[
                ("HOME", &machine.home_text()),
                ("PATH", &path),
                (fault, value),
            ],
        );
        let expected = expected.replace("<file>", &file.display().to_string());
        assert_eq!(
            (run.code, run.stdout.as_str(), run.stderr.as_str()),
            (1, "", format!("sok: {expected}\n").as_str())
        );
    }
    let machine = Machine::new("mcp-unparsed");
    let sok = machine.bundle_sok("Test.app");
    let file = machine.home.join(".claude.json");
    std::fs::write(&file, b"{\"mcpServers\": ").expect("config");
    let path = machine.claude_path();
    let run = run_sok(
        &sok,
        &["mcp", "install"],
        &[("HOME", &machine.home_text()), ("PATH", &path)],
    );
    assert_eq!(
        (run.code, run.stderr.as_str()),
        (
            1,
            format!(
                "sok: {} is not valid JSON at line 1 column 15\n",
                file.display()
            )
            .as_str()
        )
    );
    std::fs::write(&file, b"[1]").expect("config");
    let run = run_sok(
        &sok,
        &["mcp", "install"],
        &[("HOME", &machine.home_text()), ("PATH", &path)],
    );
    assert_eq!(
        run.stderr,
        format!("sok: {} is not a JSON object\n", file.display())
    );
    std::fs::write(&file, b"{\"mcpServers\": 3}").expect("config");
    let run = run_sok(
        &sok,
        &["mcp", "install"],
        &[("HOME", &machine.home_text()), ("PATH", &path)],
    );
    assert_eq!(
        run.stderr,
        format!("sok: {}: mcpServers is not an object\n", file.display())
    );
    assert_eq!(calls(&machine), Vec::<String>::new());
}

/// The setup of a test: the environment and a sok of the test.
struct TestSetup {
    environment: soksak_sok::setup::Environment,
    sok: PathBuf,
}

impl TestSetup {
    fn setup(&self) -> soksak_sok::setup::Setup<'_> {
        soksak_sok::setup::Setup {
            environment: &self.environment,
            sok: &self.sok,
            identifier: "com.soksak.test",
        }
    }
}

fn test_setup(machine: &Machine, bundle: &str) -> TestSetup {
    let sok = machine.bundle_sok(bundle);
    TestSetup {
        environment: soksak_sok::setup::Environment {
            home: Some(machine.home_text()),
            path: Some(path_of(&[
                &machine.tools(&["claude"]),
                Path::new("/usr/bin"),
                Path::new("/bin"),
            ])),
            claude_config_dir: None,
            variables: Default::default(),
        },
        sok,
    }
}

fn parts_value(parts: &[soksak_sok::setup::Part]) -> Value {
    serde_json::to_value(parts).expect("parts")
}

// contract: cli.setup.check-reports-each-part
#[test]
fn setup_check_reports_each_part() {
    let machine = Machine::new("setup-check");
    let test = test_setup(&machine, "Test's App.app");
    let claude = machine.folder(".claude");
    let agents = machine.folder(".agents");
    std::fs::create_dir_all(agents.join("skills/soksak")).expect("skills");
    std::fs::write(
        agents.join("skills").join("soksak").join("SKILL.md"),
        b"old\n",
    )
    .expect("old");
    std::fs::write(
        machine.home.join(".claude.json"),
        serde_json::json!({"mcpServers": {"soksak": {"type": "stdio", "command": "/Old.app/Contents/MacOS/sok", "args": ["mcp"]}}}).to_string(),
    )
    .expect("config");
    let quoted = format!(
        "'{}'",
        test.sok.display().to_string().replace('\'', "'\\''")
    );
    assert!(quoted.contains("Test'\\''s App.app"), "{quoted}");
    let parts = soksak_sok::setup::check(&test.setup()).expect("check");
    let expected = serde_json::json!([
        {"part": "skill", "file": claude.join("skills").join("soksak").join("SKILL.md").display().to_string(), "state": "missing", "step": format!("{quoted} skill install"), "reason": "absent"},
        {"part": "skill", "file": agents.join("skills").join("soksak").join("SKILL.md").display().to_string(), "state": "missing", "step": format!("{quoted} skill install"), "reason": "differs"},
        {"part": "mcp", "file": machine.home.join(".claude.json").display().to_string(), "state": "missing", "step": format!("{quoted} mcp install"), "reason": "differs"},
        {"part": "hook", "file": claude.join("settings.json").display().to_string(), "state": "missing", "step": format!("{quoted} setup install hook"), "reason": "absent"},
    ]);
    assert_eq!(parts_value(&parts), expected);
    assert_eq!(
        soksak_sok::setup::not_current(&parts, &[]),
        Some(format!(
            "setup parts are not current: skill {}, skill {}, mcp {}, hook {}",
            claude
                .join("skills")
                .join("soksak")
                .join("SKILL.md")
                .display(),
            agents
                .join("skills")
                .join("soksak")
                .join("SKILL.md")
                .display(),
            machine.home.join(".claude.json").display(),
            claude.join("settings.json").display()
        ))
    );
    // The check changed nothing.
    assert!(!claude.join("skills").exists());
    assert_eq!(
        std::fs::read(agents.join("skills").join("soksak").join("SKILL.md")).expect("old"),
        b"old\n"
    );
    // An unreadable skill file, and every part ok.
    std::fs::remove_file(agents.join("skills").join("soksak").join("SKILL.md")).expect("remove");
    std::fs::create_dir(agents.join("skills").join("soksak").join("SKILL.md"))
        .expect("folder as file");
    // The reason is the text of the system for the read of a folder, with a lowercase first letter: "is a directory" on macOS and
    // Linux, "access is denied." on Windows.
    let code = std::fs::read(agents.join("skills").join("soksak").join("SKILL.md"))
        .expect_err("read of a folder")
        .raw_os_error()
        .expect("error of the system");
    let text = system::system_text(code);
    let mut letters = text.chars();
    let reason = letters
        .next()
        .map(|first| first.to_lowercase().chain(letters).collect::<String>())
        .unwrap_or_default();
    let parts = soksak_sok::setup::check(&test.setup()).expect("check");
    let value = parts_value(&parts);
    assert_eq!(value[1]["state"], "error");
    assert_eq!(
        value[1]["error"],
        format!(
            "{}: {reason}",
            agents
                .join("skills")
                .join("soksak")
                .join("SKILL.md")
                .display()
        )
    );
    std::fs::remove_dir(agents.join("skills").join("soksak").join("SKILL.md"))
        .expect("remove folder");
    let installed = soksak_sok::setup::install(
        &test.setup(),
        &[
            soksak_sok::setup::Kind::Skill,
            soksak_sok::setup::Kind::Mcp,
            soksak_sok::setup::Kind::Hook,
        ],
    )
    .expect("install");
    assert_eq!(installed.error, None);
    let parts = soksak_sok::setup::check(&test.setup()).expect("check");
    assert!(
        parts
            .iter()
            .all(|part| part.state == soksak_sok::setup::State::Ok),
        "{}",
        parts_value(&parts)
    );
    assert_eq!(soksak_sok::setup::not_current(&parts, &[]), None);
}

// contract: cli.setup.install-installs-missing-parts
#[test]
fn setup_install_installs_missing_parts() {
    let machine = Machine::new("setup-install");
    let test = test_setup(&machine, "Test.app");
    let claude = machine.folder(".claude");
    use soksak_sok::setup::Kind;
    let skill_only =
        soksak_sok::setup::install(&test.setup(), &[Kind::Skill]).expect("install skill");
    let changed = |parts: &[soksak_sok::setup::Part]| -> Vec<(String, String, bool)> {
        parts
            .iter()
            .map(|part| {
                (
                    part.part.to_string(),
                    serde_json::to_value(part.state)
                        .expect("state")
                        .as_str()
                        .expect("state")
                        .to_string(),
                    part.changed.expect("changed"),
                )
            })
            .collect()
    };
    assert_eq!(
        changed(&skill_only.parts),
        vec![
            ("skill".into(), "ok".into(), true),
            ("mcp".into(), "missing".into(), false),
            ("hook".into(), "missing".into(), false),
        ]
    );
    assert!(!machine.home.join(".claude.json").exists());
    let all = soksak_sok::setup::install(&test.setup(), &Kind::ALL).expect("install");
    assert_eq!(
        changed(&all.parts),
        vec![
            ("skill".into(), "ok".into(), false),
            ("mcp".into(), "ok".into(), true),
            ("hook".into(), "ok".into(), true),
        ]
    );
    let repeated = soksak_sok::setup::install(&test.setup(), &Kind::ALL).expect("install");
    assert_eq!(
        changed(&repeated.parts),
        vec![
            ("skill".into(), "ok".into(), false),
            ("mcp".into(), "ok".into(), false),
            ("hook".into(), "ok".into(), false),
        ]
    );
    let config: Value =
        serde_json::from_slice(&std::fs::read(machine.home.join(".claude.json")).expect("config"))
            .expect("config JSON");
    assert_eq!(config["mcpServers"]["soksak"], entry(&test.sok));
    assert_eq!(
        std::fs::read(claude.join("skills").join("soksak").join("SKILL.md")).expect("skill"),
        skill_text()
    );
}

// contract: cli.no-administrator-rights
#[test]
fn setup_install_installs_every_part_and_runs_no_sudo() {
    let machine = Machine::new("setup-terminal");
    let sok = machine.bundle_sok("Test.app");
    machine.folder(".claude");
    // The fixture sudo on PATH records a call in the log, so a run of sudo would be seen.
    let tools = machine.tools(&["claude", "sudo"]);
    let path = path_of(&[&tools, Path::new("/usr/bin"), Path::new("/bin")]);
    let run = run_sok(
        &sok,
        &["setup", "install"],
        &[("HOME", &machine.home_text()), ("PATH", &path)],
    );
    let parts = run.json()["parts"].clone();
    let states: Vec<(Value, Value, Value)> = parts
        .as_array()
        .expect("parts")
        .iter()
        .map(|part| {
            (
                part["part"].clone(),
                part["state"].clone(),
                part["changed"].clone(),
            )
        })
        .collect();
    let expected = vec![
        (Value::from("skill"), Value::from("ok"), Value::from(true)),
        (Value::from("mcp"), Value::from("ok"), Value::from(true)),
        (Value::from("hook"), Value::from("ok"), Value::from(true)),
    ];
    assert_eq!((states, run.code), (expected, 0), "{}", run.stderr);
    assert_eq!(calls(&machine), vec![add_call(&sok)]);
}

// contract: cli.setup.environment-prints-the-variables
#[test]
fn setup_environment_prints_the_variables() {
    let machine = Machine::new("setup-environment");
    let sok = machine.bundle_sok("Test.app");
    let home = machine.home_text();
    let run_unset = run_sok(
        &sok,
        &["setup", "environment"],
        &[("HOME", &home), ("PATH", "/usr/bin:/bin"), ("OTHER", "a=b")],
    );
    assert_eq!((run_unset.code, run_unset.stderr.as_str()), (0, ""));
    let read =
        soksak_sok::setup::Environment::from_line(run_unset.stdout.trim_end()).expect("line");
    assert_eq!(
        (
            read.home.as_deref(),
            read.path.as_deref(),
            read.claude_config_dir.as_deref()
        ),
        (Some(home.as_str()), Some("/usr/bin:/bin"), None)
    );
    // environment holds every variable of the run, also one that the setup operations do not read.
    assert_eq!(
        (
            read.variables.get("HOME").map(String::as_str),
            read.variables.get("PATH").map(String::as_str),
            read.variables.get("OTHER").map(String::as_str),
            read.variables.get("CLAUDE_CONFIG_DIR")
        ),
        (
            Some(home.as_str()),
            Some("/usr/bin:/bin"),
            Some("a=b"),
            None
        ),
        "{}",
        run_unset.stdout
    );
    let run_set = run_sok(
        &sok,
        &["setup", "environment"],
        &[("CLAUDE_CONFIG_DIR", "/c d")],
    );
    assert!(
        run_set.stdout.starts_with(
            "{\"HOME\":null,\"PATH\":null,\"CLAUDE_CONFIG_DIR\":\"/c d\",\"environment\":{"
        ),
        "{}",
        run_set.stdout
    );
    let read = soksak_sok::setup::Environment::from_line(run_set.stdout.trim_end()).expect("line");
    assert_eq!(
        (
            read.claude_config_dir.as_deref(),
            read.variables.get("CLAUDE_CONFIG_DIR").map(String::as_str)
        ),
        (Some("/c d"), Some("/c d"))
    );
    // A line without environment is the earlier form, which the reader refuses.
    assert!(
        soksak_sok::setup::Environment::from_line(
            r#"{"HOME":null,"PATH":null,"CLAUDE_CONFIG_DIR":null}"#
        )
        .is_err()
    );
}
