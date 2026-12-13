//! The settings tab of a window ([pages](../../../docs/spec/settings.md#pages)): the menu of the declared pages with its find field,
//! and beside it the page head with the scope control, the pane with the sections of the shown page and the foot. The pages, the
//! sections and the items come from `settingsPages` and `settingsMenu` of `workbench.json`, and each item shows and writes the value
//! of its setting in the scope that the tab shows.

use std::rc::Rc;

use gpui_kit::{IntoElement, SharedString};
use serde_json::{Value, json};

use crate::{
    accounts::{CLAUDE_ALIASES, ID_MAX, is_account_id},
    binder::Press,
    components::Palette,
    components_controls::{
        Badge, Button, Caption, Choice, ControlsButton, ControlsFolder, ControlsPath,
        ControlsSegmented, ControlsSelect, ControlsToggle, Number, Search, SelectOption, Slider,
        FieldState, Text, Tone, Variant, choosing,
    },
    components_home::{HomeLook, mark},
    components_settings::{
        Account, BackLink, BrowseHead, KeyPair, Line, MenuGroup, MenuItem, ModelRow, NewAccount,
        OrderItem, Provided,
        PageHead, PluginRow, PluginTool, PreviewCard, PreviewLook, PreviewTone, ScopeMark, SetCard,
        SetEditor, SettingsBrowseColumn, SettingsPane, SettingsPluginActions, SettingsPluginNeed,
        SettingsPluginNeedName, SettingsPluginNeeds, SettingsPluginRemoval, SettingsSectionNote,
        SetupHandlers, ThemeSwatch, account_list, account_new, browse_card, browse_head,
        browse_more, contribution_line, field_error, find_card, foot, key_line, list_section,
        look_preview, main_column, menu, order_row, page_column, page_head, pane, plugin_list,
        plugin_row, plugin_tool, result_row, scope_mark, secret_control, section, set_editor,
        set_list, settings_row, settings_tab as tab, setup_status_rows, side_list, theme_swatches,
        toast, value_chips, warn_row, wide_row,
    },
    components_setup::setup_status,
    contributions,
    declarations::declarations,
    platform::MAC_KEYS,
    plugin_state,
    plugins::LoadedPlugin,
    settings_catalog::{CatalogPage, category_labels, sidecar_text},
    settings_controls::{Command, Control},
    settings_pages,
    settings_plugins::is_address,
    settings_search::SearchResults,
    settings_tab_state::BROWSE_PAGE,
    shell::{Confirm, Draw, InstalledPlugin, Model},
    shortcuts::{key_text, shortcut_hint, shortcut_row},
};

/// settings_tab draws the settings tab with the page of the model in its pane.
pub fn settings_tab(draw: &Draw) -> impl IntoElement {
    let model = draw.model;
    let look = SettingsPane::declared(&draw.applied.theme, &draw.applied.scheme, draw.look.size)
        // default: draw_error reports the refused theme once, and the pane draws the default look.
        .unwrap_or_else(|error| {
            crate::components::draw_error(format!("the settings pane: {error}"));
            let fallback = crate::shell::default_look();
            // invariant: the built-in default theme, whose pane a test draws.
            SettingsPane::declared(&fallback.theme, &fallback.scheme, draw.look.size)
                .expect("the default settings pane")
        });
    let groups = menu_groups(model);
    let find = Search::new(
        draw.binder,
        FIND,
        draw.fields.settings_find.state(),
        draw.look,
    )
    // The menu search shows its placeholder and the key of core.settings-tab.find.focus as its hint, as the other hosts do
    // ([menu](../../../docs/spec/settings.md#menu)).
    .placeholder("설정 찾기")
    .hint(shortcut_hint("core.settings-tab.find.focus"))
    .on_query(draw.input("core.settings-tab.find", "query"));
    // A search shows its result in place of the page, and clearing the query shows the page again
    // ([search](../../../docs/spec/settings.md#search)).
    if let Some(results) = model.search_results() {
        let column = search_column(draw, &look, results);
        return tab(
            &look,
            menu(
                draw.binder,
                &look,
                draw.look,
                &|command| draw.press(&command.name, command.params.clone()),
                find,
                groups,
            ),
            column,
        )
        .into_any_element();
    }
    // The page of a catalog plugin that is not installed is the page before installation
    // ([plugin page](../../../docs/spec/settings.md#plugin-page)).
    // default: a plugin state that does not read shows no page before installation; its error shows in the page head.
    if let Some(page) = model
        .settings
        .plugin
        .as_deref()
        // default: a plugin state that does not read shows no page before installation; its error shows in the head.
        .and_then(|plugin| model.catalog_page(plugin).ok().flatten())
    {
        let column = catalog_column(draw, &look, page);
        return tab(
            &look,
            menu(
                draw.binder,
                &look,
                draw.look,
                &|command| draw.press(&command.name, command.params.clone()),
                find,
                groups,
            ),
            column,
        )
        .into_any_element();
    }
    let shown = shown_page(model);
    // A plugin page shows the group Accounts of a plugin that declares accounts below the heading and above its settings, with the
    // commands of the account list of the agents page ([accounts](../../../docs/spec/plugins.md#accounts)).
    let accounts = match &model.settings.plugin {
        Some(plugin) if model.account_plugins().contains(plugin) => Some(
            section(
                draw.binder,
                &look,
                "accounts",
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
                Line::own(contribution_line(
                    draw.binder,
                    &draw.look,
                    contributions::line(item),
                )),
            )
        })
        .chain(
            shown
                .plugin
                .iter()
                .flat_map(|(plugin, _)| plugin_info(draw, &look, &plugin.id)),
        )
        .chain(shown.plugin.as_ref().map(|(plugin, _)| {
            (
                false,
                Line::row(settings_row(
                    &look,
                    "제거",
                    "설정 값은 남겨 두고, 다시 설치하면 이어서 쓴다.",
                    plugin_removal(draw, &look, &plugin.id),
                    Vec::<Caption>::new(),
                )),
            )
        }))
        .collect();
    let lines = (!lines.is_empty()).then(|| {
        section(
            draw.binder,
            &look,
            "contributions",
            "",
            "",
            lines,
            None::<Caption>,
        )
        .into_any_element()
    });
    let mut body: Vec<_> =
        lines
            .into_iter()
            .chain(accounts)
            .chain(shown.sections.iter().map(|declared| {
                page_section(draw, &look, declared, &shown.prefix).into_any_element()
            }))
            .collect();
    // A plugin page shows the group Settings with its line only when the plugin declares no settings page
    // ([plugin page](../../../docs/spec/settings.md#plugin-page)).
    if shown.plugin.is_some() && shown.sections.is_empty() {
        body.push(
            section(
                draw.binder,
                &look,
                "settings",
                "설정",
                "플러그인이 선언한 설정.",
                [(
                    false,
                    Line::own(Caption::new("이 플러그인에는 설정이 없다.", draw.look)),
                )],
                None::<Caption>,
            )
            .into_any_element(),
        );
    }
    // The group Sections of a plugin page shows the sections that the loaded plugin declares as read-only chips, and is not drawn
    // for a plugin without sections or that is not loaded ([plugin page](../../../docs/spec/settings.md#plugin-page)).
    if let Some((plugin, _)) = &shown.plugin
        && let Some(loaded) = model
            .plugins
            .iter()
            .find(|loaded| loaded.id == plugin.id && !loaded.sections.is_empty())
    {
        let chips = loaded
            .sections
            .iter()
            .map(|section| (format!("section:{}", section.id), section.name.clone()));
        body.push(
            section(
                draw.binder,
                &look,
                "plugin-sections",
                "섹션",
                "이 플러그인이 사이드바에 제공하는 섹션.",
                [(false, Line::own(value_chips(draw.binder, draw.look, chips)))],
                None::<Caption>,
            )
            .into_any_element(),
        );
    }
    // A plugin page ends with the group Window sidebars and, for a plugin with a surface, the group Card sidebar
    // ([plugin page](../../../docs/spec/settings.md#plugin-page)).
    if let Some((plugin, _)) = &shown.plugin {
        body.extend(
            plugin_side_groups(draw, &look, plugin)
                .into_iter()
                .map(IntoElement::into_any_element),
        );
    }
    let mut head = head_scope(draw, &shown, page_head_of(draw, &shown));
    if let (Some(project), "project") = (model.settings_project(), model.settings_scope()) {
        head = head.folder(project.root.clone());
    }
    let column = main_column(
        &look,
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
            body,
        ),
        foot(&look, "바꾼 값은 바로 저장된다", undo_toast(draw, &look)),
    );
    tab(
        &look,
        menu(
            draw.binder,
            &look,
            draw.look,
            &|command| draw.press(&command.name, command.params.clone()),
            find,
            groups,
        ),
        column,
    )
    .into_any_element()
}

/// undo_toast returns the undo toast of the last change that the tab made, with the ghost sm button (label of core.settings-tab.undo), the element
/// core.settings-tab.undo, which runs `core.settings-tab.undo`, or None while the tab shows no toast
/// ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)).
fn undo_toast(draw: &Draw, look: &SettingsPane) -> Option<impl IntoElement> {
    let undo = draw.model.settings.undo.as_ref()?;
    let button = Button::new(draw.binder, "core.settings-tab.undo", "되돌리기", draw.look)
        .variant(Variant::Ghost)
        .small()
        .on_press(draw.press("core.settings-tab.undo", json!({})));
    Some(toast(draw.binder, look, undo.text.clone(), button))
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
                    count: None,
                    disabled: false,
                },
                Choice {
                    value: "project".into(),
                    text: format!("{} · {count}", project.title).into(),
                    icon: None,
                    count: None,
                    disabled: false,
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
            // A value that the control does not offer runs nothing.
            return crate::components::draw_error(format!("the control offers no value {value}"));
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

/// account_field_names returns the name of each field of the accounts of custom providers that the shown pages draw, whose state the
/// window keeps: the key field of each such account, the key field of the row New account of each plugin, and the alias and model
/// fields of each row of a model mapping (Fields::account_fields).
pub fn account_field_names(model: &Model) -> Vec<String> {
    let mut names = Vec::new();
    for plugin in model.shown_account_plugins() {
        names.push(format!("new-key:{plugin}"));
        let Ok(rows) = model.account_rows(&plugin) else {
            continue;
        };
        for row in rows.iter().filter(|row| !row["provider"].is_null()) {
            let id = text(&row["id"]);
            names.push(format!("key:{plugin}/{id}"));
            for line in 1..=row["models"].as_array().map_or(0, Vec::len) {
                names.push(format!("alias:{plugin}/{id}:{line}"));
                names.push(format!("model:{plugin}/{id}:{line}"));
            }
        }
    }
    names
}

/// search_commands returns the command of each Search item of the shown plugin page, which keys its field.
pub fn search_commands(model: &Model) -> Vec<String> {
    let shown = shown_page(model);
    if shown.plugin.is_none() {
        return Vec::new();
    }
    shown
        .sections
        .iter()
        // default: a section without items holds none.
        .flat_map(|section| section["items"].as_array().cloned().unwrap_or_default())
        .filter(|item| item["component"] == "Search")
        .filter_map(|item| item["command"].as_str().map(str::to_string))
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
        // The description of Browse names the count of the catalog ([browse](../../../docs/spec/settings.md#browse)).
        let catalog = draw.model.plugin_rows().len().to_string();
        return PageHead::page(
            text(&shown.page["title"]),
            text(&shown.page["description"]).replace("<N>", &catalog),
        );
    };
    let label = match draw.model.settings.back.as_str() {
        "browse" => "찾아보기",
        _ => "설치된 플러그인",
    };
    PageHead::plugin(
        BackLink {
            label: label.into(),
            press: draw.press("core.settings-tab.back", json!({})),
        },
        plugin.name.clone(),
        // default: a plugin without a description has an empty description.
        description.clone().unwrap_or_default(),
    )
}

/// menu_groups returns the groups of the menu of model: the declared groups of `settingsMenu` with an item for each of their pages,
/// then the group Plugins with settings with an item for each installed plugin ([menu](../../../docs/spec/settings.md#menu)).
pub fn menu_groups(model: &Model) -> Vec<MenuGroup> {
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
                        .map(|id| menu_item(model, &declared_page(text(id))))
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
                .map(|plugin| plugin_item(model, plugin))
                .collect(),
        });
    }
    groups
}

/// menu_controls returns the controls of the menu of model in document order: its find field, then the controls of each item of
/// each group ([status](../../../docs/spec/settings.md#status)).
pub fn menu_controls(model: &Model) -> Vec<Control> {
    std::iter::once(Control::new(FIND, ""))
        .chain(
            menu_groups(model)
                .iter()
                .flat_map(|group| group.items.iter().flat_map(MenuItem::controls)),
        )
        .collect()
}

/// FIND is the element name of the find field of the menu.
const FIND: &str = "core.settings-tab.find";

/// plugin_item returns the item of the menu group Plugins with settings of plugin: the element core.settings-tab.plugin-item with the
/// chevron and the plugin name, which runs `core.settings-tab.plugin` with the plugin, ending in the dot of an enabled plugin or the
/// badge Off of a disabled one ([menu](../../../docs/spec/settings.md#menu)).
fn plugin_item(model: &Model, plugin: InstalledPlugin) -> MenuItem {
    let item = MenuItem::new(
        "core.settings-tab.plugin-item",
        format!("plugin:{}", plugin.id),
        plugin.name,
        "chevron",
        Command::new("core.settings-tab.plugin", json!({"plugin": plugin.id})),
    )
    .selected(model.settings.plugin.as_deref() == Some(plugin.id.as_str()) && !searching(model));
    match plugin.enabled {
        true => item.dot(),
        false => item.badge("꺼짐"),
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
        None => crate::components::fell_back(
            format!("workbench.json declares no settings page {id}"),
            Value::Null,
        ),
    }
}

/// text returns value as text, empty when it is none.
fn text(value: &Value) -> &str {
    // default: a member that a declaration leaves out is the empty text.
    value.as_str().unwrap_or_default()
}

/// menu_item returns the item of the menu that shows page, with its badge: the setup parts that are not ok on agents, the plugins
/// with a problem, else those with an update, else the plugin folders on installed, and the catalog count on browse
/// ([menu](../../../docs/spec/settings.md#menu)).
fn menu_item(model: &Model, page: &Value) -> MenuItem {
    let id = text(&page["id"]).to_string();
    let item = MenuItem::new(
        "core.settings-tab.nav",
        id.clone(),
        text(&page["label"]).to_string(),
        text(&page["icon"]).to_string(),
        Command::new("core.settings-tab.nav", json!({"page": id})),
    )
    .selected(model.settings.page == id && !searching(model));
    match id.as_str() {
        "agents" => match model.setup.warnings() {
            0 => item,
            count => item.toned_badge(count.to_string(), Tone::Warn, format!("{count}개가 다름")),
        },
        "installed" => {
            let [_, _, _, updates, problems] = model.installed_rows().counts;
            match (problems, updates, &model.plugin_state) {
                (1.., _, _) => {
                    item.toned_badge(problems.to_string(), Tone::Warn, format!("문제 {problems}"))
                }
                (_, 1.., _) => {
                    item.toned_badge(updates.to_string(), Tone::Acc, format!("업데이트 {updates}"))
                }
                (_, _, Some(Ok(read))) => item.count(read.folders.to_string()),
                // default: before the plugin state is read, and when the read failed, no folder count is known.
                _ => item,
            }
        }
        "browse" => item.count(model.plugin_rows().len().to_string()),
        // default: a page without a declared badge ends with its label.
        _ => item,
    }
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
) -> impl IntoElement {
    // A section of an Order is the side list of a sidebar group in the box of the section, with the line under the box
    // ([order rows](../../../docs/spec/settings.md#order-rows)).
    if let Some(item) = declared["items"]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["component"] == "Order"))
    {
        let plugin = prefix.strip_suffix('.').map(str::to_string);
        let list = SideList::declared(item, prefix, plugin);
        return order_section(
            draw,
            look,
            text(&declared["label"]),
            text(&declared["description"]),
            &list,
        )
        .into_any_element();
    }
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
        // default: draw_error reports the refused look once, and the preview draws the default look.
        .unwrap_or_else(|error| {
            crate::components::draw_error(format!("the look preview: {error}"));
            let d = crate::shell::default_look();
            // invariant: the built-in default look, whose preview a test draws.
            PreviewLook::declared(&d.theme, &d.scheme, d.radius, d.gap, &d.font, d.size)
                .expect("the default look preview")
        });
        return section(
            draw.binder,
            look,
            text(&declared["id"]),
            "",
            "",
            Vec::<(bool, Line)>::new(),
            Some(look_preview(
                &preview,
                text(&declared["label"]).to_string(),
                preview_cards(),
            )),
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
            text(&declared["id"]),
            text(&declared["label"]),
            text(&declared["description"]),
            Vec::<(bool, Line)>::new(),
            Some(sets(draw)),
        )
        .into_any_element();
    }
    // A section of BrowseHead and BrowseRow is the head of the catalog, its rows and the button of the next rows, which stand on the
    // page without the box of a group ([browse](../../../docs/spec/settings.md#browse)).
    let component = |name: &str| {
        declared["items"]
            .as_array()
            .and_then(|items| items.iter().find(|item| item["component"] == name))
    };
    if let (Some(head), Some(list)) = (component("BrowseHead"), component("BrowseRow")) {
        return section(
            draw.binder,
            look,
            text(&declared["id"]),
            text(&declared["label"]),
            text(&declared["description"]),
            Vec::<(bool, Line)>::new(),
            Some(browse_page(draw, head, list)),
        )
        .into_any_element();
    }
    // A section of PluginHead and InstalledList is the tool row of Installed, the rows that its filter and search keep and the card
    // that opens Browse ([installed](../../../docs/spec/settings.md#installed)).
    if let (Some(head), Some(list)) = (component("PluginHead"), component("InstalledList")) {
        return section(
            draw.binder,
            look,
            text(&declared["id"]),
            text(&declared["label"]),
            text(&declared["description"]),
            Vec::<(bool, Line)>::new(),
            Some(installed_page(draw, head, list)),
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
                    }
                    // The SetupStatus of the agents page draws the setup parts that the window read last
                    // ([agents](../../../docs/spec/settings.md#agents)).
                    "SetupStatus" => setup_rows(draw, look, item)
                        .into_iter()
                        .map(|row| (false, Line::row(row)))
                        .collect(),
                    // The row of an item that depends on a switch is a sub row, drawn with the sub pane.
                    _ => item_row(
                        draw,
                        &look.sub(item.get("dependsOn").is_some()),
                        item,
                        prefix,
                    )
                    .map(|row| (item.get("dependsOn").is_some(), Line::row(row)))
                    .into_iter()
                    .collect(),
                })
                .collect()
        })
        // default: a section without items draws no row.
        .unwrap_or_default();
    // A violated rule with a fix shows the range-fix button after the box, which writes the value cut to the range in the
    // common scope; its line is an error of the tab ([layout values](../../../docs/spec/settings.md#layout-values)).
    let fix = draw
        .model
        .rule_failure(declared, prefix)
        .and_then(|failure| failure.fix)
        .map(|(key, value)| {
            Button::new(
                draw.binder,
                "core.settings-tab.fix",
                "범위 안으로 맞추기",
                draw.look,
            )
            .key(key.clone())
            .variant(Variant::Secondary)
            .small()
            .on_press(draw.press(
                "core.settings.change",
                json!({"key": key, "value": value, "scope": "common"}),
            ))
        });
    section(
        draw.binder,
        look,
        text(&declared["id"]),
        text(&declared["label"]),
        text(&declared["description"]),
        rows,
        fix,
    )
    .into_any_element()
}

/// declared_command returns the command at position of the `commands` of item, the declaration of a special component, which declares
/// it by position ([special components](../../../docs/spec/settings.md#special-components)).
fn declared_command(item: &Value, position: usize) -> &str {
    match item["commands"][position].as_str() {
        Some(command) => command,
        None => crate::components::fell_back(
            format!(
                "the {} item has no command {}",
                text(&item["component"]),
                position + 1
            ),
            "",
        ),
    }
}

/// browse_page draws Browse from its items BrowseHead, whose one command is the browse, and BrowseRow, whose three commands are the
/// install, the plugin page and the next rows: the head with the search core.settings-tab.browse-search, the sort, the chips of the
/// categories with their counts, the segment of the maker, the switch and the count line; the rows that show, each with its name
/// button core.settings-tab.browse-row, the official badge (choice key official) of the maker soksak, the badges of its missing required plugins, its
/// description, its meta line and the install of a plugin that is not installed or the badge of its install state; the line of no
/// match; and the button of the next rows while more rows match ([browse](../../../docs/spec/settings.md#browse)).
fn browse_page(draw: &Draw, head: &Value, list: &Value) -> impl IntoElement {
    let model = draw.model;
    let browse = &model.settings.browse;
    let command = declared_command(head, 0);
    if command != "core.settings-tab.browse" {
        crate::components::draw_error(format!(
            "the BrowseHead item declares the command {command} in place of core.settings-tab.browse"
        ));
    }
    let (install, open, more) = (
        declared_command(list, 0),
        declared_command(list, 1),
        declared_command(list, 2),
    );
    let rows = model.browse_rows();
    let presses = |member: &str, values: Vec<String>| -> Vec<(String, Press)> {
        values
            .into_iter()
            .map(|value| {
                let press = draw.press(command, json!({ member: value }));
                (value, press)
            })
            .collect()
    };
    let categories: Vec<String> = rows.counts.iter().map(|(name, _)| name.clone()).collect();
    let hide = browse.hide_installed;
    let hide_press = draw.press(command, json!({"hideInstalled": !hide}));
    let search = Search::new(
        draw.binder,
        "core.settings-tab.browse-search",
        draw.fields.browse_query.state(),
        draw.look,
    )
    .key("browse-search")
    .on_query(draw.input("core.settings-tab.browse", "query"));
    let head = BrowseHead {
        sort: browse.sort.clone().into(),
        on_sort: choose(presses(
            "sort",
            ["installs", "updated", "name"].map(str::to_string).to_vec(),
        )),
        categories: rows
            .counts
            .iter()
            .map(|(name, count)| Choice {
                value: name.clone().into(),
                text: match name.as_str() {
                    "all" => "전체".into(),
                    name => declarations().category_label(name).to_string().into(),
                },
                icon: None,
                count: Some(*count),
                // A category without a plugin is disabled, except All (docs/spec/settings.md#browse).
                disabled: name != "all" && *count == 0,
            })
            .collect(),
        category: browse.category.clone().into(),
        on_category: choose(presses("category", categories)),
        maker: browse.maker.clone().into(),
        on_maker: choose(presses(
            "maker",
            ["all", "official", "community"]
                .map(str::to_string)
                .to_vec(),
        )),
        hide,
        on_hide: Rc::new(
            move |_: bool, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                hide_press(window, cx)
            },
        ),
        total: rows.total,
        matched: rows.filtered.then_some(rows.matched.len()),
    };
    // default: a plugin state that did not read names no running core.
    let core = model
        .plugins_status()
        // silent: a plugin status that did not read names no running core, as the default below states.
        .ok()
        .and_then(|status| status["core"].as_str().map(str::to_string))
        // default: a plugin state that did not read names no running core.
        .unwrap_or_default();
    let today = model.now().date();
    let busy = plugin_state::running(model.plugin_operation.as_ref());
    let shown: Vec<&Value> = rows.matched.iter().take(browse.limit).collect();
    let plugins: Vec<PluginRow> = shown
        .iter()
        .map(|row| {
            let row = settings_pages::catalog_row(row, browse.category == "all", today, &core);
            let mut plugin = PluginRow::catalog(
                row.id.clone(),
                row.title.clone(),
                mark(&row.id, &row.title, &HomeLook::declared(&draw.look)),
                draw.press(open, json!({"plugin": row.id})),
            );
            let badge = |label: &str, named: &str| {
                Badge::new(label.to_string(), tone(named), draw.look)
                    .named(draw.binder, "core.settings-tab.badge")
            };
            for (label, named) in &row.badges {
                plugin = plugin.badge(badge(label, named));
            }
            if !row.about.is_empty() {
                plugin = plugin.about(row.about.clone());
            }
            plugin = plugin.meta(row.meta.clone());
            match row.action.1.as_str() {
                "primary" => plugin.install_plugin(draw.press(install, json!({"plugin": row.id}))),
                named => plugin.state(badge(&row.action.0, named)),
            }
            .busy(busy)
        })
        .collect();
    let next = rows
        .matched
        .len()
        .saturating_sub(shown.len())
        .min(BROWSE_PAGE);
    let column = SettingsBrowseColumn::new(draw.look.unframed())
        .part(browse_head(draw.binder, &draw.look, search, head))
        .part(plugin_list(draw.binder, &draw.look, Vec::new(), plugins));
    match next > 0 {
        true => column.part(browse_more(
            draw.binder,
            &draw.look,
            next,
            draw.press(more, json!({"more": true})),
        )),
        false => column,
    }
}

/// installed_page draws Installed from its items PluginHead, whose commands are by position the search, the filter and the update of
/// all, and InstalledList, whose sixth command opens Browse: the tool row with the search core.settings-tab.search, the filter with
/// the count of each choice and the update-all button (its label is core.settings-tab.plugins.update-all) while rows have an update; the rows that the filter and the search keep, as
/// installed_row draws them, or the line of no match; and the card that opens Browse with the count of the catalog and of the catalog
/// plugins that are not installed ([installed](../../../docs/spec/settings.md#installed)).
fn installed_page(draw: &Draw, head: &Value, list: &Value) -> impl IntoElement {
    let model = draw.model;
    if declared_command(head, 0) != "core.settings-tab.search" {
        crate::components::draw_error(
            "the PluginHead item declares no search core.settings-tab.search first".to_string(),
        );
    }
    let (filter, update_all, browse) = (
        declared_command(head, 1),
        declared_command(head, 2),
        declared_command(list, 5),
    );
    let rows = model.installed_rows();
    let busy = plugin_state::running(model.plugin_operation.as_ref());
    let search = Search::new(
        draw.binder,
        "core.settings-tab.search",
        draw.fields.plugin_query.state(),
        draw.look,
    )
    .key("query")
    .on_query(draw.input("core.settings-tab.search", "query"));
    let presses: Vec<(&str, Press)> = ["all", "active", "disabled", "updates", "problems"]
        .into_iter()
        .map(|choice| (choice, draw.press(filter, json!({"filter": choice}))))
        .collect();
    let mut tool = PluginTool::new(
        search,
        model.settings.filter.clone(),
        rows.counts,
        choose(presses),
    )
    .busy(busy);
    if !rows.updates.is_empty() {
        tool = tool.update_all(rows.updates.len(), draw.press(update_all, json!({})));
    }
    let plugins: Vec<PluginRow> = rows
        .shown
        .iter()
        .map(|row| {
            let update = rows
                .updates
                .iter()
                .find(|update| update["id"] == row["id"])
                .and_then(|update| update["latest"].as_str());
            installed_row(draw, row, update)
        })
        .collect();
    let catalog = model.plugin_rows();
    let available = catalog
        .iter()
        .filter(|row| row["state"] == "available")
        .count();
    let head_rows = app_rows(draw, declared_command(head, 3), declared_command(head, 4))
        .into_iter()
        .chain(outdated_rows(draw, declared_command(head, 5)))
        .collect();
    page_column([
        plugin_tool(draw.binder, &draw.look, tool).into_any_element(),
        plugin_list(draw.binder, &draw.look, head_rows, plugins).into_any_element(),
        browse_card(
            draw.binder,
            &draw.look,
            catalog.len(),
            available,
            draw.press(browse, json!({"page": "browse"})),
        )
        .into_any_element(),
    ])
}

/// app_rows returns the core update row of Installed while the registry index lists a newer core release: the name core, the badge
/// the update badge (the update label followed by the available version), the meta line `core · v<running>`, the link to the release page that runs release while the release has a
/// page, the button Update that runs update, disabled while the update stages or applies, the line of the running update, and the
/// notice of each installed plugin that the release does not fit ([installed](../../../docs/spec/settings.md#installed)).
fn app_rows(draw: &Draw, release: &str, update: &str) -> Option<PluginRow> {
    let status = draw.model.app.status();
    let available = &status["available"];
    if available.is_null() {
        return None;
    }
    let version = text(&available["version"]).to_string();
    let running = matches!(
        status["operation"]["state"].as_str(),
        Some("staging" | "applying")
    );
    let mut row = PluginRow::app(mark("core", "core", &HomeLook::declared(&draw.look)))
        .badge(
            Badge::new(format!("업데이트 {version}"), Tone::Acc, draw.look)
                .named(draw.binder, "core.settings-tab.badge"),
        )
        .meta(format!("core · v{}", text(&status["version"])));
    if running {
        row = row.operation(format!("{version} 업데이트 진행 중"));
    }
    if !available["release"].is_null() {
        row = row.release(draw.press(release, json!({})));
    }
    row = row.app_update(draw.press(update, json!({})));
    for item in status["incompatible"].as_array().into_iter().flatten() {
        let fit = match item["compatible"].as_str() {
            Some(compatible) => format!("최신 버전 {compatible}"),
            None => "버전 없음".to_string(),
        };
        row = row.notice(format!(
            "{} {} ({}): {version}에 맞는 {fit}",
            text(&item["id"]),
            text(&item["installed"]),
            text(&item["range"])
        ));
    }
    let busy = plugin_state::running(draw.model.plugin_operation.as_ref());
    Some(row.busy(busy || running))
}

/// outdated_rows returns the row of each outdated sidecar of the plugin state, in its order: the sidecar id as its name, the badge
/// the update badge with the installed version, or the not-declared update label for a sidecar that is no longer declared, the meta line of the sidecar kind (`<kind> · <id> · v<running>`)
/// or the previous-version label (the fallback of the running version) for a running side that the service did not report, and the button that ends its sessions and applies or ends it,
/// which runs replace with the sidecar ([installed](../../../docs/spec/settings.md#installed)).
fn outdated_rows(draw: &Draw, replace: &str) -> Vec<PluginRow> {
    let status = match draw.model.plugins_status() {
        Ok(status) => status,
        // silent: the status core.plugins carries the failed read of the plugin state, which the page head shows.
        Err(_) => return Vec::new(),
    };
    let busy = plugin_state::running(draw.model.plugin_operation.as_ref());
    status["outdated"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| {
            let sidecar = text(&item["sidecar"]).to_string();
            let installed = item["installed"].as_str();
            let running = match item["running"].as_str() {
                Some(running) => format!("v{running}"),
                None => "이전 버전".to_string(),
            };
            let label = format!(
                "세션 {}개를 끝내고 {}",
                value_text(&item["sessions"]),
                if installed.is_some() {
                    "적용"
                } else {
                    "종료"
                }
            );
            PluginRow::outdated(
                sidecar.clone(),
                mark(&sidecar, &sidecar, &HomeLook::declared(&draw.look)),
            )
            .badge(
                Badge::new(
                    // default: a sidecar with no declared version shows that none is declared.
                    format!("업데이트 {}", installed.unwrap_or("선언 없음")),
                    Tone::Acc,
                    draw.look,
                )
                .named(draw.binder, "core.settings-tab.badge"),
            )
            .meta(format!("사이드카 · {sidecar} · {running}"))
            .replace(label, draw.press(replace, json!({"sidecar": sidecar})))
            .busy(busy)
        })
        .collect()
}

/// HELD_ACTIONS are the commands and the labels of the actions that a held operation runs again with `end`
/// ([installed](../../../docs/spec/settings.md#installed)).
const HELD_ACTIONS: [(&str, &str, &str); 3] = [
    ("install", "core.plugins.install", "설치"),
    ("update", "core.plugins.update", "업데이트"),
    ("enable", "core.plugins.enable", "사용"),
];

/// held_action returns the label and the press of the action of the operation of plugin that the host holds: `<session-count label (the format built by held_action)>
/// <action>`, where `<n>` is the sum of the sessions of its sidecars, which runs the command of the held action with `{plugin, end:
/// true}`; None without a held operation or while a count of sessions is unknown
/// ([installed](../../../docs/spec/settings.md#installed)).
fn held_action(draw: &Draw, plugin: &str) -> Option<(String, Press)> {
    // silent: no held operation or an unknown count gives None, as the function documents.
    let status = draw.model.plugins_status().ok()?;
    let held = status["held"]
        .as_array()?
        .iter()
        .find(|entry| entry["plugin"] == plugin)?
        .clone();
    let sessions: Option<Vec<u64>> = held["sidecars"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|sidecar| sidecar["sessions"].as_u64())
        .collect();
    let sessions: u64 = sessions?.iter().sum();
    let action = text(&held["action"]);
    let Some((_, command, label)) = HELD_ACTIONS.iter().find(|(name, _, _)| *name == action) else {
        // An action that the host holds and this build does not know shows no held row.
        return crate::components::fell_back(
            format!("plugin {plugin} holds an unknown action {action}"),
            None,
        );
    };
    Some((
        format!("세션 {sessions}개를 끝내고 {label}"),
        draw.press(command, json!({"plugin": plugin, "end": true})),
    ))
}

/// setup_rows draws the SetupStatus item of the agents page: the summary row and the row of each setup part of the last read, whose
/// buttons run the three `commands` of item by position, check, install and change; parts of a form that the component does not
/// know show their error line in place of the rows ([agents](../../../docs/spec/settings.md#agents)).
fn setup_rows(draw: &Draw, look: &SettingsPane, item: &Value) -> Vec<impl IntoElement> {
    let command = |position: usize| match item["commands"][position].as_str() {
        Some(command) => command,
        None => crate::components::fell_back(
            format!("the SetupStatus item has no command {}", position + 1),
            "",
        ),
    };
    let state = match draw
        .model
        .setup
        .shown_parts()
        .and_then(|parts| setup_status(&parts))
    {
        Ok(state) => state,
        Err(error) => {
            return vec![field_error(draw.binder, &draw.look, "setup", error).into_any_element()];
        }
    };
    // The kinds that a button installs are the kinds of Install all and of the row of each part, so each has its press.
    let mut lists: Vec<Vec<String>> = vec![state.install_kinds.clone()];
    for row in &state.rows {
        if let Some(crate::components_setup::SetupAction::Install { parts, .. }) = &row.action {
            lists.push(parts.clone());
        }
    }
    let installs: Vec<(Vec<String>, Press)> = lists
        .into_iter()
        .map(|parts| {
            let press = draw.press(command(1), json!({"parts": parts}));
            (parts, press)
        })
        .collect();
    let changes: Vec<(bool, Press)> = [true, false]
        .into_iter()
        .map(|enabled| {
            let press = draw.press(command(2), json!({"part": "path", "enabled": enabled}));
            (enabled, press)
        })
        .collect();
    let handlers = SetupHandlers {
        check: draw.press(command(0), json!({})),
        install: Rc::new(
            move |parts: Vec<String>, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                if let Some((_, press)) = installs.iter().find(|(kinds, _)| *kinds == parts) {
                    press(window, cx);
                }
            },
        ),
        change: Rc::new(
            move |enabled: bool, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                if let Some((_, press)) = changes.iter().find(|(choice, _)| *choice == enabled) {
                    press(window, cx);
                }
            },
        ),
    };
    setup_status_rows(draw.binder, look, &draw.look, &state, handlers)
}

/// category_choices returns the choices of the select of a setting with category whose value is value, each (value, text): the choice
/// the empty-value prompt choice (the `prompt` label) first while value is null, then the plugins of plugins that serve category by name, in the order of their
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
        let switch = ControlsToggle::new(
            draw.binder,
            "core.settings-tab.debug",
            name.to_string(),
            on,
            draw.look.unframed(),
        )
        .key("debug")
        .on_change(Rc::new(move |_, window, cx| press(window, cx)));
        return Some(
            settings_row(look, name, description, switch, None::<Caption>).into_any_element(),
        );
    }
    // A Search of a plugin page is its own field, the element core.settings-tab.item-search keyed by its command, whose typed text
    // runs the command of the plugin with `{query}`; the menu search field is the core one ([controls](../../../docs/spec/settings.md#controls)).
    if text(&item["component"]) == "Search" && !prefix.is_empty() {
        let command = text(&item["command"]).to_string();
        let field = draw.fields.settings_searches.get(&command)?.state();
        let search = Search::new(
            draw.binder,
            "core.settings-tab.item-search",
            field,
            draw.look,
        )
        .key(command.clone())
        .on_query(draw.query(command));
        return Some(
            settings_row(look, name, description, search, None::<Caption>).into_any_element(),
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
    // A Select of a category lists the loaded plugins of the category, after the empty-value prompt choice (the `prompt` label) while the setting has no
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
    // The empty-value prompt choice (the `prompt` label) of a category select without a value is the empty value.
    let now = match (category, &value) {
        (Some(_), Value::Null) => String::new(),
        _ => value_text(&value),
    };
    let chosen = choices.iter().any(|(choice, _)| *choice == now);
    let control = match text(&item["component"]) {
        "Toggle" => {
            let on = value.as_bool()?;
            let press = change(&json!(!on));
            ControlsToggle::new(
                draw.binder,
                "core.settings-tab.set",
                name.to_string(),
                on,
                draw.look.unframed(),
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
                    count: None,
                    disabled: false,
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
            // The folder control is controlsFolder of the spec: the path controlsPath, then the Browse button, which runs the command.
            let button = ControlsButton::new(
                draw.binder,
                "core.settings-tab.choose-folder",
                "찾아보기",
                key.clone(),
                "",
                None,
                false,
                disabled,
                false,
                "secondary",
                "sm",
                draw.look.unframed(),
            )
            .on_press(draw.press(command, json!({"key": key, "scope": scope})));
            ControlsFolder::new("", draw.look.unframed())
                .part(ControlsPath::new(path, false, draw.look.unframed()))
                .part(button)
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
            // The label of the field is its accessible name (controlsTextBox).
            if let Some(label) = item["label"].as_str() {
                text = text.label(label.to_string());
            }
            // A Text of a maxLength holds that many characters ([controls](../../../docs/spec/settings.md#controls)).
            if let Some(most) = item["maxLength"].as_u64() {
                // default: a maxLength too large for usize has no practical limit.
                text = text.max_length(usize::try_from(most).unwrap_or(usize::MAX));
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
            let set = ControlsButton::new(
                draw.binder,
                "core.settings-tab.secret-set",
                "설정",
                key.clone(),
                "",
                None,
                false,
                off,
                false,
                "primary",
                "sm",
                draw.look.unframed(),
            )
            .on_press(send);
            let clear = ControlsButton::new(
                draw.binder,
                "core.settings-tab.secret-clear",
                "지우기",
                key.clone(),
                "",
                None,
                false,
                off,
                false,
                "secondary",
                "sm",
                draw.look.unframed(),
            )
            .on_press(draw.press(
                "core.settings.secret.clear",
                json!({"plugin": plugin, "key": item_key}),
            ));
            secret_control(masked, state, set, clear).into_any_element()
        }
        "Number" | "Slider" => {
            let (min, max) = (item["min"].as_i64()?, item["max"].as_i64()?);
            // A stored value outside the range draws clamped, and the control records it once, as a read of runtime data.
            let shown = value.as_i64()?;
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
                    (
                        "core.settings-tab.stepper",
                        "core.settings-tab.step",
                        "core.settings-tab.number-value",
                    ),
                    field,
                    (shown, min, max),
                    draw.look,
                )
                .key(key.clone())
                .label(name.to_string())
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
                    (
                        "core.settings-tab.number-box",
                        "core.settings-tab.number-value",
                    ),
                    field,
                    (shown, min, max, item["step"].as_i64()?),
                    unit,
                    draw.look,
                )
                .key(key.clone())
                .label(name.to_string())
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
/// ([search](../../../docs/spec/settings.md#search)), and the card of the matching catalog plugins, whose button runs
/// `core.settings-tab.browse {query}`.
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
                    // An Order is its card as one row of the result, the side list without the line under its box
                    // ([search](../../../docs/spec/settings.md#search)).
                    if row.item["component"] == "Order" {
                        let plugin = prefix.strip_suffix('.').map(str::to_string);
                        let list = SideList::declared(&row.item, &prefix, plugin);
                        let card = side_list(
                            draw.binder,
                            &draw.look,
                            list.order.clone(),
                            text(&row.item["label"]),
                            side_rows(draw, &list),
                        );
                        return Some((
                            false,
                            Line::own(result_row(
                                look,
                                &row.group,
                                order_row(&draw.look, card, None::<Caption>),
                            )),
                        ));
                    }
                    let drawn = item_row(draw, look, &row.item, &prefix)?;
                    Some((false, Line::row(result_row(look, &row.group, drawn))))
                })
                .collect();
            section(
                draw.binder,
                look,
                &group.heading,
                &group.heading,
                "",
                rows,
                None::<Caption>,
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
                "plugins",
                "설치된 플러그인",
                "",
                Vec::<(bool, Line)>::new(),
                Some(plugin_list(draw.binder, &draw.look, Vec::new(), rows)),
            )
            .into_any_element(),
        );
    }
    // The catalog plugins that are not installed and match form the card that names up to four of them and opens Browse on the query
    // ([search](../../../docs/spec/settings.md#search)).
    if !results.catalog.is_empty() {
        let mut names = results
            .catalog
            .iter()
            .take(4)
            .cloned()
            .collect::<Vec<String>>()
            .join(", ");
        if results.catalog.len() > 4 {
            names.push_str(" …");
        }
        body.push(
            find_card(
                draw.binder,
                &draw.look,
                results.catalog.len(),
                names,
                draw.press("core.settings-tab.browse", json!({"query": results.query})),
            )
            .into_any_element(),
        );
    }
    if settings == 0 && plugins == 0 {
        body.push(Caption::new("일치하는 설정이 없다.", draw.look).into_any_element());
    }
    main_column(
        look,
        page_head(draw.binder, look, head),
        pane(
            draw.binder,
            look,
            &draw.fields.settings_scroll,
            format!("find/{}", results.query),
            body,
        ),
        foot(look, "바꾼 값은 바로 저장된다", undo_toast(draw, look)),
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
    let category = draw.model.category_label_of(row);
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
    if let Some((label, press)) = held_action(draw, &id) {
        plugin = plugin.held(label, press);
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
                key: "sets".into(),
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
        None => crate::components::fell_back(
            "the shown setting mode is no text".to_string(),
            "dark".to_string(),
        ),
    };
    let Some(themes) = declarations().setting_choices("theme") else {
        return crate::components::fell_back(
            "workbench.json declares no choices of the setting theme".to_string(),
            None,
        );
    };
    let swatches = themes
        .into_iter()
        .filter_map(|theme| {
            let theme = value_text(&theme);
            let palette = match Palette::declared(&theme, &scheme) {
                Ok(palette) => palette,
                Err(error) => {
                    crate::components::draw_error(format!("the swatch of {theme}: {error}"));
                    return None;
                }
            };
            Some(ThemeSwatch {
                palette,
                on: shown == theme.as_str(),
                press: draw.press(
                    "core.settings.theme",
                    json!({"name": theme, "scope": model.settings_scope()}),
                ),
                name: theme.into(),
            })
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
        None => crate::components::fell_back(
            "workbench.json declares no AccountList on the agents page".to_string(),
            Value::Null,
        ),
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
) -> Vec<(bool, Line)> {
    let model = draw.model;
    let command = |position: usize| match item["commands"][position].as_str() {
        Some(command) => command,
        None => crate::components::fell_back(
            format!("the AccountList item has no command {}", position + 1),
            "",
        ),
    };
    let (add, remove, login, cancel, logout) =
        (command(0), command(1), command(2), command(3), command(4));
    plugins
        .into_iter()
        .filter_map(|plugin| {
            // The plugins are those that declare accounts, so their declaration and their row New account are read.
            let declared = match model.account_plugin(&plugin) {
                Ok(declared) => declared,
                // invariant: account_plugins lists only plugins that declare accounts.
                Err(error) => panic!("the account list of {plugin}: {error}"),
            };
            let (id, kind) = match model.new_account(&plugin) {
                Ok(fields) => fields,
                // invariant: account_plugins lists only plugins that declare accounts, whose row new_account reads.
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
            let label = |kind: &str| declared.label(kind).to_string();
            // A field of an account of a custom provider, which the shell makes before the frame draws it.
            let account_field = |name: String| match draw.fields.account_fields.get(&name) {
                Some(field) => field,
                // invariant: the shell makes each field of account_field_names before the frame draws it.
                None => panic!("the window keeps no account field {name}"),
            };
            // The until and the resets of an account are written in the time zone of the system (docs/spec/plugins.md#accounts).
            // default: jiff answers UTC for a system that names no time zone.
            let zone = jiff::tz::TimeZone::system();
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
                            account = account.until(crate::accounts::instant_text(until, &zone));
                        }
                        if let Some(source) = row["source"].as_str() {
                            account = account.source(source.to_string());
                        }
                        for usage in row["usage"].as_array().into_iter().flatten() {
                            account = account.usage(crate::accounts::usage_line(usage, &zone));
                        }
                        if let Some(error) = row["error"].as_str() {
                            account = account.error(field_error(
                                draw.binder,
                                &draw.look,
                                id.clone(),
                                error.to_string(),
                            ));
                        }
                        if let Some(provider) = declared.provider(&kind) {
                            account = account.provided(provided(
                                draw,
                                (&plugin, &id),
                                provider.interface == "claude",
                                row,
                                &account_field,
                            ));
                        }
                        account
                    })
                    .collect(),
                Err(error) => {
                    return Some((
                        false,
                        Line::row(wide_row(
                            look,
                            name,
                            "",
                            field_error(
                                draw.binder,
                                &draw.look,
                                format!("accounts:{plugin}"),
                                error,
                            ),
                            Vec::<Caption>::new(),
                        )),
                    ));
                }
            };
            // invariant: the shell makes the identifier field of each plugin of account_plugins before the frame draws it.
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
            // The field holds the most characters of an identifier, as the page holds it.
            .max_length(ID_MAX)
            .placeholder("새 계정 식별자")
            .on_change(typed.clone())
            .on_submit(typed);
            // The records of the plugin were read for its rows above, so the check of the typed identifier reads them.
            let error = match model.new_account_error(&plugin) {
                Ok(error) => error,
                // invariant: the records of the plugin read above, or the row returned with their error before this line.
                Err(error) => panic!("the row New account of {plugin}: {error}"),
            };
            // While the select names a custom provider, the row takes its key in a masked field, whose text is the key of the add.
            let key = declared.provider(&kind).map(|_| {
                Text::new(
                    draw.binder,
                    "core.settings-tab.account-new-key",
                    account_field(format!("new-key:{plugin}")).state(),
                    draw.look,
                )
                .key(plugin.clone())
                .masked()
                .label("API 키")
                .into_any_element()
            });
            let typed_key = declared
                .provider(&kind)
                .map(|_| account_field(format!("new-key:{plugin}")).state().clone());
            let form = NewAccount {
                plugin: plugin.clone().into(),
                kinds: declared
                    .kinds
                    .iter()
                    .map(|(value, label)| (value, label))
                    .chain(declared.providers.iter().map(|provider| (&provider.id, &provider.label)))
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
                add: (is_account_id(&id) && error.is_none()).then(|| {
                    let params = json!({"plugin": plugin, "id": id, "kind": kind});
                    match typed_key {
                        // The add takes the typed key, once, and empties the field; an empty field adds the account without a key.
                        Some(state) => {
                            let (shell, command) = (draw.shell.clone(), add.to_string());
                            Rc::new(move |window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                                let typed = state.read(cx).value();
                                state.update(cx, |state, cx| state.set_value("", window, cx));
                                let mut params = params.clone();
                                if !typed.is_empty() {
                                    params["key"] = json!(typed.as_ref());
                                }
                                // default: a shell that ended has no account to add.
                                drop(shell.update(cx, |shell, cx| {
                                    shell.perform(&command, &params, cx);
                                    cx.notify();
                                }));
                            }) as Press
                        }
                        None => draw.press(add, params),
                    }
                }),
                kind: kind.into(),
                error: error.map(SharedString::from),
                key,
            };
            let list = account_list(
                draw.binder,
                &draw.look,
                rows,
                account_new(draw.binder, &draw.look, id_field, form),
            );
            Some((
                false,
                Line::row(wide_row(look, name, "", list, Vec::<Caption>::new())),
            ))
        })
        .collect()
}

/// provided returns the key and the model mapping of the account id of plugin of a custom provider of the status row row
/// ([plugin page](../../../docs/spec/plugins.md#model-mapping)): the masked key field the API key label of the account, whose Enter runs core.accounts.key-set
/// with the typed text as the Set button does and empties the field, the Clear button, and one row per row of the mapping whose alias is a select of the four
/// aliases for interface claude and a text field otherwise, whose model is a text field, each running core.accounts.model-set with the
/// row number and both values when it reports its text, whose remove button runs core.accounts.model-remove, and whose error line
/// stands under it; the add model button runs core.accounts.model-add.
fn provided<'a>(
    draw: &Draw,
    (plugin, id): (&str, &str),
    claude: bool,
    row: &Value,
    field: &dyn Fn(String) -> &'a FieldState,
) -> Provided {
    let own = json!({"plugin": plugin, "id": id});
    let key = field(format!("key:{plugin}/{id}")).state().clone();
    let entered = draw.entry("core.accounts.key-set", own.clone(), "value");
    let send = {
        let key = key.clone();
        Rc::new(move |window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
            let typed = key.read(cx).value();
            key.update(cx, |key, cx| key.set_value("", window, cx));
            entered(typed, window, cx);
        })
    };
    let submit = send.clone();
    let masked = Text::new(draw.binder, "core.settings-tab.account-key", &key, draw.look)
        .key(id.to_string())
        .masked()
        .label(format!("{id} API 키"))
        .on_submit(Rc::new(move |_, window, cx| submit(window, cx)))
        .into_any_element();
    // default: a provider account without a model mapping has no model rows.
    let rows = row["models"].as_array().cloned().unwrap_or_default();
    let models = rows
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let number = index + 1;
            let (alias, model) = (text(&line["alias"]).to_string(), text(&line["model"]).to_string());
            let alias_state = field(format!("alias:{plugin}/{id}:{number}")).state();
            let model_state = field(format!("model:{plugin}/{id}:{number}")).state();
            // A field reports its text with the other value of its row, which the record holds until the field reports.
            let set = |alias: Option<String>, model: Option<String>| {
                let shell = draw.shell.clone();
                let own = json!({"plugin": plugin, "id": id, "row": number});
                let (kept_alias, kept_model) = (alias, model);
                Rc::new(move |typed: SharedString, _: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                    let mut params = own.clone();
                    // default: the field of the alias reports its typed text, and the row keeps the model of the record.
                    params["alias"] = json!(kept_alias.clone().unwrap_or_else(|| typed.to_string()));
                    // default: the field of the model reports its typed text, and the row keeps the alias of the record.
                    params["model"] = json!(kept_model.clone().unwrap_or_else(|| typed.to_string()));
                    let ran = shell.update(cx, |shell, cx| {
                        shell.perform("core.accounts.model-set", &params, cx);
                        cx.notify();
                    });
                    // default: a shell that ended has no account to change.
                    drop(ran);
                }) as crate::binder::Text
            };
            let alias_control = match claude {
                true => {
                    // default: an alias that is not one of the four is shown as its own option, so its error line names it.
                    let mut options: Vec<SelectOption> = CLAUDE_ALIASES
                        .iter()
                        .map(|value| SelectOption {
                            value: (*value).into(),
                            text: (*value).into(),
                            hint: None,
                        })
                        .collect();
                    if !alias.is_empty() && !CLAUDE_ALIASES.contains(&alias.as_str()) {
                        options.push(SelectOption {
                            value: alias.clone().into(),
                            text: alias.clone().into(),
                            hint: None,
                        });
                    }
                    let now = match alias.is_empty() {
                        true => CLAUDE_ALIASES[0].to_string(),
                        false => alias.clone(),
                    };
                    ControlsSelect::new(
                        draw.binder,
                        "core.settings-tab.account-model-alias",
                        "core.settings-tab.account-model-alias",
                        "core.settings-tab.select-value",
                        options,
                        draw.look.unframed(),
                    )
                    .item(format!("{id}:{number}"))
                    .now(now)
                    .label("별칭")
                    .on_choose(choosing(set(None, Some(model.clone()))))
                    .into_any_element()
                }
                false => {
                    let changed = set(None, Some(model.clone()));
                    Text::new(draw.binder, "core.settings-tab.account-model-alias", &alias_state, draw.look)
                        .key(format!("{id}:{number}"))
                        .mono()
                        .value(alias.clone())
                        .placeholder("별칭")
                        .on_submit(changed)
                        .into_any_element()
                }
            };
            // The model field reports with the alias that the row shows: the shown option of a select, which is the first alias
            // while the row holds none.
            let shown_alias = match (claude, alias.is_empty()) {
                (true, true) => CLAUDE_ALIASES[0].to_string(),
                _ => alias.clone(),
            };
            let model_control =
                Text::new(draw.binder, "core.settings-tab.account-model-name", &model_state, draw.look)
                    .key(format!("{id}:{number}"))
                    .mono()
                    .value(model.clone())
                    .placeholder("모델")
                    .on_submit(set(Some(shown_alias), None))
                    .into_any_element();
            let error = line["error"].as_str().map(|error| {
                field_error(
                    draw.binder,
                    &draw.look,
                    format!("account-model:{id}:{number}"),
                    error.to_string(),
                )
                .into_any_element()
            });
            ModelRow {
                row: number,
                alias: alias_control,
                model: model_control,
                on_remove: draw.press(
                    "core.accounts.model-remove",
                    json!({"plugin": plugin, "id": id, "row": number}),
                ),
                error,
            }
        })
        .collect();
    Provided {
        key: row["key"].as_str().map(|key| key == "set"),
        field: masked,
        on_set: send,
        on_clear: draw.press("core.accounts.key-clear", own.clone()),
        models,
        on_add: draw.press("core.accounts.model-add", own),
    }
}

/// SideList is what one sidebar Order edits: the setting of its order, the place prefix of its set selects (None for an Order without
/// them), the plugin of its links (None on a core page), whether its rows hold the switches of the sides, whether a window row shows the
/// focus note, and whether the line under its box holds the shortcuts of the sides ([order rows](../../../docs/spec/settings.md#order-rows)).
struct SideList {
    order: String,
    places: Option<String>,
    plugin: Option<String>,
    switches: bool,
    note: bool,
    shortcuts: bool,
}

impl SideList {
    /// declared returns the list of the Order item of a page whose keys take prefix, linking the places of plugin.
    fn declared(item: &Value, prefix: &str, plugin: Option<String>) -> Self {
        let controls = item["rowControls"].as_array();
        SideList {
            order: format!("{prefix}{}", text(&item["key"])),
            places: controls
                .into_iter()
                .flatten()
                .find(|control| control["select"].is_string())
                .map(|control| text(&control["prefix"]).to_string()),
            plugin,
            switches: controls
                .is_some_and(|controls| controls.iter().any(|control| control == "toggle")),
            note: item["note"] == "focus",
            shortcuts: item["shortcuts"] == true,
        }
    }

    /// plugin returns the window list (kind win) or the card list (kind card) of plugin, whose rows hold the set select of the place
    /// `window-<side>` or `card-<side>`; the window list shows the focus note ([plugin page](../../../docs/spec/settings.md#plugin-page)).
    fn plugin(plugin: &str, kind: &str) -> Self {
        SideList {
            order: format!("{plugin}.{kind}.order"),
            places: Some(if kind == "win" { "window-" } else { "card-" }.to_string()),
            plugin: Some(plugin.to_string()),
            switches: false,
            note: kind == "win",
            shortcuts: false,
        }
    }
}

/// FOCUS_NOTE is the note of a window row whose side the workspace hides while the plugin links a set to it
/// ([order rows](../../../docs/spec/settings.md#order-rows)).
const FOCUS_NOTE: &str = "포커스 동안만 보임";

/// choice_of returns the set that the link of place and plugin among links selects, or `off` while no link stores one
/// ([sidebar choices](../../../docs/spec/settings.md#sidebar-choices)).
fn choice_of(links: &Value, place: &str, plugin: Option<&str>) -> String {
    links
        .as_array()
        .into_iter()
        .flatten()
        .find(|link| link["place"] == place && link["plugin"].as_str() == plugin)
        .map_or_else(|| "off".to_string(), |link| text(&link["set"]).to_string())
}

/// plugin_side_groups returns the group Window sidebars of plugin and, for a plugin with a surface, the group Card sidebar
/// ([plugin page](../../../docs/spec/settings.md#plugin-page)).
fn plugin_side_groups(
    draw: &Draw,
    look: &SettingsPane,
    plugin: &InstalledPlugin,
) -> Vec<impl IntoElement> {
    let surface = draw
        .model
        .plugins
        .iter()
        .any(|loaded| loaded.id == plugin.id && loaded.surface);
    let window = (
        "창 사이드바",
        "이 플러그인의 탭이 포커스 카드의 활성 탭인 동안 쓰는 창 사이드바. 세트를 고른 변만 바뀌고, 위에 있는 줄부터 자리를 잡는다.",
        SideList::plugin(&plugin.id, "win"),
    );
    let card = (
        "카드 사이드바",
        "카드 안쪽 네 변. 세트를 고른 변만 보이고, 위에 있는 줄부터 자리를 잡는다. 순서는 이 플러그인의 카드에만 적용된다.",
        SideList::plugin(&plugin.id, "card"),
    );
    let groups: Vec<_> = std::iter::once(window)
        .chain(surface.then_some(card))
        .collect();
    groups
        .into_iter()
        .map(|(title, description, list)| {
            order_section(draw, look, title, description, &list).into_any_element()
        })
        .collect()
}

/// order_section draws the section title and description with the side list of list in its box and the line under the box: the
/// shortcuts of the sides with the reset of the project overrides of a workspace list, or the badge `<project>` order and its reset of a
/// plugin list whose order the project overrides ([order rows](../../../docs/spec/settings.md#order-rows)).
fn order_section(
    draw: &Draw,
    look: &SettingsPane,
    title: &str,
    description: &str,
    list: &SideList,
) -> impl IntoElement {
    let rows = side_rows(draw, list);
    let line = order_line(draw, look, list);
    list_section(
        draw.binder,
        look,
        title,
        description,
        side_list(draw.binder, &draw.look, list.order.clone(), title, rows),
        line,
    )
}

/// side_rows returns the rows of list in its stored order: each with the side name, the badge `<project>` value of a row whose order,
/// switch or link the project overrides in the project scope, the chip of a side switch that the project overrides in the common scope,
/// the focus note, the set select core.settings-tab.link of its place, disabled while the switch of its side is off, the switch
/// core.settings-tab.side of a workspace side and the moves, each running its command with the scope of the tab
/// ([order rows](../../../docs/spec/settings.md#order-rows)).
fn side_rows(draw: &Draw, list: &SideList) -> Vec<OrderItem> {
    let model = draw.model;
    let scope = model.settings_scope();
    let order: Vec<Value> = model
        .shown_setting(&list.order)
        .as_array()
        .cloned()
        // default: an order that is no list has no rows; the store refuses such a value.
        .unwrap_or_default();
    let links = model.shown_setting("links");
    let sets = model.shown_setting("sets");
    let project = model.settings_project();
    let overridden = |key: &str| project.is_some_and(|project| project.settings.contains_key(key));
    let link_overridden = |place: &str| {
        let Some(project) = project.filter(|_| scope == "project" && overridden("links")) else {
            return false;
        };
        let plugin = list.plugin.as_deref();
        choice_of(
            &model.scope_value(Some(project.id.as_str()), "links"),
            place,
            plugin,
        ) != choice_of(&model.scope_value(None, "links"), place, plugin)
    };
    let mut options = vec![SelectOption {
        value: "off".into(),
        text: "사용 안 함".into(),
        hint: None,
    }];
    options.extend(sets.as_array().into_iter().flatten().map(|set| {
        let layout = match text(&set["layout"]) {
            "tabs" => "탭",
            _ => "목록",
        };
        let count = set["sections"].as_array().map_or(0, Vec::len);
        SelectOption {
            value: text(&set["id"]).to_string().into(),
            text: text(&set["title"]).to_string().into(),
            hint: Some(format!("{layout} · {count}").into()),
        }
    }));
    let change = |key: &str, value: Value| {
        draw.press(
            "core.settings.change",
            json!({"key": key, "value": value, "scope": scope}),
        )
    };
    let swapped = |a: usize, b: usize| {
        let mut next = order.clone();
        next.swap(a, b);
        Value::Array(next)
    };
    order
        .iter()
        .enumerate()
        .map(|(index, side)| {
            let side = text(side);
            let name = crate::settings_sets::side_name(side)
                // default: none is substituted; a side order that is no side panics with its error.
                .unwrap_or_else(|error| panic!("the order {}: {error}", list.order));
            let up = (index > 0).then(|| change(&list.order, swapped(index - 1, index)));
            let down = (index + 1 < order.len()).then(|| change(&list.order, swapped(index, index + 1)));
            let mut row = OrderItem::new(name, up, down).item(side.to_string());
            let shown = model.shown_setting(side);
            let on = shown != Value::Bool(false);
            let place = list.places.as_ref().map(|prefix| format!("{prefix}{side}"));
            let choice = place
                .as_deref()
                .map(|place| choice_of(&links, place, list.plugin.as_deref()));
            if let Some(project) = project {
                let title = SharedString::from(project.title.clone());
                let row_overridden = overridden(&list.order)
                    || (list.switches && overridden(side))
                    || place.as_deref().is_some_and(&link_overridden);
                if scope == "project" && row_overridden {
                    row = row.mark(scope_mark(
                        draw.binder,
                        &draw.look,
                        ScopeMark::Override { project: title },
                    ));
                } else if scope == "common" && list.switches && overridden(side) {
                    let value = match project.settings.get(side) {
                        Some(Value::Bool(true)) => "켬",
                        _ => "끔",
                    };
                    row = row.mark(scope_mark(
                        draw.binder,
                        &draw.look,
                        ScopeMark::Applied {
                            project: title,
                            value: value.into(),
                            key: side.to_string().into(),
                            press: draw.press("core.settings-tab.scope", json!({"scope": "project"})),
                        },
                    ));
                }
            }
            let window_place = place.as_deref().is_some_and(|place| place.starts_with("window-"));
            if list.note && window_place && !on && choice.as_deref().is_some_and(|choice| choice != "off") {
                row = row.note(FOCUS_NOTE);
            }
            if let (Some(place), Some(choice)) = (&place, choice) {
                let plugin = list.plugin.clone();
                let presses: Vec<(SharedString, Press)> = options
                    .iter()
                    .map(|option| {
                        (
                            option.value.clone(),
                            draw.press(
                                "core.settings.link",
                                json!({"place": place, "plugin": plugin, "set": option.value.to_string(), "scope": scope}),
                            ),
                        )
                    })
                    .collect();
                row = row.select(
                    ControlsSelect::new(
                        draw.binder,
                        "core.settings-tab.link",
                        "core.settings-tab.link",
                        "core.settings-tab.select-value",
                        options.clone(),
                        draw.look.unframed(),
                    )
                    // default: a list without a plugin keys its link with an empty plugin.
                    .item(format!("link:{place}:{}", list.plugin.as_deref().unwrap_or_default()))
                    .now(choice)
                    .label(format!("{name} 세트"))
                    .disabled(list.switches && !on)
                    .on_choose(choosing(choose(presses))),
                );
            }
            if list.switches {
                let press = change(side, Value::Bool(!on));
                row = row.control(
                    ControlsToggle::new(
                        draw.binder,
                        "core.settings-tab.side",
                        format!("{name} 사이드바 보이기"),
                        on,
                        draw.look.unframed(),
                    )
                    .key(side.to_string())
                    .on_change(Rc::new(move |_, window, cx| press(window, cx))),
                );
            }
            row
        })
        .collect()
}

/// order_line returns the line under the box of list: the shortcuts of `core.sidebar.toggle` for the sides in the fixed order left,
/// right, top and bottom, leaving out a side without a key, and the button `<project>` value reset of the keys of the list that the
/// project overrides in the project scope for a workspace list; the badge `<project>` order and the button Clear of the order of a
/// plugin list that the project overrides in the project scope; and no line otherwise
/// ([order rows](../../../docs/spec/settings.md#order-rows)).
fn order_line(draw: &Draw, look: &SettingsPane, list: &SideList) -> Option<impl IntoElement> {
    let model = draw.model;
    let project = model
        .settings_project()
        .filter(|_| model.settings_scope() == "project");
    let reset = |label: String, keys: Vec<String>| {
        Button::new(draw.binder, "core.settings-tab.reset", label, draw.look)
            .key(keys.join(","))
            .variant(Variant::Ghost)
            .small()
            .icon("settings-reset")
            .on_press(draw.press(
                "core.settings.reset",
                json!({"keys": keys, "scope": "project"}),
            ))
            .into_any_element()
    };
    const SIDES: [&str; 4] = ["left", "right", "top", "bottom"];
    if list.shortcuts {
        let keys = SIDES
            .iter()
            .filter_map(|side| {
                // invariant: the built-in shortcuts.json declares the toggle of each of the constant SIDES, which a test reads.
                let row = shortcut_row(
                    declarations().shortcuts(),
                    "core.sidebar.toggle",
                    &json!({"side": side}),
                )
                .expect("shortcuts.json");
                let key = key_text(&row.command, &row.key, MAC_KEYS).expect("shortcuts.json");
                (!key.is_empty()).then(|| KeyPair {
                    key: key.into(),
                    // invariant: SIDES are the four sides that side_name names.
                    label: crate::settings_sets::side_name(side)
                        .expect("a side")
                        .into(),
                })
            })
            .collect();
        let after = project
            .map(|project| {
                let overridden: Vec<String> = SIDES
                    .iter()
                    .map(|side| side.to_string())
                    .chain(["links".to_string(), list.order.clone()])
                    .filter(|key| project.settings.contains_key(key.as_str()))
                    .collect();
                match overridden.is_empty() {
                    true => Vec::new(),
                    false => vec![reset(format!("{} 값 지우기", project.title), overridden)],
                }
            })
            // default: the common scope resets nothing under the box.
            .unwrap_or_default();
        return Some(key_line(look, keys, after).into_any_element());
    }
    let project = project.filter(|project| project.settings.contains_key(list.order.as_str()))?;
    let badge = Badge::new(format!("{} 순서", project.title), Tone::Acc, draw.look)
        .named(draw.binder, "core.settings-tab.override")
        .into_any_element();
    Some(
        key_line(
            look,
            Vec::new(),
            vec![badge, reset("지우기".to_string(), vec![list.order.clone()])],
        )
        .into_any_element(),
    )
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
            key: key.to_string().into(),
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

/// tone returns the tone of a badge by its name, which the catalog rows give from the declared tones.
fn tone(name: &str) -> Tone {
    match Tone::named(name) {
        Some(tone) => tone,
        None => {
            crate::components::fell_back(format!("no badge has the tone {name}"), Tone::Neutral)
        }
    }
}

/// plugin_info returns the rows Uses and Requires of the info card of the installed plugin id, above its row Remove: Uses with the meta line
/// `<categories> · <package or id> · Install <version> · Release <latest>` or `· Latest`, `Sidecar <sidecars>` and `<point> <n> · <state>` of
/// each contribution, and in one line the badge Development build of an installed version newer than the release, the switch, the button
/// `Update to <latest>` and the action of a held operation; then one row Requires for each missing required plugin with its install
/// button. While a plugin operation runs, every action is disabled ([plugin page](../../../docs/spec/settings.md#plugin-page)).
fn plugin_info(draw: &Draw, look: &SettingsPane, id: &str) -> Vec<(bool, Line)> {
    let rows = draw.model.plugin_rows();
    let Some(row) = rows.iter().find(|row| row["id"] == id) else {
        return Vec::new();
    };
    let installed = &row["installed"];
    let version = text(&installed["version"]);
    let latest = row["latest"].as_str();
    // The read of the plugin state refuses a version that is not x.y.z, so both versions compare.
    // default: both versions are x.y.z after the read of the plugin state, so the compare never fails.
    let newer = |a: &str, b: &str| plugin_state::newer(a, b).unwrap_or(false);
    let update = latest.filter(|latest| newer(latest, version));
    let developing = latest.is_some_and(|latest| newer(version, latest));
    let release = match update {
        Some(latest) => format!("설치 {version} · 배포 {latest}"),
        None => format!("설치 {version} · 최신"),
    };
    let sidecars = match row["sidecars"]
        .as_array()
        .is_some_and(|all| !all.is_empty())
    {
        true => format!("사이드카 {}", sidecar_text(row)),
        false => String::new(),
    };
    let meta: Vec<String> = [
        category_labels(row).join(", "),
        // default: a plugin without a registry package shows its id.
        row["package"].as_str().unwrap_or(id).to_string(),
        release,
        sidecars,
    ]
    .into_iter()
    .chain(
        draw.model
            .contributions
            .iter()
            .filter(|item| item["plugin"] == id)
            .map(contributions::summary),
    )
    .filter(|part| !part.is_empty())
    .collect();
    let busy = plugin_state::running(draw.model.plugin_operation.as_ref());
    let button = |name: &'static str, key: String, label: String, press| {
        Button::new(draw.binder, name, label, draw.look)
            .key(key)
            .disabled(busy)
            .on_press(press)
    };
    let mut actions = SettingsPluginActions::new(look.parts);
    if developing {
        actions = actions.part(
            Badge::new("개발 빌드", Tone::Warn, draw.look)
                .named(draw.binder, "core.settings-tab.badge"),
        );
    }
    let enable = draw.press("core.plugins.enable", json!({"plugin": id}));
    let disable = draw.press("core.plugins.disable", json!({"plugin": id}));
    actions = actions.part(
        ControlsToggle::new(
            draw.binder,
            "core.settings-tab.plugins.switch",
            format!("{} 사용", text(&row["name"])),
            installed["enabled"] != false,
            draw.look.unframed(),
        )
        .key(format!("plugin:{id}"))
        .disabled(busy)
        .on_change(Rc::new(move |on: bool, window, cx| match on {
            true => enable(window, cx),
            false => disable(window, cx),
        })),
    );
    if let Some(latest) = update {
        actions = actions.part(
            button(
                "core.settings-tab.plugins.action",
                format!("{id}:update"),
                format!("{latest}로 업데이트"),
                draw.press("core.plugins.update", json!({"plugin": id})),
            )
            .small(),
        );
    }
    if let Some((label, press)) = held_action(draw, id) {
        actions = actions.part(
            button(
                "core.settings-tab.plugins.end",
                format!("{id}:end"),
                label,
                press,
            )
            .small(),
        );
    }
    let mut info = vec![(
        false,
        Line::row(settings_row(
            look,
            "사용",
            &meta.join(" · "),
            actions,
            Vec::<Caption>::new(),
        )),
    )];
    for need in row["needs"].as_array().into_iter().flatten() {
        let need = text(need);
        // default: a required plugin that the state does not list is named by its id.
        let name = rows
            .iter()
            .find(|row| row["id"] == need)
            .map_or(need, |row| text(&row["name"]));
        let install = button(
            "core.settings-tab.plugins.action",
            format!("{id}:install-dependency"),
            format!("{name} 설치"),
            draw.press("core.plugins.install", json!({"plugin": need})),
        )
        .variant(Variant::Primary);
        info.push((
            false,
            Line::row(warn_row(
                look,
                "필요",
                &format!("필요한 {name}({need}) 플러그인이 설치되어 있지 않다."),
                install,
            )),
        ));
    }
    info
}

/// plugin_removal draws the removal control of the installed plugin, the line SettingsPluginRemoval of the spec: the danger button
/// Remove… that asks, and while the removal of the plugin is asked the ghost button Cancel and the danger button Remove, each small and running
/// `core.settings-tab.confirm` with its answer ([plugin page](../../../docs/spec/settings.md#plugin-page)).
fn plugin_removal(draw: &Draw, look: &SettingsPane, plugin: &str) -> SettingsPluginRemoval {
    let asked = matches!(&draw.model.settings.confirm, Some(Confirm::Plugin(id)) if id == plugin);
    let button = |name: &'static str, key: &'static str, label: &'static str, variant, answer| {
        Button::new(draw.binder, name, label, draw.look)
            .key(key)
            .variant(variant)
            .small()
            .on_press(draw.press(
                "core.settings-tab.confirm",
                json!({"kind": "plugin", "id": plugin, "answer": answer}),
            ))
    };
    let line = SettingsPluginRemoval::new(look.parts);
    match asked {
        false => line.part(button(
            "core.settings-tab.delete",
            "plugin-ask",
            "제거…",
            Variant::Danger,
            "ask",
        )),
        true => line
            .part(button(
                "core.settings-tab.confirm-no",
                "plugin-no",
                "취소",
                Variant::Ghost,
                "no",
            ))
            .part(button(
                "core.settings-tab.confirm-yes",
                "plugin-yes",
                "제거",
                Variant::Danger,
                "yes",
            )),
    }
}

/// catalog_column draws the page before installation of a catalog plugin: the head with the back link, the name and the description
/// of the registry entry; the box with the card row (the Mark, the name, the badge Official, the meta line and the install button that names
/// the required plugins that install with it), the info rows and the row Requires with a badge for each dependency; and the note
/// settingsSectionNote under the box ([plugin page](../../../docs/spec/settings.md#plugin-page)).
fn catalog_column(draw: &Draw, look: &SettingsPane, page: CatalogPage) -> impl IntoElement {
    let label = match draw.model.settings.back.as_str() {
        "browse" => "찾아보기",
        _ => "설치된 플러그인",
    };
    let head = PageHead::plugin(
        BackLink {
            label: label.into(),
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
    let mut rows = vec![(false, Line::own(plugin_row(draw.binder, &draw.look, card)))];
    let value = |text: String| Caption::new(text, draw.look);
    for (label, shown) in page.info.iter().take(4) {
        rows.push((
            false,
            Line::row(settings_row(
                look,
                label,
                "",
                value(shown.clone()),
                Vec::<Caption>::new(),
            )),
        ));
    }
    // The row Requires is one wrapping line of the names with their badges, the .pl-v of the design, not a column.
    // The row Requires is the line SettingsPluginNeeds of the spec: each required plugin is SettingsPluginNeed, its name and its badge, and a
    // plugin without dependencies shows the name None.
    let needs = match &page.needs {
        Some(needs) => needs.iter().fold(
            SettingsPluginNeeds::new(look.parts),
            |line, (name, badge)| {
                let named = match badge.as_str() {
                    "있음" => Tone::Ok,
                    _ => Tone::Warn,
                };
                line.part(
                    SettingsPluginNeed::new(look.parts)
                        .part(SettingsPluginNeedName::new(name.clone(), look.parts))
                        .part(
                            Badge::new(badge.clone(), named, draw.look)
                                .named(draw.binder, "core.settings-tab.badge"),
                        ),
                )
            },
        ),
        None => SettingsPluginNeeds::new(look.parts)
            .part(SettingsPluginNeedName::new("없음", look.parts)),
    };
    rows.push((
        false,
        Line::row(settings_row(look, "필요", "", needs, Vec::<Caption>::new())),
    ));
    for (label, shown) in page.info.iter().skip(4) {
        rows.push((
            false,
            Line::row(settings_row(
                look,
                label,
                "",
                value(shown.clone()),
                Vec::<Caption>::new(),
            )),
        ));
    }
    let body = section(
        draw.binder,
        look,
        "",
        "",
        "",
        rows,
        [SettingsSectionNote::new(page.note.clone(), look.parts)],
    );
    main_column(
        look,
        page_head(draw.binder, look, head),
        pane(
            draw.binder,
            look,
            &draw.fields.settings_scroll,
            format!("plugin/{}/preview", page.id),
            vec![page_column(vec![body.into_any_element()])],
        ),
        foot(look, "바꾼 값은 바로 저장된다", None::<Caption>),
    )
}
