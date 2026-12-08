//! Tests of the account runs and the account homes of a plugin (docs/spec/native-surfaces.md#account-runs). Each test starts real programs without a
//! shell and carries the contract row that it checks.

use std::ffi::OsString;
use std::path::Path;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use crate::account_run::{Move, Record, accounts_root, copy_home, create, homes, move_homes};
use crate::program_run::{Declaration, Declarations, End, Finished, ProgramRuns, Request, Slot};

use crate::test_folder as folder;

const PLUGIN: &str = "plugin-a";

fn declarations(program: &str) -> Declarations {
    Declarations::from([(
        "account-status".to_string(),
        Declaration {
            program: program.to_string(),
            slots: vec![
                Slot::Pattern("[a-z][a-z0-9-]*".to_string()),
                Slot::Pattern("/.+".to_string()),
            ],
        },
    )])
}

/// An account run of plugin in the data folder data, whose plugin folder is the folder plugin of data.
fn account_request(plugin: &str, run: u64, data: &Path, program: &str, home: &Path) -> Request {
    Request {
        surface: plugin.to_string(),
        plugin: plugin.to_string(),
        id: run,
        name: "account-status".to_string(),
        args: vec!["claude".to_string(), home.to_string_lossy().into_owned()],
        project: Some(data.to_path_buf()),
        plugin_folder: Ok(data.join("plugin")),
        environment: vec![("PATH".into(), OsString::from("/usr/bin:/bin"))],
        account: Some(declarations(program)),
    }
}

fn plugin_script(data: &Path, body: &str) {
    let path = data.join("plugin/bin/account");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    crate::platform::current()
        .unwrap()
        .set_file_mode(&path, 0o755)
        .unwrap();
}

/// A program that writes its working folder to the file of its second argument and waits for its background child.
const HOLDING: &str = "pwd > \"$2\"\nsleep 60 & wait";

fn start(
    runs: &Arc<ProgramRuns>,
    plugin: &str,
    run: u64,
    data: &Path,
    marker: &Path,
) -> JoinHandle<Result<Finished, String>> {
    let runs = Arc::clone(runs);
    let request = account_request(plugin, run, data, "plugin:bin/account", marker);
    std::thread::spawn(move || runs.run(request))
}

fn wait_for(marker: &Path) -> String {
    // The start of the program is judged by its marker and by nothing else: no timer judges it, and the limit of the test bounds the
    // wait (docs/spec/verification.md#agent-verification-rules). A new program file can take seconds to start on a loaded machine.
    loop {
        if let Ok(text) = std::fs::read_to_string(marker)
            && let Some(line) = text.strip_suffix('\n')
        {
            return line.to_string();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

// contract: account.run.working-folder-is-the-plugin-data-folder
#[test]
fn an_account_run_starts_in_the_plugin_data_folder() {
    let data = folder::Folder::new();
    plugin_script(data.path(), "pwd\necho \"$1\"");
    let runs = ProgramRuns::new();
    let home = data.path().join("accounts/account-1");
    let finished = runs
        .run(account_request(
            PLUGIN,
            1,
            data.path(),
            "plugin:bin/account",
            &home,
        ))
        .unwrap();
    let real = dunce::canonicalize(data.path()).unwrap();
    assert_eq!(
        finished.stdout.text,
        format!("{}\nclaude\n", real.display())
    );
    let refused = runs
        .run(Request {
            args: vec!["Claude".to_string(), "/h".to_string()],
            ..account_request(PLUGIN, 2, data.path(), "plugin:bin/account", &home)
        })
        .unwrap_err();
    assert_eq!(
        refused,
        "program account-status argument 1 Claude does not match its pattern"
    );
}

// contract: account.run.refuses-a-path-program
#[test]
fn an_account_run_refuses_a_program_path() {
    let data = folder::Folder::new();
    let runs = ProgramRuns::new();
    let error = runs
        .run(account_request(
            PLUGIN,
            1,
            data.path(),
            "bin/account",
            &data.path().join("h"),
        ))
        .unwrap_err();
    assert_eq!(
        error,
        "program account-status must be a plugin path or a bare name in an account run"
    );
}

// contract: account.run.refuses-fifth-open-run, account.run.refuses-an-open-run-identifier, account.run.window-close-ends-the-run
#[test]
fn the_fifth_and_a_repeated_account_run_are_refused_and_the_window_ends_the_rest() {
    let data = folder::Folder::new();
    plugin_script(data.path(), HOLDING);
    let runs = Arc::new(ProgramRuns::new());
    let markers: Vec<_> = (1..=4)
        .map(|run| data.path().join(format!("marker-{run}")))
        .collect();
    let handles: Vec<_> = markers
        .iter()
        .enumerate()
        .map(|(index, marker)| start(&runs, PLUGIN, index as u64 + 1, data.path(), marker))
        .collect();
    for marker in &markers {
        wait_for(marker);
    }
    let fifth = runs
        .run(account_request(
            PLUGIN,
            5,
            data.path(),
            "plugin:bin/account",
            &data.path().join("m5"),
        ))
        .unwrap_err();
    assert_eq!(fifth, "program run: 4 runs are open on plugin plugin-a");
    let other = start(
        &runs,
        "plugin-b",
        1,
        data.path(),
        &data.path().join("other"),
    );
    wait_for(&data.path().join("other"));
    // The end of a surface of the same name leaves the account run open, so its run identifier stays refused.
    runs.end_surface("plugin-b");
    runs.end_view("plugin-b");
    let again = runs
        .run(account_request(
            "plugin-b",
            1,
            data.path(),
            "plugin:bin/account",
            &data.path().join("m7"),
        ))
        .unwrap_err();
    assert_eq!(
        again,
        "program run: run 1 is already open on plugin plugin-b"
    );
    runs.end_window();
    assert_eq!(other.join().unwrap().unwrap().end, Some(End::WindowClosed));
    for handle in handles {
        assert_eq!(handle.join().unwrap().unwrap().end, Some(End::WindowClosed));
    }
}

// contract: account.run.cancel-is-idempotent
#[test]
fn a_repeated_account_run_cancel_ends_the_run_once() {
    let data = folder::Folder::new();
    plugin_script(data.path(), HOLDING);
    let runs = Arc::new(ProgramRuns::new());
    let marker = data.path().join("marker");
    let handle = start(&runs, PLUGIN, 1, data.path(), &marker);
    wait_for(&marker);
    runs.cancel(PLUGIN, 1);
    runs.cancel_account(PLUGIN, 9);
    assert!(
        !handle.is_finished(),
        "another cancel ended the account run"
    );
    runs.cancel_account(PLUGIN, 1);
    runs.cancel_account(PLUGIN, 1);
    assert_eq!(handle.join().unwrap().unwrap().end, Some(End::Cancelled));
}

fn record(id: &str, kind: &str) -> Record {
    Record {
        id: id.to_string(),
        kind: kind.to_string(),
    }
}

fn mode_of(path: &Path) -> u32 {
    crate::platform::current().unwrap().file_mode(path).unwrap() & 0o777
}

fn kind_of(home: &Path) -> String {
    std::fs::read_to_string(home.join(".soksak-account.json")).unwrap()
}

// contract: account.home.is-one-folder-for-every-application
// Two applications with their own configuration directories name the same home of an account, so a login that one of them makes
// in the home is the login of the other, and an add of the same account in the other application keeps it.
#[test]
fn two_applications_name_one_home_of_an_account() {
    let (shared, first, second) = (
        folder::Folder::new(),
        folder::Folder::new(),
        folder::Folder::new(),
    );
    let root = shared.path().join("accounts");
    let records = [record("work", "claude")];
    create(&root, "agents", "work", "claude").unwrap();
    let homes_of_first = homes(&root, first.path(), "agents", &records).unwrap();
    let folder = root.join("agents");
    assert_eq!(homes_of_first["folder"], folder.to_string_lossy().as_ref());
    std::fs::write(folder.join("work/login.json"), "login").unwrap();
    let homes_of_second = homes(&root, second.path(), "agents", &records).unwrap();
    assert_eq!(homes_of_second, homes_of_first);
    create(&root, "agents", "work", "claude").unwrap();
    assert_eq!(
        std::fs::read_to_string(folder.join("work/login.json")).unwrap(),
        "login"
    );
}

// contract: account.home.shared-root-of-the-system
// The shared root is SOKSAK_ACCOUNTS_DIR when the process has it, soksak/accounts of the user data folder otherwise, and a value
// that is not an absolute path is refused.
#[test]
fn the_shared_root_is_the_variable_or_the_user_data_folder() {
    let unused = || -> Result<std::path::PathBuf, String> { panic!("the data folder was read") };
    assert_eq!(
        accounts_root(Some("/data/accounts/".into()), unused).unwrap(),
        Path::new("/data/accounts")
    );
    for value in ["", "accounts"] {
        assert_eq!(
            accounts_root(Some(value.into()), unused).unwrap_err(),
            format!("SOKSAK_ACCOUNTS_DIR {value} is not an absolute path")
        );
    }
    assert_eq!(
        accounts_root(None, || Ok("/home/person/.local/share".into())).unwrap(),
        Path::new("/home/person/.local/share/soksak/accounts")
    );
    assert_eq!(
        accounts_root(None, || Err("no data folder".to_string())).unwrap_err(),
        "no data folder"
    );
}

// contract: account.home.creates-a-private-folder
#[test]
fn an_account_home_is_created_private_with_its_kind() {
    let shared = folder::Folder::new();
    let root = shared.path().join("soksak/accounts");
    create(&root, "agents", "work", "claude").unwrap();
    let home = root.join("agents/work");
    for folder in [root.clone(), root.join("agents"), home.clone()] {
        assert_eq!(mode_of(&folder), 0o700, "{}", folder.display());
    }
    assert_eq!(kind_of(&home), "{\"format\":1,\"kind\":\"claude\"}\n");
    assert_eq!(mode_of(&home.join(".soksak-account.json")), 0o600);
}

// contract: account.home.reuses-a-home-of-the-same-kind
#[test]
fn an_account_home_of_the_same_kind_is_reused_and_of_another_kind_refused() {
    let shared = folder::Folder::new();
    let root = shared.path();
    let platform = crate::platform::current().unwrap();
    create(root, "agents", "work", "claude").unwrap();
    let home = root.join("agents/work");
    std::fs::write(home.join("login.json"), "login").unwrap();
    platform.set_file_mode(&home, 0o755).unwrap();
    create(root, "agents", "work", "claude").unwrap();
    assert_eq!(
        std::fs::read_to_string(home.join("login.json")).unwrap(),
        "login"
    );
    assert_eq!(mode_of(&home), 0o700);
    assert_eq!(
        create(root, "agents", "work", "codex").unwrap_err(),
        "the home of account work holds an account of kind claude"
    );
    let empty = root.join("agents/empty");
    std::fs::create_dir_all(&empty).unwrap();
    create(root, "agents", "empty", "codex").unwrap();
    assert_eq!(kind_of(&empty), "{\"format\":1,\"kind\":\"codex\"}\n");
    let unknown = root.join("agents/unknown");
    std::fs::create_dir_all(&unknown).unwrap();
    std::fs::write(unknown.join("login.json"), "").unwrap();
    assert_eq!(
        create(root, "agents", "unknown", "claude").unwrap_err(),
        "the home of account unknown records no kind"
    );
    std::fs::write(unknown.join(".soksak-account.json"), r#"{"kind":"claude"}"#).unwrap();
    assert_eq!(
        create(root, "agents", "unknown", "claude").unwrap_err(),
        "account home unknown: .soksak-account.json is not {format: 1, kind}"
    );
}

// contract: account.home.moves-the-home-of-the-data-folder
// The home of an earlier version that a record names moves into the shared root with its files and receives its kind and mode
// 0700; a second read changes nothing, and a folder that no record names stays.
#[test]
fn account_homes_move_the_home_of_the_data_folder_once() {
    let (shared, config) = (folder::Folder::new(), folder::Folder::new());
    let root = shared.path().join("accounts");
    let earlier = config.path().join("plugin-data/agents/accounts");
    for id in ["work", "removed"] {
        std::fs::create_dir_all(earlier.join(id)).unwrap();
        std::fs::write(earlier.join(id).join("login.json"), id).unwrap();
    }
    let records = [record("work", "claude"), record("personal", "codex")];
    let (folder, moves) = move_homes(&root, config.path(), "agents", &records);
    let home = root.join("agents/work");
    assert_eq!(folder.unwrap(), root.join("agents"));
    assert_eq!(
        moves.unwrap(),
        [Move {
            id: "work".to_string(),
            from: earlier.join("work"),
            home: home.clone(),
            result: "rename",
        }]
    );
    assert_eq!(
        std::fs::read_to_string(home.join("login.json")).unwrap(),
        "work"
    );
    assert_eq!(kind_of(&home), "{\"format\":1,\"kind\":\"claude\"}\n");
    assert_eq!(mode_of(&home), 0o700);
    assert!(!earlier.join("work").exists());
    assert!(earlier.join("removed/login.json").exists());
    let (_, moves) = move_homes(&root, config.path(), "agents", &records);
    assert!(moves.unwrap().is_empty(), "a second read moved a home");
    assert_eq!(
        homes(&root, config.path(), "agents", &records).unwrap(),
        serde_json::json!({"folder": root.join("agents").to_string_lossy()})
    );
}

// contract: account.home.keeps-both-homes
#[test]
fn account_homes_keep_both_homes_when_the_shared_root_holds_one() {
    let (shared, config) = (folder::Folder::new(), folder::Folder::new());
    let root = shared.path();
    create(root, "agents", "work", "claude").unwrap();
    let from = config.path().join("plugin-data/agents/accounts/work");
    std::fs::create_dir_all(&from).unwrap();
    std::fs::write(from.join("login.json"), "earlier").unwrap();
    let (_, moves) = move_homes(root, config.path(), "agents", &[record("work", "claude")]);
    let home = root.join("agents/work");
    assert_eq!(
        moves.unwrap(),
        [Move {
            id: "work".to_string(),
            from: from.clone(),
            home: home.clone(),
            result: "kept",
        }]
    );
    assert!(!home.join("login.json").exists());
    assert_eq!(
        std::fs::read_to_string(from.join("login.json")).unwrap(),
        "earlier"
    );
}

// contract: account.home.copies-to-another-volume
// A home that moves to another volume is copied with its folders, the modes of its files and its symbolic links.
#[test]
fn a_copied_home_keeps_its_files_their_modes_and_its_links() {
    let (source, target) = (folder::Folder::new(), folder::Folder::new());
    let platform = crate::platform::current().unwrap();
    let (from, to) = (source.path().join("work"), target.path().join("work"));
    std::fs::create_dir_all(from.join("sessions")).unwrap();
    for (name, mode) in [("login.json", 0o600), ("sessions/run.sh", 0o755)] {
        std::fs::write(from.join(name), name).unwrap();
        platform.set_file_mode(&from.join(name), mode).unwrap();
    }
    platform
        .symbolic_link(Path::new("login.json"), &from.join("current"))
        .unwrap();
    copy_home(&from, &to).unwrap();
    for (name, mode) in [
        ("login.json", 0o600),
        ("sessions/run.sh", 0o755),
        ("sessions", 0o700),
        ("", 0o700),
    ] {
        assert_eq!(mode_of(&to.join(name)), mode, "{name}");
    }
    assert_eq!(
        std::fs::read_to_string(to.join("sessions/run.sh")).unwrap(),
        "sessions/run.sh"
    );
    assert_eq!(
        std::fs::read_link(to.join("current")).unwrap(),
        Path::new("login.json")
    );
}

// contract: account.home.refuses-an-identifier
#[test]
fn an_account_home_refuses_an_identifier_a_kind_and_a_plugin() {
    let (shared, config, accepted) = (
        folder::Folder::new(),
        folder::Folder::new(),
        folder::Folder::new(),
    );
    let root = shared.path();
    for id in [
        "work",
        "9",
        "_",
        "-",
        "work_2-b",
        "a234567890123456789012345678901234567890",
    ] {
        create(accepted.path(), "plugin-x", id, "claude").unwrap();
    }
    for id in [
        "",
        "Account",
        "../x",
        "a/b",
        "a.b",
        "a b",
        "a2345678901234567890123456789012345678901",
    ] {
        let want = format!("account home {id} is not an account identifier");
        assert_eq!(create(root, "plugin-x", id, "claude").unwrap_err(), want);
        assert_eq!(
            homes(root, config.path(), "plugin-x", &[record(id, "claude")]).unwrap_err(),
            want
        );
    }
    for kind in ["", "Claude", "../x"] {
        assert_eq!(
            create(root, "plugin-x", "work", kind).unwrap_err(),
            format!("account home: kind {kind} is not a kind")
        );
    }
    for plugin in ["..", "a/b", "X"] {
        let want = format!("account home: plugin {plugin} is not a plugin identifier");
        assert_eq!(
            create(root, plugin, "account-1", "claude").unwrap_err(),
            want
        );
        assert_eq!(homes(root, config.path(), plugin, &[]).unwrap_err(), want);
    }
    assert_eq!(
        create(Path::new("accounts"), "plugin-x", "work", "claude").unwrap_err(),
        "SOKSAK_ACCOUNTS_DIR accounts is not an absolute path"
    );
    for folder in [root, config.path()] {
        assert_eq!(std::fs::read_dir(folder).unwrap().count(), 0);
    }
}
