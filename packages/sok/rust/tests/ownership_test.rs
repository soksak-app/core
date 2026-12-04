//! The ownership of the configuration directory for the duration of a write of a plugin command of the command line
//! (docs/spec/installation.md). The same cases run in the Go host.

use std::fs;
use std::path::Path;

use soksak_sok::plugins::run_plugin_action;

#[path = "support/folder.rs"]
mod folder;

use folder::Folder;

fn write_raw(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// The current form of plugins/installed.json with two plugins and their folders.
fn installed_of_two_plugins(config: &Path) {
    write_raw(
        &config.join("plugins/installed.json"),
        r#"{"format": 3, "plugins": {"probe": {"version": "0.0.4", "path": "plugins/probe/0.0.4", "enabled": true, "sidecars": {}}, "probe2": {"version": "0.0.2", "path": "plugins/probe2/0.0.2", "enabled": true, "sidecars": {}}}, "sidecars": {}}"#,
    );
    for (id, version, name) in [
        ("probe", "0.0.4", "@scope/plugin-probe"),
        ("probe2", "0.0.2", "@scope/plugin-probe2"),
    ] {
        let plugin = config.join("plugins").join(id).join(version);
        fs::create_dir_all(&plugin).unwrap();
        write_raw(
            &plugin.join("package.json"),
            &format!(r#"{{"name":"{name}"}}"#),
        );
        write_raw(&plugin.join("plugin.json"), &format!(r#"{{"id":"{id}"}}"#));
    }
}

/// The command line run of the plugins tests, with the configuration directory of the test.
fn run_cli(config: &Path, args: &[&str]) -> (i32, String, String) {
    let mut full: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    full.push("--config-dir".into());
    full.push(config.display().to_string());
    let (mut stdout, mut stderr) = (vec![], vec![]);
    let options = soksak_sok::Options {
        identifier: "com.soksak.test",
        core_version: "0.0.2",
        config_dir_variable: None,
    };
    let code = soksak_sok::run(&full, &mut stdout, &mut stderr, &options);
    (
        code,
        String::from_utf8(stdout).expect("stdout"),
        String::from_utf8(stderr).expect("stderr"),
    )
}

/// The owner of a live process in the form of the host: the process identifier and the boot identifier of its run.
fn owner_text() -> String {
    format!(
        r#"{{"pid":{},"boot":"1700000000-{}"}}"#,
        std::process::id(),
        std::process::id()
    )
}

/// Opens process.lock of the configuration directory and takes the lock of the platform on it, the lock that a running host
/// holds (docs/spec/endpoint.md#discovery). The lock is held until the returned file closes.
fn hold_process_lock(config: &Path) -> fs::File {
    let path = config.join("process.lock");
    let owner = fs::File::open(&path).unwrap();
    let held = soksak_sok::platform::current()
        .unwrap()
        .try_lock_file(&owner, &path)
        .unwrap();
    assert!(held, "another open file holds process.lock");
    owner
}

// contract: cli.plugin.writing-commands-own-the-configuration
#[test]
fn a_plugin_command_refuses_while_another_process_owns_the_configuration() {
    let config = Folder::new("own-refuse");
    fs::create_dir_all(config.join("plugins")).unwrap();
    installed_of_two_plugins(&config);
    // A live process (this test) owns the configuration directory through its advisory lock, as a running host does.
    fs::write(config.join("process.lock"), owner_text()).unwrap();
    let _owner = hold_process_lock(&config);
    let (code, _, stderr) = run_cli(&config, &["plugin", "disable", "probe"]);
    assert_eq!(code, 1, "{stderr}");
    let want = format!(
        "sok: configuration directory {} is already owned by process {}\n",
        config.display(),
        std::process::id()
    );
    assert_eq!(stderr, want);
    fs::remove_file(config.join("process.lock")).unwrap();
}

// contract: cli.plugin.writing-commands-own-the-configuration
#[test]
fn a_writing_command_releases_the_configuration_when_it_ends() {
    let config = Folder::new("own-release");
    installed_of_two_plugins(&config);
    let (code, _, stderr) = run_cli(&config, &["plugin", "disable", "probe"]);
    assert_eq!(code, 0, "{stderr}");
    assert!(!config.join("process.lock").exists(), "the lock stayed");
    // A second command runs at once: the first released the configuration when it ended.
    let (code, _, stderr) = run_cli(&config, &["plugin", "disable", "probe2"]);
    assert_eq!(code, 0, "{stderr}");
    let installed: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(config.join("plugins/installed.json")).unwrap())
            .unwrap();
    assert_eq!(
        installed["plugins"]["probe"]["enabled"],
        serde_json::Value::Bool(false),
        "the second command did not see the first command's write"
    );
}

// contract: cli.plugin.host-entry-takes-no-lock
// The host calls run_plugin_action inside its own ownership of the configuration directory, so that entry takes no
// lock: a host that holds process.lock for its lifetime still runs its plugin operations.
#[test]
fn run_plugin_action_takes_no_lock_beside_a_live_owner() {
    let config = Folder::new("own-host");
    installed_of_two_plugins(&config);
    // The host's own lock is present and held by this live process.
    fs::write(config.join("process.lock"), owner_text()).unwrap();
    let _owner = hold_process_lock(&config);
    if let Err(error) = run_plugin_action(&config, "disable", "probe", "", "", &Default::default())
    {
        panic!("the host entry refused beside its own lock: {error}");
    }
}
