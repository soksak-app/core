//! Checks `sok open <url>` (docs/spec/cli.md#opening-an-address) with the built sok, the shared cases of docs/spec/cases/url-open.json and the endpoint cases sok-open-*. The tests mirror
//! the Go tests of packages/sok/go/tests/open_test.go: the same names in Rust form, the same inputs and the same expected results.

use std::process::{Command, Stdio};

#[path = "support/folder.rs"]
mod folder;

#[path = "support/case_player.rs"]
mod case_player;
#[path = "support/platform/system.rs"]
mod system;

use case_player::{play_case, play_case_with_text};

use folder::Folder;

/// The address that the cases open.
const ADDRESS: &str = "http://127.0.0.1:47391/authorize?client=a&state=b";

/// Runs `sok open` with `BROWSER_TARGET` set to `target`, or unset for None, and returns the status and both outputs.
fn run_open(target: Option<&str>, args: &[&str]) -> (i32, String, String) {
    let home = Folder::new("open-home");
    let mut command = Command::new(env!("CARGO_BIN_EXE_sok"));
    command
        .arg("open")
        .args(args)
        .env_clear()
        .env("HOME", home.path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(target) = target {
        command.env("BROWSER_TARGET", target);
    }
    // An address is opened by a process of a surface, whose environment names the configuration directory.
    if let Some(at) = args.iter().position(|arg| *arg == "--config-dir") {
        command.env("SOKSAK_CONFIG_DIR", args[at + 1]);
    }
    let output = command.output().expect("sok runs");
    (
        output.status.code().expect("exit status"),
        String::from_utf8(output.stdout).expect("stdout"),
        String::from_utf8(output.stderr).expect("stderr"),
    )
}

// contract: cli.open.checks-before-connecting
#[test]
fn open_refuses_an_address_that_is_not_http_before_connecting() {
    let config = Folder::new("open-config");
    let dir = config.path().display().to_string();
    let long = format!("http://host/{}", "a".repeat(8192));
    for address in [
        "file:///etc/hosts",
        "javascript:alert(1)",
        "http://",
        "https:///path",
        "http://a b",
        "ftp://host/x",
        "-x",
        long.as_str(),
    ] {
        let (code, stdout, stderr) = run_open(None, &["--config-dir", &dir, address]);
        let want =
            format!("sok: open: {address} is not an http or https address\nusage: sok <command>");
        assert!(
            code == 2 && stdout.is_empty() && stderr.starts_with(&want),
            "{address:?}: code {code} stdout {stdout:?} stderr {stderr:?}"
        );
    }
    for args in [vec![], vec!["http://a/", "http://b/"]] {
        let mut all = vec!["--config-dir", dir.as_str()];
        all.extend(args.iter());
        let (code, _, stderr) = run_open(None, &all);
        assert!(
            code == 2 && stderr.starts_with("sok: open takes one http or https address\n"),
            "{args:?}: code {code} stderr {stderr:?}"
        );
    }
    for option in ["--window", "--surface"] {
        let (code, _, stderr) = run_open(None, &["--config-dir", &dir, "http://a/", option, "x"]);
        assert!(
            code == 2 && stderr.starts_with(&format!("sok: unknown option {option}\n")),
            "{option}: code {code} stderr {stderr:?}"
        );
    }
}

/// The shared case file of the targets and addresses of core.url.open (docs/spec/cases/url-open.json).
fn url_open_cases() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/spec/cases/url-open.json"
    );
    let text = std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{path}: {error}"));
    serde_json::from_str(&text).expect("url-open.json is JSON")
}

/// The failure of sok open whose address and target passed the checks, in a configuration directory without an application.
const NOT_RUNNING: &str =
    "sok: open requires a running application, which answers the surface of this process\n";

// contract: cli.open.checks-before-connecting
#[test]
fn open_checks_every_target_of_the_shared_cases_before_connecting() {
    let config = Folder::new("open-config");
    let dir = config.path().display().to_string();
    let cases = url_open_cases();
    let targets = cases["targets"].as_array().expect("targets");
    assert!(!targets.is_empty(), "url-open.json holds no target");
    for entry in targets {
        let target = entry["target"].as_str().expect("target");
        let (code, stdout, stderr) = run_open(
            Some(target),
            &["--config-dir", &dir, "https://example.com/"],
        );
        match entry["refused"].as_str() {
            None => assert!(
                code == 1 && stdout.is_empty() && stderr == NOT_RUNNING,
                "accepted target {target:?}: code {code} stdout {stdout:?} stderr {stderr:?}"
            ),
            Some(reason) => {
                let want =
                    format!("sok: open: BROWSER_TARGET {target}: {reason}\nusage: sok <command>");
                assert!(
                    code == 2 && stdout.is_empty() && stderr.starts_with(&want),
                    "{target:?}: code {code} stdout {stdout:?} stderr {stderr:?}, want {want:?}"
                );
            }
        }
    }
}

// contract: cli.open.checks-before-connecting
#[test]
fn open_checks_every_address_of_the_shared_cases_before_connecting() {
    let config = Folder::new("open-config");
    let dir = config.path().display().to_string();
    let cases = url_open_cases();
    let addresses = cases["addresses"].as_array().expect("addresses");
    assert!(!addresses.is_empty(), "url-open.json holds no address");
    for entry in addresses {
        let url = entry["url"].as_str().expect("url");
        let (code, stdout, stderr) = run_open(None, &["--config-dir", &dir, url]);
        if entry["accepted"] == serde_json::Value::Bool(true) {
            assert!(
                code == 1 && stdout.is_empty() && stderr == NOT_RUNNING,
                "accepted address {url:?}: code {code} stdout {stdout:?} stderr {stderr:?}"
            );
        } else {
            let want =
                format!("sok: open: {url} is not an http or https address\nusage: sok <command>");
            assert!(
                code == 2 && stdout.is_empty() && stderr.starts_with(&want),
                "{url:?}: code {code} stdout {stdout:?} stderr {stderr:?}"
            );
        }
    }
}

// contract: cli.open.target-runs-layout-open
#[test]
fn open_without_a_target_runs_core_url_open_without_a_target() {
    let player = play_case("sok-open-modal");
    let (code, stdout, stderr) = run_open(None, &["--config-dir", &player.dir(), ADDRESS]);
    let want = "{\n  \"target\": \"modal\",\n  \"plugin\": \"browser\",\n  \"card\": null,\n  \"tab\": \"dialog/main/browser/@modal-1\"\n}\n";
    assert!(
        code == 0 && stdout == want,
        "code {code} stdout {stdout:?} stderr {stderr:?}"
    );
}

// contract: cli.open.target-runs-layout-open
#[test]
fn open_runs_core_url_open_with_the_target_tab() {
    let player = play_case("sok-open-tab");
    let (code, stdout, stderr) = run_open(Some("tab"), &["--config-dir", &player.dir(), ADDRESS]);
    let want = "{\n  \"target\": \"tab\",\n  \"plugin\": \"browser\",\n  \"card\": \"card-1\",\n  \"tab\": \"tab-21\"\n}\n";
    assert!(
        code == 0 && stdout == want,
        "code {code} stdout {stdout:?} stderr {stderr:?}"
    );
}

// contract: cli.open.target-runs-layout-open
#[test]
fn open_from_a_tab_overlay_runs_core_url_open_in_its_window() {
    let player = play_case("sok-open-split");
    let (code, stdout, stderr) = run_open(
        Some("split:bottom"),
        &["--config-dir", &player.dir(), ADDRESS],
    );
    let want = "{\n  \"target\": \"tab\",\n  \"plugin\": \"browser\",\n  \"card\": \"card-7\",\n  \"tab\": \"tab-22\"\n}\n";
    assert!(
        code == 0 && stdout == want,
        "code {code} stdout {stdout:?} stderr {stderr:?}"
    );
}

// contract: cli.open.target-runs-layout-open
#[test]
fn open_passes_browser_target_as_it_is_to_the_command() {
    let player = play_case("sok-open-card");
    let (code, stdout, stderr) = run_open(
        Some("modal,tab=card:card-2,plugin=web2"),
        &["--config-dir", &player.dir(), ADDRESS],
    );
    let want = "{\n  \"target\": \"modal\",\n  \"plugin\": \"web2\",\n  \"card\": null,\n  \"tab\": \"dialog/main/web2/@modal-1\"\n}\n";
    assert!(
        code == 0 && stdout == want,
        "code {code} stdout {stdout:?} stderr {stderr:?}"
    );
}

// contract: cli.open.window-of-the-process
#[test]
fn open_fails_with_the_refusal_of_the_command_or_without_a_surface() {
    let refusal = "process 1 is not a process of a surface";
    let player = play_case_with_text("sok-open-refused", "refusal", refusal);
    for want in [
        "sok: the window has no web plugin (-32000)\n".to_string(),
        format!("sok: open: {refusal}\n"),
    ] {
        let (code, stdout, stderr) = run_open(None, &["--config-dir", &player.dir(), ADDRESS]);
        assert!(
            code == 1 && stdout.is_empty() && stderr == want,
            "code {code} stdout {stdout:?} stderr {stderr:?}, want {want:?}"
        );
    }
    assert_eq!(
        player.methods().join(" "),
        "agent.surface surface.window command.run agent.surface"
    );
}

// contract: cli.open.checks-before-connecting
#[test]
fn open_without_a_running_application_fails() {
    let config = Folder::new("open-config");
    let (code, stdout, stderr) = run_open(
        None,
        &[
            "--config-dir",
            &config.path().display().to_string(),
            ADDRESS,
        ],
    );
    assert!(
        code == 1
            && stdout.is_empty()
            && stderr
                == "sok: open requires a running application, which answers the surface of this process\n",
        "code {code} stdout {stdout:?} stderr {stderr:?}"
    );
}
