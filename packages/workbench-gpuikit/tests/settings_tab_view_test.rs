//! The rows of the settings tab of the gpuikit shell that the plain controls of the component set draw
//! ([controls](../../../docs/spec/settings.md#controls), [values](../../../docs/spec/settings.md#values)): a Number item is a stepper
//! with its steps and its value field, a Slider item a slider with its value field, an entry in a value field is sent to
//! `core.settings.change` as typed, and an item that depends on a switch is disabled while the switch is off
//! ([dependency and validation rules](../../../docs/spec/settings.md#dependency-and-validation-rules)).

#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, EntityInputHandler, TestAppContext, VisualTestContext, size};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    declarations::declarations,
    host_calls::Calls,
    registry::answer,
    shell::{Model, Shell},
};

/// host returns the calls of a host that answers the appearance of the system dark, answers the folder dialog `folderChoose` with
/// chosen, and records the argument of each `workspace` call, the write of a setting, in writes, answering true.
fn host(writes: Arc<Mutex<Vec<Value>>>, chosen: Arc<Mutex<Value>>) -> Calls {
    Arc::new(move |name, argument| match name {
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        "folderChoose" if argument.is_null() => {
            Ok(chosen.lock().map_err(|error| error.to_string())?.clone())
        }
        "appearance" if argument.is_null() => Ok(json!({"mode": "dark"})),
        "appUpdateState" if argument.is_null() => {
            Ok(json!({"version": "1.0.0", "available": null}))
        }
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        "workspace" => {
            writes
                .lock()
                .map_err(|error| error.to_string())?
                .push(argument.clone());
            Ok(json!(true))
        }
        // The event writer of the workbench delivers its batches through log, which the host answers with null.
        // The host holds the theme that the workbench sends before a placement and answers null.
        // The host answers a layout preparation with its ticket and placements
        // ([placement sequence](../../../docs/spec/native-surfaces.md#placement-sequence)).
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
        "setTheme" => Ok(Value::Null),
        "log" => Ok(Value::Null),
        _ => Err(format!(
            "the settings tab calls no host call {name} {argument}"
        )),
    })
}

/// Tab is a window that shows no project, with its settings tab open.
struct Tab {
    binder: Rc<Binder>,
    shell: Entity<Shell>,
    writes: Arc<Mutex<Vec<Value>>>,
    chosen: Arc<Mutex<Value>>,
}

/// open opens the settings tab of a window that shows no project and loads no plugin, and draws the page page.
fn open<'a>(app: &'a mut TestAppContext, page: &str) -> (Tab, &'a mut VisualTestContext) {
    open_loaded(app, page, &[])
}

/// open_loaded opens the settings tab of a window that shows no project and loads the plugins of manifests, and draws the page page.
fn open_loaded<'a>(
    app: &'a mut TestAppContext,
    page: &str,
    manifests: &[Value],
) -> (Tab, &'a mut VisualTestContext) {
    let model = Model::declared(
        "main",
        &json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}}),
        manifests,
    )
    .expect("the model");
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let writes = Arc::new(Mutex::new(Vec::new()));
    let chosen = Arc::new(Mutex::new(Value::Null));
    let (shell, cx) = app.add_window_view({
        let (binder, writes, chosen) = (binder.clone(), writes.clone(), chosen.clone());
        move |window, cx| Shell::new(binder, model, host(writes, chosen), window, cx)
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(2000.)));
    redraw(cx);
    let tab = Tab {
        binder,
        shell,
        writes,
        chosen,
    };
    act(
        &tab,
        cx,
        "core.chrome.settings",
        0,
        json!({"action": "click"}),
    )
    .expect("the chip");
    // The items of the menu run core.settings-tab.nav in the order of the pages of settingsMenu.
    let at = declarations()
        .settings_menu()
        .iter()
        .flat_map(|group| group["pages"].as_array().cloned().unwrap_or_default())
        .position(|id| id == page)
        .expect("a page of the menu");
    act(
        &tab,
        cx,
        "core.settings-tab.nav",
        at,
        json!({"action": "click"}),
    )
    .expect("the page");
    assert_eq!(
        cx.update(|_, cx| tab.shell.read(cx).model().settings.page.clone()),
        page
    );
    (tab, cx)
}

impl Tab {
    /// named returns the elements of name in the last frame.
    fn named(&self, name: &str) -> Vec<Element> {
        self.binder
            .tree()
            .into_iter()
            .filter(|element| element.name == name)
            .collect()
    }

    /// written returns the patches of the settings that the host received.
    fn written(&self) -> Vec<Value> {
        self.writes
            .lock()
            .expect("the writes")
            .iter()
            .map(|write| write["patch"].clone())
            .collect()
    }
}

/// act runs element.act with fields on the element of name at index in the last frame and draws the next frame.
fn act(
    tab: &Tab,
    cx: &mut VisualTestContext,
    name: &str,
    index: usize,
    mut fields: Value,
) -> Result<(), String> {
    fields["name"] = json!(name);
    fields["index"] = json!(index);
    cx.update(|window, cx| answer(&tab.binder, "element.act", &fields, window, cx))
        .map_err(|error| format!("{name} {index}: {error:?}"))?;
    redraw(cx);
    Ok(())
}

/// redraw runs the pending work of the window and draws the next frame.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
}

/// The look page draws the Number item Text size as a stepper with its two steps and its value field, and the Slider items Gap and
/// Radius as sliders with their value fields; a step writes the value one step away, and an entry in a value field writes the typed
/// value, or shows the refusal of the store and writes nothing.
#[test]
fn the_number_and_slider_rows_step_and_take_an_entry() {
    let mut app = TestAppContext::single();
    let (tab, cx) = open(&mut app, "look");
    assert_eq!(tab.named("core.settings-tab.stepper").len(), 1);
    let steps = tab.named("core.settings-tab.step");
    assert_eq!(steps.len(), 2);
    assert!(steps.iter().all(|step| step.role == Some("button")));
    let sliders: Vec<Element> = tab
        .named("core.settings-tab.set")
        .into_iter()
        .filter(|element| element.role == Some("slider"))
        .collect();
    assert_eq!(sliders.len(), 2);
    // The value fields of Gap, Radius and Text size, in the order of the page.
    let values = tab.named("core.settings-tab.number-value");
    assert_eq!(values.len(), 3);
    // The value of a Slider and the number of a Stepper are spin buttons, as the input of the type number on the page, and the value
    // of a Slider stands in its box core.settings-tab.number-box.
    let roles: Vec<_> = values.iter().map(|value| value.role).collect();
    assert_eq!(
        roles,
        [Some("spinbutton"), Some("spinbutton"), Some("spinbutton")]
    );
    let boxes = tab.named("core.settings-tab.number-box");
    assert_eq!(boxes.len(), 2);
    assert!(boxes.iter().all(|each| each.role == Some("group")));

    let size = cx.update(|_, cx| tab.shell.read(cx).model().shown_setting("size"));
    let size = size.as_i64().expect("the size is an integer");
    act(
        &tab,
        cx,
        "core.settings-tab.step",
        1,
        json!({"action": "click"}),
    )
    .expect("the step +");
    act(
        &tab,
        cx,
        "core.settings-tab.number-value",
        0,
        json!({"action": "input", "value": "12"}),
    )
    .expect("the entry of 통로");
    assert_eq!(
        tab.written(),
        [json!({"size": size + 1}), json!({"gap": 12})]
    );

    act(
        &tab,
        cx,
        "core.settings-tab.number-value",
        1,
        json!({"action": "input", "value": "99"}),
    )
    .expect("the entry of 모서리");
    assert_eq!(tab.written().len(), 2, "the store refuses 99 for 모서리");
    let failures = cx.update(|_, cx| tab.shell.read(cx).model().failures.clone());
    assert_eq!(
        failures.last().map(|failure| failure.text.clone()),
        Some("Invalid setting radius: 99 is not an integer from 0 to 20".to_string())
    );
}

/// On the behavior page the Slider Delay before unload depends on the switch Memory saver, which is on by default, and the Number Delay before close
/// on the switch Close errors and warnings automatically, which is off by default: the value field of the first takes an entry and that of the second,
/// with its steps, is disabled.
#[test]
fn an_item_is_disabled_while_its_switch_is_off() {
    let mut app = TestAppContext::single();
    let (tab, _cx) = open(&mut app, "behavior");
    let values = tab.named("core.settings-tab.number-value");
    assert_eq!(values.len(), 2);
    assert!(values[0].value.is_some(), "memorySaverDelay takes an entry");
    assert!(
        values[1].value.is_none(),
        "problemToastDismissSeconds is disabled"
    );
    assert!(
        tab.named("core.settings-tab.step")
            .iter()
            .all(|step| step.press.is_none()),
        "the steps of a disabled stepper take no press"
    );
}

/// The Folder item Project folder of the workspace page shows its path and its button core.settings-tab.choose-folder, which runs
/// core.settings.choose-folder with its key and the shown scope: a cancelled folder dialog writes nothing, and a chosen folder is written
/// as the value of the key ([controls](../../../docs/spec/settings.md#controls)).
#[test]
fn the_folder_row_chooses_a_folder_and_writes_it() {
    let mut app = TestAppContext::single();
    let (tab, cx) = open(&mut app, "workspace");
    let button = tab.named("core.settings-tab.choose-folder");
    assert_eq!(button.len(), 1);
    assert_eq!(button[0].role, Some("button"));
    act(
        &tab,
        cx,
        "core.settings-tab.choose-folder",
        0,
        json!({"action": "click"}),
    )
    .expect("the button of a cancelled dialog");
    assert!(
        tab.written().is_empty(),
        "a cancelled dialog writes nothing"
    );
    *tab.chosen.lock().expect("the chosen folder") = json!("/srv/work");
    act(
        &tab,
        cx,
        "core.settings-tab.choose-folder",
        0,
        json!({"action": "click"}),
    )
    .expect("the button");
    assert_eq!(tab.written(), [json!({"projectsFolder": "/srv/work"})]);
    let shown = cx.update(|_, cx| tab.shell.read(cx).model().shown_setting("projectsFolder"));
    assert_eq!(shown, json!("/srv/work"));
}

/// The value text in the box of each Select of the look page, Mode, Font and Text scale, is the element
/// core.settings-tab.select-value, inside the box of its Select, the element core.settings-tab.choice.
#[test]
fn the_value_text_of_each_select_is_named() {
    let mut app = TestAppContext::single();
    let (tab, _cx) = open(&mut app, "look");
    let boxes: Vec<Element> = tab
        .named("core.settings-tab.choice")
        .into_iter()
        .filter(|element| element.role == Some("combobox"))
        .collect();
    let values = tab.named("core.settings-tab.select-value");
    assert_eq!(boxes.len(), 3);
    assert_eq!(values.len(), boxes.len());
    for (value, select) in values.iter().zip(&boxes) {
        let (value, select) = (
            value.bounds.expect("the value text in the layout"),
            select.bounds.expect("the select in the layout"),
        );
        assert!(
            select.contains(&value.origin) && value.size.width < select.size.width,
            "the value text at {value:?} lies outside its select at {select:?}"
        );
    }
}

/// notes returns the manifest of the plugin notes with its description and a settings page whose section holds the switch sync and
/// the Number interval, which depends on sync.
fn notes() -> Value {
    json!({
        "id": "notes",
        "name": "Notes",
        "description": "Keeps notes beside the work.",
        "settings": [{
            "id": "main",
            "label": "노트",
            "description": "노트 설정.",
            "sections": [{
                "id": "sync",
                "label": "동기화",
                "items": [
                    {"component": "Toggle", "key": "sync", "label": "동기화", "default": true},
                    {"component": "Number", "key": "interval", "label": "간격", "min": 1, "max": 60,
                     "default": 5, "dependsOn": "sync"}
                ]
            }]
        }]
    })
}

/// The menu group Plugins with settings lists each loaded plugin as the element core.settings-tab.plugin-item; its press opens the
/// plugin page with the back link to Installed, the description line of the plugin and the rows of its declared sections, which store
/// under `<plugin>.<key>` and follow dependsOn within the plugin; the back link returns to Installed, and a plugin without settings shows
/// no row ([menu](../../../docs/spec/settings.md#menu), [plugin page](../../../docs/spec/settings.md#plugin-page)).
#[test]
fn a_plugin_item_opens_the_plugin_page_with_its_rows() {
    let mut app = TestAppContext::single();
    let (tab, cx) = open_loaded(
        &mut app,
        "look",
        &[notes(), json!({"id": "plain", "name": "Plain"})],
    );
    let items = tab.named("core.settings-tab.plugin-item");
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|item| item.role == Some("button")));
    act(
        &tab,
        cx,
        "core.settings-tab.plugin-item",
        0,
        json!({"action": "click"}),
    )
    .expect("the item of notes");
    let settings = cx.update(|_, cx| tab.shell.read(cx).model().settings.clone());
    assert_eq!(
        (settings.page.as_str(), settings.plugin.as_deref()),
        ("plugin", Some("notes"))
    );
    assert_eq!(tab.named("core.settings-tab.back").len(), 1);
    assert_eq!(tab.named("core.settings-tab.plugins.about").len(), 1);
    assert_eq!(tab.named("core.settings-tab.set").len(), 1);
    let values = tab.named("core.settings-tab.number-value");
    assert_eq!(values.len(), 1);
    assert!(
        values[0].value.is_some(),
        "interval takes an entry while sync is on"
    );

    act(
        &tab,
        cx,
        "core.settings-tab.set",
        0,
        json!({"action": "click"}),
    )
    .expect("the switch sync");
    assert_eq!(tab.written(), [json!({"notes.sync": false})]);
    assert!(
        tab.named("core.settings-tab.number-value")[0]
            .value
            .is_none(),
        "interval is disabled while sync is off"
    );

    act(
        &tab,
        cx,
        "core.settings-tab.back",
        0,
        json!({"action": "click"}),
    )
    .expect("the back link");
    let settings = cx.update(|_, cx| tab.shell.read(cx).model().settings.clone());
    assert_eq!(
        (settings.page.as_str(), settings.plugin.as_deref()),
        ("installed", None)
    );

    act(
        &tab,
        cx,
        "core.settings-tab.plugin-item",
        1,
        json!({"action": "click"}),
    )
    .expect("the item of plain");
    assert_eq!(tab.named("core.settings-tab.plugins.about").len(), 0);
    assert_eq!(tab.named("core.settings-tab.set").len(), 0);
}

/// The Text items of a plugin page, title of kind text and site of kind address, are the fields core.settings-tab.text: a submitted
/// text is stored as typed, and while the text of the address field is not an accepted address it is not stored and the field shows
/// the line Starts with http:// or https:// under it as the element core.settings-tab.text-error
/// ([controls](../../../docs/spec/settings.md#controls)).
#[test]
fn a_text_row_stores_its_text_and_refuses_an_address() {
    let mut app = TestAppContext::single();
    let links = json!({
        "id": "links",
        "name": "Links",
        "settings": [{
            "id": "main",
            "label": "링크",
            "description": "링크 설정.",
            "sections": [{
                "id": "main",
                "label": "링크",
                "items": [
                    {"component": "Text", "kind": "text", "key": "title", "label": "제목", "maxLength": 40,
                     "default": "Links"},
                    {"component": "Text", "kind": "address", "key": "site", "label": "주소", "default": "",
                     "placeholder": "https://"}
                ]
            }]
        }]
    });
    let (tab, cx) = open_loaded(&mut app, "look", &[links]);
    act(
        &tab,
        cx,
        "core.settings-tab.plugin-item",
        0,
        json!({"action": "click"}),
    )
    .expect("the item of links");
    let fields = tab.named("core.settings-tab.text");
    assert_eq!(fields.len(), 2);
    assert!(fields.iter().all(|field| field.role == Some("textbox")));

    act(
        &tab,
        cx,
        "core.settings-tab.text",
        0,
        json!({"action": "input", "value": "My links"}),
    )
    .expect("the title");
    act(
        &tab,
        cx,
        "core.settings-tab.text",
        1,
        json!({"action": "input", "value": "ftp://example.com"}),
    )
    .expect("the refused address");
    assert_eq!(tab.written(), [json!({"links.title": "My links"})]);
    assert_eq!(tab.named("core.settings-tab.text-error").len(), 1);

    act(
        &tab,
        cx,
        "core.settings-tab.text",
        1,
        json!({"action": "input", "value": "https://example.com"}),
    )
    .expect("the address");
    assert_eq!(
        tab.written(),
        [
            json!({"links.title": "My links"}),
            json!({"links.site": "https://example.com"})
        ]
    );
    assert!(tab.named("core.settings-tab.text-error").is_empty());
}

/// A Text item of a declared maxLength holds at most that many characters, Unicode scalar values: a longer typed text keeps its first
/// maxLength characters, and a text that an input method composes stays whole while it is composed and is cut when the composition
/// ends, so the stored text is the cut one ([controls](../../../docs/spec/settings.md#controls)).
#[test]
fn a_text_row_holds_its_max_length_and_cuts_a_composition_when_it_ends() {
    let mut app = TestAppContext::single();
    let links = json!({
        "id": "links",
        "name": "Links",
        "settings": [{
            "id": "main",
            "label": "링크",
            "description": "링크 설정.",
            "sections": [{
                "id": "main",
                "label": "링크",
                "items": [
                    {"component": "Text", "kind": "text", "key": "title", "label": "제목", "maxLength": 3, "default": "ab"}
                ]
            }]
        }]
    });
    let (tab, cx) = open_loaded(&mut app, "look", &[links]);
    act(
        &tab,
        cx,
        "core.settings-tab.plugin-item",
        0,
        json!({"action": "click"}),
    )
    .expect("the item of links");
    let field = cx.update(|_, cx| {
        tab.shell
            .read(cx)
            .fields()
            .settings_texts
            .get("links.title")
            .expect("the field of links.title")
            .state()
            .clone()
    });
    let value = |cx: &mut VisualTestContext| cx.update(|_, cx| field.read(cx).value().to_string());
    cx.update(|window, cx| field.update(cx, |input, cx| input.focus(window, cx)));
    cx.simulate_input("😀😀");
    redraw(cx);
    assert_eq!(value(cx), "ab😀", "two wide characters typed after ab");

    cx.update(|window, cx| field.update(cx, |input, cx| input.set_value("가나", window, cx)));
    cx.update(|window, cx| {
        field.update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(None, "だい", Some(2..2), window, cx)
        })
    });
    redraw(cx);
    assert_eq!(
        value(cx),
        "가나だい",
        "a text is not cut while it is composed"
    );
    cx.update(|window, cx| field.update(cx, |input, cx| input.unmark_text(window, cx)));
    redraw(cx);
    assert_eq!(
        value(cx),
        "가나だ",
        "the end of the composition cuts the text"
    );
    cx.simulate_keystrokes("enter");
    redraw(cx);
    assert_eq!(tab.written(), [json!({"links.title": "가나だ"})]);
}

/// focus_set runs `core.focus.set` with params on the window and draws the next frame.
fn focus_set(tab: &Tab, cx: &mut VisualTestContext, params: Value) -> Result<Value, String> {
    let answer = cx.update(|_, cx| {
        tab.shell
            .update(cx, |shell, cx| shell.answer("core.focus.set", &params, cx))
    });
    redraw(cx);
    answer
}

/// `core.focus.set` gives the keyboard focus to the exposed element at its index, 0 when the index is left out, and refuses an
/// unknown name, an index that the frame did not draw and an element that takes no keyboard focus
/// ([keyboard focus](../../../docs/spec/exposure.md#keyboard-focus)).
#[test]
fn core_focus_set_gives_the_keyboard_focus_to_an_exposed_element() {
    let mut app = TestAppContext::single();
    let (tab, cx) = open(&mut app, "look");
    let focused = |tab: &Tab| {
        tab.binder
            .focused()
            .map(|element| (element.name.to_string(), element.index))
    };
    let field = "core.settings-tab.number-value";
    assert_eq!(
        focus_set(&tab, cx, json!({"name": field, "index": 1})),
        Ok(Value::Null)
    );
    assert_eq!(focused(&tab), Some((field.to_string(), 1)));
    assert_eq!(focus_set(&tab, cx, json!({"name": field})), Ok(Value::Null));
    assert_eq!(focused(&tab), Some((field.to_string(), 0)));
    assert_eq!(
        focus_set(&tab, cx, json!({"name": "core.nothing", "index": 0})),
        Err("unknown element core.nothing".to_string())
    );
    assert_eq!(
        focus_set(&tab, cx, json!({"name": field, "index": 9})),
        Err(format!("element {field} has no element at index 9"))
    );
    // The title of the page is a heading, which takes no keyboard focus; the step − is a press part, which takes it
    // (docs/spec/host-parity.md#components-from-one-spec, docs/spec/settings.md#page-head).
    assert_eq!(
        focus_set(
            &tab,
            cx,
            json!({"name": "core.settings-tab.title", "index": 0})
        ),
        Err("element core.settings-tab.title at index 0 takes no keyboard focus".to_string())
    );
    // A refusal leaves the focus where it was.
    assert_eq!(focused(&tab), Some((field.to_string(), 0)));
}
