//! Checks the plugin operations in the application (docs/spec/installation.md#plugin-operations-in-the-application).

use soksak_host_test_support::file_url::file_url;
use soksak_host_test_support::folder;
use soksak_sok::release_server;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};

use serde_json::{Value, json};
use soksak_host::plugins::{Changed, Plugins, RegistryRequest, RunRequest, StarterRequest};

/// Runs the sok command and returns its JSON output.
fn sok_json(args: &[&str]) -> Value {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let (mut stdout, mut stderr) = (vec![], vec![]);
    let options = soksak_sok::Options {
        identifier: "com.soksak.test",
        core_version: soksak_sok::version::CORE_VERSION,
        config_dir_variable: None,
    };
    let code = soksak_sok::run(&args, &mut stdout, &mut stderr, &options);
    assert_eq!(
        code,
        0,
        "sok {args:?}: {}",
        String::from_utf8_lossy(&stderr)
    );
    serde_json::from_slice(&stdout).expect("sok JSON output")
}

fn write_tree(dir: &Path, files: &[(&str, &str)]) {
    for (name, content) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
}

/// The current release of tests/fixtures/plugin-probe and its registry. The folder is
/// deleted when the value is dropped.
struct Registry {
    index: String,
    _dirs: Vec<folder::Folder>,
}

/// Writes the release of tests/fixtures/plugin-probe in the layout that `pnpm pack` writes (docs/spec/installation.md#plugin-release),
/// with the two files of the fixture under `package/`, into dir; returns its path and sha256.
fn pack_fixture(dir: &Path) -> (String, String) {
    use sha2::Digest;
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plugin-probe");
    let mut data = vec![];
    {
        let zipped = flate2::write::GzEncoder::new(&mut data, flate2::Compression::default());
        let mut release = tar::Builder::new(zipped);
        for name in ["package.json", "plugin.json"] {
            let content = std::fs::read(source.join(name)).unwrap();
            let mut header = tar::Header::new_ustar();
            header.set_entry_type(tar::EntryType::Regular);
            header.set_size(content.len() as u64);
            header.set_mode(0o644);
            release
                .append_data(&mut header, format!("package/{name}"), content.as_slice())
                .unwrap();
        }
        release.into_inner().unwrap().finish().unwrap();
    }
    let path = dir.join(format!(
        "plugin-probe-{}.tgz",
        soksak_sok::version::CORE_VERSION
    ));
    std::fs::write(&path, &data).unwrap();
    let sum = sha2::Sha256::digest(&data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    (path.to_str().unwrap().to_string(), sum)
}

fn plugin_registry() -> Registry {
    let (releases, registry) = (folder::Folder::new(), folder::Folder::new());
    let (release, sum) = pack_fixture(releases.path());
    let owner = release_server::register(registry.path());
    let entry = json!({
        "id": "probe", "package": "plugin-probe", "name": "Probe", "description": "검사용 plugin.",
        "license": "MIT", "repository": format!("https://github.com/{owner}/probe"),
        "versions": [{"version": soksak_sok::version::CORE_VERSION, "release": {"url": file_url(&release), "sha256": sum},
            "engines": {"soksak": ">=0.0.1 <1.0.0"}, "sidecars": {}}],
    });
    write_tree(
        registry.path(),
        &[
            ("plugins/probe.json", &entry.to_string()),
            ("revoked.json", r#"{"plugins": [], "sidecars": []}"#),
        ],
    );
    sok_json(&["registry", "build", registry.path().to_str().unwrap()]);
    Registry {
        index: registry
            .path()
            .join("index.json")
            .to_str()
            .unwrap()
            .to_string(),
        _dirs: vec![releases, registry],
    }
}

fn new_plugins(config: &Path) -> (Plugins, Arc<Mutex<Vec<Changed>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    let plugins = Plugins::new(
        config.to_path_buf(),
        Box::new(|| None),
        Box::new(|| Ok(())),
        Box::new(move |change| sink.lock().unwrap().push(change)),
    )
    .expect("plugins");
    (plugins, seen)
}

fn request(action: &str, plugin: Value) -> RunRequest {
    RunRequest {
        action: action.to_string(),
        plugin,
        end: None,
    }
}

fn state_text(plugins: &Plugins) -> String {
    serde_json::to_string(&plugins.state().expect("plugins state")).unwrap()
}

// contract: plugins.state.reports-registry-and-installed
#[test]
fn plugins_state_reports_the_registry_and_the_installation() {
    let config = folder::Folder::new();
    let (plugins, _) = new_plugins(config.path());
    assert_eq!(
        state_text(&plugins),
        format!(
            r#"{{"core":"{}","registry":null,"index":null,"installed":{{"format":3,"plugins":{{}},"sidecars":{{}}}},"folders":0,"firstRun":true,"starter":null,"held":[]}}"#,
            soksak_sok::version::CORE_VERSION
        )
    );
    let registry = plugin_registry();
    soksak_sok::plugins::use_registry(
        config.path(),
        &registry.index,
        &soksak_sok::fetch::Fetcher::default(),
    )
    .unwrap();
    plugins.run(request("install", json!("probe"))).unwrap();
    let state: Value = serde_json::from_str(&state_text(&plugins)).unwrap();
    assert_eq!(state["registry"], file_url(&registry.index));
    assert_eq!(state["index"]["plugins"][0]["id"], "probe");
    assert_eq!(
        state["installed"]["plugins"]["probe"]["version"],
        soksak_sok::version::CORE_VERSION
    );
    assert_eq!(state["installed"]["plugins"]["probe"]["enabled"], true);
    std::fs::remove_file(&registry.index).unwrap();
    let state: Value = serde_json::from_str(&state_text(&plugins)).unwrap();
    let error = state["index"]["error"].as_str().expect("index error");
    assert!(error.contains(&registry.index), "{error}");
    assert_eq!(
        state["installed"]["plugins"]["probe"]["version"],
        soksak_sok::version::CORE_VERSION
    );
    std::fs::write(config.path().join("plugins/installed.json"), "{").unwrap();
    let error = plugins.state().err().expect("invalid installed.json fails");
    assert!(
        error.contains("installed.json is not valid JSON"),
        "{error}"
    );
}

// contract: cli.plugin.starter-job-transitions-are-bound-to-snapshot
#[test]
fn plugins_starter_persists_pending_and_completed_job() {
    let config = folder::Folder::new();
    let registry = plugin_registry();
    soksak_sok::plugins::use_registry(
        config.path(),
        &registry.index,
        &soksak_sok::fetch::Fetcher::default(),
    )
    .unwrap();
    let (plugins, _) = new_plugins(config.path());
    let starter_request = |state: &str| StarterRequest {
        state: state.to_string(),
        pack: "starter".to_string(),
        registry: file_url(&registry.index),
        plugins: vec!["probe".to_string()],
    };
    assert_eq!(
        plugins
            .set_starter(starter_request("pending"))
            .unwrap()
            .state,
        "pending"
    );
    drop(plugins);
    let (plugins, _) = new_plugins(config.path());
    assert_eq!(
        plugins.state().unwrap().starter.unwrap().state,
        "pending",
        "the pending starter job survives manager recreation"
    );
    plugins.run(request("install", json!("probe"))).unwrap();
    assert_eq!(
        plugins
            .set_starter(starter_request("complete"))
            .unwrap()
            .state,
        "complete"
    );
    drop(plugins);
    let (plugins, _) = new_plugins(config.path());
    assert_eq!(
        plugins.state().unwrap().starter.unwrap().state,
        "complete",
        "the completed starter job survives manager recreation"
    );
    plugins.run(request("remove", json!("probe"))).unwrap();
    assert_eq!(plugins.state().unwrap().starter.unwrap().state, "complete");
}

// contract: plugins.run.changes-like-the-command
#[test]
fn plugins_run_changes_the_installation_like_the_command() {
    let config = folder::Folder::new();
    let registry = plugin_registry();
    soksak_sok::plugins::use_registry(
        config.path(),
        &registry.index,
        &soksak_sok::fetch::Fetcher::default(),
    )
    .unwrap();
    let (plugins, seen) = new_plugins(config.path());
    let installed = plugins.run(request("install", json!("probe"))).unwrap();
    let want = format!(
        r#"{{"plugin":{{"version":"{}","path":"plugins/probe/{}","enabled":true,"sidecars":{{}}}},"sidecars":{{}}}}"#,
        soksak_sok::version::CORE_VERSION,
        soksak_sok::version::CORE_VERSION
    );
    assert_eq!(serde_json::to_string(&installed).unwrap(), want);
    for action in ["update", "disable", "enable"] {
        plugins.run(request(action, json!("probe"))).unwrap();
    }
    let disabled = plugins.run(request("disable", json!("probe"))).unwrap();
    assert_eq!(serde_json::to_value(&disabled).unwrap()["enabled"], false);
    let removed = plugins.run(request("remove", json!("probe"))).unwrap();
    assert_eq!(serde_json::to_string(&removed).unwrap(), "null");
    assert!(!config.path().join("plugins/probe").exists());
    let seen = seen.lock().unwrap();
    assert!(
        seen.iter().all(|change| change.plugin == "probe"),
        "{seen:?}"
    );
    let actions: Vec<&str> = seen.iter().map(|change| change.action.as_str()).collect();
    assert_eq!(
        actions,
        [
            "install", "update", "disable", "enable", "disable", "remove"
        ]
    );
}

// contract: plugins.run.applies-before-it-notifies
#[test]
fn plugins_run_applies_the_change_before_it_notifies() {
    let config = folder::Folder::new();
    let registry = plugin_registry();
    soksak_sok::plugins::use_registry(
        config.path(),
        &registry.index,
        &soksak_sok::fetch::Fetcher::default(),
    )
    .unwrap();
    let steps = Arc::new(Mutex::new(Vec::new()));
    let (applied, changed) = (steps.clone(), steps.clone());
    let plugins = Plugins::new(
        config.path().to_path_buf(),
        Box::new(|| None),
        Box::new(move || {
            applied.lock().unwrap().push("apply".to_string());
            Ok(())
        }),
        Box::new(move |change| {
            changed
                .lock()
                .unwrap()
                .push(format!("changed {}", change.action))
        }),
    )
    .expect("plugins");
    plugins.run(request("install", json!("probe"))).unwrap();
    assert_eq!(
        *steps.lock().unwrap(),
        ["apply", "changed install"],
        "the change was not applied to the sidecars before plugins-changed"
    );
}

// contract: plugins.run.rejects-invalid-and-concurrent
#[test]
fn plugins_run_rejects_invalid_and_concurrent_operations() {
    let config = folder::Folder::new();
    let registry = plugin_registry();
    soksak_sok::plugins::use_registry(
        config.path(),
        &registry.index,
        &soksak_sok::fetch::Fetcher::default(),
    )
    .unwrap();
    // The apply step of an operation waits for applied once the test holds it, so the first install is running while the test
    // sends the second.
    let (applying, apply_began) = mpsc::channel::<()>();
    let (applied, apply_ends) = mpsc::channel::<()>();
    let held = Arc::new(AtomicBool::new(false));
    let holding = held.clone();
    let apply_ends = Mutex::new(apply_ends);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    let plugins = Plugins::new(
        config.path().to_path_buf(),
        Box::new(|| None),
        Box::new(move || {
            if holding.load(Ordering::SeqCst) {
                applying.send(()).map_err(|error| error.to_string())?;
                apply_ends
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .recv()
                    .map_err(|error| error.to_string())?;
            }
            Ok(())
        }),
        Box::new(move |change| sink.lock().unwrap().push(change)),
    )
    .expect("plugins");
    for (action, plugin, want) in [
        (
            "rename",
            json!("probe"),
            r#"unknown plugin action "rename""#,
        ),
        ("install", json!(5), "plugin must be a non-empty string"),
        ("install", json!(""), "plugin must be a non-empty string"),
        ("remove", json!("probe"), "plugin probe is not installed"),
    ] {
        let error = plugins
            .run(request(action, plugin))
            .err()
            .expect("rejected");
        assert_eq!(error, want);
    }
    held.store(true, Ordering::SeqCst);
    let plugins = Arc::new(plugins);
    let first = {
        let plugins = plugins.clone();
        std::thread::spawn(move || plugins.run(request("install", json!("probe"))).map(|_| ()))
    };
    apply_began
        .recv()
        .expect("the first install applies its change");
    let error = plugins
        .run(request("install", json!("probe")))
        .err()
        .expect("concurrent install is rejected");
    assert_eq!(error, "another plugin operation is running");
    assert!(seen.lock().unwrap().is_empty());
    applied.send(()).unwrap();
    first.join().unwrap().expect("first install");
    assert_eq!(
        *seen.lock().unwrap(),
        [Changed {
            action: "install".to_string(),
            plugin: "probe".to_string()
        }]
    );
}

// contract: plugins.registry.sets-like-the-command
#[test]
fn plugins_use_registry_sets_the_registry_like_the_command() {
    let config = folder::Folder::new();
    let (plugins, _) = new_plugins(config.path());
    let registry = plugin_registry();
    let result = plugins
        .use_registry(RegistryRequest {
            index: json!(registry.index),
        })
        .unwrap();
    assert_eq!(result, json!({"index": file_url(&registry.index)}));
    assert_eq!(
        std::fs::read_to_string(config.path().join("plugins/registry.json")).unwrap(),
        format!(
            "{{\"format\":1,\"index\":\"{}\"}}\n",
            file_url(&registry.index)
        )
    );
    for value in [Value::Null, json!(""), json!(3)] {
        assert_eq!(
            plugins.use_registry(RegistryRequest { index: value }),
            Err("index must be a non-empty string".to_string())
        );
    }
}
