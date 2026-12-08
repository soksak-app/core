//! Tests of the account runs and the account homes of a plugin (docs/spec/native-surfaces.md#account-runs). Each test starts real
//! programs without a shell and carries the contract row that it checks. The program of a run is this test binary in a program
//! child role (program_child_test.rs), placed in the plugin folder, which runs on every system.

use std::ffi::OsString;
use std::path::Path;
use std::sync::Arc;
use std::thread::JoinHandle;

use crate::account_run::{create, homes, remove};
use crate::program_child_test::{
    child_environment, place_child_program, program_file, start_group_run,
};
use crate::program_run::{Declaration, Declarations, End, Finished, ProgramRuns, Request, Slot};

use crate::test_folder as folder;

const PLUGIN: &str = "plugin-a";

/// The home that an account run names, a literal path as the Go tests write it: the pattern of its slot takes a path with a
/// leading `/`, and the program of a test does not read it.
const HOME: &str = "/data/plugin-x/accounts/account-1";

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

/// Places the program child in the folder `plugin/bin` of data under the program file name of `account` and answers its plugin
/// path.
fn plugin_program(data: &Path) -> String {
    let name = program_file("account");
    place_child_program(&data.join("plugin").join("bin"), &name);
    format!("plugin:bin/{name}")
}

/// An account run of plugin in the data folder data, whose plugin folder is the folder plugin of data, with the program child in
/// the role and the arguments `claude` and home.
fn account_request(
    plugin: &str,
    run: u64,
    data: &Path,
    program: &str,
    role: &str,
    home: &str,
) -> Request {
    Request {
        surface: plugin.to_string(),
        plugin: plugin.to_string(),
        id: run,
        name: "account-status".to_string(),
        args: vec!["claude".to_string(), home.to_string()],
        project: Some(data.to_path_buf()),
        plugin_folder: Ok(data.join("plugin")),
        environment: child_environment(role, vec![("PATH".into(), OsString::new())]),
        account: Some(declarations(program)),
    }
}

/// Starts an account run of plugin in the group role and returns after the role started its sleeper.
fn start(
    runs: &Arc<ProgramRuns>,
    plugin: &str,
    run: u64,
    data: &Path,
    program: &str,
) -> JoinHandle<Result<Finished, String>> {
    start_group_run(
        runs,
        &data.join(format!("started-{plugin}-{run}")),
        |role| account_request(plugin, run, data, program, &role, HOME),
    )
}

// contract: account.run.working-folder-is-the-plugin-data-folder
#[test]
fn an_account_run_starts_in_the_plugin_data_folder() {
    let data = folder::Folder::new();
    let program = plugin_program(data.path());
    let runs = ProgramRuns::new();
    let finished = runs
        .run(account_request(
            PLUGIN,
            1,
            data.path(),
            &program,
            "directory",
            HOME,
        ))
        .unwrap();
    let real = dunce::canonicalize(data.path()).unwrap();
    assert_eq!(finished.stdout.text, format!("{}\n", real.display()));
    let finished = runs
        .run(account_request(
            PLUGIN,
            2,
            data.path(),
            &program,
            "arguments",
            HOME,
        ))
        .unwrap();
    assert_eq!(finished.stdout.text, format!("claude\n{HOME}\n"));
    let refused = runs
        .run(Request {
            args: vec!["Claude".to_string(), "/h".to_string()],
            ..account_request(PLUGIN, 3, data.path(), &program, "arguments", HOME)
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
            "arguments",
            HOME,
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
    let program = plugin_program(data.path());
    let runs = Arc::new(ProgramRuns::new());
    let handles: Vec<_> = (1..=4)
        .map(|run| start(&runs, PLUGIN, run, data.path(), &program))
        .collect();
    let fifth = runs
        .run(account_request(
            PLUGIN,
            5,
            data.path(),
            &program,
            "say:fifth",
            HOME,
        ))
        .unwrap_err();
    assert_eq!(fifth, "program run: 4 runs are open on plugin plugin-a");
    let other = start(&runs, "plugin-b", 1, data.path(), &program);
    // The end of a surface of the same name leaves the account run open, so its run identifier stays refused.
    runs.end_surface("plugin-b");
    runs.end_view("plugin-b");
    let again = runs
        .run(account_request(
            "plugin-b",
            1,
            data.path(),
            &program,
            "say:again",
            HOME,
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
    let program = plugin_program(data.path());
    let runs = Arc::new(ProgramRuns::new());
    let handle = start(&runs, PLUGIN, 1, data.path(), &program);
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

fn names(config: &std::path::Path) -> Vec<String> {
    let listed = homes(config, "plugin-x").unwrap();
    serde_json::from_value(listed["names"].clone()).unwrap()
}

// contract: account.home.lists-the-folders, account.home.creates-a-private-folder
#[test]
fn account_homes_are_listed_created_and_removed() {
    let config = folder::Folder::new();
    let listed = homes(config.path(), "plugin-x").unwrap();
    let accounts = config
        .path()
        .join("plugin-data")
        .join("plugin-x")
        .join("accounts");
    assert_eq!(listed["folder"], accounts.to_string_lossy().as_ref());
    assert!(names(config.path()).is_empty());
    for id in ["account-2", "account-1"] {
        create(config.path(), "plugin-x", id).unwrap();
    }
    std::fs::write(accounts.join("note"), "").unwrap();
    let mode = crate::platform::current()
        .unwrap()
        .file_mode(&accounts.join("account-1"))
        .unwrap();
    assert_eq!(mode & 0o777, 0o700);
    std::fs::write(accounts.join("account-1/settings.json"), "{}").unwrap();
    assert_eq!(names(config.path()), ["account-1", "account-2"]);
    remove(config.path(), "plugin-x", "account-1").unwrap();
    remove(config.path(), "plugin-x", "account-1").unwrap();
    assert_eq!(names(config.path()), ["account-2"]);
}

// contract: account.home.refuses-an-identifier
#[test]
fn an_account_home_refuses_an_identifier_and_a_plugin() {
    let config = folder::Folder::new();
    let accepted = folder::Folder::new();
    for id in [
        "work",
        "9",
        "_",
        "-",
        "work_2-b",
        "a234567890123456789012345678901234567890",
    ] {
        create(accepted.path(), "plugin-x", id).unwrap();
        remove(accepted.path(), "plugin-x", id).unwrap();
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
        assert_eq!(create(config.path(), "plugin-x", id).unwrap_err(), want);
        assert_eq!(remove(config.path(), "plugin-x", id).unwrap_err(), want);
    }
    for plugin in ["..", "a/b", "X"] {
        let want = format!("account home: plugin {plugin} is not a plugin identifier");
        assert_eq!(
            create(config.path(), plugin, "account-1").unwrap_err(),
            want
        );
        assert_eq!(homes(config.path(), plugin).unwrap_err(), want);
    }
    assert_eq!(std::fs::read_dir(config.path()).unwrap().count(), 0);
}
