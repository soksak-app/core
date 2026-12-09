//! The settings tab of a window ([pages](../../../docs/spec/settings.md#pages)): the menu of the declared pages with its find field,
//! and beside it the page head with the scope control, the pane with the sections of the shown page and the foot. The pages, the
//! sections and the items come from `settingsPages` and `settingsMenu` of `workbench.json`, and each item shows and writes the value
//! of its setting in the scope that the tab shows.

use std::rc::Rc;

use gpui_kit::{IntoElement, SharedString};
use serde_json::{Value, json};

use crate::{
    accounts::is_account_id,
    binder::Press,
    components::Palette,
    components_controls::{
        Badge, Button, Caption, Choice, ControlsSegmented, ControlsSelect, Folder, Number, Search,
        SelectOption, Slider, Text, Toggle, Tone, Variant, choosing,
    },
    components_home::{HomeLook, mark},
    components_settings::{
        Account, BackLink, BrowseCategory, BrowseHead, MenuGroup, MenuItem, NewAccount, PageHead,
        PluginRow, PreviewCard, PreviewLook, PreviewTone, ScopeMark, SetCard, SetEditor,
        SettingsPane, SettingsSectionNote, ThemeSwatch, account_list, account_new, browse_head,
        browse_more, contribution_line, field_error, foot, look_preview, main_column, menu,
        page_column, page_head, pane, plugin_list, plugin_need, plugin_needs, plugin_row,
        result_row, scope_mark, secret_control, section, set_editor, set_list, settings_row,
        settings_tab as tab, theme_swatches, wide_row,
    },
    contributions,
    declarations::declarations,
    plugin_state,
    plugins::LoadedPlugin,
    settings_catalog::CatalogPage,
    settings_plugins::is_address,
    settings_search::SearchResults,
    shell::{Confirm, Draw, InstalledPlugin, Model},
};

/// settings_tab draws the settings tab with the page of the model in its pane.
pub fn settings_tab(draw: &Draw) -> impl IntoElement {
    let model = draw.model;
    let look = SettingsPane::declared(&draw.applied.theme, &draw.applied.scheme, draw.look.size)
        .expect("the settings pane");
    let mut groups: Vec<MenuGroup> = declarations()
        .settings_menu()
        .iter()
        .map(|group| MenuGroup {
            label: text(&group["label"]).into(),
            items: group["pages"]
                .as_array()
                .map(|pages| {
                    pages
                        .iter()
                        .map(|id| menu_item(draw, &declared_page(text(id))))
                        .collect()
                })
                // default: a menu group without pages lists no item.
                .unwrap_or_default(),
        })
        .collect();
    let installed = model.installed_plugins();
    if !installed.is_empty() {
        groups.push(MenuGroup {
            label: "설정이 있는 플러그인".into(),
            items: installed
                .into_iter()
                .map(|plugin| plugin_item(draw, plugin))
                .collect(),
        });
    }
    let find = Search::new(
        draw.binder,
        "core.settings-tab.find",
        draw.fields.settings_find.state(),
        draw.look,
    )
    .on_query(draw.input("core.settings-tab.find", "query"));
    // A search shows its result in place of the page, and clearing the query shows the page again
    // ([search](../../../docs/spec/settings.md#search)).
    if let Some(results) = model.search_results() {
        let column = search_column(draw, &look, results);
        return tab(&look, menu(draw.binder, &look, find, groups), column).into_any_element();
    }
    // The page of a catalog plugin that is not installed is the page before installation
    // ([plugin page](../../../docs/spec/settings.md#plugin-page)).
    // default: a plugin state that does not read shows no page before installation; its error shows in the page head.
    if let Some(page) = model
        .settings
        .plugin
        .as_deref()
        .and_then(|plugin| model.catalog_page(plugin).ok().flatten())
    {
        let column = catalog_column(draw, &look, page);
        return tab(&look, menu(draw.binder, &look, find, groups), column).into_any_element();
    }
    let shown = shown_page(model);
    let count = shown.sections.len();
    // A plugin page shows the group Accounts of a plugin that declares accounts below the heading and above its settings, with the
    // commands of the account list of the agents page ([accounts](../../../docs/spec/plugins.md#accounts)).
    let accounts = match &model.settings.plugin {
        Some(plugin) if model.account_plugins().contains(plugin) => Some(
            section(
                draw.binder,
                &look,
                "계정",
                "에이전트 CLI 계정.",
                account_lists(
                    draw,
                    &look,
                    &core_account_list(),
                    vec![plugin.clone()],
                    false,
                ),
                None::<Caption>,
                false,
            )
            .into_any_element(),
        ),
        _ => None,
    };
    // A plugin page shows one line for each contribution of the plugin, in a box without a title under the page head
    // ([plugin page](../../../docs/spec/settings.md#plugin-page)).
    let lines: Vec<_> = model
        .contributions
        .iter()
        .filter(|item| model.settings.plugin.as_deref() == item["plugin"].as_str())
        .map(|item| {
            (
                false,
                contribution_line(draw.binder, &draw.look, contributions::line(item)),
            )
        })
        .collect();
    let lines = (!lines.is_empty()).then(|| {
        section(draw.binder, &look, "", "", lines, None::<Caption>, false).into_any_element()
    });
    let mut body: Vec<_> = lines
        .into_iter()
        .chain(accounts)
        .chain(shown.sections.iter().enumerate().map(|(index, declared)| {
            page_section(draw, &look, declared, &shown.prefix, index + 1 == count)
                .into_any_element()
        }))
        .collect();
    // A plugin page shows the group Settings with its line only when the plugin declares no settings page
    // ([plugin page](../../../docs/spec/settings.md#plugin-page)).
    if shown.plugin.is_some() && shown.sections.is_empty() {
        body.push(
            section(
                draw.binder,
                &look,
                "설정",
                "플러그인이 선언한 설정.",
                [(
                    false,
                    Caption::new("이 플러그인에는 설정이 없다.", draw.look),
                )],
                None::<Caption>,
                true,
            )
            .into_any_element(),
        );
    }
    let mut head = head_scope(draw, &shown, page_head_of(draw, &shown));
    if let (Some(project), "project") = (model.settings_project(), model.settings_scope()) {
        head = head.folder(project.root.clone());
    }
    let column = main_column(
        page_head(draw.binder, &look, head),
        pane(
            draw.binder,
            &look,
            &draw.fields.settings_scroll,
            format!(
                "{}/{}/{}",
                model.settings.page,
                // default: a core page has no plugin part in its key.
                model.settings.plugin.as_deref().unwrap_or_default(),
                model.settings_scope()
            ),
            page_column(body),
        ),
        foot(
            &look,
            "icons/badge-ok.svg",
            "바꾼 값은 바로 저장된다",
            None::<Caption>,
        ),
    );
    tab(&look, menu(draw.binder, &look, find, groups), column).into_any_element()
}

/// head_scope returns head with the scope control of page ([page head](../../../docs/spec/settings.md#page-head)): the badge
/// Global only for a page declared with the scope `global` or with rows but no setting that a project overrides, and otherwise, while
/// a project is selected, the Segmented of the common scope and the project scope, whose project segment counts the settings of the
/// page that the project overrides, and whose choice runs `core.settings-tab.scope`.
fn head_scope(draw: &Draw, shown: &ShownPage, head: PageHead) -> PageHead {
    let global_badge = |head: PageHead| {
        head.scope(
            Badge::new("전역 전용", Tone::Neutral, draw.look)
                .named(draw.binder, "core.settings-tab.badge"),
        )
    };
    if shown.global {
        return global_badge(head);
    }
    let items: Vec<Value> = shown
        .sections
        .iter()
        // default: a section without items holds none.
        .flat_map(|section| section["items"].as_array().cloned().unwrap_or_default())
        .collect();
    let mut keys: Vec<String> = Vec::new();
    for item in &items {
        let stored: Vec<String> = match (item["key"].as_str(), text(&item["component"])) {
            (Some(key), _) => vec![format!("{}{key}", shown.prefix)],
            (None, "Order") => declarations()
                .setting_sides()
                .into_iter()
                .chain(["links".to_string()])
                .collect(),
            (None, "SetList") => vec!["sets".to_string(), "links".to_string()],
            // default: a component without a key stores no setting.
            (None, _) => Vec::new(),
        };
        for key in stored {
            if !keys.contains(&key) && !declarations().is_global(&key) {
                keys.push(key);
            }
        }
    }
    if keys.is_empty() {
        let rows = items
            .iter()
            .any(|item| item.get("key").is_some() || item["command"] == "core.settings.debug");
        return if rows { global_badge(head) } else { head };
    }
    let Some(project) = draw.model.settings_project() else {
        return head;
    };
    let count = keys
        .iter()
        .filter(|key| project.settings.contains_key(key.as_str()))
        .count();
    let presses: Vec<(&str, Press)> = ["common", "project"]
        .into_iter()
        .map(|scope| {
            (
                scope,
                draw.press("core.settings-tab.scope", json!({"scope": scope})),
            )
        })
        .collect();
    head.scope(
        ControlsSegmented::new(
            draw.binder,
            "core.settings-tab.segmented",
            "core.settings-tab.scope",
            vec![
                Choice {
                    value: "common".into(),
                    text: "전역".into(),
                    icon: None,
                },
                Choice {
                    value: "project".into(),
                    text: format!("{} · {count}", project.title).into(),
                    icon: None,
                },
            ],
            draw.look.unframed(),
        )
        .item("scope")
        .now(draw.model.settings_scope())
        .label("설정 범위")
        .on_choose(choosing(choose(presses))),
    )
}

/// Chosen is the handler of a choice of a Segmented or a Select: it runs with the chosen value.
type Chosen = Rc<dyn Fn(SharedString, &mut gpui_kit::Window, &mut gpui_kit::App)>;

/// choose returns the handler of a choice that runs the press of the chosen value among presses. A value outside presses is a
/// defect of the control, which offers only the values of presses.
fn choose<V: AsRef<str> + 'static>(presses: Vec<(V, Press)>) -> Chosen {
    Rc::new(move |value: SharedString, window, cx| {
        let Some((_, press)) = presses
            .iter()
            .find(|(choice, _)| choice.as_ref() == value.as_ref())
        else {
            panic!("the control offers no value {value}");
        };
        press(window, cx)
    })
}

/// number_keys returns the setting key of each Number and Slider item of the page that the settings tab of model shows, whose value
/// fields the window keeps.
pub fn number_keys(model: &Model) -> Vec<String> {
    let shown = shown_page(model);
    shown
        .sections
        .iter()
        // default: a section without items holds none.
        .flat_map(|section| section["items"].as_array().cloned().unwrap_or_default())
        .filter(|item| matches!(text(&item["component"]), "Number" | "Slider"))
        .filter_map(|item| {
            item["key"]
                .as_str()
                .map(|key| format!("{}{key}", shown.prefix))
        })
        .collect()
}

/// text_keys returns the setting key of each Text item of the page that the settings tab of model shows, whose fields the window
/// keeps: those of kind secret when secret is true, and those of kind text or address otherwise.
pub fn text_keys(model: &Model, secret: bool) -> Vec<String> {
    let shown = shown_page(model);
    shown
        .sections
        .iter()
        // default: a section without items holds none.
        .flat_map(|section| section["items"].as_array().cloned().unwrap_or_default())
        .filter(|item| item["component"] == "Text" && (item["kind"] == "secret") == secret)
        .filter_map(|item| {
            item["key"]
                .as_str()
                .map(|key| format!("{}{key}", shown.prefix))
        })
        .collect()
}

/// ShownPage is the page that the settings tab shows: the declaration of a core page, or the plugin of a plugin page with the sections
/// of every settings page that it declares, in their order; prefix is the text before the key of each item in the setting key, empty
/// for a core page and `<plugin id>.` for a plugin page, and global tells a core page declared with the scope `global`.
struct ShownPage {
    page: Value,
    plugin: Option<(InstalledPlugin, Option<String>)>,
    sections: Vec<Value>,
    prefix: String,
    global: bool,
}

/// shown_page returns the page that the settings tab of model shows. A plugin page of a plugin that the window did not load has no
/// sections and no description ([plugin page](../../../docs/spec/settings.md#plugin-page)).
fn shown_page(model: &Model) -> ShownPage {
    let Some(id) = &model.settings.plugin else {
        let page = declared_page(&model.settings.page);
        return ShownPage {
            // default: a page without sections draws none.
            sections: page["sections"].as_array().cloned().unwrap_or_default(),
            global: page["scope"] == "global",
            page,
            plugin: None,
            prefix: String::new(),
        };
    };
    // A catalog plugin that is not installed has the page before installation, which holds no setting
    // ([plugin page](../../../docs/spec/settings.md#plugin-page)).
    let Some(installed) = model
        .installed_plugins()
        .into_iter()
        .find(|plugin| plugin.id == *id)
    else {
        return ShownPage {
            page: Value::Null,
            plugin: None,
            sections: Vec::new(),
            prefix: format!("{id}."),
            global: false,
        };
    };
    let loaded = model.plugin_pages.iter().find(|page| page.id == *id);
    ShownPage {
        page: Value::Null,
        sections: loaded
            .into_iter()
            .flat_map(|loaded| &loaded.pages)
            // default: a page without sections draws none.
            .flat_map(|page| page["sections"].as_array().cloned().unwrap_or_default())
            .collect(),
        plugin: Some((
            installed,
            model
                .plugins
                .iter()
                .find(|plugin| plugin.id == *id)
                .and_then(|plugin| plugin.description.clone()),
        )),
        prefix: format!("{id}."),
        global: false,
    }
}

/// page_head_of returns the head of shown: the title and the description of a core page, and for a plugin page the back link to the
/// page named by back, the plugin name and its description ([page head](../../../docs/spec/settings.md#page-head)).
fn page_head_of(draw: &Draw, shown: &ShownPage) -> PageHead {
    let Some((plugin, description)) = &shown.plugin else {
        return PageHead::page(text(&shown.page["title"]), text(&shown.page["description"]));
    };
    let label = match draw.model.settings.back.as_str() {
        "browse" => "찾아보기",
        _ => "설치된 플러그인",
    };
    PageHead::plugin(
        BackLink {
            label: label.into(),
            icon: "icons/settings-left.svg".into(),
            press: draw.press("core.settings-tab.back", json!({})),
        },
        plugin.name.clone(),
        description.clone().unwrap_or_default(),
    )
}

/// plugin_item returns the item of the menu group Plugins with settings of plugin: the element core.settings-tab.plugin-item with the
/// chevron and the plugin name, which runs `core.settings-tab.plugin` with the plugin, ending in the dot of an enabled plugin or the
/// badge Off of a disabled one ([menu](../../../docs/spec/settings.md#menu)).
fn plugin_item(draw: &Draw, plugin: InstalledPlugin) -> MenuItem {
    let item = MenuItem::new(
        "core.settings-tab.plugin-item",
        format!("plugin:{}", plugin.id),
        plugin.name,
        "icons/chevron.svg",
        draw.press("core.settings-tab.plugin", json!({"plugin": plugin.id})),
    )
    .selected(
        draw.model.settings.plugin.as_deref() == Some(plugin.id.as_str()) && !searching(draw.model),
    );
    match plugin.enabled {
        true => item.dot(),
        false => item.badge(
            Badge::new("꺼짐", Tone::Neutral, draw.look)
                .named(draw.binder, "core.settings-tab.badge"),
        ),
    }
}

/// declared_page returns the declaration of the settings page id, which the model holds only when it is declared.
fn declared_page(id: &str) -> Value {
    match declarations()
        .settings_pages()
        .iter()
        .find(|page| page["id"] == id)
    {
        Some(page) => page.clone(),
        None => panic!("workbench.json declares no settings page {id}"),
    }
}

/// text returns value as text, empty when it is none.
fn text(value: &Value) -> &str {
    // default: a member that a declaration leaves out is the empty text.
    value.as_str().unwrap_or_default()
}

/// menu_item returns the item of the menu that shows page.
fn menu_item(draw: &Draw, page: &Value) -> MenuItem {
    let id = text(&page["id"]).to_string();
    MenuItem::new(
        "core.settings-tab.nav",
        id.clone(),
        text(&page["label"]).to_string(),
        format!("icons/{}.svg", text(&page["icon"])),
        draw.press("core.settings-tab.nav", json!({"page": id})),
    )
    .selected(draw.model.settings.page == id && !searching(draw.model))
}

/// searching returns whether the settings tab of model shows a search result, which marks no menu item
/// ([search](../../../docs/spec/settings.md#search)).
fn searching(model: &Model) -> bool {
    !model.settings.find.trim().is_empty()
}

/// page_section draws a section of the shown page with a row for each item of a setting that a plain control of the component set
/// shows, a Toggle, a Segmented, a Select, a Number or a Slider, at the value that the tab shows for its setting in the shown scope,
/// whose change runs `core.settings.change` with that scope, the row of the theme swatches and the row of the diagnostic switch; in the
/// project scope the control of a global setting is disabled, the control of an item that depends on a switch is disabled while the
/// switch is off, and the row of a setting shows its scope marks
/// ([scope of a control](../../../docs/spec/settings.md#scope-of-a-control)). The items of the other special components of the tab
/// have no row yet.
fn page_section(
    draw: &Draw,
    look: &SettingsPane,
    declared: &Value,
    prefix: &str,
    last: bool,
) -> impl IntoElement {
    let row = |item: &Value| item_row(draw, look, item, prefix);
    // A section of the LookPreview is the preview of the design, its own box without a title or rows ([look](../../../docs/spec/settings.md#look)).
    if declared["items"]
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item["component"] == "LookPreview"))
    {
        let applied = draw.applied;
        let preview = PreviewLook::declared(
            &applied.theme,
            &applied.scheme,
            applied.radius,
            applied.gap,
            &applied.font,
            applied.size,
        )
        .expect("the look preview");
        return section(
            draw.binder,
            look,
            "",
            "",
            Vec::<(bool, Caption)>::new(),
            Some(look_preview(
                &preview,
                text(&declared["label"]).to_string(),
                preview_cards(),
            )),
            last,
        )
        .into_any_element();
    }
    // A section of BrowseHead and BrowseRow is the head of 찾아보기 and its catalog rows, which draw their own rows
    // ([browse](../../../docs/spec/settings.md#browse)).
    if let Some(items) = declared["items"].as_array().filter(|items| {
        items
            .iter()
            .any(|item| matches!(text(&item["component"]), "BrowseHead" | "BrowseRow"))
    }) {
        return section(
            draw.binder,
            look,
            "",
            "",
            Vec::<(bool, Caption)>::new(),
            Some(browse(draw, items)),
            last,
        )
        .into_any_element();
    }
    // A section of the SetList is the list of the sets, which stands on the page without the box of a group
    // ([sidebar sets](../../../docs/spec/settings.md#sidebar-sets)).
    if declared["items"]
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item["component"] == "SetList"))
    {
        return section(
            draw.binder,
            look,
            text(&declared["label"]),
            text(&declared["description"]),
            Vec::<(bool, Caption)>::new(),
            Some(sets(draw)),
            last,
        )
        .into_any_element();
    }
    let rows: Vec<_> = declared["items"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .flat_map(|item| match text(&item["component"]) {
                    // The AccountList of the agents page is one list for each plugin that declares accounts
                    // ([agents](../../../docs/spec/settings.md#agents)).
                    "AccountList" => {
                        account_lists(draw, look, item, draw.model.account_plugins(), true)
                            .into_iter()
                            .map(|(sub, row)| (sub, row.into_any_element()))
                            .collect::<Vec<_>>()
                    }
                    _ => row(item)
                        .map(|row| (item.get("dependsOn").is_some(), row.into_any_element()))
                        .into_iter()
                        .collect(),
                })
                .collect()
        })
        // default: a section without items draws no row.
        .unwrap_or_default();
    section(
        draw.binder,
        look,
        text(&declared["label"]),
        text(&declared["description"]),
        rows,
        None::<Caption>,
        last,
    )
    .into_any_element()
}

/// category_choices returns the choices of the select of a setting with category whose value is value, each (value, text): the choice
/// 선택 of the empty value first while value is null, then the plugins of plugins that serve category by name, in the order of their
/// ids ([plugins](../../../docs/spec/settings.md#plugins)).
pub fn category_choices(
    plugins: &[LoadedPlugin],
    category: &str,
    value: &Value,
) -> Vec<(String, String)> {
    let mut serving: Vec<&LoadedPlugin> = plugins
        .iter()
        .filter(|plugin| plugin.categories.iter().any(|served| served == category))
        .collect();
    serving.sort_by(|one, other| one.id.cmp(&other.id));
    let prompt = value.is_null().then(|| (String::new(), "선택".to_string()));
    prompt
        .into_iter()
        .chain(
            serving
                .into_iter()
                .map(|plugin| (plugin.id.clone(), plugin.name.clone())),
        )
        .collect()
}

/// item_row draws the row of item, an item of a declared section whose stored key is prefix and its key: a row for an item of a
/// setting that a plain control of the component set shows, a Toggle, a Segmented, a Select, a Folder, a Text, a Number or a
/// Slider, the row of the theme swatches and the row of the diagnostic switch, or None for an item that no row shows.
fn item_row(
    draw: &Draw,
    look: &SettingsPane,
    item: &Value,
    prefix: &str,
) -> Option<impl IntoElement + use<>> {
    // The item of a plugin page stores its value under `<plugin>.<key>`, and its dependsOn names a key of the same plugin
    // ([plugin page](../../../docs/spec/settings.md#plugin-page)).
    let key = match item["key"].as_str() {
        Some(key) => format!("{prefix}{key}"),
        None => String::new(),
    };
    let name = text(&item["label"]);
    let description = text(&item["description"]);
    if text(&item["component"]) == "Theme" {
        let marks = scope_marks(draw, item, "theme", name);
        return theme_row(draw, look, name, description, marks).map(IntoElement::into_any_element);
    }
    // A Toggle with a command and no key is the diagnostic switch: it shows whether the trace is on and runs its declared
    // command with the state that it does not show, and writes no setting of its own, as the page draws it with the key debug
    // ([diagnostic switch](../../../docs/spec/settings.md#diagnostic-switch)).
    if text(&item["component"]) == "Toggle" && item["command"] == "core.settings.debug" {
        let on = draw.model.debug_on();
        let press = draw.press("core.settings.debug", json!({"on": !on}));
        let switch = Toggle::new(
            draw.binder,
            "core.settings-tab.debug",
            name.to_string(),
            on,
            draw.look,
        )
        .key("debug")
        .on_change(Rc::new(move |_, window, cx| press(window, cx)));
        return Some(
            settings_row(look, name, description, switch, None::<Caption>).into_any_element(),
        );
    }
    if key.is_empty() {
        return None;
    }
    let value = draw.model.shown_setting(&key);
    let scope = draw.model.settings_scope();
    // An item that depends on a switch is disabled while the switch is off
    // ([dependency and validation rules](../../../docs/spec/settings.md#dependency-and-validation-rules)).
    let parent_off = item["dependsOn"].as_str().is_some_and(|parent| {
        draw.model.shown_setting(&format!("{prefix}{parent}")) == Value::Bool(false)
    });
    let disabled = (scope == "project" && declarations().is_global(&key)) || parent_off;
    let change = |value: &Value| {
        draw.press(
            "core.settings.change",
            json!({"key": key, "value": value, "scope": scope}),
        )
    };
    // A Select of a category lists the loaded plugins of the category, after the choice 선택 of the empty value while the setting has no
    // value ([plugins](../../../docs/spec/settings.md#plugins)).
    let category = item["category"].as_str();
    let choices: Vec<(String, String)> = match category {
        Some(category) => category_choices(&draw.model.plugins, category, &value),
        None => item["values"]
            .as_array()
            .map(|values| {
                values
                    .iter()
                    .map(|choice| {
                        (
                            value_text(&choice["value"]),
                            text(&choice["label"]).to_string(),
                        )
                    })
                    .collect()
            })
            // default: an item without choices offers none.
            .unwrap_or_default(),
    };
    let plugins: Vec<String> = match category {
        Some(_) => choices
            .iter()
            .map(|(value, _)| value.clone())
            .filter(|value| !value.is_empty())
            .collect(),
        None => Vec::new(),
    };
    let presses = || -> Vec<(String, Press)> {
        match category {
            Some(_) => plugins
                .iter()
                .map(|id| (id.clone(), change(&json!(id))))
                .collect(),
            None => item["values"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|choice| (value_text(&choice["value"]), change(&choice["value"])))
                .collect(),
        }
    };
    // The choice 선택 of a category select without a value is the empty value.
    let now = match (category, &value) {
        (Some(_), Value::Null) => String::new(),
        _ => value_text(&value),
    };
    let chosen = choices.iter().any(|(choice, _)| *choice == now);
    let control = match text(&item["component"]) {
        "Toggle" => {
            let on = value.as_bool()?;
            let press = change(&json!(!on));
            Toggle::new(
                draw.binder,
                "core.settings-tab.set",
                name.to_string(),
                on,
                draw.look,
            )
            .key(key.clone())
            .disabled(disabled)
            .on_change(Rc::new(move |_, window, cx| press(window, cx)))
            .into_any_element()
        }
        "Segmented" if chosen => ControlsSegmented::new(
            draw.binder,
            "core.settings-tab.segmented",
            "core.settings-tab.choice",
            choices
                .into_iter()
                .map(|(value, label)| Choice {
                    value: value.into(),
                    text: label.into(),
                    icon: None,
                })
                .collect(),
            draw.look.unframed(),
        )
        .item(key.clone())
        .now(now)
        .label(name.to_string())
        .disabled(disabled)
        .on_choose(choosing(choose(presses())))
        .into_any_element(),
        "Select" if chosen => ControlsSelect::new(
            draw.binder,
            "core.settings-tab.choice",
            "core.settings-tab.choice",
            "core.settings-tab.select-value",
            choices
                .into_iter()
                .map(|(value, label)| SelectOption {
                    value: SharedString::from(value),
                    text: label.into(),
                    hint: None,
                })
                .collect(),
            draw.look.unframed(),
        )
        .item(key.clone())
        .now(now)
        .label(name.to_string())
        .disabled(disabled)
        .on_choose(choosing(choose(presses())))
        .into_any_element(),
        "Folder" => {
            let path = value.as_str()?.to_string();
            let command = item["command"].as_str()?;
            Folder::new(
                draw.binder,
                "core.settings-tab.choose-folder",
                path,
                draw.look,
            )
            .key(key.clone())
            .disabled(disabled)
            .on_press(draw.press(command, json!({"key": key, "scope": scope})))
            .into_any_element()
        }
        // A Text of kind text or address is one line that stores its text on Enter and on blur; while the text of an address
        // is not an accepted address, the field shows the line Starts with http:// or https:// and stores nothing
        // ([controls](../../../docs/spec/settings.md#controls)).
        "Text" if item["kind"] != "secret" => {
            let field = draw.fields.settings_texts.get(&key)?.state();
            let mut text = Text::new(draw.binder, "core.settings-tab.text", field, draw.look)
                .key(key.clone())
                .value(value.as_str()?.to_string())
                .disabled(disabled)
                .on_submit(draw.entry(
                    "core.settings.change",
                    json!({"key": key, "scope": scope}),
                    "value",
                ));
            if let Some(placeholder) = item["placeholder"].as_str() {
                text = text.placeholder(placeholder.to_string());
            }
            if item["kind"] == "address" {
                text = text.validate(|typed: &str| {
                    (!is_address(typed)).then(|| "http:// 또는 https:// 로 시작".into())
                });
            }
            text.into_any_element()
        }
        // A Text of kind secret is the masked field, always empty, the badge of the stored state while it is known and the
        // buttons Set and Clear; Enter in the field and Set send the typed text once and empty the field. On a platform without
        // a keychain the field and both buttons are disabled ([secret settings](../../../docs/spec/settings.md#secret-settings)).
        "Text" => {
            let plugin = prefix.trim_end_matches('.').to_string();
            let item_key = text(&item["key"]).to_string();
            let off = disabled || draw.model.secrets.unsupported.is_some();
            let field = draw.fields.settings_secrets.get(&key)?.state().clone();
            let entered = draw.entry(
                "core.settings.secret.set",
                json!({"plugin": plugin, "key": item_key}),
                "value",
            );
            let send = {
                let field = field.clone();
                Rc::new(
                    move |window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                        let typed = field.read(cx).value();
                        field.update(cx, |field, cx| field.set_value("", window, cx));
                        entered(typed, window, cx);
                    },
                )
            };
            let submit = send.clone();
            let masked = Text::new(draw.binder, "core.settings-tab.secret", &field, draw.look)
                .key(key.clone())
                .masked()
                .disabled(off)
                .on_submit(Rc::new(move |_, window, cx| submit(window, cx)));
            let state = draw.model.secrets.states.get(&key).map(|set| {
                match set {
                    true => Badge::new("설정됨", Tone::Ok, draw.look),
                    false => Badge::new("설정 안 됨", Tone::Neutral, draw.look),
                }
                .named(draw.binder, "core.settings-tab.secret-state")
            });
            let set = Button::new(
                draw.binder,
                "core.settings-tab.secret-set",
                "설정",
                draw.look,
            )
            .key(key.clone())
            .variant(Variant::Primary)
            .small()
            .disabled(off)
            .on_press(send);
            let clear = Button::new(
                draw.binder,
                "core.settings-tab.secret-clear",
                "지우기",
                draw.look,
            )
            .key(key.clone())
            .small()
            .disabled(off)
            .on_press(draw.press(
                "core.settings.secret.clear",
                json!({"plugin": plugin, "key": item_key}),
            ));
            secret_control(masked, state, set, clear).into_any_element()
        }
        "Number" | "Slider" => {
            let (min, max) = (item["min"].as_i64()?, item["max"].as_i64()?);
            let shown = value.as_i64().filter(|shown| (min..=max).contains(shown))?;
            let field = draw.fields.settings_numbers.get(&key)?.state();
            // An entry is sent as typed; the store refuses a value that is not an integer inside the range
            // ([controls](../../../docs/spec/settings.md#controls)).
            let entered = draw.entry(
                "core.settings.change",
                json!({"key": key, "scope": scope}),
                "value",
            );
            let unit = text(&item["unit"]).to_string();
            if text(&item["component"]) == "Number" {
                let number = Number::new(
                    draw.binder,
                    "core.settings-tab.stepper",
                    "core.settings-tab.step",
                    field,
                    (shown, min, max),
                    draw.look,
                )
                .value_name("core.settings-tab.number-value")
                .key(key.clone())
                // default: a Number item without a step steps by 1.
                .step(item["step"].as_i64().unwrap_or(1))
                .disabled(disabled)
                .on_change(entered);
                match unit.is_empty() {
                    true => number,
                    false => number.unit(unit),
                }
                .into_any_element()
            } else {
                Slider::new(
                    draw.binder,
                    "core.settings-tab.set",
                    "core.settings-tab.number-value",
                    field,
                    (shown, min, max, item["step"].as_i64()?),
                    unit,
                    draw.look,
                )
                .key(key.clone())
                .disabled(disabled)
                .on_change(entered)
                .into_any_element()
            }
        }
        _ => return None,
    };
    let marks = scope_marks(draw, item, &key, name);
    // On a platform without a keychain the description line of a secret row shows the refusal `not implemented on <os>` in
    // place of the declared description ([secret settings](../../../docs/spec/settings.md#secret-settings)).
    let description = match (&draw.model.secrets.unsupported, item["kind"].as_str()) {
        (Some(reason), Some("secret")) => reason.as_str(),
        _ => description,
    };
    Some(settings_row(look, name, description, control, marks).into_any_element())
}

/// search_column draws the result of a search in the main column: the heading Search “<query>” over the line of the counts, the scope
/// control of the matching settings, the group of each page with the rows of its matching settings, each with its section label
/// above it, the group Installed plugins of the matching installed plugins, and No setting matches for a query that matches nothing
/// ([search](../../../docs/spec/settings.md#search)). The card of the matching catalog plugins runs `core.settings-tab.browse`,
/// which the window does not run yet, so the result counts those plugins without the card.
fn search_column(draw: &Draw, look: &SettingsPane, results: SearchResults) -> impl IntoElement {
    let settings: usize = results.groups.iter().map(|group| group.rows.len()).sum();
    let plugins = results.plugins.len() + results.catalog.len();
    let line = match plugins {
        0 => format!("{settings}개 설정"),
        _ => format!("{settings}개 설정 · 플러그인 {plugins}개"),
    };
    // The scope control judges the stored keys of the matching settings, so each item carries its stored key.
    let items: Vec<Value> = results
        .groups
        .iter()
        .flat_map(|group| &group.rows)
        .map(|row| {
            let mut item = row.item.clone();
            if item.get("key").is_some() {
                item["key"] = json!(row.key);
            }
            item
        })
        .collect();
    let shown = ShownPage {
        page: Value::Null,
        plugin: None,
        sections: vec![json!({ "items": items })],
        prefix: String::new(),
        global: false,
    };
    let head = head_scope(
        draw,
        &shown,
        PageHead::page(format!("“{}” 찾기", results.query), line),
    );
    let last = results.groups.len() + usize::from(!results.plugins.is_empty());
    let mut body: Vec<_> = results
        .groups
        .iter()
        .enumerate()
        .map(|(index, group)| {
            let prefix = group
                .plugin
                .as_ref()
                .map(|plugin| format!("{plugin}."))
                // default: a core page has no plugin prefix on its keys.
                .unwrap_or_default();
            let rows: Vec<(bool, _)> = group
                .rows
                .iter()
                .filter_map(|row| {
                    let drawn = item_row(draw, look, &row.item, &prefix)?;
                    Some((
                        false,
                        result_row(look, &row.group, drawn).into_any_element(),
                    ))
                })
                .collect();
            section(
                draw.binder,
                look,
                &group.heading,
                "",
                rows,
                None::<Caption>,
                index + 1 == last,
            )
            .into_any_element()
        })
        .collect();
    if !results.plugins.is_empty() {
        let rows = results
            .plugins
            .iter()
            .map(|row| {
                let update = results
                    .updates
                    .iter()
                    .find(|update| update["id"] == row["id"])
                    .and_then(|update| update["latest"].as_str());
                installed_row(draw, row, update)
            })
            .collect();
        body.push(
            section(
                draw.binder,
                look,
                "설치된 플러그인",
                "",
                Vec::<(bool, Caption)>::new(),
                Some(plugin_list(draw.binder, &draw.look, Vec::new(), rows)),
                true,
            )
            .into_any_element(),
        );
    }
    if settings == 0 && plugins == 0 {
        body.push(Caption::new("일치하는 설정이 없다.", draw.look).into_any_element());
    }
    main_column(
        page_head(draw.binder, look, head),
        pane(
            draw.binder,
            look,
            &draw.fields.settings_scroll,
            format!("find/{}", results.query),
            page_column(body),
        ),
        foot(
            look,
            "icons/badge-ok.svg",
            "바꾼 값은 바로 저장된다",
            None::<Caption>,
        ),
    )
}

/// installed_row returns the plugin row of row, an entry of the plugin list of `core.plugins`, as Installed shows it: the Mark of the
/// plugin, its name, the badges Off, Update `<latest>` for the newer release update, `<id>` required and Applies when the window reloads that its state gives, the meta line
/// `<category> · <package or key> · v<version> · <author>`, and its actions: Install `<id>` for each missing required plugin, Update when it has an
/// update, the switch that enables or disables it and the button that opens its plugin page. While a plugin operation runs, every
/// action is disabled and the row of its plugin shows `<plugin> <action>` in progress
/// ([installed](../../../docs/spec/settings.md#installed)).
fn installed_row(draw: &Draw, row: &Value, update: Option<&str>) -> PluginRow {
    let id = text(&row["id"]).to_string();
    let name = text(&row["name"]).to_string();
    let badge = |label: String, tone: Tone| {
        Badge::new(label, tone, draw.look).named(draw.binder, "core.settings-tab.badge")
    };
    let mut plugin = PluginRow::installed(
        id.clone(),
        name.clone(),
        mark(&id, &name, &HomeLook::declared(&draw.look)),
    );
    let installed = &row["installed"];
    if installed["enabled"] == false {
        plugin = plugin.badge(badge("꺼짐".to_string(), Tone::Neutral));
    }
    if let Some(latest) = update {
        plugin = plugin.badge(badge(format!("업데이트 {latest}"), Tone::Acc));
    }
    for need in row["needs"].as_array().into_iter().flatten() {
        plugin = plugin.badge(badge(format!("{} 필요", text(need)), Tone::Warn));
    }
    if row["state"] == "reload" {
        plugin = plugin.badge(badge("창을 다시 불러오면 적용".to_string(), Tone::Warn));
    }
    let category = row["categories"]
        .as_array()
        .and_then(|categories| categories.first())
        .map(|category| declarations().category_label(text(category)).to_string());
    // default: a row without a package is keyed by its id.
    let key = row["package"].as_str().unwrap_or(&id).to_string();
    let version = installed["version"]
        .as_str()
        .map(|version| format!("v{version}"));
    let maker = row["maker"]
        .as_str()
        .filter(|maker| *maker != "soksak")
        .map(str::to_string);
    let meta: Vec<String> = category
        .into_iter()
        .chain([key])
        .chain(version)
        .chain(maker)
        .collect();
    plugin = plugin.meta(meta.join(" · "));
    for need in row["needs"].as_array().into_iter().flatten() {
        let need = text(need);
        plugin = plugin.install(
            need.to_string(),
            draw.press("core.plugins.install", json!({"plugin": need})),
        );
    }
    if update.is_some() {
        plugin = plugin.update(draw.press("core.plugins.update", json!({"plugin": id})));
    }
    let enable = draw.press("core.plugins.enable", json!({"plugin": id}));
    let disable = draw.press("core.plugins.disable", json!({"plugin": id}));
    let operation = draw.model.plugin_operation.as_ref();
    let busy = plugin_state::running(operation);
    if let Some(operation) = operation.filter(|operation| busy && operation.plugin == id) {
        plugin = plugin.operation(format!("{} {} 진행 중", operation.plugin, operation.action));
    }
    plugin
        .switch(
            installed["enabled"] != false,
            Rc::new(move |on: bool, window, cx| match on {
                true => enable(window, cx),
                false => disable(window, cx),
            }),
        )
        .open(draw.press("core.settings-tab.plugin", json!({"plugin": id})))
        .busy(busy)
}

/// sets draws the SetList of the sets that the settings tab shows in its scope: the row of each set with its usage line, its section
/// chips and its buttons, the confirmation of a removal in place of the buttons, the editor of the edited set under its row, and the
/// button New set, each running its command with the scope of the tab, then the scope marks of `sets`, whose chip in the common scope
/// reads `<project>`: `<n>` sets ([set editor](../../../docs/spec/settings.md#set-editor),
/// [scope of a control](../../../docs/spec/settings.md#scope-of-a-control)).
fn sets(draw: &Draw) -> impl IntoElement {
    let model = draw.model;
    let scope = model.settings_scope();
    let shown = model.shown_setting("sets");
    let cards = shown
        .as_array()
        .into_iter()
        .flatten()
        .map(|set| {
            let id = text(&set["id"]).to_string();
            let editing = model.settings.editing.as_deref() == Some(id.as_str());
            let used = model.set_users(&id);
            let layout = match text(&set["layout"]) {
                "tabs" => "탭",
                _ => "목록",
            };
            let mut card = SetCard::new(
                id.clone(),
                text(&set["title"]).to_string(),
                layout,
                draw.press(
                    "core.settings-tab.edit",
                    match editing {
                        true => json!({"set": null}),
                        false => json!({"set": id}),
                    },
                ),
                draw.press(
                    "core.settings-tab.confirm",
                    json!({"kind": "set", "id": id, "answer": "ask"}),
                ),
            );
            for section in set_sections(draw, set) {
                card = card.section(section.0, section.1);
            }
            if model.settings.confirm == Some(Confirm::Set(id.clone())) {
                let answer = |answer: &str| {
                    draw.press(
                        "core.settings-tab.confirm",
                        json!({"kind": "set", "id": id, "answer": answer}),
                    )
                };
                let line = match used {
                    Some(_) => "쓰는 곳은 “사용 안 함”이 된다.",
                    None => "삭제할까?",
                };
                card = card.confirm(line, answer("no"), answer("yes"));
            }
            if let Some(users) = used {
                card = card.usage(users);
            }
            if editing {
                card = card.editing().editor(set_editor(
                    draw.binder,
                    &draw.look,
                    editor(draw, set, scope),
                ));
            }
            card
        })
        .collect();
    let mark = |project: &crate::shell::Project| -> Vec<ScopeMark> {
        let title: SharedString = project.title.clone().into();
        match (project.settings.get("sets"), scope) {
            (Some(sets), "common") => vec![ScopeMark::Applied {
                project: title,
                value: format!("세트 {}개", sets.as_array().map_or(0, Vec::len)).into(),
                press: draw.press("core.settings-tab.scope", json!({"scope": "project"})),
            }],
            (Some(_), _) => vec![
                ScopeMark::Override { project: title },
                ScopeMark::Reset {
                    label: "세트 목록".into(),
                    press: draw.press(
                        "core.settings.reset",
                        json!({"keys": ["sets"], "scope": "project"}),
                    ),
                },
            ],
            // default: a project that does not override the sets has no mark.
            (None, _) => Vec::new(),
        }
    };
    let marks = model
        .settings_project()
        .map(mark)
        // default: the common scope draws no scope mark.
        .unwrap_or_default()
        .into_iter()
        .map(|mark| scope_mark(draw.binder, &draw.look, mark))
        .collect();
    set_list(
        draw.binder,
        &draw.look,
        cards,
        draw.press("core.settings.sets.create", json!({"scope": scope})),
        marks,
    )
}

/// set_sections returns the chip of each section of set: the name of a section of a loaded plugin, and the id of a section of a plugin
/// that is not loaded with the tip `<name>(<id>)` plugin required, where the name is the plugin id
/// ([missing plugins](../../../docs/spec/plugins.md#missing-plugins)).
fn set_sections(draw: &Draw, set: &Value) -> Vec<(String, Option<SharedString>)> {
    set["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|section| {
            let plugin = section.split_once('.').map_or("", |(plugin, _)| plugin);
            let declared = draw
                .model
                .plugins
                .iter()
                .flat_map(|loaded| &loaded.sections)
                .find(|known| known.id == section);
            match declared {
                Some(declared) => (declared.name.clone(), None),
                None => (
                    section.to_string(),
                    Some(format!("{plugin}({plugin}) 플러그인 필요").into()),
                ),
            }
        })
        .collect()
}

/// editor returns the editor of set, whose controls run the commands of the sets with scope: the name field, which stores a name on
/// Enter and on blur and shows A name is required for an empty name, the layout segments, the chips of the sections with their removals
/// and the select of the registered sections that the set does not contain, in plugin and declaration order with the plugin id as
/// the hint ([set editor](../../../docs/spec/settings.md#set-editor)).
fn editor(draw: &Draw, set: &Value, scope: &str) -> SetEditor {
    let id = text(&set["id"]).to_string();
    let name = Text::new(
        draw.binder,
        "core.settings-tab.set-title",
        draw.fields.set_title.state(),
        draw.look,
    )
    .key(id.clone())
    .value(text(&set["title"]).to_string())
    .validate(|typed: &str| typed.trim().is_empty().then(|| "이름이 필요하다.".into()))
    .on_submit(draw.entry(
        "core.settings.sets.update",
        json!({"id": id, "scope": scope}),
        "title",
    ));
    let layouts: Vec<(&str, Press)> = ["list", "tabs"]
        .into_iter()
        .map(|layout| {
            (
                layout,
                draw.press(
                    "core.settings.sets.update",
                    json!({"id": id, "layout": layout, "scope": scope}),
                ),
            )
        })
        .collect();
    let add = draw.entry(
        "core.settings.sets.row",
        json!({"id": id, "action": "add", "scope": scope}),
        "section",
    );
    let mut editor = SetEditor::new(
        id.clone(),
        name,
        text(&set["layout"]).to_string(),
        choose(layouts),
        add,
        draw.press("core.settings-tab.edit", json!({"set": null})),
    );
    for (index, (name, missing)) in set_sections(draw, set).into_iter().enumerate() {
        editor = editor.section(
            name,
            missing,
            draw.press(
                "core.settings.sets.row",
                json!({"id": id, "action": "remove", "index": index, "scope": scope}),
            ),
        );
    }
    let contained: Vec<&str> = set["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    for plugin in &draw.model.plugins {
        for section in &plugin.sections {
            if !contained.contains(&section.id.as_str()) {
                editor = editor.option(SelectOption {
                    value: section.id.clone().into(),
                    text: section.name.clone().into(),
                    hint: Some(plugin.id.clone().into()),
                });
            }
        }
    }
    editor
}

/// theme_row draws the row of the Theme item: the theme swatches of the catalog, each in the colors of its theme in the scheme of the
/// mode that the tab shows, with the swatch of the shown theme selected, whose press runs `core.settings.theme` with its theme and the
/// scope that the tab shows ([theme](../../../docs/spec/settings.md#theme)), and the scope marks of the theme under them. While the
/// shown mode is `system` and the host has not reported the appearance of the system, the scheme is unknown and the row is not drawn;
/// the report draws the tab again.
fn theme_row(
    draw: &Draw,
    look: &SettingsPane,
    name: &str,
    description: &str,
    marks: Vec<impl IntoElement>,
) -> Option<impl IntoElement> {
    let model = draw.model;
    let shown = model.shown_setting("theme");
    let scheme = match model.shown_setting("mode").as_str() {
        Some("system") => model.appearance.clone()?,
        Some(mode) => mode.to_string(),
        None => panic!("the shown setting mode is no text"),
    };
    let Some(themes) = declarations().setting_choices("theme") else {
        panic!("workbench.json declares no choices of the setting theme");
    };
    let swatches = themes
        .into_iter()
        .map(|theme| {
            let theme = value_text(&theme);
            let palette = match Palette::declared(&theme, &scheme) {
                Ok(palette) => palette,
                Err(error) => panic!("the swatch of {theme}: {error}"),
            };
            ThemeSwatch {
                palette,
                on: shown == theme.as_str(),
                press: draw.press(
                    "core.settings.theme",
                    json!({"name": theme, "scope": model.settings_scope()}),
                ),
                name: theme.into(),
            }
        })
        .collect();
    Some(wide_row(
        look,
        name,
        description,
        theme_swatches(draw.binder, &draw.look, swatches),
        marks,
    ))
}

/// core_account_list returns the AccountList item of the agents page, whose commands the group Accounts of a plugin page runs.
fn core_account_list() -> Value {
    match declared_page("agents")["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|section| section["items"].as_array().into_iter().flatten())
        .find(|item| item["component"] == "AccountList")
        .cloned()
    {
        Some(item) => item,
        None => panic!("workbench.json declares no AccountList on the agents page"),
    }
}

/// account_lists draws the AccountList item for each plugin of plugins: a wide row, headed by the plugin name when headed, that
/// holds the row of each account in the order of its records and the row New account, whose buttons run the five commands of the item by
/// their position, 1 add, 2 remove, 3 login, 4 login-cancel and 5 logout, each with the plugin
/// ([accounts](../../../docs/spec/plugins.md#accounts), [account list](../../../docs/spec/settings.md#plugin-page)). Records that the
/// store refuses draw their error in place of the rows; the read of the page showed it when the page appeared.
fn account_lists(
    draw: &Draw,
    look: &SettingsPane,
    item: &Value,
    plugins: Vec<String>,
    headed: bool,
) -> Vec<(bool, impl IntoElement)> {
    let model = draw.model;
    let command = |position: usize| match item["commands"][position].as_str() {
        Some(command) => command,
        None => panic!("the AccountList item has no command {}", position + 1),
    };
    let (add, remove, login, cancel, logout) =
        (command(0), command(1), command(2), command(3), command(4));
    plugins
        .into_iter()
        .map(|plugin| {
            // The plugins are those that declare accounts, so their declaration and their row New account are read.
            let declared = match model.account_plugin(&plugin) {
                Ok(declared) => declared,
                Err(error) => panic!("the account list of {plugin}: {error}"),
            };
            let (id, kind) = match model.new_account(&plugin) {
                Ok(fields) => fields,
                Err(error) => panic!("the row New account of {plugin}: {error}"),
            };
            let name = match headed {
                true => model
                    .plugins
                    .iter()
                    .find(|loaded| loaded.id == plugin)
                    .map_or(plugin.as_str(), |loaded| loaded.name.as_str()),
                false => "",
            };
            let label = |kind: &str| {
                declared
                    .kinds
                    .iter()
                    .find(|(value, _)| value == kind)
                    .map_or(kind, |(_, label)| label.as_str())
                    .to_string()
            };
            let rows = match model.account_rows(&plugin) {
                Ok(rows) => rows
                    .iter()
                    .map(|row| {
                        let id = text(&row["id"]).to_string();
                        let kind = text(&row["kind"]).to_string();
                        let press = |command: &str| {
                            draw.press(command, json!({"plugin": plugin, "id": id}))
                        };
                        let mut account = Account::new(
                            id.clone(),
                            (kind.clone(), label(&kind)),
                            row["login"].as_bool(),
                            press(login),
                            press(cancel),
                            press(logout),
                            press(remove),
                        );
                        if row["running"] == true {
                            account = account.running();
                        }
                        if let Some(until) = row["until"].as_str() {
                            account = account.until(until.to_string());
                        }
                        if let Some(source) = row["source"].as_str() {
                            account = account.source(source.to_string());
                        }
                        for usage in row["usage"].as_array().into_iter().flatten() {
                            let mut line = format!("{} {}%", text(&usage["label"]), usage["used"]);
                            if let Some(resets) = usage["resets"].as_str() {
                                line.push_str(&format!(" · {resets} 초기화"));
                            }
                            account = account.usage(line);
                        }
                        if let Some(error) = row["error"].as_str() {
                            account = account.error(field_error(
                                draw.binder,
                                &draw.look,
                                error.to_string(),
                            ));
                        }
                        account
                    })
                    .collect(),
                Err(error) => {
                    return (
                        false,
                        wide_row(
                            look,
                            name,
                            "",
                            field_error(draw.binder, &draw.look, error),
                            Vec::<Caption>::new(),
                        )
                        .into_any_element(),
                    );
                }
            };
            let Some(field) = draw.fields.account_ids.get(&plugin) else {
                panic!("the window keeps no identifier field of {plugin}");
            };
            let field = field.state();
            let typed = draw.entry(
                "core.settings-tab.account-id",
                json!({"plugin": plugin}),
                "id",
            );
            let id_field = Text::new(
                draw.binder,
                "core.settings-tab.account-id",
                field,
                draw.look,
            )
            .key(plugin.clone())
            .mono()
            .placeholder("새 계정 식별자")
            .on_change(typed.clone())
            .on_submit(typed);
            // The records of the plugin were read for its rows above, so the check of the typed identifier reads them.
            let error = match model.new_account_error(&plugin) {
                Ok(error) => error,
                Err(error) => panic!("the row New account of {plugin}: {error}"),
            };
            let form = NewAccount {
                kinds: declared
                    .kinds
                    .iter()
                    .map(|(value, label)| SelectOption {
                        value: value.clone().into(),
                        text: label.clone().into(),
                        hint: None,
                    })
                    .collect(),
                on_kind: draw.entry(
                    "core.settings-tab.account-kind",
                    json!({"plugin": plugin}),
                    "kind",
                ),
                add: (is_account_id(&id) && error.is_none())
                    .then(|| draw.press(add, json!({"plugin": plugin, "id": id, "kind": kind}))),
                kind: kind.into(),
                error: error.map(SharedString::from),
            };
            let list = account_list(
                draw.binder,
                &draw.look,
                rows,
                account_new(draw.binder, &draw.look, id_field, form),
            );
            (
                false,
                wide_row(look, name, "", list, Vec::<Caption>::new()).into_any_element(),
            )
        })
        .collect()
}

/// scope_marks returns the scope marks of the row of the setting key of item, whose label is label, while a project is selected
/// ([scope of a control](../../../docs/spec/settings.md#scope-of-a-control)): in the project scope the badge Global only of a global
/// setting, and the badge `<project>` value and the reset control of a setting that the project overrides, whose press runs
/// `core.settings.reset` with the key; in the common scope the chip `<project>: <value>` of a setting that the project overrides,
/// whose press runs `core.settings-tab.scope` with the project scope.
fn scope_marks(draw: &Draw, item: &Value, key: &str, label: &str) -> Vec<impl IntoElement> {
    let model = draw.model;
    let Some(project) = model.settings_project() else {
        return Vec::new();
    };
    let title = SharedString::from(project.title.clone());
    let global = declarations().is_global(key);
    let marks = match (model.settings_scope(), global, project.settings.get(key)) {
        ("project", true, _) => vec![ScopeMark::Global],
        ("project", false, Some(_)) => vec![
            ScopeMark::Override {
                project: title.clone(),
            },
            ScopeMark::Reset {
                label: label.to_string().into(),
                press: draw.press(
                    "core.settings.reset",
                    json!({"keys": [key], "scope": "project"}),
                ),
            },
        ],
        ("common", false, Some(value)) => vec![ScopeMark::Applied {
            project: title,
            value: value_label(item, value).into(),
            press: draw.press("core.settings-tab.scope", json!({"scope": "project"})),
        }],
        // default: a setting that the project does not override in the project scope, and a global setting in the common scope,
        // have no mark.
        _ => Vec::new(),
    };
    marks
        .into_iter()
        .map(|mark| scope_mark(draw.binder, &draw.look, mark))
        .collect()
}

/// value_label returns the text of value of the setting of item in a mark: a switch shows On or Off, a declared choice shows its
/// label, and another value shows its text with the declared unit of item.
fn value_label(item: &Value, value: &Value) -> String {
    if let Some(on) = value.as_bool() {
        return if on { "켬" } else { "끔" }.to_string();
    }
    let label = item["values"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|choice| &choice["value"] == value)
        .and_then(|choice| choice["label"].as_str());
    match label {
        Some(label) => label.to_string(),
        None => format!("{}{}", value_text(value), text(&item["unit"])),
    }
}

/// preview_cards returns the two sample cards of the look preview with the sample text and spans of the design, as its miniPreview
/// draws them ([look](../../../docs/spec/settings.md#look)).
pub fn preview_cards() -> [PreviewCard; 2] {
    let span = |text: &str, tone: PreviewTone| (SharedString::from(text.to_string()), tone);
    [
        PreviewCard {
            name: "터미널".into(),
            lines: vec![
                vec![
                    span("~/project1", PreviewTone::Bold),
                    span(" $ sok status", PreviewTone::Plain),
                ],
                vec![
                    span("●", PreviewTone::Accent),
                    span(" 3 cards · 2 agents", PreviewTone::Plain),
                ],
            ],
        },
        PreviewCard {
            name: "브라우저".into(),
            lines: vec![
                vec![span("localhost:5173", PreviewTone::Plain)],
                vec![
                    span("200", PreviewTone::Bold),
                    span(" GET /settings", PreviewTone::Plain),
                ],
            ],
        },
    ]
}

/// value_text returns the text of a declared value: a text as it is, any other value as JSON.
fn value_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// command_of returns the command at position of the declared commands of item.
fn command_of(item: &Value, position: usize) -> String {
    match item["commands"][position].as_str() {
        Some(command) => command.to_string(),
        None => panic!(
            "the item {} declares no command {}",
            item["component"],
            position + 1
        ),
    }
}

/// tone returns the tone of a badge by its name, which the catalog rows give from the declared tones.
fn tone(name: &str) -> Tone {
    match Tone::named(name) {
        Some(tone) => tone,
        None => panic!("no badge has the tone {name}"),
    }
}

/// browse draws the items of 찾아보기: BrowseHead, the search, the sort, the chips with their counts, the maker, the switch and the
/// count line, each running the command of the head, and BrowseRow, the catalog rows that the filter keeps with their install, the
/// press of the name that opens the plugin page and the button of the next rows ([browse](../../../docs/spec/settings.md#browse)).
fn browse(draw: &Draw, items: &[Value]) -> impl IntoElement {
    let list = match draw.model.browse_list() {
        Ok(list) => list,
        Err(error) => panic!("찾아보기: {error}"),
    };
    let state = &draw.model.settings.browse;
    let mut parts: Vec<gpui_kit::AnyElement> = Vec::new();
    for item in items {
        match text(&item["component"]) {
            "BrowseHead" => {
                let command = command_of(item, 0);
                let presses = |member: &str, values: Vec<String>| {
                    choose(
                        values
                            .into_iter()
                            .map(|value| {
                                let press = draw.press(&command, json!({member: value}));
                                (value, press)
                            })
                            .collect(),
                    )
                };
                let categories: Vec<String> = list
                    .categories
                    .iter()
                    .map(|(value, _, _)| value.clone())
                    .collect();
                let on = draw.press(&command, json!({"hideInstalled": true}));
                let off = draw.press(&command, json!({"hideInstalled": false}));
                let head = BrowseHead {
                    sort: state.sort.clone().into(),
                    on_sort: presses(
                        "sort",
                        ["installs", "updated", "name"].map(str::to_string).to_vec(),
                    ),
                    categories: list
                        .categories
                        .iter()
                        .map(|(value, label, count)| BrowseCategory {
                            value: value.clone().into(),
                            text: label.clone().into(),
                            count: *count,
                        })
                        .collect(),
                    category: state.category.clone().into(),
                    on_category: presses("category", categories),
                    maker: state.maker.clone().into(),
                    on_maker: presses(
                        "maker",
                        ["all", "official", "community"]
                            .map(str::to_string)
                            .to_vec(),
                    ),
                    hide: state.hide_installed,
                    on_hide: Rc::new(move |hide: bool, window, cx| match hide {
                        true => on(window, cx),
                        false => off(window, cx),
                    }),
                    total: list.total,
                    matched: list.matched,
                };
                let search = Search::new(
                    draw.binder,
                    "core.settings-tab.browse-search",
                    draw.fields.browse_search.state(),
                    draw.look,
                )
                .on_query(draw.entry(
                    // The command of the head is the declared core.settings-tab.browse, a name of the exposure.
                    "core.settings-tab.browse",
                    json!({}),
                    "query",
                ));
                parts.push(browse_head(draw.binder, &draw.look, search, head).into_any_element());
            }
            "BrowseRow" => {
                let (install, open, more) = (
                    command_of(item, 0),
                    command_of(item, 1),
                    command_of(item, 2),
                );
                let busy = plugin_state::running(draw.model.plugin_operation.as_ref());
                let rows = list
                    .rows
                    .iter()
                    .map(|row| {
                        let mut plugin = PluginRow::catalog(
                            row.id.clone(),
                            row.title.clone(),
                            mark(&row.id, &row.title, &HomeLook::declared(&draw.look)),
                            draw.press(&open, json!({"plugin": row.id})),
                        );
                        for (label, named) in &row.badges {
                            plugin = plugin.badge(
                                Badge::new(label.clone(), tone(named), draw.look)
                                    .named(draw.binder, "core.settings-tab.badge"),
                            );
                        }
                        if !row.about.is_empty() {
                            plugin = plugin.about(row.about.clone());
                        }
                        plugin = plugin.meta(row.meta.clone());
                        plugin = match row.action.1.as_str() {
                            "primary" => plugin
                                .install_plugin(draw.press(&install, json!({"plugin": row.id}))),
                            named => plugin.state(
                                Badge::new(row.action.0.clone(), tone(named), draw.look)
                                    .named(draw.binder, "core.settings-tab.badge"),
                            ),
                        };
                        plugin.busy(busy)
                    })
                    .collect();
                parts.push(
                    plugin_list(draw.binder, &draw.look, Vec::new(), rows).into_any_element(),
                );
                if list.more > 0 {
                    parts.push(
                        browse_more(
                            draw.binder,
                            &draw.look,
                            list.more,
                            draw.press(&more, json!({"more": true})),
                        )
                        .into_any_element(),
                    );
                }
            }
            // default: the section of 찾아보기 holds only its two items.
            _ => {}
        }
    }
    page_column(parts)
}

/// catalog_column draws the page before installation of a catalog plugin: the head with the back link, the name and the description
/// of the registry entry; the box with the card row (the Mark, the name, the badge 공식, the meta line and the install button that names
/// the required plugins that install with it), the info rows and the row 필요 with a badge for each dependency; and the note
/// settingsSectionNote under the box ([plugin page](../../../docs/spec/settings.md#plugin-page)).
fn catalog_column(draw: &Draw, look: &SettingsPane, page: CatalogPage) -> impl IntoElement {
    let label = match draw.model.settings.back.as_str() {
        "browse" => "찾아보기",
        _ => "설치된 플러그인",
    };
    let head = PageHead::plugin(
        BackLink {
            label: label.into(),
            icon: "icons/settings-left.svg".into(),
            press: draw.press("core.settings-tab.back", json!({})),
        },
        page.title.clone(),
        page.about.clone(),
    );
    let busy = plugin_state::running(draw.model.plugin_operation.as_ref());
    let mut card = PluginRow::preview(
        page.id.clone(),
        page.title.clone(),
        mark(&page.id, &page.title, &HomeLook::declared(&draw.look)),
    );
    for (label, named) in &page.badges {
        card = card.badge(
            Badge::new(label.clone(), tone(named), draw.look)
                .named(draw.binder, "core.settings-tab.badge"),
        );
    }
    let card = card
        .meta(page.meta.clone())
        .install_with(
            page.install.clone(),
            draw.press("core.plugins.install", json!({"plugin": page.id})),
        )
        .busy(busy);
    let mut rows: Vec<(bool, gpui_kit::AnyElement)> = vec![(
        false,
        plugin_row(draw.binder, &draw.look, card).into_any_element(),
    )];
    let value = |text: String| Caption::new(text, draw.look);
    for (label, shown) in page.info.iter().take(4) {
        rows.push((
            false,
            settings_row(look, label, "", value(shown.clone()), Vec::<Caption>::new())
                .into_any_element(),
        ));
    }
    // The row 필요 is one wrapping line of the names with their badges, the .pl-v of the design, not a column.
    let needs: Vec<gpui_kit::AnyElement> = match &page.needs {
        Some(needs) => needs
            .iter()
            .map(|(name, badge)| {
                let named = match badge.as_str() {
                    "있음" => Tone::Ok,
                    _ => Tone::Warn,
                };
                plugin_need(
                    look,
                    name.clone().into(),
                    Some(
                        Badge::new(badge.clone(), named, draw.look)
                            .named(draw.binder, "core.settings-tab.badge")
                            .into_any_element(),
                    ),
                )
            })
            .collect(),
        None => vec![plugin_need(look, "없음".into(), None)],
    };
    rows.push((
        false,
        settings_row(
            look,
            "필요",
            "",
            plugin_needs(look, needs),
            Vec::<Caption>::new(),
        )
        .into_any_element(),
    ));
    for (label, shown) in page.info.iter().skip(4) {
        rows.push((
            false,
            settings_row(look, label, "", value(shown.clone()), Vec::<Caption>::new())
                .into_any_element(),
        ));
    }
    let body = section(
        draw.binder,
        look,
        "",
        "",
        rows,
        [SettingsSectionNote::new(page.note.clone(), look.parts)],
        true,
    );
    main_column(
        page_head(draw.binder, look, head),
        pane(
            draw.binder,
            look,
            &draw.fields.settings_scroll,
            format!("plugin/{}/preview", page.id),
            page_column(vec![body.into_any_element()]),
        ),
        foot(
            look,
            "icons/badge-ok.svg",
            "바꾼 값은 바로 저장된다",
            None::<Caption>,
        ),
    )
}
