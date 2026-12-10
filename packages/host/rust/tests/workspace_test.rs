//! Tests of the settings and project list store and the project directory check.

use soksak_host_test_support::folder;

use std::fs;
use std::path::Path;

use soksak_host_test_support::records;

use serde_json::{Value, json};
use soksak_host::platform;
use soksak_host::projects::folder;
use soksak_host::workspace::{Workspace, global_keys, prepare_config_directory};

fn apply(store: &Workspace, request: Value) -> Value {
    store
        .apply(serde_json::from_value(request).unwrap())
        .unwrap()
}

fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

/// The identity that the platform gives the directory at root, which a stored project of that root holds.
fn directory_identity(root: &Path) -> String {
    folder(root.to_str().unwrap(), root).unwrap().identity
}

// contract: workspace.settings.project-file-holds-only-overrides, workspace.settings.persist-across-reopen, workspace.settings.reset-removes-override, workspace.settings.rejects-project-opening-override, workspace.settings.invalid-common-file-not-overwritten
#[test]
fn settings_use_common_and_project_files_and_reset_removes_override() {
    let config = folder::Folder::new();
    let root = folder::Folder::new();
    let store = Workspace::new(config.path().into());
    apply(
        &store,
        json!({"kind":"add", "project":{"id":"prj-test", "root":root.path(), "identity": directory_identity(root.path())}}),
    );
    apply(
        &store,
        json!({"kind":"settings", "patch":{"mode":"light", "gap":6, "projectOpening":"windows"}}),
    );
    apply(
        &store,
        json!({"kind":"settings", "id":"prj-test", "patch":{"gap":12}}),
    );
    // The written file is in the current numbered form (docs/spec/installation.md#stored-data-formats).
    assert_eq!(
        read(&root.path().join(".soksak/settings.json")),
        json!({"format": 1, "gap": 12})
    );
    let reopened = Workspace::new(config.path().into());
    let snapshot = apply(&reopened, json!({"kind":"snapshot"}));
    assert_eq!(snapshot["common"]["mode"], "light");
    assert_eq!(snapshot["projects"][0]["settings"], json!({"gap":12}));
    apply(
        &store,
        json!({"kind":"settings", "id":"prj-test", "remove":["gap"]}),
    );
    assert_eq!(
        read(&root.path().join(".soksak/settings.json")),
        json!({"format": 1})
    );
    assert!(
        store
            .apply(
                serde_json::from_value(
                    json!({"kind":"settings", "id":"prj-test", "patch":{"projectOpening":"tabs"}})
                )
                .unwrap()
            )
            .is_err()
    );
    fs::write(config.path().join("settings.json"), "{broken").unwrap();
    assert!(
        store
            .apply(serde_json::from_value(json!({"kind":"settings", "patch":{"gap":2}})).unwrap())
            .is_err()
    );
    assert_eq!(
        fs::read_to_string(config.path().join("settings.json")).unwrap(),
        "{broken"
    );
}

// contract: workspace.settings.concurrent-patches-preserved, workspace.projects.move-reorders, workspace.projects.remove-keeps-remaining-order
#[test]
fn concurrent_updates_preserve_fields_and_saved_project_order() {
    let config = folder::Folder::new();
    let roots: Vec<_> = (0..3).map(|_| folder::Folder::new()).collect();
    let store = std::sync::Arc::new(Workspace::new(config.path().into()));
    for (i, root) in roots.iter().enumerate() {
        apply(
            &store,
            json!({"kind":"add", "project":{"id":format!("p{i}"), "root":root.path(), "identity": directory_identity(root.path())}}),
        );
    }
    let jobs: Vec<_> = ["mode", "theme", "rail"]
        .iter()
        .map(|key| {
            let store = store.clone();
            std::thread::spawn(move || {
                apply(
                    &store,
                    json!({"kind":"settings", "patch":{key.to_string():key}}),
                )
            })
        })
        .collect();
    for job in jobs {
        job.join().unwrap();
    }
    apply(&store, json!({"kind":"move", "id":"p2", "delta":-2}));
    let snapshot = apply(&store, json!({"kind":"snapshot"}));
    assert_eq!(snapshot["common"].as_object().unwrap().len(), 3);
    assert_eq!(snapshot["projects"][0]["id"], "p2");
    apply(&store, json!({"kind":"remove", "id":"p2"}));
    assert_eq!(
        apply(&store, json!({"kind":"snapshot"}))["projects"][0]["id"],
        "p0"
    );
}

// contract: workspace.folder.aliases-share-identity, workspace.folder.rejects-file
#[test]
fn directory_aliases_have_one_identity() {
    let root = folder::Folder::new();
    let parent = folder::Folder::new();
    let alias = parent.path().join("alias");
    soksak_host_test_support::test_system::link(root.path(), &alias).unwrap();
    let first =
        serde_json::to_value(folder(root.path().to_str().unwrap(), root.path()).unwrap()).unwrap();
    let second =
        serde_json::to_value(folder(alias.to_str().unwrap(), root.path()).unwrap()).unwrap();
    assert_eq!(first, second);
    let file = root.path().join("file");
    fs::write(&file, "x").unwrap();
    assert!(folder(file.to_str().unwrap(), root.path()).is_err());
}

// contract: workspace.folder.replaced-directory-changes-identity
#[test]
fn a_directory_replaced_at_its_root_has_another_identity() {
    let parent = folder::Folder::new();
    let root = parent.path().join("project");
    fs::create_dir(&root).unwrap();
    let first = folder(root.to_str().unwrap(), parent.path()).unwrap();
    let again = folder(root.to_str().unwrap(), parent.path()).unwrap();
    assert_eq!(
        first.identity, again.identity,
        "an unchanged directory changed its identity"
    );
    // The earlier directory stays under another name, so the system cannot give its inode to the new one.
    fs::rename(&root, parent.path().join("earlier")).unwrap();
    fs::create_dir(&root).unwrap();
    let replaced = folder(root.to_str().unwrap(), parent.path()).unwrap();
    assert_eq!(replaced.root, first.root);
    assert_ne!(
        replaced.identity, first.identity,
        "a copy at the same root kept the identity of the earlier directory"
    );
}

// contract: workspace.config-dir.creates-requested-path, workspace.config-dir.rejects-empty-path, workspace.config-dir.rejects-path-under-file
#[test]
fn config_directory_is_created_and_canonical() {
    let root = folder::Folder::new();
    let path = root.path().join("new").join("configuration");
    let prepared = prepare_config_directory(&path, create).unwrap();
    assert_eq!(prepared, dunce::canonicalize(&path).unwrap());
    assert!(prepared.is_dir(), "configuration directory was not created");
    assert!(
        prepare_config_directory(Path::new(""), create).is_err(),
        "empty path was accepted"
    );
    let file = root.path().join("file");
    fs::write(&file, "unchanged").unwrap();
    assert!(
        prepare_config_directory(&file.join("config"), create).is_err(),
        "a file was treated as a configuration directory"
    );
}

/// The platform operation that creates directories for the current user only.
fn create(path: &Path) -> Result<(), String> {
    platform::current()?.create_private_directories(path)
}

// contract: workspace.config-dir.creates-owner-only
#[test]
fn a_created_config_directory_is_owner_only_and_an_existing_one_keeps_its_mode() {
    let platform = soksak_host::platform::current().unwrap();
    let root = folder::Folder::new();
    let created = prepare_config_directory(&root.path().join("created"), create).unwrap();
    assert_eq!(platform.file_mode(&created).unwrap() & 0o777, 0o700);
    let existing = root.path().join("existing");
    fs::create_dir(&existing).unwrap();
    platform.set_file_mode(&existing, 0o755).unwrap();
    let kept = prepare_config_directory(&existing, create).unwrap();
    assert_eq!(platform.file_mode(&kept).unwrap() & 0o777, 0o755);
}

// contract: workspace.projects.plugin-data-patched
#[test]
fn a_project_patch_stores_plugin_data_and_rejects_unknown_fields() {
    let config = folder::Folder::new();
    let root = folder::Folder::new();
    let store = Workspace::new(config.path().into());
    apply(
        &store,
        json!({"kind":"add", "project":{"id":"prj-test", "root":root.path(), "identity": directory_identity(root.path())}}),
    );
    apply(
        &store,
        json!({"kind":"patch", "id":"prj-test", "patch":{"plugins":{"probe":{"marks":["a.txt"]}}}}),
    );
    let snapshot = apply(
        &Workspace::new(config.path().into()),
        json!({"kind":"snapshot"}),
    );
    assert_eq!(
        snapshot["projects"][0]["plugins"],
        json!({"probe":{"marks":["a.txt"]}})
    );
    assert!(
        store
            .apply(
                serde_json::from_value(
                    json!({"kind":"patch", "id":"prj-test", "patch":{"other":1}})
                )
                .unwrap()
            )
            .is_err()
    );
}

// contract: workspace.stored.whole-numbers
#[test]
fn a_stored_file_writes_a_whole_number_without_a_fraction() {
    let config = folder::Folder::new();
    let root = folder::Folder::new();
    let store = Workspace::new(config.path().into());
    apply(
        &store,
        json!({"kind":"add", "project":{"id":"prj-test", "root":root.path(), "identity": directory_identity(root.path())}}),
    );
    // A native workbench hands the host its sizes as doubles, such as the size 240 of a card sidebar.
    apply(
        &store,
        json!({"kind":"patch", "id":"prj-test", "patch":{"plugins":{"probe":{"sizes":[240.0, 0.5, 3]}}}}),
    );
    let text = fs::read_to_string(config.path().join("projects.json")).unwrap();
    let sizes: String = text
        .split("\"sizes\": [")
        .nth(1)
        .and_then(|rest| rest.split(']').next())
        .expect("projects.json holds the sizes")
        .split_whitespace()
        .collect();
    assert_eq!(sizes, "240,0.5,3", "{text}");
}

// contract: workspace.stored.text-of-json-stringify
#[test]
fn a_stored_file_writes_its_texts_and_numbers_as_json_stringify() {
    let config = folder::Folder::new();
    let root = folder::Folder::new();
    let store = Workspace::new(config.path().into());
    apply(
        &store,
        json!({"kind":"add", "project":{"id":"prj-test", "root":root.path(), "identity": directory_identity(root.path())}}),
    );
    apply(
        &store,
        json!({"kind":"patch", "id":"prj-test", "patch":{"plugins":{"probe":{"values":["<a&b>\u{2028}\u{2029}", -0.0]}}}}),
    );
    let text = fs::read_to_string(config.path().join("projects.json")).unwrap();
    let probe: String = text
        .split("\"values\": [")
        .nth(1)
        .and_then(|rest| rest.split(']').next())
        .expect("projects.json holds the values of the probe")
        .chars()
        .filter(|c| *c != ' ' && *c != '\n')
        .collect();
    assert_eq!(probe, "\"<a&b>\u{2028}\u{2029}\",0", "{text}");
}

// contract: workspace.stored.member-order
#[test]
fn a_stored_file_writes_the_members_in_the_order_of_their_names() {
    let config = folder::Folder::new();
    let root = folder::Folder::new();
    let store = Workspace::new(config.path().into());
    apply(
        &store,
        json!({"kind":"add", "project":{"id":"prj-test", "root":root.path(), "identity": directory_identity(root.path())}}),
    );
    // A build whose serde_json keeps the order of arrival, as the build of gpuikit does, receives zeta before alpha.
    let mut members = serde_json::Map::new();
    members.insert("zeta".into(), json!(1));
    members.insert("alpha".into(), json!(2));
    apply(
        &store,
        json!({"kind":"patch", "id":"prj-test", "patch":{"plugins":{"probe": Value::Object(members)}}}),
    );
    let text = fs::read_to_string(config.path().join("projects.json")).unwrap();
    let (alpha, zeta) = (text.find("\"alpha\""), text.find("\"zeta\""));
    assert!(alpha.is_some() && zeta.is_some() && alpha < zeta, "{text}");
}

// contract: workspace.folder.messages
#[test]
fn folder_errors_name_the_folder_once() {
    let platform = soksak_host::platform::current().unwrap();
    let root = folder::Folder::new();
    let missing = root.path().join("gone").join("child");
    assert_eq!(
        folder(missing.to_str().unwrap(), root.path()).unwrap_err(),
        format!("project directory does not exist: {}", missing.display())
    );
    let file = root.path().join("file");
    fs::write(&file, "x").unwrap();
    assert_eq!(
        folder(file.to_str().unwrap(), root.path()).unwrap_err(),
        format!(
            "not a project directory: {}",
            dunce::canonicalize(&file).unwrap().display()
        )
    );
    let closed = root.path().join("closed");
    fs::create_dir(&closed).unwrap();
    platform.set_file_mode(&closed, 0o0).unwrap();
    let inside = closed.join("child");
    // A process of uid 0 passes the mode, so the read runs bound by the file permission bits.
    let result = soksak_host_test_support::test_system::with_file_permissions(|| {
        folder(inside.to_str().unwrap(), root.path())
    });
    platform.set_file_mode(&closed, 0o700).unwrap();
    assert_eq!(
        result.unwrap_err(),
        format!("project directory is not readable: {}", inside.display())
    );
}

// contract: workspace.projects.move-requires-delta
#[test]
fn move_without_delta_is_refused() {
    let config = folder::Folder::new();
    let root = folder::Folder::new();
    let store = Workspace::new(config.path().into());
    apply(
        &store,
        json!({"kind":"add", "project":{"id":"first", "root":root.path(), "identity": directory_identity(root.path())}}),
    );
    for request in [
        json!({"kind":"move", "id":"first"}),
        json!({"kind":"move", "id":"first", "delta":null}),
    ] {
        let error = store
            .apply(serde_json::from_value(request.clone()).unwrap())
            .unwrap_err();
        assert_eq!(error.to_string(), "move delta is missing", "{request}");
    }
}

/// The global keys, each with a value.
fn global_cases() -> [(&'static str, Value); 15] {
    [
        ("autoDismissProblemToasts", json!(true)),
        ("language", json!("ko")),
        ("memorySaver", json!(false)),
        ("memorySaverDelay", json!(30)),
        ("noticeCenterStyle", json!("popover")),
        ("problemToastDismissSeconds", json!(5)),
        ("projectOpening", json!("tabs")),
        ("projectsFolder", json!("~/Work")),
        ("quietToasts", json!(false)),
        ("sidebarMaxWidth", json!(400)),
        ("sidebarMinWidth", json!(120)),
        ("sidebarWidth", json!(240)),
        ("textSize", json!(1.5)),
        ("toastStyle", json!("card")),
        ("viewProcess", json!("view")),
    ]
}

// contract: workspace.settings.global-keys-are-the-declared-list
#[test]
fn global_keys_are_the_declared_list() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/workbench.json");
    let declaration: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    assert!(
        declaration["settings"].get("global").is_none(),
        "workbench.json lists settings.global, which the global keys of the items replace"
    );
    let declared: Vec<String> = declaration["settingsPages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|page| page["sections"].as_array().unwrap().iter())
        .flat_map(|section| section["items"].as_array().unwrap().iter())
        .filter(|item| item["scope"] == "global")
        .map(|item| item["key"].as_str().unwrap().to_string())
        .collect();
    assert!(
        !declared.is_empty(),
        "workbench.json declares no item with scope global"
    );
    assert_eq!(global_keys(), declared);
    let cases = global_cases().map(|(key, _)| key.to_string());
    let mut sorted = declared.clone();
    sorted.sort();
    assert_eq!(
        cases.as_slice(),
        sorted.as_slice(),
        "the refusal test covers other keys than workbench.json declares"
    );
}

// contract: workspace.settings.rejects-project-global-keys
#[test]
fn project_global_keys_are_rejected() {
    let mut failures = Vec::new();
    for (key, value) in global_cases() {
        let config = folder::Folder::new();
        let root = folder::Folder::new();
        let store = Workspace::new(config.path().into());
        apply(
            &store,
            json!({"kind":"add", "project":{"id":"prj-test", "root":root.path(), "identity": directory_identity(root.path())}}),
        );
        let refused = store.apply(
            serde_json::from_value(
                json!({"kind":"settings", "id":"prj-test", "patch":{key: value}}),
            )
            .unwrap(),
        );
        if refused.as_ref().err() != Some(&format!("{key} is global")) {
            failures.push(format!("a project {key} write returned {refused:?}"));
        }
        let path = root.path().join(".soksak/settings.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, json!({"format": 1, key: value}).to_string()).unwrap();
        let snapshot = apply(&store, json!({"kind":"snapshot"}));
        let want = json!(format!("{}: {key} is global", path.display()));
        if snapshot["projects"][0]["settingsError"] != want {
            failures.push(format!(
                "a project settings file with {key} reported {}",
                snapshot["projects"][0]["settingsError"]
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// contract: workspace.settings.refuses-relative-projects-folder
#[test]
fn a_relative_projects_folder_is_refused() {
    let config = folder::Folder::new();
    let store = Workspace::new(config.path().into());
    let path = config.path().join("settings.json");
    let relative = [
        json!(""),
        json!("Projects"),
        json!("projects/work"),
        json!("~"),
        json!("~user/work"),
        json!(3),
    ];
    let mut failures = Vec::new();
    for value in &relative {
        let refused = store.apply(
            serde_json::from_value(json!({"kind":"settings", "patch":{"projectsFolder": value}}))
                .unwrap(),
        );
        let want = format!(
            "Invalid setting projectsFolder: {value} is not an absolute path or a path that starts with ~/"
        );
        if refused.as_ref().err() != Some(&want) {
            failures.push(format!(
                "a projectsFolder write of {value} returned {refused:?}"
            ));
        }
        assert!(
            !path.exists(),
            "a refused projectsFolder write of {value} wrote settings.json"
        );
    }
    for value in ["/work/base", "~/Work"] {
        apply(
            &store,
            json!({"kind":"settings", "patch":{"projectsFolder": value}}),
        );
    }
    let snapshot = apply(&store, json!({"kind":"snapshot"}));
    assert_eq!(snapshot["common"]["projectsFolder"], json!("~/Work"));
    for value in &relative {
        fs::write(
            &path,
            json!({"format": 1, "projectsFolder": value}).to_string(),
        )
        .unwrap();
        let snapshot = apply(&store, json!({"kind":"snapshot"}));
        let want = json!(format!(
            "{}: Invalid setting projectsFolder: {value} is not an absolute path or a path that starts with ~/",
            path.display()
        ));
        if snapshot["settingsError"] != want {
            failures.push(format!(
                "a settings file with projectsFolder {value} reported {}",
                snapshot["settingsError"]
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// contract: workspace.settings.refuses-project-file-at-its-project
#[test]
fn a_refused_project_settings_file_is_reported_at_its_project() {
    let config = folder::Folder::new();
    let refused_root = folder::Folder::new();
    let kept_root = folder::Folder::new();
    let store = Workspace::new(config.path().into());
    apply(
        &store,
        json!({"kind":"add", "project":{"id":"prj-refused", "root":refused_root.path(), "identity": directory_identity(refused_root.path())}}),
    );
    apply(
        &store,
        json!({"kind":"add", "project":{"id":"prj-kept", "root":kept_root.path(), "identity": directory_identity(kept_root.path())}}),
    );
    let refused = refused_root.path().join(".soksak/settings.json");
    fs::create_dir_all(refused.parent().unwrap()).unwrap();
    fs::write(&refused, r#"{"gap":5}"#).unwrap();
    let kept = kept_root.path().join(".soksak/settings.json");
    fs::create_dir_all(kept.parent().unwrap()).unwrap();
    fs::write(&kept, r#"{"format":1,"gap":7}"#).unwrap();
    let snapshot = apply(&store, json!({"kind":"snapshot"}));
    let project = |id: &str| {
        snapshot["projects"]
            .as_array()
            .unwrap()
            .iter()
            .find(|project| project["id"] == id)
            .unwrap()
            .clone()
    };
    // The refused file is reported at its project without settings, and the other project keeps its settings.
    assert_eq!(
        project("prj-refused"),
        json!({"id":"prj-refused", "root":refused_root.path(), "identity": directory_identity(refused_root.path()),
            "settingsError": format!("{}: settings.json: format must be 1", refused.display())})
    );
    assert_eq!(project("prj-kept")["settings"], json!({"gap":7}));
    assert_eq!(project("prj-kept").get("settingsError"), None);
}

// contract: workspace.settings.records-each-change
#[test]
fn each_settings_change_is_recorded_with_its_keys() {
    // The writer of the records belongs to the process, so the scenario runs in a child process.
    if let Some(config) = std::env::var_os("SOKSAK_SETTINGS_CHILD") {
        let config = std::path::PathBuf::from(config);
        let root = folder::Folder::new();
        let writer = records::start_writer(&config);
        let store = Workspace::new(config.clone());
        for request in [
            json!({"kind":"add", "project":{"id":"prj-test", "root":root.path(), "identity": directory_identity(root.path())}}),
            json!({"kind":"settings", "patch":{"mode":"light", "gap":6}}),
            json!({"kind":"settings", "remove":["gap", "missing"]}),
            json!({"kind":"settings", "id":"prj-test", "patch":{"gap":12}}),
        ] {
            apply(&store, request);
        }
        writer.flush().unwrap();
        return;
    }
    let config = folder::Folder::new();
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "each_settings_change_is_recorded_with_its_keys",
            "--nocapture",
        ])
        .env("SOKSAK_SETTINGS_CHILD", config.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "the child check failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let seen: Vec<String> = records::read_events(&records::event_log_path(config.path()))
        .into_iter()
        .filter(|event| event["event"] == "host.workspace.settings")
        .map(|event| {
            let fields = &event["fields"];
            format!(
                "{} set={} removed={}",
                fields["scope"].as_str().unwrap(),
                fields["set"].as_str().unwrap(),
                fields["removed"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            "common set=gap,mode removed=",
            "common set= removed=gap",
            "prj-test set=gap removed="
        ]
    );
}

// contract: workspace.tab-state.put-keeps-other-entries
#[test]
fn tab_state_put_keeps_other_entries() {
    let config = folder::Folder::new();
    let first = Workspace::new(config.path().into());
    let second = Workspace::new(config.path().into());
    assert_eq!(apply(&first, json!({"kind":"tabState"})), Value::Null);
    let written = apply(
        &first,
        json!({"kind":"tabStatePut", "tab":"tab-a", "entry":{"kept":true}}),
    );
    assert!(written.as_u64().unwrap() > 0, "{written}");
    apply(
        &second,
        json!({"kind":"tabStatePut", "tab":"tab-b", "entry":{"label":"b", "state":{"format":1, "value":{"x":1}}}}),
    );
    assert_eq!(
        apply(&first, json!({"kind":"tabState"})),
        json!({"format":1, "tabs":{"tab-a":{"kept":true}, "tab-b":{"label":"b", "state":{"format":1, "value":{"x":1}}}}})
    );
    let last = apply(
        &second,
        json!({"kind":"tabStatePut", "tab":"tab-a", "entry":null}),
    );
    let size = fs::metadata(config.path().join("tab-state.json"))
        .unwrap()
        .len();
    assert_eq!(last.as_u64(), Some(size));
    assert_eq!(
        apply(&first, json!({"kind":"tabState"})),
        json!({"format":1, "tabs":{"tab-b":{"label":"b", "state":{"format":1, "value":{"x":1}}}}})
    );
}

// contract: workspace.tab-session.put-rewrites-own-file
#[test]
fn tab_session_put_rewrites_only_its_own_file() {
    let config = tempfile::tempdir().unwrap();
    let store = Workspace::new(config.path().into());
    assert_eq!(
        apply(&store, json!({"kind":"tabSession", "tab":"tab-a"})),
        Value::Null
    );
    assert_eq!(apply(&store, json!({"kind":"tabSessions"})), json!([]));
    apply(
        &store,
        json!({"kind":"tabStatePut", "tab":"tab-a", "entry":{"kept":true}}),
    );
    let state = fs::read(config.path().join("tab-state.json")).unwrap();
    let written = apply(
        &store,
        json!({"kind":"tabSessionPut", "tab":"tab-a", "regions":{"page":{"session":"AAAA"}}}),
    );
    apply(
        &store,
        json!({"kind":"tabSessionPut", "tab":"tab-b", "regions":{"page":{"session":"BBBB"}}}),
    );
    let path = config.path().join("tab-sessions").join("tab-a.json");
    let other = fs::read(config.path().join("tab-sessions").join("tab-b.json")).unwrap();
    assert_eq!(written.as_u64(), Some(fs::metadata(&path).unwrap().len()));
    apply(
        &store,
        json!({"kind":"tabSessionPut", "tab":"tab-a", "regions":{"page":{"session":"CCCC"}, "side":{"session":"DDDD"}}}),
    );
    assert_eq!(
        apply(&store, json!({"kind":"tabSession", "tab":"tab-a"})),
        json!({"format":1, "regions":{"page":{"session":"CCCC"}, "side":{"session":"DDDD"}}})
    );
    assert_eq!(
        fs::read(config.path().join("tab-sessions").join("tab-b.json")).unwrap(),
        other
    );
    assert_eq!(
        fs::read(config.path().join("tab-state.json")).unwrap(),
        state
    );
    assert_eq!(
        apply(&store, json!({"kind":"tabSessions"})),
        json!(["tab-a", "tab-b"])
    );
    assert_eq!(
        apply(
            &store,
            json!({"kind":"tabSessionPut", "tab":"tab-a", "regions":null})
        ),
        Value::Null
    );
    assert!(!path.exists());
    assert_eq!(
        apply(
            &store,
            json!({"kind":"tabSessionPut", "tab":"tab-a", "regions":null})
        ),
        Value::Null
    );
    assert_eq!(
        apply(&store, json!({"kind":"tabSessions"})),
        json!(["tab-b"])
    );
}

// A section surface id names its session file by the RFC 3986 percent-encoding of the id; the listing returns the id again.
// contract: workspace.tab-session.section-surface-file
#[test]
fn tab_session_names_a_section_surface_file() {
    let config = tempfile::tempdir().unwrap();
    let store = Workspace::new(config.path().into());
    for (tab, file) in [
        ("tab-a", "tab-a.json"),
        (
            "spc-aaaaaa/left/probe.tree",
            "spc-aaaaaa%2Fleft%2Fprobe.tree.json",
        ),
        (
            "spc-aaaaaa/c3:right/probe.dom",
            "spc-aaaaaa%2Fc3%3Aright%2Fprobe.dom.json",
        ),
        (
            "spc-aaaaaa/top/probe.tree",
            "spc-aaaaaa%2Ftop%2Fprobe.tree.json",
        ),
        (
            "spc-aaaaaa/bottom/probe.tree",
            "spc-aaaaaa%2Fbottom%2Fprobe.tree.json",
        ),
    ] {
        apply(
            &store,
            json!({"kind":"tabSessionPut", "tab":tab, "regions":{"page":{"session":"AAAA"}}}),
        );
        assert!(
            config.path().join("tab-sessions").join(file).is_file(),
            "the session file of {tab} is {file}"
        );
        assert_eq!(
            apply(&store, json!({"kind":"tabSession", "tab":tab}))["regions"],
            json!({"page":{"session":"AAAA"}})
        );
    }
    assert_eq!(
        apply(&store, json!({"kind":"tabSessions"})),
        json!([
            "spc-aaaaaa/bottom/probe.tree",
            "spc-aaaaaa/c3:right/probe.dom",
            "spc-aaaaaa/left/probe.tree",
            "spc-aaaaaa/top/probe.tree",
            "tab-a"
        ])
    );
}

// The store takes any non-empty surface id and reads no form of it (docs/spec/exposure.md#surface-ids): an id with "/" that is no
// section surface id, an id with a space, "+", "%" or a letter that is not ASCII, and an id whose file name is 255 bytes each name the
// file of the RFC 3986 percent-encoding of the id inside the folder, which the listing returns as the id.
// contract: workspace.tab-session.any-surface-id
#[test]
fn tab_session_takes_any_surface_id() {
    let config = tempfile::tempdir().unwrap();
    let store = Workspace::new(config.path().into());
    let longest = "a".repeat(255 - ".json".len());
    let cases = [
        (
            "dialog/x/y/z".to_string(),
            "dialog%2Fx%2Fy%2Fz.json".to_string(),
        ),
        ("../tab-a".to_string(), "..%2Ftab-a.json".to_string()),
        (
            "left/probe.tree".to_string(),
            "left%2Fprobe.tree.json".to_string(),
        ),
        ("a b+c%d".to_string(), "a%20b%2Bc%25d.json".to_string()),
        ("탭".to_string(), "%ED%83%AD.json".to_string()),
        (longest.clone(), format!("{longest}.json")),
    ];
    for (tab, file) in &cases {
        apply(
            &store,
            json!({"kind":"tabSessionPut", "tab":tab, "regions":{"page":{"session":"AAAA"}}}),
        );
        assert!(
            config.path().join("tab-sessions").join(file).is_file(),
            "the session file of {tab} is {file}"
        );
        assert_eq!(
            apply(&store, json!({"kind":"tabSession", "tab":tab}))["regions"],
            json!({"page":{"session":"AAAA"}})
        );
    }
    assert!(
        !config.path().join("tab-a.json").exists(),
        "the id ../tab-a writes no file outside the folder"
    );
    let mut listed: Vec<String> = cases.iter().map(|(tab, _)| tab.clone()).collect();
    listed.sort();
    assert_eq!(apply(&store, json!({"kind":"tabSessions"})), json!(listed));
}

// A stored session file whose name is not the percent-encoding of the id that it decodes to is refused by name.
// contract: workspace.tab-session.list-refuses-other-name
#[test]
fn tab_session_list_refuses_a_file_of_another_name() {
    let config = tempfile::tempdir().unwrap();
    let store = Workspace::new(config.path().into());
    let folder = config.path().join("tab-sessions");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(".tmp123"), "{}").unwrap();
    assert_eq!(apply(&store, json!({"kind":"tabSessions"})), json!([]));
    for name in ["a+b", "%41", "%2fx", "%zz"] {
        let path = folder.join(format!("{name}.json"));
        fs::write(&path, r#"{"format":1,"regions":{}}"#).unwrap();
        let error = store
            .apply(serde_json::from_value(json!({"kind":"tabSessions"})).unwrap())
            .unwrap_err();
        assert_eq!(
            error,
            format!("tab-sessions/{name}.json does not name a surface id")
        );
        fs::remove_file(&path).unwrap();
    }
}

// contract: workspace.tab-session.rejects-other-format, workspace.tab-session.rejects-invalid-request
#[test]
fn tab_session_rejects_other_format_and_invalid_requests() {
    let config = tempfile::tempdir().unwrap();
    let store = Workspace::new(config.path().into());
    let refused = |request: Value| {
        store
            .apply(serde_json::from_value(request).unwrap())
            .unwrap_err()
    };
    let folder = config.path().join("tab-sessions");
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("tab-a.json");
    for (text, found) in [
        (
            r#"{"format":2,"regions":{}}"#,
            "tab-sessions/tab-a.json: format must be 1",
        ),
        (
            r#"{"regions":{}}"#,
            "tab-sessions/tab-a.json: format must be 1",
        ),
        (
            r#"{"format":1,"regions":[]}"#,
            "tab session regions is not an object",
        ),
    ] {
        fs::write(&path, text).unwrap();
        assert_eq!(
            refused(json!({"kind":"tabSession", "tab":"tab-a"})),
            format!("{}: {found}", path.display())
        );
    }
    for (request, want) in [
        (
            json!({"kind":"tabSession"}),
            "tab session requires a tab".to_string(),
        ),
        (
            json!({"kind":"tabSession", "tab":""}),
            "tab session requires a tab".to_string(),
        ),
        (
            json!({"kind":"tabSession", "tab":"a".repeat(251)}),
            format!(
                "tab session file name of {} exceeds 255 bytes",
                "a".repeat(251)
            ),
        ),
        (
            json!({"kind":"tabSessionPut", "tab":"/".repeat(84), "regions":{"page":{"session":"A"}}}),
            format!(
                "tab session file name of {} exceeds 255 bytes",
                "/".repeat(84)
            ),
        ),
        (
            json!({"kind":"tabSessionPut", "tab":"tab-a", "regions":{}}),
            "invalid tab session of tab-a: empty".to_string(),
        ),
        (
            json!({"kind":"tabSessionPut", "tab":"tab-a", "regions":{"page":{"session":""}}}),
            "invalid tab session region of tab-a: page".to_string(),
        ),
        (
            json!({"kind":"tabSessionPut", "tab":"tab-a", "regions":{"page":{"session":"A", "other":1}}}),
            "invalid tab session region of tab-a: page".to_string(),
        ),
        (
            json!({"kind":"tabSessionPut", "tab":"tab-a", "regions":{"page":"A"}}),
            "invalid tab session region of tab-a: page".to_string(),
        ),
    ] {
        assert_eq!(refused(request), want);
    }
}

// contract: workspace.tab-state.rejects-other-format, workspace.tab-state.rejects-invalid-entry
#[test]
fn tab_state_rejects_other_format_and_invalid_entries() {
    let config = folder::Folder::new();
    let store = Workspace::new(config.path().into());
    let path = config.path().join("tab-state.json");
    fs::write(&path, r#"{"format":2,"tabs":{}}"#).unwrap();
    let put = |tab: &str, entry: Value| {
        store
            .apply(
                serde_json::from_value(json!({"kind":"tabStatePut", "tab":tab, "entry":entry}))
                    .unwrap(),
            )
            .unwrap_err()
    };
    assert_eq!(
        put("tab-a", json!({"kept":true})),
        format!("{}: tab-state.json: format must be 1", path.display())
    );
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        r#"{"format":2,"tabs":{}}"#
    );
    fs::remove_file(&path).unwrap();
    for (tab, entry, want) in [
        ("", json!({"kept":true}), "tab state put requires a tab"),
        (
            "tab-a",
            json!({}),
            "invalid tab state entry of tab-a: empty",
        ),
        (
            "tab-a",
            json!({"kept":false}),
            "invalid tab state entry of tab-a: kept",
        ),
        (
            "tab-a",
            json!({"label":""}),
            "invalid tab state entry of tab-a: label",
        ),
        (
            "tab-a",
            json!({"state":{"format":0, "value":1}}),
            "invalid tab state entry of tab-a: state",
        ),
        (
            "tab-a",
            json!({"state":{"format":1}}),
            "invalid tab state entry of tab-a: state",
        ),
        (
            "tab-a",
            json!({"other":1}),
            "invalid tab state entry of tab-a: other",
        ),
    ] {
        assert_eq!(put(tab, entry.clone()), want, "{tab} {entry}");
    }
}

// contract: workspace.settings.write-refuses-another-form
#[test]
fn a_project_settings_write_refuses_another_form_and_stores_the_current_form() {
    let config = folder::Folder::new();
    let store = Workspace::new(config.path().into());
    // A project whose settings file is in the earlier form (no format member).
    let earlier = folder::Folder::new();
    apply(
        &store,
        json!({"kind":"add", "project":{"id":"prj-earlier", "root":earlier.path(), "identity": directory_identity(earlier.path())}}),
    );
    fs::create_dir_all(earlier.path().join(".soksak")).unwrap();
    let file = earlier.path().join(".soksak/settings.json");
    fs::write(&file, r#"{"gap":6}"#).unwrap();
    let refused = store
        .apply(
            serde_json::from_value(
                json!({"kind":"settings", "id":"prj-earlier", "patch":{"gap":12}}),
            )
            .unwrap(),
        )
        .unwrap_err();
    assert_eq!(
        refused,
        format!("{}: settings.json: format must be 1", file.display())
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), r#"{"gap":6}"#);
    // A project whose settings file does not exist yet.
    let fresh = folder::Folder::new();
    apply(
        &store,
        json!({"kind":"add", "project":{"id":"prj-fresh", "root":fresh.path(), "identity": directory_identity(fresh.path())}}),
    );
    apply(
        &store,
        json!({"kind":"settings", "id":"prj-fresh", "patch":{"gap":3}}),
    );
    assert_eq!(
        read(&fresh.path().join(".soksak/settings.json")),
        json!({"format": 1, "gap": 3})
    );
}

// contract: workspace.projects.refuses-identity-of-another-form
#[test]
fn a_project_with_an_identity_of_another_form_is_refused_by_name() {
    let config = folder::Folder::new();
    let store = Workspace::new(config.path().into());
    let projects = config.path().join("projects.json");
    let other = r#"{"format":4,"projects":[{"id":"prj-a","root":"/x","identity":"1:1"}]}"#;
    fs::write(&projects, other).unwrap();
    let form = platform::current().unwrap().directory_identity_form();
    let refusal = format!("projects.json: project /x has the identity 1:1, not {form}");
    assert_eq!(
        apply(&store, json!({"kind":"snapshot"})),
        json!({"projects": [], "common": {}, "pluginData": {}, "projectsError": refusal})
    );
    let add = serde_json::from_value(json!({"kind":"add", "project":{"id":"prj-b", "root":"/y", "identity":"6F1D2C3B-4A5B-4C6D-8E9F-0A1B2C3D4E5F:9"}})).unwrap();
    assert_eq!(store.apply(add).unwrap_err(), refusal);
    assert_eq!(fs::read_to_string(&projects).unwrap(), other);
}

// contract: install.stored.rejects-an-earlier-form, workspace.snapshot.reports-refused-stored-files
#[test]
fn earlier_stored_forms_are_reported_by_snapshot_and_refused_by_writes() {
    let config = folder::Folder::new();
    let store = Workspace::new(config.path().into());
    let apply = |request: Value| store.apply(serde_json::from_value(request).unwrap());
    let projects = config.path().join("projects.json");
    let bare =
        r#"[{"id":"prj-a","root":"/x","identity": "6F1D2C3B-4A5B-4C6D-8E9F-0A1B2C3D4E5F:1"}]"#;
    fs::write(&projects, bare).unwrap();
    let refusal_bare = format!(
        "{}: projects: format must be 5, found null",
        projects.display()
    );
    let refusal = format!(
        "{}: projects: format must be 5, found 3",
        projects.display()
    );
    assert_eq!(
        apply(json!({"kind":"snapshot"})).unwrap(),
        json!({"projects": [], "common": {}, "pluginData": {}, "projectsError": refusal_bare})
    );
    // A file of format 3 holds tabs without the member role (docs/spec/agent-roles.md#tab-role-state), so it is refused as a whole.
    let earlier = concat!(
        r#"{"format":3,"projects":[{"id":"prj-a","root":"/x","identity": "6F1D2C3B-4A5B-4C6D-8E9F-0A1B2C3D4E5F:1","spaces":[{"id":"s1","layout":"#,
        r#"{"state":{"xs":[0,1],"ys":[0,1],"cards":[{"id":"c1","c0":0,"c1":1,"r0":0,"r1":1}]},"groups":[],"lastCard":1,"leader":"c1"}}]}]}"#
    );
    fs::write(&projects, earlier).unwrap();
    assert_eq!(
        apply(json!({"kind":"snapshot"})).unwrap(),
        json!({"projects": [], "common": {}, "pluginData": {}, "projectsError": refusal})
    );
    assert_eq!(
        apply(json!({"kind":"add","project":{"id":"prj-b","root":"/y","identity": "6F1D2C3B-4A5B-4C6D-8E9F-0A1B2C3D4E5F:2"}}))
            .unwrap_err(),
        refusal
    );
    assert_eq!(fs::read_to_string(&projects).unwrap(), earlier);
    // A write into a missing projects.json stores the current form, format 5.
    fs::remove_file(&projects).unwrap();
    apply(json!({"kind":"add","project":{"id":"prj-b","root":"/y","identity": "6F1D2C3B-4A5B-4C6D-8E9F-0A1B2C3D4E5F:2"}})).unwrap();
    let written: Value = serde_json::from_str(&fs::read_to_string(&projects).unwrap()).unwrap();
    assert_eq!(written["format"], json!(5));
    fs::write(&projects, bare).unwrap();
    assert_eq!(
        apply(json!({"kind":"add","project":{"id":"prj-b","root":"/y","identity": "6F1D2C3B-4A5B-4C6D-8E9F-0A1B2C3D4E5F:2"}}))
            .unwrap_err(),
        refusal_bare
    );
    assert_eq!(fs::read_to_string(&projects).unwrap(), bare);
    fs::remove_file(&projects).unwrap();
    let settings = config.path().join("settings.json");
    fs::write(&settings, r#"{"gap":6}"#).unwrap();
    let refusal = format!("{}: settings.json: format must be 1", settings.display());
    assert_eq!(
        apply(json!({"kind":"snapshot"})).unwrap(),
        json!({"projects": [], "common": {}, "pluginData": {}, "settingsError": refusal})
    );
    assert_eq!(
        apply(json!({"kind":"settings","patch":{"gap":3}})).unwrap_err(),
        refusal
    );
    assert_eq!(fs::read_to_string(&settings).unwrap(), r#"{"gap":6}"#);
}

// contract: workspace.projects.writes-format-5
#[test]
fn projects_writer_writes_format_5() {
    let config = folder::Folder::new();
    let root = folder::Folder::new();
    let store = Workspace::new(config.path().into());
    apply(
        &store,
        json!({"kind":"add", "project":{"id":"prj-a", "root":root.path(), "identity": directory_identity(root.path())}}),
    );
    assert_eq!(
        read(&config.path().join("projects.json"))["format"],
        json!(5)
    );
}

// A projects.json of a later format is refused as a whole and stays unchanged, the path on which a reader of format 4 refuses
// format 5 (docs/spec/installation.md#stored-data-formats).
// contract: workspace.projects.refuses-a-later-format
#[test]
fn a_projects_file_of_a_later_format_is_refused_and_stays_unchanged() {
    let config = folder::Folder::new();
    let store = Workspace::new(config.path().into());
    let apply = |request: Value| store.apply(serde_json::from_value(request).unwrap());
    let projects = config.path().join("projects.json");
    let later = r#"{"format":6,"projects":[{"id":"prj-a","root":"/x","identity":"6F1D2C3B-4A5B-4C6D-8E9F-0A1B2C3D4E5F:1"}]}"#;
    fs::write(&projects, later).unwrap();
    let refusal = format!(
        "{}: projects: format must be 5, found 6",
        projects.display()
    );
    assert_eq!(
        apply(json!({"kind":"snapshot"})).unwrap(),
        json!({"projects": [], "common": {}, "pluginData": {}, "projectsError": refusal})
    );
    let add = json!({"kind":"add","project":{"id":"prj-b","root":"/y","identity":"6F1D2C3B-4A5B-4C6D-8E9F-0A1B2C3D4E5F:2"}});
    assert_eq!(apply(add).unwrap_err(), refusal);
    assert_eq!(fs::read_to_string(&projects).unwrap(), later);
}

// A projects.json of format 4 is read as format 5 with every project and member it holds, a read leaves it unchanged, and the next
// write stores format 5 with every project (docs/spec/installation.md#stored-data-formats).
// contract: workspace.projects.reads-format-4-as-5
#[test]
fn a_projects_file_of_format_4_is_read_as_format_5_and_its_next_write_stores_format_5() {
    let config = folder::Folder::new();
    let (one, two, three) = (
        folder::Folder::new(),
        folder::Folder::new(),
        folder::Folder::new(),
    );
    let layout = json!({"state": {"root": {"card": "main", "data": {
        "tabs": [{"id": "tab-a", "plugin": "alpha", "title": "a", "role": null}], "activeId": "tab-a"}}}, "leader": "main", "lastCard": 1});
    let projects = json!([
        {"id": "prj-one", "root": one.path(), "identity": directory_identity(one.path()), "title": "one", "color": "#ffb36b", "named": 1,
            "activeSpaceId": "spc-one", "spaces": [{"id": "spc-one", "title": "SPACE1", "layout": layout}]},
        {"id": "prj-two", "root": two.path(), "identity": directory_identity(two.path()), "title": "two", "color": "#7fe3b0", "named": 1,
            "activeSpaceId": "spc-two", "spaces": [{"id": "spc-two", "title": "SPACE1", "layout": layout}]}
    ]);
    let earlier = json!({"format": 4, "projects": projects}).to_string();
    let current = json!({"format": 5, "projects": projects}).to_string();
    let file = config.path().join("projects.json");
    fs::write(&file, &current).unwrap();
    let want = attempt(
        &Workspace::new(config.path().into()),
        json!({"kind": "snapshot"}),
    );
    fs::write(&file, &earlier).unwrap();
    let store = Workspace::new(config.path().into());
    let got = attempt(&store, json!({"kind": "snapshot"}));
    assert_eq!(
        got, want,
        "a projects.json of format 4 reads as the same file of format 5"
    );
    assert_eq!(
        got.as_ref()
            .map(|snapshot| snapshot["projects"].as_array().map(Vec::len)),
        Ok(Some(2)),
        "a projects.json of format 4 reads both projects"
    );
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        earlier,
        "a read of format 4 leaves the file unchanged"
    );
    attempt(
        &store,
        json!({"kind": "add", "project": {"id": "prj-three", "root": three.path(), "identity": directory_identity(three.path())}}),
    )
    .expect("an add to a projects.json of format 4");
    let written = read(&file);
    assert_eq!(
        written["format"],
        json!(5),
        "the write after a read of format 4 stores format 5"
    );
    let stored = written["projects"].as_array().cloned().unwrap_or_default();
    let ids: Vec<&str> = stored
        .iter()
        .filter_map(|project| project["id"].as_str())
        .collect();
    assert_eq!(
        ids,
        ["prj-one", "prj-two", "prj-three"],
        "the write after a read of format 4 keeps every project"
    );
    assert_eq!(
        stored[..2],
        projects.as_array().unwrap()[..],
        "the write after a read of format 4 keeps every member"
    );
}

/// Runs a store request and returns its answer or its error.
fn attempt(store: &Workspace, request: Value) -> Result<Value, String> {
    store.apply(serde_json::from_value(request).unwrap())
}

// The operation pluginData stores one entry of a plugin key in plugin-data.json and leaves the other keys, and the snapshot carries the
// keys as pluginData; a missing file holds no keys (docs/spec/plugins.md#plugin-data).
// contract: workspace.plugin-data.stores-one-entry
#[test]
fn the_plugin_data_operation_stores_one_entry_and_the_snapshot_carries_it() {
    let config = folder::Folder::new();
    let snapshot = || {
        apply(
            &Workspace::new(config.path().into()),
            json!({"kind":"snapshot"}),
        )
    };
    assert_eq!(snapshot()["pluginData"], json!({}));
    let store = Workspace::new(config.path().into());
    for (plugin, key, value) in [
        ("probe", "accounts", json!(["a"])),
        ("probe", "chosen", json!("a")),
        ("other", "accounts", json!([])),
    ] {
        let request = json!({"kind":"pluginData", "plugin":plugin, "key":key, "entry":{"format":1, "value":value}});
        assert_eq!(apply(&store, request), json!(true), "{plugin} {key}");
    }
    assert_eq!(
        snapshot()["pluginData"],
        json!({"other":{"accounts":{"format":1,"value":[]}},"probe":{"accounts":{"format":1,"value":["a"]},"chosen":{"format":1,"value":"a"}}})
    );
    assert_eq!(
        read(&config.path().join("plugin-data.json"))["format"],
        json!(1)
    );
    for (request, text) in [
        (
            json!({"kind":"pluginData", "key":"k", "entry":{"format":1, "value":1}}),
            "pluginData requires plugin",
        ),
        (
            json!({"kind":"pluginData", "plugin":"probe", "entry":{"format":1, "value":1}}),
            "pluginData requires key",
        ),
        (
            json!({"kind":"pluginData", "plugin":"probe", "key":"k", "entry":{"value":1}}),
            "pluginData requires entry",
        ),
        (
            json!({"kind":"pluginData", "plugin":"probe", "key":"k", "entry":{"format":0, "value":1}}),
            "pluginData requires entry",
        ),
        (
            json!({"kind":"pluginData", "plugin":"probe", "key":"k", "entry":{"format":1, "value":1}, "base":1}),
            "pluginData requires base and default",
        ),
    ] {
        assert_eq!(
            attempt(&store, request.clone()),
            Err(text.into()),
            "{request}"
        );
    }
}

// With base and default the operation stores the entry only when the stored value, or default for a key that stores no entry, equals
// base as a JSON value, and answers false and stores nothing otherwise (docs/spec/plugins.md#plugin-data).
// contract: workspace.plugin-data.replace-compares-base
#[test]
fn a_plugin_data_replace_stores_only_on_its_base() {
    let config = folder::Folder::new();
    let store = Workspace::new(config.path().into());
    let steps = [
        (json!({"n":1, "s":"x"}), json!([]), Value::Null, false),
        (
            json!({"n":1, "s":"x"}),
            json!({}),
            json!({"format":1,"value":{"n":1,"s":"x"}}),
            true,
        ),
        (
            json!("second"),
            json!({}),
            json!({"format":1,"value":{"n":1,"s":"x"}}),
            false,
        ),
        (
            json!("second"),
            serde_json::from_str(r#"{"s":"\u0078","n":1.0}"#).unwrap(),
            json!({"format":1,"value":"second"}),
            true,
        ),
    ];
    for (i, (value, base, want, stored)) in steps.into_iter().enumerate() {
        let request = json!({"kind":"pluginData", "plugin":"probe", "key":"marks", "entry":{"format":1, "value":value}, "base":base, "default":{}});
        assert_eq!(apply(&store, request), json!(stored), "step {i}");
        let snapshot = apply(
            &Workspace::new(config.path().into()),
            json!({"kind":"snapshot"}),
        );
        assert_eq!(snapshot["pluginData"]["probe"]["marks"], want, "step {i}");
    }
}

// A plugin-data.json that is refused is reported as pluginDataError of the snapshot, which still carries the projects, and refuses each
// operation with its error and stays unchanged (docs/spec/plugins.md#plugin-data).
// contract: workspace.plugin-data.refused-file
#[test]
fn a_refused_plugin_data_file_is_reported_and_refuses_writes() {
    let config = folder::Folder::new();
    let path = config.path().join("plugin-data.json");
    let shown = path.display().to_string();
    for (text, error) in [
        (
            r#"{"format":2,"plugins":{}}"#,
            format!("{shown}: plugin-data.json: format must be 1"),
        ),
        (
            r#"{"format":1,"plugins":{"probe":[]}}"#,
            format!("{shown}: plugins.probe must be an object"),
        ),
        (
            r#"{"format":1}"#,
            format!("{shown}: plugin-data.json must hold only format and the object plugins"),
        ),
    ] {
        fs::write(&path, text).unwrap();
        let store = Workspace::new(config.path().into());
        let snapshot = apply(&store, json!({"kind":"snapshot"}));
        assert_eq!(snapshot["pluginDataError"], json!(error), "{text}");
        assert!(snapshot.get("pluginData").is_none(), "{text}");
        assert_eq!(snapshot["projects"], json!([]), "{text}");
        let request = json!({"kind":"pluginData", "plugin":"probe", "key":"marks", "entry":{"format":1, "value":1}});
        assert_eq!(attempt(&store, request), Err(error.clone()), "{text}");
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }
}

// The tab files of the surfaces (docs/spec/projects.md#persistence, F2043): the workbench lists the surfaces that have a folder and
// removes the folder of a surface on the paths that remove its tab state.
// contract: workspace.tab-files.list-and-remove
#[test]
fn tab_files_list_and_remove_the_folders_of_surfaces() {
    let config = tempfile::tempdir().unwrap();
    let store = Workspace::new(config.path().into());
    assert_eq!(apply(&store, json!({"kind": "tabFiles"})), json!([]));
    for surface in [
        "tab-b",
        "tab-a",
        "spc-abcdef/left/notes.tree",
        "overlay/tab-a/guiprobe.gui",
        "dialog/main/notes/@modal-1",
    ] {
        soksak_host::tab_file::append(config.path(), surface, "room.jsonl", "x\n").unwrap();
    }
    assert_eq!(
        apply(&store, json!({"kind": "tabFiles"})),
        json!([
            "dialog/main/notes/@modal-1",
            "overlay/tab-a/guiprobe.gui",
            "spc-abcdef/left/notes.tree",
            "tab-a",
            "tab-b"
        ])
    );
    assert_eq!(
        apply(&store, json!({"kind": "tabFilesRemove", "tab": "tab-a"})),
        Value::Null
    );
    assert!(!config.path().join("tab-files/tab-a").exists());
    let left = json!([
        "dialog/main/notes/@modal-1",
        "overlay/tab-a/guiprobe.gui",
        "spc-abcdef/left/notes.tree",
        "tab-b"
    ]);
    assert_eq!(apply(&store, json!({"kind": "tabFiles"})), left);
    assert_eq!(
        apply(&store, json!({"kind": "tabFilesRemove", "tab": "tab-gone"})),
        Value::Null
    );
    assert_eq!(apply(&store, json!({"kind": "tabFiles"})), left);
}

// contract: workspace.tab-files.list-refuses-other-name
#[test]
fn tab_files_list_refuses_a_folder_of_another_name() {
    let config = tempfile::tempdir().unwrap();
    let store = Workspace::new(config.path().into());
    fs::create_dir_all(config.path().join("tab-files/left%2Fprobe.tree")).unwrap();
    let error = store
        .apply(serde_json::from_value(json!({"kind": "tabFiles"})).unwrap())
        .unwrap_err();
    assert_eq!(
        error,
        "tab-files/left%2Fprobe.tree does not name a surface with a tab state"
    );
}

// A placed modal turns into a tab that starts with the tab state of the modal, so its tab files move to the new tab (F2043).
// contract: workspace.tab-files.move
#[test]
fn tab_files_move_the_folder_of_a_modal_to_its_tab() {
    let config = tempfile::tempdir().unwrap();
    let store = Workspace::new(config.path().into());
    let modal = "dialog/main/notes/@modal-1";
    soksak_host::tab_file::append(config.path(), modal, "room.jsonl", "x\n").unwrap();
    assert_eq!(
        apply(
            &store,
            json!({"kind": "tabFilesMove", "tab": modal, "to": "tab-new"})
        ),
        Value::Null
    );
    assert_eq!(
        soksak_host::tab_file::read(config.path(), "tab-new", "room.jsonl", 0, 2).unwrap()["text"],
        "x\n"
    );
    assert_eq!(
        apply(&store, json!({"kind": "tabFiles"})),
        json!(["tab-new"])
    );
    assert_eq!(
        apply(
            &store,
            json!({"kind": "tabFilesMove", "tab": modal, "to": "tab-other"})
        ),
        Value::Null
    );
    soksak_host::tab_file::append(config.path(), "tab-b", "room.jsonl", "y\n").unwrap();
    let error = store
        .apply(
            serde_json::from_value(
                json!({"kind": "tabFilesMove", "tab": "tab-b", "to": "tab-new"}),
            )
            .unwrap(),
        )
        .unwrap_err();
    assert_eq!(error, "tab files of tab-new exist");
    assert_eq!(
        soksak_host::tab_file::read(config.path(), "tab-new", "room.jsonl", 0, 2).unwrap()["text"],
        "x\n"
    );
}
