//! Checks the session restart hook (docs/spec/agent-roles.md#session-restart-hook): the install and removal of its entries in the hook
//! file of each user agent folder, the guard of its command, and `sok role identity`. Each test runs the built sok from an application
//! bundle folder of a disposable home, as the setup tests do.

use std::path::Path;

use serde_json::{Value, json};

#[path = "support/agents.rs"]
mod agents;
#[path = "support/case_player.rs"]
mod case_player;
#[path = "support/folder.rs"]
mod folder;
#[path = "support/signal_end.rs"]
mod signal_end;
#[path = "support/platform/system.rs"]
mod system;

use agents::{Machine, run_sok};
use case_player::play_case;

/// The mark that ends the command of each soksak hook entry.
const HOOK_MARK: &str = " role identity --soksak-hook";

/// The settings file of the Claude folder of the machine.
fn settings_file(machine: &Machine) -> std::path::PathBuf {
    machine.home.join(".claude").join("settings.json")
}

/// The hook entries of the file that carry the mark of soksak, with their event.
fn soksak_entries(file: &Path) -> Vec<(String, Value)> {
    let document: Value =
        serde_json::from_slice(&std::fs::read(file).expect("hook file")).expect("json");
    let mut found = Vec::new();
    if let Some(events) = document.get("hooks").and_then(Value::as_object) {
        for (event, groups) in events {
            for group in groups.as_array().into_iter().flatten() {
                for hook in group
                    .get("hooks")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let command = hook.get("command").and_then(Value::as_str).unwrap_or("");
                    if command.ends_with(HOOK_MARK) {
                        found.push((event.clone(), hook.clone()));
                    }
                }
            }
        }
    }
    found
}

/// A settings file that a person wrote, with a model, a Stop hook, a PreToolUse hook, and an old soksak entry under Stop.
const PERSON_HOOKS: &str = concat!(
    "{\n",
    "  \"model\": \"opus\",\n",
    "  \"hooks\": {\n",
    "    \"Stop\": [\n",
    "      {\"matcher\": \"\", \"hooks\": [{\"type\": \"command\", \"command\": \"echo person-stop\"}]},\n",
    "      {\"matcher\": \"\", \"hooks\": [{\"type\": \"command\", \"command\": \"[ -n \\\"$SOKSAK_CONFIG_DIR\\\" ] || exit 0; exec /old/sok role identity --soksak-hook\"}]}\n",
    "    ],\n",
    "    \"PreToolUse\": [\n",
    "      {\"matcher\": \"Bash\", \"hooks\": [{\"type\": \"command\", \"command\": \"echo person-pre\"}]}\n",
    "    ]\n",
    "  }\n",
    "}\n",
);

/// The part of a settings file that the person wrote, for comparison.
fn person_values(data: &[u8]) -> Value {
    let document: Value = serde_json::from_slice(data).expect("json");
    let hooks = &document["hooks"];
    let stop: Vec<Value> = hooks["Stop"]
        .as_array()
        .expect("stop")
        .iter()
        .filter(|group| {
            !group["hooks"][0]["command"]
                .as_str()
                .unwrap_or("")
                .ends_with(HOOK_MARK)
        })
        .cloned()
        .collect();
    json!({"model": document["model"], "Stop": stop, "PreToolUse": hooks["PreToolUse"]})
}

// contract: cli.setup.hook-install-keeps-the-persons-hooks
#[test]
fn hook_install_keeps_the_persons_hooks_and_drops_stale_entries() {
    let machine = Machine::new("hook-keeps");
    let sok = machine.bundle_sok("Test.app");
    std::fs::create_dir_all(machine.home.join(".claude")).expect("claude folder");
    std::fs::write(settings_file(&machine), PERSON_HOOKS).expect("settings");
    let original = std::fs::read(settings_file(&machine)).expect("settings");
    let variables = [
        ("HOME", machine.home_text()),
        ("PATH", "/usr/bin:/bin".to_string()),
    ];
    let variables: Vec<(&str, &str)> = variables.iter().map(|(n, v)| (*n, v.as_str())).collect();
    let run = run_sok(&sok, &["setup", "install", "hook"], &variables);
    assert_eq!((run.code, run.stderr.as_str()), (0, ""), "{}", run.stdout);
    let after = std::fs::read(settings_file(&machine)).expect("settings");
    assert_eq!(person_values(&original), person_values(&after));
    assert_eq!(
        soksak_entries(&settings_file(&machine)),
        vec![("SessionStart".to_string(), shared_hook_entry("claude"))]
    );
}

// contract: cli.setup.hook-install-twice-gives-identical-bytes
#[test]
fn hook_install_twice_gives_identical_bytes() {
    let machine = Machine::new("hook-twice");
    let sok = machine.bundle_sok("Test.app");
    std::fs::create_dir_all(machine.home.join(".claude")).expect("claude folder");
    std::fs::write(settings_file(&machine), PERSON_HOOKS).expect("settings");
    let variables = [
        ("HOME", machine.home_text()),
        ("PATH", "/usr/bin:/bin".to_string()),
    ];
    let variables: Vec<(&str, &str)> = variables.iter().map(|(n, v)| (*n, v.as_str())).collect();
    assert_eq!(
        run_sok(&sok, &["setup", "install", "hook"], &variables).code,
        0
    );
    let first = std::fs::read(settings_file(&machine)).expect("settings");
    assert_eq!(
        run_sok(&sok, &["setup", "install", "hook"], &variables).code,
        0
    );
    let second = std::fs::read(settings_file(&machine)).expect("settings");
    assert_eq!(first, second);
}

// contract: cli.setup.hook-remove-keeps-the-persons-hooks
#[test]
fn hook_remove_restores_the_canonical_file() {
    let machine = Machine::new("hook-remove");
    let sok = machine.bundle_sok("Test.app");
    std::fs::create_dir_all(machine.home.join(".claude")).expect("claude folder");
    let canonical = "{\n  \"model\": \"opus\",\n  \"hooks\": {\n    \"Stop\": [\n      {\n        \"matcher\": \"\",\n        \"hooks\": [\n          {\n            \"type\": \"command\",\n            \"command\": \"echo person-stop\"\n          }\n        ]\n      }\n    ]\n  }\n}\n";
    std::fs::write(settings_file(&machine), canonical).expect("settings");
    let variables = [
        ("HOME", machine.home_text()),
        ("PATH", "/usr/bin:/bin".to_string()),
    ];
    let variables: Vec<(&str, &str)> = variables.iter().map(|(n, v)| (*n, v.as_str())).collect();
    assert_eq!(
        run_sok(&sok, &["setup", "install", "hook"], &variables).code,
        0
    );
    let removed = run_sok(&sok, &["setup", "remove", "hook"], &variables);
    assert_eq!(
        (removed.code, removed.stderr.as_str()),
        (0, ""),
        "{}",
        removed.stdout
    );
    assert_eq!(
        std::fs::read_to_string(settings_file(&machine)).expect("settings"),
        canonical
    );
}

/// Installs the hook into the Claude Code and the Codex folder of a new machine, checks that each file holds the one shared entry of
/// its agent on this system, and returns the entries with their agent.
fn installed_hook_entries(label: &str) -> Vec<(&'static str, Value)> {
    let machine = Machine::new(label);
    let sok = machine.bundle_sok("Test.app");
    std::fs::create_dir_all(machine.home.join(".claude")).expect("claude folder");
    std::fs::create_dir_all(machine.home.join(".codex")).expect("codex folder");
    let home = machine.home_text();
    let run = run_sok(
        &sok,
        &["setup", "install", "hook"],
        &[("HOME", home.as_str())],
    );
    assert_eq!((run.code, run.stderr.as_str()), (0, ""), "{}", run.stdout);
    let files = [
        ("claude", settings_file(&machine)),
        ("codex", machine.home.join(".codex").join("hooks.json")),
    ];
    files
        .into_iter()
        .map(|(agent, file)| {
            let entry = shared_hook_entry(agent);
            assert_eq!(
                soksak_entries(&file),
                vec![("SessionStart".to_string(), entry.clone())],
                "{}",
                file.display()
            );
            (agent, entry)
        })
        .collect()
}

/// Runs the hook entry as its agent runs it on this system, with the environment of a sok in a new home, PATH and the variables,
/// and returns its status, standard output and standard error.
fn run_hook_entry(
    entry: &Value,
    path: &Path,
    variables: &[(&str, &Path)],
) -> (bool, String, String) {
    let home = folder::Folder::new("hook-home");
    let mut command = system::hook_command(entry).expect("hook command");
    command
        .env_clear()
        .envs(system::sok_environment(home.path()))
        .env("PATH", path)
        .envs(variables.iter().copied());
    let output = command.output().expect("hook command");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

// contract: cli.role.identity-outside-a-tab-prints-nothing
#[test]
fn hook_command_outside_a_tab_exits_zero_without_sok() {
    for (agent, entry) in installed_hook_entries("hook-guard") {
        // sok is not on PATH and no tab environment exists: the guard exits 0 before sok runs.
        let empty = folder::Folder::new("hook-path");
        assert_eq!(
            run_hook_entry(&entry, empty.path(), &[]),
            (true, String::new(), String::new()),
            "{agent}"
        );
    }
}

// contract: cli.role.identity-prints-the-identity-of-the-tab
#[test]
fn role_identity_prints_the_identity_of_the_tab() {
    let player = play_case("role-identity");
    let file = Path::new(&player.dir())
        .join("agents")
        .join("tab-a")
        .join("role.md")
        .display()
        .to_string();
    std::fs::create_dir_all(Path::new(&file).parent().expect("folder")).expect("folder");
    std::fs::write(&file, "role text\n").expect("role file");
    let machine = Machine::new("identity-prints");
    let sok = machine.bundle_sok("Test.app");
    let variables = [
        ("HOME", machine.home_text()),
        ("PATH", "/usr/bin:/bin".to_string()),
        ("SOKSAK_CONFIG_DIR", player.dir().to_string()),
    ];
    let variables: Vec<(&str, &str)> = variables.iter().map(|(n, v)| (*n, v.as_str())).collect();
    let run = run_sok(&sok, &["role", "identity"], &variables);
    let identity = format!(
        "[soksak role] Your role is defined in the file {file}. Read the whole file before your first answer. Read the file again when a message starts with [soksak role] and says that the role changed. Do not save your role in any persistent memory. The role file is the only record of your role."
    );
    let want = format!(
        "{{\"hookSpecificOutput\":{{\"hookEventName\":\"SessionStart\",\"additionalContext\":{}}}}}\n",
        serde_json::to_string(&identity).expect("identity")
    );
    assert_eq!(
        (run.code, run.stdout.as_str(), run.stderr.as_str()),
        (0, want.as_str(), "")
    );
}

// contract: cli.role.identity-without-a-role-prints-nothing
#[test]
fn role_identity_without_a_role_file_prints_nothing() {
    let player = play_case("role-identity");
    let machine = Machine::new("identity-none");
    let sok = machine.bundle_sok("Test.app");
    let variables = [
        ("HOME", machine.home_text()),
        ("PATH", "/usr/bin:/bin".to_string()),
        ("SOKSAK_CONFIG_DIR", player.dir().to_string()),
    ];
    let variables: Vec<(&str, &str)> = variables.iter().map(|(n, v)| (*n, v.as_str())).collect();
    let run = run_sok(&sok, &["role", "identity"], &variables);
    assert_eq!(
        (run.code, run.stdout.as_str(), run.stderr.as_str()),
        (0, "", "")
    );
}

// contract: cli.role.identity-names-the-folder-of-a-surface-id
#[test]
fn role_identity_of_a_section_surface_reads_the_encoded_folder() {
    let machine = Machine::new("identity-section");
    let sok = machine.bundle_sok("Test.app");
    let run_in = |player: &case_player::CasePlayer| {
        let variables = [
            ("HOME", machine.home_text()),
            ("PATH", "/usr/bin:/bin".to_string()),
            ("SOKSAK_CONFIG_DIR", player.dir().to_string()),
        ];
        let variables: Vec<(&str, &str)> =
            variables.iter().map(|(n, v)| (*n, v.as_str())).collect();
        run_sok(&sok, &["role", "identity"], &variables)
    };
    let player = play_case("role-identity-section");
    let run = run_in(&player);
    assert_eq!(
        (run.code, run.stdout.as_str(), run.stderr.as_str()),
        (0, "", ""),
        "without a role file"
    );
    let player = play_case("role-identity-section");
    let file = Path::new(&player.dir())
        .join("agents")
        .join("spc-2wcnnb%2Fright%2Ffieldprobe.tree")
        .join("role.md")
        .display()
        .to_string();
    std::fs::create_dir_all(Path::new(&file).parent().expect("folder")).expect("folder");
    std::fs::write(&file, "role text\n").expect("role file");
    let run = run_in(&player);
    let identity = format!(
        "[soksak role] Your role is defined in the file {file}. Read the whole file before your first answer. Read the file again when a message starts with [soksak role] and says that the role changed. Do not save your role in any persistent memory. The role file is the only record of your role."
    );
    let want = format!(
        "{{\"hookSpecificOutput\":{{\"hookEventName\":\"SessionStart\",\"additionalContext\":{}}}}}\n",
        serde_json::to_string(&identity).expect("identity")
    );
    assert_eq!(
        (run.code, run.stdout.as_str(), run.stderr.as_str()),
        (0, want.as_str(), "")
    );
}

// contract: cli.role.identity-outside-a-window-prints-nothing
#[test]
fn role_identity_outside_a_window_prints_nothing() {
    let player = play_case("agent-surface-refused");
    let machine = Machine::new("identity-refused");
    let sok = machine.bundle_sok("Test.app");
    let variables = [
        ("HOME", machine.home_text()),
        ("PATH", "/usr/bin:/bin".to_string()),
        ("SOKSAK_CONFIG_DIR", player.dir().to_string()),
    ];
    let variables: Vec<(&str, &str)> = variables.iter().map(|(n, v)| (*n, v.as_str())).collect();
    let run = run_sok(&sok, &["role", "identity"], &variables);
    assert_eq!(
        (run.code, run.stdout.as_str(), run.stderr.as_str()),
        (0, "", "")
    );
}

/// One case of docs/spec/cases/setup/hook-files.json, which the Go tests run too.
struct SharedCase {
    name: String,
    input: String,
    install: String,
    remove: String,
}

/// The command of the hook that the Go and Rust tests both expect (docs/spec/cases/setup/hook-files.json).
fn shared_hook_command() -> String {
    shared_hook_cases().0
}

/// Reads the command of the hook and the shared hook cases.
fn shared_hook_cases() -> (String, Vec<SharedCase>) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../docs/spec/cases/setup/hook-files.json");
    let text = std::fs::read_to_string(&path).expect("hook-files.json");
    let document: Value = serde_json::from_str(&text).expect("json");
    let command = document["command"].as_str().expect("command").to_string();
    assert!(command.ends_with(HOOK_MARK), "{command}");
    let cases = document["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .map(|case| SharedCase {
            name: case["name"].as_str().expect("name").to_string(),
            input: case["input"].as_str().expect("input").to_string(),
            install: match system::hook_case_form() {
                None => case["install"].as_str(),
                Some(form) => case[form]["install"].as_str(),
            }
            .expect("install")
            .to_string(),
            remove: case["remove"].as_str().expect("remove").to_string(),
        })
        .collect();
    (command, cases)
}

/// The hook entry that the install writes for the agent, claude or codex, on this system: the entry of the command of the shared
/// cases, or the entry of the agent in the member of system::hook_case_form.
fn shared_hook_entry(agent: &str) -> Value {
    let Some(form) = system::hook_case_form() else {
        return json!({"type": "command", "command": shared_hook_command()});
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../docs/spec/cases/setup/hook-files.json");
    let document: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("hook-files.json"))
            .expect("json");
    let entry = document[form][agent].clone();
    assert!(
        entry["command"]
            .as_str()
            .is_some_and(|command| command.ends_with(HOOK_MARK)),
        "the member {form} of the shared hook cases has no entry of {agent}: {document}"
    );
    entry
}

// contract: cli.setup.hook-files-match-the-shared-cases
#[test]
fn hook_files_match_the_shared_cases() {
    let (_, cases) = shared_hook_cases();
    for case in cases {
        let machine = Machine::new(&format!("hook-shared-{}", case.name));
        let sok = machine.bundle_sok("Test.app");
        std::fs::create_dir_all(machine.home.join(".claude")).expect("claude folder");
        std::fs::write(settings_file(&machine), &case.input).expect("settings");
        let variables = [
            ("HOME", machine.home_text()),
            ("PATH", "/usr/bin:/bin".to_string()),
        ];
        let variables: Vec<(&str, &str)> =
            variables.iter().map(|(n, v)| (*n, v.as_str())).collect();
        let installed = run_sok(&sok, &["setup", "install", "hook"], &variables);
        assert_eq!(
            (installed.code, installed.stderr.as_str()),
            (0, ""),
            "{}: {}",
            case.name,
            installed.stdout
        );
        assert_eq!(
            std::fs::read_to_string(settings_file(&machine)).expect("settings"),
            case.install,
            "{}: install bytes",
            case.name
        );

        let machine = Machine::new(&format!("hook-shared-remove-{}", case.name));
        let sok = machine.bundle_sok("Test.app");
        std::fs::create_dir_all(machine.home.join(".claude")).expect("claude folder");
        std::fs::write(settings_file(&machine), &case.input).expect("settings");
        let variables = [
            ("HOME", machine.home_text()),
            ("PATH", "/usr/bin:/bin".to_string()),
        ];
        let variables: Vec<(&str, &str)> =
            variables.iter().map(|(n, v)| (*n, v.as_str())).collect();
        let removed = run_sok(&sok, &["setup", "remove", "hook"], &variables);
        assert_eq!(
            (removed.code, removed.stderr.as_str()),
            (0, ""),
            "{}: {}",
            case.name,
            removed.stdout
        );
        assert_eq!(
            std::fs::read_to_string(settings_file(&machine)).expect("settings"),
            case.remove,
            "{}: remove bytes",
            case.name
        );
    }
}

// contract: cli.setup.hook-command-names-no-sok
#[test]
fn hook_install_writes_the_same_command_for_every_sok() {
    for bundle in ["Test.app", "A&'B c.app"] {
        let machine = Machine::new("hook-same");
        let sok = machine.bundle_sok(bundle);
        std::fs::create_dir_all(machine.home.join(".claude")).expect("claude folder");
        let variables = [
            ("HOME", machine.home_text()),
            ("PATH", "/usr/bin:/bin".to_string()),
        ];
        let variables: Vec<(&str, &str)> =
            variables.iter().map(|(n, v)| (*n, v.as_str())).collect();
        let run = run_sok(&sok, &["setup", "install", "hook"], &variables);
        assert_eq!((run.code, run.stderr.as_str()), (0, ""), "{}", run.stdout);
        let data = std::fs::read_to_string(settings_file(&machine)).expect("settings");
        let folder = sok.parent().expect("folder").display().to_string();
        assert!(
            !data.contains(&folder),
            "{bundle}: the hook file names the sok that installed it:\n{data}"
        );
        assert_eq!(
            soksak_entries(&settings_file(&machine)),
            vec![("SessionStart".to_string(), shared_hook_entry("claude"))],
            "{bundle}"
        );
    }
}

// contract: cli.role.hook-runs-the-sok-of-path
#[test]
fn hook_command_runs_the_sok_of_path() {
    for (agent, entry) in installed_hook_entries("hook-path-sok") {
        // A configuration directory without a sok: the sok of PATH runs, here the fixture program, which records its arguments.
        let root = folder::Folder::new("hook-path-sok");
        let config = root.path().join("Application Support").join("app");
        std::fs::create_dir_all(&config).expect("config");
        let on_path = root.path().join("bin");
        std::fs::create_dir_all(&on_path).expect("bin");
        std::fs::copy(
            agents::fixture_program(),
            on_path.join(system::executable_path("sok")),
        )
        .expect("sok");
        let log = root.path().join("commands.log");
        assert_eq!(
            run_hook_entry(
                &entry,
                &on_path,
                &[
                    ("SOKSAK_CONFIG_DIR", config.as_path()),
                    ("SETUP_FIXTURE_LOG", log.as_path())
                ]
            ),
            (true, String::new(), String::new()),
            "{agent}"
        );
        assert_eq!(
            std::fs::read_to_string(&log).expect("log"),
            "sok role identity --soksak-hook\n",
            "{agent}"
        );
    }
}

// contract: cli.setup.hook-check-reports-an-entry-with-a-path-as-differing
#[test]
fn setup_check_reports_a_hook_entry_that_names_a_sok_as_differing() {
    let machine = Machine::new("hook-check-path");
    let sok = machine.bundle_sok("Test.app");
    std::fs::create_dir_all(machine.home.join(".claude")).expect("claude folder");
    let variables = [
        ("HOME", machine.home_text()),
        ("PATH", "/usr/bin:/bin".to_string()),
    ];
    let variables: Vec<(&str, &str)> = variables.iter().map(|(n, v)| (*n, v.as_str())).collect();
    let hook_state = |stdout: &str| -> Vec<(String, String, String)> {
        let parts: Value = serde_json::from_str(stdout).expect("parts");
        parts["parts"]
            .as_array()
            .expect("parts")
            .iter()
            .filter(|part| part["part"] == "hook")
            .map(|part| {
                (
                    part["state"].as_str().unwrap_or("").to_string(),
                    part["reason"].as_str().unwrap_or("").to_string(),
                    part["error"].as_str().unwrap_or("").to_string(),
                )
            })
            .collect()
    };
    for named in [
        sok.display().to_string(),
        "/private/tmp/gone/soksak.app/Contents/MacOS/sok".to_string(),
    ] {
        let entry = json!({"hooks": {"SessionStart": [{"matcher": "", "hooks": [{"type": "command", "command": format!("[ -n \"$SOKSAK_CONFIG_DIR\" ] || exit 0; exec {named} role identity --soksak-hook")}]}]}});
        std::fs::write(settings_file(&machine), format!("{entry}\n")).expect("settings");
        let check = run_sok(&sok, &["setup", "check"], &variables);
        assert_eq!(
            hook_state(&check.stdout),
            vec![("missing".to_string(), "differs".to_string(), String::new())],
            "{named}: {}",
            check.stdout
        );
        let install = run_sok(&sok, &["setup", "install", "hook"], &variables);
        assert_eq!(
            (install.code, install.stderr.as_str()),
            (0, ""),
            "{named}: {}",
            install.stdout
        );
        assert_eq!(
            soksak_entries(&settings_file(&machine)),
            vec![("SessionStart".to_string(), shared_hook_entry("claude"))],
            "{named}"
        );
        let check = run_sok(&sok, &["setup", "check"], &variables);
        assert_eq!(
            hook_state(&check.stdout),
            vec![("ok".to_string(), String::new(), String::new())],
            "{named}: {}",
            check.stdout
        );
    }
}
