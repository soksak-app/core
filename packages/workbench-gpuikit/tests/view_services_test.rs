//! The view calls that the gpuikit workbench answers with a host call or with what the window holds, as the main page and the mygo
//! workbench answer them ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).

use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    declarations::Shortcut,
    shell::Model,
    view_calls::{Call, Route, route},
    view_services::{
        clipboard_persist, clipboard_persisted, clipboard_read, clipboard_read_answer,
        Dialog, Follows, clipboard_text, command_run, composition_declaration, composition_place,
        contributions_of, dialog_close, error_line, fail_contribution, failure_id, files_watch,
        link, program_run, region_call, region_answer, screen_watched, session_of, shortcut_rows,
        sidecar_route, sidecar_send,
    },
};

fn call(command: &str, params: Value) -> Call {
    Call {
        surface: "a1".to_string(),
        plugin: "notes".to_string(),
        generation: 3,
        id: 7,
        command: command.to_string(),
        params,
        cids: None,
    }
}

#[test]
fn the_error_and_the_link_calls_are_routed() {
    assert_eq!(route("runtime.error"), Route::RuntimeError);
    assert_eq!(route("runtime.links.open"), Route::RuntimeLinksOpen);
}

/// `runtime.error` takes `{where, text}` and records `surface <surface> <where>: <text>`; a where with a control character or `: `
/// and an empty text are refused, and nothing is recorded.
#[test]
fn a_view_error_is_a_where_and_a_text() {
    assert_eq!(
        error_line("a1", &json!({"where": "load notes", "text": "gone"})),
        Ok(("surface a1 load notes".to_string(), "gone".to_string()))
    );
    let place = r#"view call runtime.error requires a non-empty where without a control character or ": ""#;
    for params in [
        json!({"where": "", "text": "gone"}),
        json!({"where": "a: b", "text": "gone"}),
        json!({"where": "a\u{7}", "text": "gone"}),
        json!({"text": "gone"}),
        Value::Null,
    ] {
        assert_eq!(error_line("a1", &params), Err(place.to_string()), "{params}");
    }
    for params in [json!({"where": "load"}), json!({"where": "load", "text": ""})] {
        assert_eq!(
            error_line("a1", &params),
            Err("view call runtime.error requires a non-empty text".to_string()),
            "{params}"
        );
    }
}

/// `runtime.links.open` takes a non-empty URL text, which the host call `linkOpen {url}` opens.
#[test]
fn a_link_is_a_non_empty_url() {
    assert_eq!(
        link(&json!("https://example.com")),
        Ok(json!({"url": "https://example.com"}))
    );
    assert_eq!(
        link(&json!("")),
        Err("view call runtime.links.open requires a non-empty URL".to_string())
    );
    assert_eq!(
        link(&json!(7)),
        Err("view call runtime.links.open requires a string".to_string())
    );
}

#[test]
fn the_clipboard_and_the_sidecar_calls_are_routed() {
    assert_eq!(route("runtime.clipboard.read"), Route::RuntimeClipboardRead);
    assert_eq!(route("runtime.clipboard.writeText"), Route::RuntimeClipboardWriteText);
    assert_eq!(route("runtime.clipboard.persistPNG"), Route::RuntimeClipboardPersistPNG);
    assert_eq!(route("runtime.sidecar.send"), Route::RuntimeSidecarSend);
    assert_eq!(route("runtime.sidecar.on"), Route::RuntimeSidecarOn);
    assert_eq!(route("runtime.sidecar.onFailure"), Route::RuntimeSidecarOnFailure);
}

/// A text read and a file URL read go through `clipboardRead`, and a PNG read through `clipboardReadViewPNG` of the surface, each
/// user-initiated; another type is not served.
#[test]
fn a_clipboard_read_names_its_type() {
    assert_eq!(
        clipboard_read("a1", &json!("text")),
        Ok(("clipboardRead", json!({"type": "text", "userInitiated": true})))
    );
    assert_eq!(
        clipboard_read("a1", &json!("fileURLs")),
        Ok(("clipboardRead", json!({"type": "fileURLs", "userInitiated": true})))
    );
    assert_eq!(
        clipboard_read("a1", &json!("png")),
        Ok(("clipboardReadViewPNG", json!({"surface": "a1", "userInitiated": true})))
    );
    assert_eq!(
        clipboard_read("a1", &json!("html")),
        Err("view call runtime.clipboard.read html is not served".to_string())
    );
    assert_eq!(
        clipboard_read("a1", &json!(1)),
        Err("view call runtime.clipboard.read requires a string".to_string())
    );
}

/// The answer of a read is the value of its type, null for a clipboard without a payload of that type, and an error for a reply of
/// another type.
#[test]
fn a_clipboard_read_answers_the_value_of_its_type() {
    let text = json!({"present": true, "type": "text", "text": "hello"});
    assert_eq!(clipboard_read_answer("text", text), Ok(json!("hello")));
    let urls = json!({"present": true, "type": "fileURLs", "urls": ["file:///a"]});
    assert_eq!(clipboard_read_answer("fileURLs", urls), Ok(json!(["file:///a"])));
    let absent = json!({"present": false, "type": "text"});
    assert_eq!(clipboard_read_answer("text", absent), Ok(Value::Null));
    assert_eq!(
        clipboard_read_answer("text", json!({"present": true, "type": "fileURLs"})),
        Err("clipboard response type mismatch for text".to_string())
    );
    let binary = "0123456789abcdef0123456789abcdef";
    let png = json!({"present": true, "type": "png", "binary": binary});
    assert_eq!(clipboard_read_answer("png", png.clone()), Ok(png));
    assert_eq!(
        clipboard_read_answer("png", json!({"present": false, "type": "png"})),
        Ok(Value::Null)
    );
    assert_eq!(
        clipboard_read_answer("png", json!({"present": true, "type": "png", "binary": "x"})),
        Err("view call runtime.clipboard.read png: the clipboard png reply of the host is invalid".to_string())
    );
}

/// A write takes a text, and a persist takes the id of an upload to the binary path of the view and answers the path with its shell
/// quoting.
#[test]
fn a_clipboard_write_takes_a_text_and_a_persist_an_upload() {
    assert_eq!(clipboard_text(&json!("a")), Ok(json!("a")));
    assert_eq!(
        clipboard_text(&json!({})),
        Err("view call runtime.clipboard.writeText requires a string".to_string())
    );
    let binary = "0123456789abcdef0123456789abcdef";
    assert_eq!(
        clipboard_persist("a1", &json!({"binary": binary})),
        Ok(json!({"surface": "a1", "binary": binary}))
    );
    let refusal = "view call runtime.clipboard.persistPNG requires binary, the id of an upload to the binary path of the view";
    for params in [json!({"data": "AAAA"}), json!({"binary": "ABC"})] {
        assert_eq!(clipboard_persist("a1", &params), Err(refusal.to_string()), "{params}");
    }
    assert_eq!(
        clipboard_persist("a1", &json!("x")),
        Err("view call runtime.clipboard.persistPNG requires an object".to_string())
    );
    assert_eq!(
        clipboard_persisted(json!({"path": "/tmp/it's.png"})),
        Ok(json!({"path": "/tmp/it's.png", "shellQuotedPath": "'/tmp/it'\\''s.png'"}))
    );
    assert_eq!(
        clipboard_persisted(json!({"path": ""})),
        Err("view call runtime.clipboard.persistPNG: the clipboard PNG persistence reply of the host is invalid".to_string())
    );
}

/// A send goes to a declared sidecar for the surface of the view with its source generation, its correlation identifiers and its
/// grant; a route names a declared sidecar and a non-empty id, and a failure follow a non-empty id.
#[test]
fn a_sidecar_call_names_a_declared_sidecar() {
    let sidecars = ["notes-sync".to_string()];
    assert_eq!(
        sidecar_send(
            &call("runtime.sidecar.send", json!({"sidecar": "notes-sync", "id": "a1", "body": {"op": 1}})),
            &sidecars
        ),
        Ok(json!({"source": "a1", "generation": 3, "sidecar": "notes-sync", "surface": "a1", "body": {"op": 1}, "cids": []}))
    );
    assert_eq!(
        sidecar_send(
            &call("runtime.sidecar.send", json!({"sidecar": "notes-sync", "id": "a1", "body": 1, "cids": ["c"], "grant": "notes.folder"})),
            &sidecars
        ),
        Ok(json!({"source": "a1", "generation": 3, "sidecar": "notes-sync", "surface": "a1", "body": 1, "cids": ["c"], "grant": "notes.folder"}))
    );
    for (params, refusal) in [
        (json!({"sidecar": "other", "id": "a1"}), "surface a1 cannot send to sidecar other"),
        (json!({"sidecar": "notes-sync", "id": "b2"}), "surface a1 cannot send to sidecar surface b2"),
        (json!({"sidecar": "notes-sync", "id": "a1", "grant": ""}), "surface a1 sends an empty grant to sidecar notes-sync"),
    ] {
        assert_eq!(
            sidecar_send(&call("runtime.sidecar.send", params.clone()), &sidecars),
            Err(refusal.to_string()),
            "{params}"
        );
    }
    assert_eq!(
        sidecar_route(&call("runtime.sidecar.on", json!({"sidecar": "notes-sync", "id": "a1"})), &sidecars),
        Ok(json!({"surface": "a1", "generation": 3, "sidecar": "notes-sync", "id": "a1", "on": true}))
    );
    assert_eq!(
        sidecar_route(&call("runtime.sidecar.on", json!({"sidecar": "notes-sync", "id": ""})), &sidecars),
        Err("view call runtime.sidecar.on requires a non-empty id".to_string())
    );
    assert_eq!(
        sidecar_route(&call("runtime.sidecar.on", json!({"sidecar": "other", "id": "a1"})), &sidecars),
        Err("view call runtime.sidecar.on: notes declares no sidecar other".to_string())
    );
    assert_eq!(failure_id(&json!({"id": "a1", "sidecar": "notes-sync"})), Ok("a1".to_string()));
    assert_eq!(
        failure_id(&json!({"id": ""})),
        Err("view call runtime.sidecar.onFailure requires a non-empty id".to_string())
    );
}

#[test]
fn the_session_and_the_file_watches_are_routed() {
    assert_eq!(route("runtime.session.watch"), Route::RuntimeSessionWatch);
    assert_eq!(route("runtime.session.unwatch"), Route::RuntimeSessionUnwatch);
    assert_eq!(route("runtime.files.watch"), Route::RuntimeFilesWatch);
    assert_eq!(route("runtime.files.unwatch"), Route::RuntimeFilesUnwatch);
}

/// A file watch names a non-empty array of paths and whether it is recursive, false when absent, for the generation of the view; an
/// unwatch names the watch, a positive integer ([file watches](../../../docs/spec/native-surfaces.md#file-watches)).
#[test]
fn a_file_watch_names_its_paths_and_an_unwatch_its_watch() {
    assert_eq!(
        files_watch(&call("runtime.files.watch", json!({"paths": ["/a"]}))),
        Ok(("filesWatch", json!({"surface": "a1", "generation": 3, "paths": ["/a"], "recursive": false})))
    );
    assert_eq!(
        files_watch(&call("runtime.files.watch", json!({"paths": ["/a", "/b"], "recursive": true}))),
        Ok(("filesWatch", json!({"surface": "a1", "generation": 3, "paths": ["/a", "/b"], "recursive": true})))
    );
    for params in [json!({"paths": []}), json!({"paths": [1]}), json!({})] {
        assert_eq!(
            files_watch(&call("runtime.files.watch", params.clone())),
            Err("view call runtime.files.watch requires paths as a non-empty array of texts".to_string()),
            "{params}"
        );
    }
    assert_eq!(
        files_watch(&call("runtime.files.watch", json!({"paths": ["/a"], "recursive": 1}))),
        Err("view call runtime.files.watch requires recursive as a boolean".to_string())
    );
    assert_eq!(
        files_watch(&call("runtime.files.unwatch", json!({"watch": 4}))),
        Ok(("filesUnwatch", json!({"surface": "a1", "generation": 3, "watch": 4})))
    );
    for params in [json!({"watch": 0}), json!({"watch": 1.5}), json!({})] {
        assert_eq!(
            files_watch(&call("runtime.files.unwatch", params.clone())),
            Err("view call runtime.files.unwatch requires watch as a positive integer".to_string()),
            "{params}"
        );
    }
    assert_eq!(
        files_watch(&call("runtime.files.watch", json!("/a"))),
        Err("view call runtime.files.watch requires an object".to_string())
    );
}

/// A session watch names a non-empty session; the first watch of a session registers the screen notifications at its sidecar and the
/// last unwatch ends the registration, and a reply that names another session or another watching fails.
#[test]
fn a_screen_watch_registers_once_for_its_session() {
    assert_eq!(
        session_of("runtime.session.watch", &json!({"session": "s1"})),
        Ok("s1".to_string())
    );
    assert_eq!(
        session_of("runtime.session.unwatch", &json!({"session": ""})),
        Err("view call runtime.session.unwatch requires a non-empty session".to_string())
    );
    let mut follows = Follows::default();
    assert!(follows.watch_screen("s1", "a1", 3), "the first watch registers");
    follows.screen_registered("s1", true);
    assert!(!follows.watch_screen("s1", "b2", 1), "a registered session registers no more");
    assert_eq!(
        follows.screen_watchers("s1"),
        vec![("a1".to_string(), 3), ("b2".to_string(), 1)]
    );
    assert!(!follows.unwatch_screen("s1", "a1", 3), "a watch is left");
    assert!(follows.unwatch_screen("s1", "b2", 1), "the last unwatch ends the registration");
    follows.screen_registered("s1", false);
    assert!(follows.screen_watchers("s1").is_empty());
    assert!(!follows.unwatch_screen("s1", "b2", 1), "an unwatch of no watch changes nothing");
    assert_eq!(
        screen_watched(&json!({"session": "s1", "watching": true}), "s1", true),
        Ok(())
    );
    assert_eq!(
        screen_watched(&json!({"session": "s2", "watching": true}), "s1", true),
        Err("runtime.session.watch: the sidecar reply names no session s1".to_string())
    );
    assert_eq!(
        screen_watched(&json!({"session": "s1", "watching": true}), "s1", false),
        Err("runtime.session.watch: the sidecar reply names another watching for session s1".to_string())
    );
}

/// model returns a window that loads notes, which declares the dialog pick and depends on the package of tasks, tasks, which declares
/// the command tasks.add, and mail, which notes does not reach.
fn model() -> Model {
    let surface = json!({"composition": {"kind": "view", "page": "index.html"}});
    let notes = json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>", "surface": surface,
        "dependencies": {"@soksak/tasks": "^1.0.0", "notes-sync": "^1.0.0"},
        "dialogs": {"pick": {"page": "pick.html"}},
    });
    let tasks = json!({
        "id": "tasks", "name": "Tasks", "mark": "T", "icon": "<path d=\"M0 0h16v16H0z\"/>", "surface": surface,
        "exposes": {"commands": [{"name": "tasks.add"}]},
    });
    let mail = json!({
        "id": "mail", "name": "Mail", "mark": "M", "icon": "<path d=\"M0 0h16v16H0z\"/>", "surface": surface,
        "exposes": {"commands": [{"name": "mail.send"}]},
    });
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model =
        Model::declared("main", &environment, &[notes, tasks, mail]).expect("the declared model");
    for (id, package) in [("notes", "@soksak/notes"), ("tasks", "@soksak/tasks"), ("mail", "@soksak/mail")] {
        model.packages.insert(id.to_string(), package.to_string());
    }
    model
}

#[test]
fn the_command_the_program_and_the_dialog_calls_are_routed() {
    assert_eq!(route("runtime.command.run"), Route::RuntimeCommandRun);
    assert_eq!(route("runtime.program.run"), Route::RuntimeProgramRun);
    assert_eq!(route("runtime.dialog.open"), Route::RuntimeDialogOpen);
    assert_eq!(route("runtime.dialog.close"), Route::RuntimeDialogClose);
}

/// A sidecar of a plugin is a dependency that names no package of a plugin of the window.
#[test]
fn the_sidecars_of_a_plugin_are_its_dependencies_that_name_no_plugin() {
    assert_eq!(model().plugin_sidecars("notes"), vec!["notes-sync".to_string()]);
    assert!(model().plugin_sidecars("tasks").is_empty());
}

/// `runtime.command.run {name, surface, params}` runs a command of the plugin of the view, or a declared command of a plugin that
/// it reaches, on a named surface of the owner of the command.
#[test]
fn a_command_run_names_a_command_that_the_view_reaches() {
    let model = model();
    let run = |params: Value| command_run(&model, &call("runtime.command.run", params));
    assert_eq!(
        run(json!({"name": "notes.save", "surface": "a1", "params": {"x": 1}})),
        Ok(("notes".to_string(), "notes.save".to_string(), "a1".to_string(), json!({"x": 1})))
    );
    assert_eq!(
        run(json!({"name": "tasks.add", "surface": "t1"})),
        Ok(("tasks".to_string(), "tasks.add".to_string(), "t1".to_string(), Value::Null))
    );
    assert_eq!(
        run(json!({"name": "tasks.remove", "surface": "t1"})),
        Err("view call runtime.command.run tasks.remove is not a declared command".to_string())
    );
    assert_eq!(
        run(json!({"name": "mail.send", "surface": "m1"})),
        Err("view call runtime.command.run mail.send is not a command of notes".to_string())
    );
    assert_eq!(
        run(json!([])),
        Err("view call runtime.command.run requires an object".to_string())
    );
}

/// `runtime.program.run {name, args?}` runs a declared program of the plugin with the argument texts, an empty list when absent.
#[test]
fn a_program_run_names_a_program_and_its_arguments() {
    assert_eq!(
        program_run(&call("runtime.program.run", json!({"name": "git", "args": ["status"]}))),
        Ok(json!({"surface": "a1", "id": 7, "name": "git", "args": ["status"]}))
    );
    assert_eq!(
        program_run(&call("runtime.program.run", json!({"name": "git"}))),
        Ok(json!({"surface": "a1", "id": 7, "name": "git", "args": []}))
    );
    assert_eq!(
        program_run(&call("runtime.program.run", json!({"name": ""}))),
        Err("view call runtime.program.run requires a non-empty name".to_string())
    );
    assert_eq!(
        program_run(&call("runtime.program.run", json!({"name": "git", "args": [1]}))),
        Err("view call runtime.program.run args must be an array of texts".to_string())
    );
}

/// `runtime.dialog.open {name, params}` opens a declared dialog of the plugin of the view, one at a time, as the surface
/// `dialog/<window>/<plugin>/<name>` whose start values name the dialog and its opener; only that dialog view closes it with
/// `runtime.dialog.close {result}` ([dialogs](../../../docs/spec/plugins.md#dialogs)).
#[test]
fn a_dialog_opens_once_and_only_its_view_closes_it() {
    let mut model = model();
    let open = call("runtime.dialog.open", json!({"name": "pick", "params": {"file": "a"}}));
    assert_eq!(
        model.open_dialog(&open),
        Ok(Dialog {
            id: "dialog/main/notes/pick".to_string(),
            plugin: "notes".to_string(),
            name: "pick".to_string(),
            composition: json!({"kind": "view", "page": "pick.html"}),
            params: json!({"file": "a"}),
            opener: "a1".to_string(),
        })
    );
    assert_eq!(
        model.open_dialog(&open),
        Err("view call runtime.dialog.open: the window shows the dialog pick of notes".to_string())
    );
    assert_eq!(
        model.open_dialog(&call("runtime.dialog.open", json!({"name": "other"}))),
        Err("view call runtime.dialog.open other is not a dialog of notes".to_string())
    );
    assert_eq!(
        dialog_close(model.dialog.as_ref(), &call("runtime.dialog.close", json!({"result": 1}))),
        Err("view call runtime.dialog.close is served only to a dialog".to_string())
    );
    let mut close = call("runtime.dialog.close", json!({"result": {"file": "b"}}));
    close.surface = "dialog/main/notes/pick".to_string();
    assert_eq!(dialog_close(model.dialog.as_ref(), &close), Ok(json!({"file": "b"})));
    close.params = json!({});
    assert_eq!(dialog_close(model.dialog.as_ref(), &close), Ok(Value::Null));
}

#[test]
fn the_reads_and_the_follows_of_the_window_are_routed() {
    assert_eq!(route("runtime.shortcuts.read"), Route::RuntimeShortcutsRead);
    assert_eq!(route("runtime.contributions"), Route::RuntimeContributions);
    assert_eq!(route("runtime.contributions.fail"), Route::RuntimeContributionsFail);
    assert_eq!(route("runtime.textSize.read"), Route::RuntimeTextSizeRead);
    assert_eq!(route("runtime.textSize.on"), Route::RuntimeTextSizeOn);
    assert_eq!(route("runtime.log.levels.on"), Route::RuntimeLogLevelsOn);
    assert_eq!(route("runtime.settings.read"), Route::RuntimeSettingsRead);
    assert_eq!(route("runtime.settings.on"), Route::RuntimeSettingsOn);
}

/// A view reads the rows of the shortcut table that the workbench and the views own, as `{key, owner, command}`.
#[test]
fn a_view_reads_the_shortcuts_of_the_workbench_and_the_views() {
    let row = |key: &str, owner: &str, command: &str| Shortcut {
        key: key.to_string(),
        owner: owner.to_string(),
        command: command.to_string(),
        menu: None,
        when: String::new(),
        params: None,
    };
    let table = [
        row("cmd+t", "workbench", "core.tab.new"),
        row("cmd+f", "view", "find"),
        row("cmd+q", "host", "quit"),
    ];
    assert_eq!(
        shortcut_rows(&table),
        json!([
            {"key": "cmd+t", "owner": "workbench", "command": "core.tab.new"},
            {"key": "cmd+f", "owner": "view", "command": "find"},
        ])
    );
}

/// A view reads the connected items of an extension point that its plugin declares, each with its module on the core root, and
/// fails one of them, which makes it invalid with its reason.
#[test]
fn a_view_reads_and_fails_the_connected_items_of_its_point() {
    let connected = json!({"plugin": "tasks", "point": "notes.export", "index": 0, "state": "connected", "reason": null,
        "provider": "notes", "item": {"label": "PDF"}, "module": "/modules/@soksak/tasks/pdf.js", "folder": "/plugins/tasks"});
    let missing = json!({"plugin": "mail", "point": "notes.export", "index": 0, "state": "provider-missing", "reason": "x"});
    let mut resolved = vec![connected, missing];
    let points = ["export".to_string()];
    assert_eq!(
        contributions_of(&resolved, &points, "notes", &json!({"point": "export"})),
        Ok(json!([{"plugin": "tasks", "index": 0, "item": {"label": "PDF"},
            "module": "soksak://core/modules/@soksak/tasks/pdf.js", "folder": "/plugins/tasks"}]))
    );
    assert_eq!(
        contributions_of(&resolved, &points, "notes", &json!({"point": "import"})),
        Err("extension point import is not declared by notes".to_string())
    );
    assert_eq!(
        fail_contribution(&mut resolved, &points, "notes", &json!({"point": "export", "plugin": "tasks", "index": 0, "reason": ""})),
        Err("view call runtime.contributions.fail requires a non-empty reason".to_string())
    );
    assert_eq!(
        fail_contribution(&mut resolved, &points, "notes", &json!({"point": "export", "plugin": "mail", "index": 0, "reason": "no"})),
        Err("view call runtime.contributions.fail: export has no connected item 0 of mail".to_string())
    );
    assert_eq!(
        fail_contribution(&mut resolved, &points, "notes", &json!({"point": "export", "plugin": "tasks", "index": 0, "reason": "broken"})),
        Ok(())
    );
    assert_eq!(resolved[0]["state"], "invalid");
    assert_eq!(resolved[0]["reason"], "extend failed: broken");
    assert_eq!(
        contributions_of(&resolved, &points, "notes", &json!({"point": "export"})),
        Ok(json!([]))
    );
}

/// The text scale of a service is the frame factor, and the settings that a view reads are the values of the settings of its plugin
/// by their local keys.
#[test]
fn a_view_reads_its_text_scale_and_the_settings_of_its_plugin() {
    let model = model();
    assert_eq!(model.surface_text_size("service/main/notes"), Ok(1.0));
    assert_eq!(
        model.surface_text_size("z9"),
        Err("surface z9 is not in the layout".to_string())
    );
    assert_eq!(model.view_settings("notes"), json!({}));
}

/// A view that follows a value receives it when it differs from the value that it received last.
#[test]
fn a_follow_sends_only_a_changed_value() {
    let mut follows = Follows::default();
    follows.follow_text_size("a1", 3, 1.0);
    assert_eq!(follows.text_size_changes(|_| Some(1.0)), vec![]);
    assert_eq!(
        follows.text_size_changes(|_| Some(1.2)),
        vec![("a1".to_string(), 3, json!(1.2))]
    );
    assert_eq!(follows.text_size_changes(|_| Some(1.2)), vec![]);
    assert_eq!(follows.text_size_changes(|_| None), vec![], "a surface off the screen keeps its scale");
    follows.follow_settings("a1", 3, json!({"wrap": true}));
    assert_eq!(follows.settings_changes(|_| json!({"wrap": true})), vec![]);
    assert_eq!(
        follows.settings_changes(|_| json!({"wrap": false})),
        vec![("a1".to_string(), 3, json!({"wrap": false}))]
    );
    follows.follow_levels("a1", 3);
    assert_eq!(
        follows.levels_changes(&json!({"view": "info"})),
        vec![("a1".to_string(), 3, json!({"view": "info"}))]
    );
    assert_eq!(follows.levels_changes(&json!({"view": "info"})), vec![]);
    follows.view_ended("a1", 3);
    assert_eq!(follows.levels_changes(&json!({"view": "debug"})), vec![]);
}

#[test]
fn the_composition_and_the_region_calls_are_routed() {
    for (command, route_of) in [
        ("composition.declaration", Route::CompositionDeclaration),
        ("composition.place", Route::CompositionPlace),
        ("composition.report", Route::CompositionReport),
        ("document.attach", Route::DocumentAttach),
        ("document.load", Route::DocumentLoad),
        ("document.zoom", Route::DocumentZoom),
        ("document.go", Route::DocumentGo),
        ("document.capture", Route::DocumentCapture),
        ("document.boxes", Route::DocumentBoxes),
        ("document.post", Route::DocumentPost),
        ("document.subscribe", Route::DocumentSubscribe),
        ("document.unsubscribe", Route::DocumentUnsubscribe),
        ("document.detach", Route::DocumentDetach),
        ("image.attach", Route::ImageAttach),
        ("image.focus", Route::ImageFocus),
        ("image.caret", Route::ImageCaret),
        ("image.text", Route::ImageText),
        ("image.detach", Route::ImageDetach),
    ] {
        assert_eq!(route(command), route_of, "{command}");
    }
}

/// A view reads the composition of its surface: that of its plugin, without regions and overlays for a service, and that of its
/// declaration for a dialog; it places its regions and overlays with a revision that increases across the views of the window.
#[test]
fn a_view_reads_its_composition_and_places_it() {
    let mut model = model();
    assert_eq!(
        composition_declaration(&model, &call("composition.declaration", Value::Null)),
        Ok(json!({"kind": "view", "regions": [], "overlays": []}))
    );
    let mut service = call("composition.declaration", Value::Null);
    service.surface = "service/main/notes".to_string();
    assert_eq!(
        composition_declaration(&model, &service),
        Ok(json!({"kind": "view", "regions": [], "overlays": []}))
    );
    model
        .open_dialog(&call("runtime.dialog.open", json!({"name": "pick"})))
        .expect("the dialog");
    let mut dialog = call("composition.declaration", Value::Null);
    dialog.surface = "dialog/main/notes/pick".to_string();
    assert_eq!(
        composition_declaration(&model, &dialog),
        Ok(json!({"kind": "view", "regions": [], "overlays": []}))
    );
    let regions = json!([{"name": "doc", "kind": "document"}]);
    assert_eq!(
        composition_place(&call("composition.place", json!({"regions": regions, "overlays": []})), 4),
        Ok(json!({"surface": "a1", "revision": 4, "regions": regions, "overlays": []}))
    );
    assert_eq!(
        composition_place(&call("composition.place", json!({"regions": []})), 4),
        Err("view call composition.place requires the arrays regions and overlays".to_string())
    );
}

/// A region call names a non-empty region and runs the host call of that region of the surface of the view with its fields, as the
/// mygo workbench runs it.
#[test]
fn a_region_call_runs_the_host_call_of_its_region() {
    let cases = [
        ("document.attach", json!({"name": "doc"}), "documentAttach", json!({"surface": "a1", "document": "doc"})),
        ("document.load", json!({"name": "doc", "url": "https://a"}), "documentLoad",
            json!({"surface": "a1", "document": "doc", "url": "https://a"})),
        ("document.zoom", json!({"name": "doc", "zoom": 1.5}), "documentZoom",
            json!({"surface": "a1", "document": "doc", "zoom": 1.5})),
        ("document.go", json!({"name": "doc", "action": "back"}), "documentGo",
            json!({"surface": "a1", "document": "doc", "action": "back"})),
        ("document.go", json!({"name": "doc", "action": "offset", "offset": -2}), "documentGo",
            json!({"surface": "a1", "document": "doc", "action": "offset", "offset": -2})),
        ("document.boxes", json!({"name": "doc", "selector": "a", "properties": ["x"]}), "documentBoxes",
            json!({"surface": "a1", "document": "doc", "selector": "a", "properties": ["x"]})),
        ("document.capture", json!({"name": "doc", "options": {}}), "documentCapture",
            json!({"surface": "a1", "document": "doc", "options": {}})),
        ("document.post", json!({"name": "doc", "message": {"a": 1}}), "documentPost",
            json!({"surface": "a1", "document": "doc", "message": {"a": 1}})),
        ("document.subscribe", json!({"name": "doc", "stream": "log"}), "documentSubscribe",
            json!({"surface": "a1", "document": "doc", "stream": "log"})),
        ("document.unsubscribe", json!({"name": "doc", "handle": 2}), "documentUnsubscribe",
            json!({"surface": "a1", "document": "doc", "handle": 2})),
        ("document.detach", json!({"name": "doc"}), "documentDetach", json!({"surface": "a1", "document": "doc"})),
        ("image.attach", json!({"name": "img", "sidecar": "notes-sync"}), "imageAttach",
            json!({"surface": "a1", "name": "img", "sidecar": "notes-sync"})),
        ("image.focus", json!({"name": "img"}), "imageFocus", json!({"surface": "a1", "name": "img"})),
        ("image.caret", json!({"name": "img", "x": 1, "y": 2, "width": 3, "height": 4}), "imageCaret",
            json!({"surface": "a1", "name": "img", "x": 1.0, "y": 2.0, "width": 3.0, "height": 4.0})),
        ("image.text", json!({"name": "img", "text": "hi"}), "imageText",
            json!({"surface": "a1", "name": "img", "text": "hi"})),
        ("image.detach", json!({"name": "img"}), "imageDetach", json!({"surface": "a1", "name": "img"})),
    ];
    for (command, params, host, argument) in cases {
        assert_eq!(
            region_call(&call(command, params)),
            Ok((host, argument)),
            "{command}"
        );
    }
    assert_eq!(
        region_call(&call("document.load", json!({"url": "https://a"}))),
        Err("view call document.load requires a non-empty region name".to_string())
    );
    assert_eq!(
        region_call(&call("image.focus", json!("img"))),
        Err("view call image.focus requires an object".to_string())
    );
}

/// An attach answers that it restored no history, a subscribe answers the handle of the host reply, and every other region call
/// answers null.
#[test]
fn a_region_call_answers_from_its_host_reply() {
    assert_eq!(
        region_answer("document.attach", "doc", Value::Null),
        Ok(json!({"history": false}))
    );
    assert_eq!(
        region_answer("document.subscribe", "doc", json!({"handle": 5})),
        Ok(json!(5))
    );
    assert_eq!(
        region_answer("document.subscribe", "doc", json!({})),
        Err("document.subscribe doc: the host reply has no handle".to_string())
    );
    assert_eq!(region_answer("document.go", "doc", json!(true)), Ok(json!(true)));
    assert_eq!(region_answer("image.focus", "img", Value::Null), Ok(Value::Null));
}
