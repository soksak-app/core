//! Checks the provision of the plugins installed in the configuration folder and finding their sidecars (the provision
//! of installed plugins in docs/spec/installation.md).

use soksak_host_test_support::folder;

use std::borrow::Cow;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use soksak_host::assets::Assets;
use soksak_host::installed::{self, InstalledAssets, Module};
use soksak_host::sidecars::{Failure, Message, Owner, Sidecars};

/// Writes the content to the configuration folder for each path.
fn write_installed(config: &Path, files: &[(&str, &str)]) {
    for (name, content) in files {
        let file = config.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, content).unwrap();
    }
}

/// A configuration folder in which two enabled plugins, one disabled plugin and one sidecar are installed.
fn installed_fixture() -> folder::Folder {
    let config = folder::Folder::new();
    let state = r#"{"format": 3, "plugins": {
        "tty": {"version": "0.1.0", "path": "plugins/tty/0.1.0", "enabled": true, "sidecars": {"@scope/sidecar-worker": "^0.1.0"}},
        "alpha": {"version": "1.0.0", "path": "plugins/alpha/1.0.0", "enabled": true, "sidecars": {}},
        "off": {"version": "1.0.0", "path": "plugins/off/1.0.0", "enabled": false, "sidecars": {}}},
        "sidecars": {"@scope/sidecar-worker": {"version": "0.1.2", "path": "sidecars/scope-sidecar-worker/0.1.2/darwin-arm64"}}}"#;
    write_installed(
        config.path(),
        &[
            ("plugins/installed.json", state),
            (
                "plugins/tty/0.1.0/package.json",
                r#"{"name": "@scope/plugin-tty"}"#,
            ),
            (
                "plugins/alpha/1.0.0/package.json",
                r#"{"name": "plugin-alpha"}"#,
            ),
            (
                "plugins/off/1.0.0/package.json",
                r#"{"name": "plugin-off"}"#,
            ),
            (
                "plugins/tty/0.1.0/plugin.json",
                r#"{"id": "tty", "dependencies": {"@scope/sidecar-worker": "^0.1.0"}}"#,
            ),
            ("plugins/tty/0.1.0/ui/tty.js", "export const tty = 1;"),
            (
                "plugins/tty/0.1.0/diagnostics.json",
                "{\n  \"module\": \"ui/d.js\",\n  \"exposes\": {}\n}\n",
            ),
            ("plugins/alpha/1.0.0/plugin.json", r#"{"id": "alpha"}"#),
            ("plugins/off/1.0.0/plugin.json", r#"{"id": "off"}"#),
            (
                "sidecars/scope-sidecar-worker/0.1.2/darwin-arm64/sidecar.json",
                r#"{"executable": "build/worker", "protocol": 1}"#,
            ),
        ],
    );
    config
}

/// with_config puts the installed folder for each `CONFIG/<path>` of the JSON text, because folder is the absolute path of the
/// installed folder: the configuration directory of the test joined with each part of the path, as JSON text.
fn with_config(config: &folder::Folder, text: &str) -> String {
    let mut parts = text.split("CONFIG/");
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let end = part.find('"').expect("a CONFIG path ends at its quote");
        let folder = part[..end]
            .split('/')
            .fold(config.path().to_path_buf(), |path, name| path.join(name));
        out.push_str(&json_text(&folder.display().to_string()));
        out.push_str(&part[end..]);
    }
    out
}

/// The text as it stands between the quotes of a JSON string.
fn json_text(text: &str) -> String {
    let quoted = serde_json::to_string(text).unwrap();
    quoted[1..quoted.len() - 1].to_string()
}

fn text(data: Vec<u8>) -> String {
    String::from_utf8(data).unwrap()
}

// contract: installed.document.lists-enabled-plugins
#[test]
fn installed_plugins_document_lists_enabled_plugins_by_id() {
    let config = installed_fixture();
    let release = with_config(
        &config,
        r#"{"plugins":[{"id":"alpha","package":"plugin-alpha","version":"1.0.0","folder":"CONFIG/plugins/alpha/1.0.0","manifest":{"id":"alpha"}},{"id":"tty","package":"@scope/plugin-tty","version":"0.1.0","folder":"CONFIG/plugins/tty/0.1.0","manifest":{"id":"tty","dependencies":{"@scope/sidecar-worker":"^0.1.0"}},"sidecars":{"@scope/sidecar-worker":{}}}]}"#,
    );
    assert_eq!(
        text(installed::installed_plugins_document(config.path(), false)),
        release
    );
    let diagnostic = with_config(
        &config,
        r#"{"plugins":[{"id":"alpha","package":"plugin-alpha","version":"1.0.0","folder":"CONFIG/plugins/alpha/1.0.0","manifest":{"id":"alpha"}},{"id":"tty","package":"@scope/plugin-tty","version":"0.1.0","folder":"CONFIG/plugins/tty/0.1.0","manifest":{"id":"tty","dependencies":{"@scope/sidecar-worker":"^0.1.0"}},"sidecars":{"@scope/sidecar-worker":{}},"diagnostics":{"module":"ui/d.js","exposes":{}}}]}"#,
    );
    assert_eq!(
        text(installed::installed_plugins_document(config.path(), true)),
        diagnostic
    );
    let empty = folder::Folder::new();
    assert_eq!(
        text(installed::installed_plugins_document(empty.path(), true)),
        r#"{"plugins":[]}"#
    );
}

// contract: installed.document.sidecar-facts
#[test]
fn installed_plugins_document_declares_the_message_form_and_host_operations_of_each_sidecar() {
    let config = installed_fixture();
    write_installed(
        config.path(),
        &[(
            "sidecars/scope-sidecar-worker/0.1.2/darwin-arm64/sidecar.json",
            r#"{"executable": "build/worker", "protocol": 1, "message": {"form": "json-object", "operationField": "operation"}, "hostReadOperations": ["list"]}"#,
        )],
    );
    assert_eq!(
        text(installed::installed_plugins_document(config.path(), false)),
        with_config(
            &config,
            r#"{"plugins":[{"id":"alpha","package":"plugin-alpha","version":"1.0.0","folder":"CONFIG/plugins/alpha/1.0.0","manifest":{"id":"alpha"}},{"id":"tty","package":"@scope/plugin-tty","version":"0.1.0","folder":"CONFIG/plugins/tty/0.1.0","manifest":{"id":"tty","dependencies":{"@scope/sidecar-worker":"^0.1.0"}},"sidecars":{"@scope/sidecar-worker":{"message":{"form":"json-object","operationField":"operation"}}}}]}"#
        )
    );
}

// contract: installed.document.names-from-package-json
#[test]
fn installed_plugins_document_reads_the_name_from_the_package_json() {
    let config = installed_fixture();
    write_installed(
        config.path(),
        &[(
            "plugins/alpha/1.0.0/package.json",
            r#"{"name": "plugin-renamed"}"#,
        )],
    );
    let renamed = text(installed::installed_plugins_document(config.path(), false));
    assert!(
        renamed.contains(r#"{"id":"alpha","package":"plugin-renamed","version":"1.0.0","folder":"#),
        "renamed document {renamed}"
    );
    let file = config
        .path()
        .join("plugins")
        .join("alpha")
        .join("1.0.0")
        .join("package.json");
    std::fs::remove_file(&file).unwrap();
    assert_eq!(
        text(installed::installed_plugins_document(config.path(), false)),
        format!(
            r#"{{"error":"{}: {}"}}"#,
            json_text(&file.display().to_string()),
            soksak_host_test_support::test_system::MISSING_FILE_REASON
        )
    );
}

// contract: installed.document.refuses-package
#[test]
fn installed_plugins_document_refuses_a_package_field() {
    let config = installed_fixture();
    write_installed(
        config.path(),
        &[(
            "plugins/installed.json",
            r#"{"format": 3, "plugins": {"alpha": {"package": "plugin-alpha", "version": "1.0.0", "path": "plugins/alpha/1.0.0", "enabled": true, "sidecars": {}}}, "sidecars": {}}"#,
        )],
    );
    let state = config.path().join("plugins").join("installed.json");
    assert_eq!(
        text(installed::installed_plugins_document(config.path(), false)),
        format!(
            r#"{{"error":"{}: plugins/installed.json alpha: unknown field package"}}"#,
            json_text(&state.display().to_string())
        )
    );
}

// contract: installed.document.reports-errors
#[test]
fn installed_plugins_document_reports_an_invalid_state() {
    let config = installed_fixture();
    write_installed(
        config.path(),
        &[("plugins/tty/0.1.0/diagnostics.json", "{")],
    );
    let file = config
        .path()
        .join("plugins")
        .join("tty")
        .join("0.1.0")
        .join("diagnostics.json");
    assert_eq!(
        text(installed::installed_plugins_document(config.path(), true)),
        format!(
            r#"{{"error":"{} is not valid JSON"}}"#,
            json_text(&file.display().to_string())
        )
    );
    write_installed(
        config.path(),
        &[
            ("plugins/tty/0.1.0/diagnostics.json", "{}"),
            ("plugins/alpha/1.0.0/plugin.json", "{"),
        ],
    );
    let manifest = config
        .path()
        .join("plugins")
        .join("alpha")
        .join("1.0.0")
        .join("plugin.json");
    assert_eq!(
        text(installed::installed_plugins_document(config.path(), false)),
        format!(
            r#"{{"error":"{} is not valid JSON"}}"#,
            json_text(&manifest.display().to_string())
        )
    );
    std::fs::remove_file(&manifest).unwrap();
    assert_eq!(
        text(installed::installed_plugins_document(config.path(), false)),
        format!(
            r#"{{"error":"{}: the plugin manifest is missing"}}"#,
            json_text(&manifest.display().to_string())
        )
    );
    write_installed(
        config.path(),
        &[(
            "plugins/installed.json",
            r#"{"format": 9, "plugins": {}, "sidecars": {}}"#,
        )],
    );
    let file = config.path().join("plugins").join("installed.json");
    assert_eq!(
        text(installed::installed_plugins_document(config.path(), false)),
        format!(
            r#"{{"error":"{}: plugins/installed.json: format must be 3"}}"#,
            json_text(&file.display().to_string())
        )
    );
}

// contract: installed.plugin-json.invalid-text
#[test]
fn installed_plugin_json_invalid_text_names_only_the_file() {
    let config = installed_fixture();
    let manifest = config
        .path()
        .join("plugins")
        .join("alpha")
        .join("1.0.0")
        .join("plugin.json");
    for content in ["", "{"] {
        write_installed(
            config.path(),
            &[("plugins/alpha/1.0.0/plugin.json", content)],
        );
        assert_eq!(
            text(installed::installed_plugins_document(config.path(), false)),
            format!(
                r#"{{"error":"{} is not valid JSON"}}"#,
                json_text(&manifest.display().to_string())
            )
        );
    }
}

// contract: installed.json.invalid-text
#[test]
fn installed_json_invalid_text_names_only_the_file() {
    let config = installed_fixture();
    write_installed(config.path(), &[("plugins/installed.json", "{")]);
    let file = config.path().join("plugins").join("installed.json");
    assert_eq!(
        text(installed::installed_plugins_document(config.path(), false)),
        format!(
            r#"{{"error":"{} is not valid JSON"}}"#,
            json_text(&file.display().to_string())
        )
    );
}

// contract: installed.package-json.invalid-text
#[test]
fn installed_package_json_invalid_text_names_only_the_file() {
    let config = installed_fixture();
    write_installed(config.path(), &[("plugins/alpha/1.0.0/package.json", "{")]);
    let file = config
        .path()
        .join("plugins")
        .join("alpha")
        .join("1.0.0")
        .join("package.json");
    assert_eq!(
        text(installed::installed_plugins_document(config.path(), false)),
        format!(
            r#"{{"error":"{} is not valid JSON"}}"#,
            json_text(&file.display().to_string())
        )
    );
}

/// A frontend that returns the path as it is.
struct Frontend;

impl Assets for Frontend {
    fn get(&self, key: &str) -> Option<Cow<'_, [u8]>> {
        ["/modules/soksak/dist/index.js", "/index.html"]
            .contains(&key)
            .then(|| Cow::Owned(format!("frontend {key}").into_bytes()))
    }
}

// contract: installed.modules.serve-installed-files
#[test]
fn installed_assets_serve_the_files_of_enabled_packages() {
    let config = installed_fixture();
    let directory = Arc::new(OnceLock::new());
    let assets = InstalledAssets {
        frontend: std::sync::Arc::new(Frontend),
        config_dir: directory.clone(),
        diagnostics: false,
    };
    let get = |path: &str| assets.get(path).map(|data| text(data.into_owned()));
    assert_eq!(
        get("/index.html"),
        None,
        "assets answer nothing before the host sets the configuration directory"
    );
    directory.set(config.path().to_path_buf()).unwrap();
    assert_eq!(
        get("/modules/@scope/plugin-tty/ui/tty.js").as_deref(),
        Some("export const tty = 1;")
    );
    for path in [
        "/modules/@scope/plugin-tty/ui/missing.js",
        "/modules/@scope/plugin-tty/ui/../plugin.json",
        "/modules/plugin-alpha//plugin.json",
    ] {
        assert_eq!(
            installed::installed_module(config.path(), path),
            Ok(Module::Missing),
            "{path}"
        );
    }
    assert_eq!(get("/modules/plugin-off/plugin.json"), None);
    for path in ["/modules/soksak/dist/index.js", "/index.html"] {
        assert_eq!(get(path), Some(format!("frontend {path}")), "{path}");
    }
    assert!(
        get(installed::INSTALLED_PLUGINS_PATH)
            .unwrap()
            .starts_with(r#"{"plugins":[{"id":"alpha""#)
    );
}

// contract: installed.modules.unreadable-installation-serves-frontend
#[test]
fn an_unreadable_installation_serves_the_frontend_modules() {
    let config = folder::Folder::new();
    write_installed(
        config.path(),
        &[("plugins/installed.json", r#"{"format": 2, "plugins": {}}"#)],
    );
    for path in [
        "/modules/soksak/dist/index.js",
        "/modules/@soksak/plugin-api/index.js",
    ] {
        assert_eq!(
            installed::installed_module(config.path(), path),
            Ok(Module::Frontend),
            "{path} with an unreadable installation"
        );
    }
}

/// A configuration directory where the enabled plugin alpha declares the shared modules of the point language and the
/// disabled plugin off declares a point of the same name.
fn shared_fixture() -> folder::Folder {
    let config = installed_fixture();
    write_installed(
        config.path(),
        &[
            (
                "plugins/alpha/1.0.0/plugin.json",
                r#"{"id": "alpha", "extends": {"language": {"version": "1.0.0", "schema": {},
                "modules": {"@codemirror/state": "ui/state.js", "gone": "ui/gone.js", "outside": "../../tty/0.1.0/ui/tty.js"}}}}"#,
            ),
            ("plugins/alpha/1.0.0/ui/state.js", "export const state = 1;"),
            (
                "plugins/off/1.0.0/plugin.json",
                r#"{"id": "off", "extends": {"language": {"version": "1.0.0", "schema": {}, "modules": {"x": "ui/x.js"}}}}"#,
            ),
            ("plugins/off/1.0.0/ui/x.js", "export const x = 1;"),
        ],
    );
    config
}

// contract: installed.shared.serve-extension-point-modules
#[test]
fn installed_assets_serve_the_shared_modules_of_extension_points() {
    let config = shared_fixture();
    let directory = Arc::new(OnceLock::new());
    directory.set(config.path().to_path_buf()).unwrap();
    let assets = InstalledAssets {
        frontend: std::sync::Arc::new(Frontend),
        config_dir: directory,
        diagnostics: false,
    };
    let served = assets
        .get("/shared/alpha.language/@codemirror/state.js")
        .map(|data| data.into_owned());
    assert_eq!(served.map(text).as_deref(), Some("export const state = 1;"));
    // A path without .js, an undeclared point, an unmapped specifier, a missing file, a path outside the package and
    // a disabled plugin are not found.
    for path in [
        "/shared/alpha.language/@codemirror/state",
        "/shared/alpha.missing/@codemirror/state.js",
        "/shared/alpha.language/@codemirror/view.js",
        "/shared/alpha.language/gone.js",
        "/shared/alpha.language/outside.js",
        "/shared/off.language/x.js",
        "/shared/nobody.language/x.js",
        "/shared/alpha",
        "/shared/alpha.language/.js",
    ] {
        assert_eq!(
            installed::installed_shared(config.path(), path),
            Ok(Module::Missing),
            "{path}"
        );
        assert!(assets.get(path).is_none(), "{path}");
    }
    write_installed(config.path(), &[("plugins/alpha/1.0.0/plugin.json", "{")]);
    let error =
        installed::installed_shared(config.path(), "/shared/alpha.language/@codemirror/state.js")
            .unwrap_err();
    let manifest = config
        .path()
        .join("plugins")
        .join("alpha")
        .join("1.0.0")
        .join("plugin.json");
    assert!(error.contains(&manifest.display().to_string()), "{error}");
}

/// A window that receives nothing: the checks of the installed sidecars read only the error of a send.
#[derive(Clone)]
struct Window;

impl Owner for Window {
    fn key(&self) -> String {
        "a".into()
    }
    fn root(&self) -> Result<String, String> {
        Ok("/projects/a".into())
    }

    fn deliver(&self, _message: Message) {}
    fn deliver_failure(&self, failure: Failure) {
        panic!("unexpected sidecar failure: {failure:?}");
    }
}

/// The error of a send to the installed sidecar name after the host declares the installed sidecars of config.
fn send_error(config: &Path, name: &str) -> String {
    let declarations = installed::installed_sidecars(config).unwrap();
    let sidecars = Sidecars::<Window>::new(&declarations, config.to_path_buf()).unwrap();
    let body = serde_json::value::RawValue::from_string("{}".into()).unwrap();
    let error = sidecars.send(&Window, name, "s1", &body).unwrap_err();
    sidecars.stop();
    error
}

// contract: installed.sidecars.resolve-installed-folders, sidecars.declaration.refuses-missing-sidecar-json
#[test]
fn installed_sidecars_resolve_the_installed_version_folders() {
    let config = installed_fixture();
    let declarations = installed::installed_sidecars(config.path()).unwrap();
    let folder = config
        .path()
        .join("sidecars")
        .join("scope-sidecar-worker")
        .join("0.1.2")
        .join("darwin-arm64");
    assert_eq!(declarations.len(), 1);
    assert_eq!(declarations[0].name, "@scope/sidecar-worker");
    assert_eq!(declarations[0].folder, folder);
    assert_eq!(
        text(declarations[0].data.clone()),
        r#"{"executable": "build/worker", "protocol": 1}"#
    );
    let missing = folder.join("sidecar.json");
    std::fs::remove_file(&missing).unwrap();
    // The sidecar without sidecar.json is not declared, and a send to it names the missing file.
    let error = send_error(config.path(), "@scope/sidecar-worker");
    assert!(
        error.starts_with(&format!(
            "sidecar @scope/sidecar-worker: {}: ",
            missing.display()
        )),
        "{error}"
    );
    write_installed(
        config.path(),
        &[(
            "plugins/tty/0.1.0/plugin.json",
            r#"{"id": "tty", "dependencies": {"@scope/sidecar-other": "^0.1.0"}}"#,
        )],
    );
    let manifest = config
        .path()
        .join("plugins")
        .join("tty")
        .join("0.1.0")
        .join("plugin.json");
    assert_eq!(
        send_error(config.path(), "@scope/sidecar-other"),
        format!(
            "sidecar @scope/sidecar-other: {}: sidecar @scope/sidecar-other has no installed version",
            manifest.display()
        )
    );
    let empty = folder::Folder::new();
    assert!(
        installed::installed_sidecars(empty.path())
            .unwrap()
            .is_empty()
    );
}

// contract: installed.sidecars.unreadable-installation-starts-without-sidecars
#[test]
fn an_unreadable_installation_starts_the_sidecars_without_declarations() {
    for (case, file, text) in [
        (
            "an earlier installed.json form",
            "plugins/installed.json",
            r#"{"format": 2, "plugins": {}}"#,
        ),
        (
            "an invalid plugin.json",
            "plugins/tty/0.1.0/plugin.json",
            "{",
        ),
    ] {
        let config = installed_fixture();
        write_installed(config.path(), &[(file, text)]);
        let sidecars = installed::new_installed_sidecars::<Window>(config.path().to_path_buf())
            .unwrap_or_else(|error| panic!("{case}: the start failed: {error}"));
        let body = serde_json::value::RawValue::from_string("{}".into()).unwrap();
        assert_eq!(
            sidecars
                .send(&Window, "@scope/sidecar-worker", "s1", &body)
                .unwrap_err(),
            "sidecar @scope/sidecar-worker is not declared by any plugin",
            "{case}"
        );
        sidecars.stop();
    }
}

// contract: installed.sidecars.leave-out-plugin-dependencies
#[test]
fn installed_sidecars_leave_out_the_packages_of_installed_plugins() {
    let config = installed_fixture();
    // The packages of an enabled and a disabled plugin are plugin dependencies, not sidecars.
    write_installed(
        config.path(),
        &[(
            "plugins/tty/0.1.0/plugin.json",
            r#"{"id": "tty", "dependencies": {"@scope/sidecar-worker": "^0.1.0", "plugin-alpha": "^1.0.0", "plugin-off": "^1.0.0"}}"#,
        )],
    );
    let declarations = installed::installed_sidecars(config.path()).unwrap();
    let names: Vec<&str> = declarations.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["@scope/sidecar-worker"]);
}

// contract: installed.sidecars.dependents-of-a-shared-sidecar
#[test]
fn installed_sidecars_list_every_dependent_plugin() {
    let config = installed_fixture();
    // A second enabled plugin that lists the same sidecar is one more dependent of the one declaration.
    write_installed(
        config.path(),
        &[(
            "plugins/alpha/1.0.0/plugin.json",
            r#"{"id": "alpha", "dependencies": {"@scope/sidecar-worker": "^0.1.0"}}"#,
        )],
    );
    let declarations = installed::installed_sidecars(config.path()).unwrap();
    assert_eq!(declarations.len(), 1);
    assert_eq!(declarations[0].dependents, ["alpha", "tty"]);
}

// contract: document.plugin.folder
#[test]
fn plugin_folder_is_the_folder_of_the_enabled_installed_plugin() {
    let config = installed_fixture();
    assert_eq!(
        installed::plugin_folder(config.path(), "alpha"),
        Ok(config.path().join("plugins/alpha/1.0.0"))
    );
    for plugin in ["off", "nobody"] {
        assert_eq!(
            installed::plugin_folder(config.path(), plugin),
            Err(format!("plugin {plugin} is not installed and enabled"))
        );
    }
}

// contract: document.message.forward
#[test]
fn document_message_is_sent_to_the_surface_or_its_reason_is_logged() {
    use soksak_host::documents::{Message, document_message};
    match document_message("tab-1", "page", r#"{"message":{"type":"reply","id":3}}"#) {
        Ok(Message::Forward(payload)) => assert_eq!(
            payload.to_string(),
            r#"{"document":"page","message":{"id":3,"type":"reply"},"surface":"tab-1"}"#
        ),
        _ => panic!("the message was not forwarded"),
    }
    match document_message(
        "tab-1",
        "page",
        r#"{"error":"the message data is not JSON"}"#,
    ) {
        Ok(Message::Failure(reason)) => assert_eq!(reason, "the message data is not JSON"),
        _ => panic!("the failure was not reported"),
    }
    assert_eq!(
        document_message("tab-1", "page", "{}").err(),
        Some("document message page has neither message nor error".to_string())
    );
}
