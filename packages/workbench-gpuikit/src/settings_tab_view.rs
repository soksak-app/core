//! The settings tab of a window ([pages](../../../docs/spec/settings.md#pages)): the menu of the declared pages with its find field,
//! and beside it the page head, the pane with the sections of the shown page and the foot. The pages, the sections and the items
//! come from `settingsPages` and `settingsMenu` of `workbench.json`, and each item shows the value of its default.

use std::rc::Rc;

use gpui_kit::{IntoElement, SharedString};
use serde_json::{Value, json};

use crate::{
    components::Palette,
    components_controls::{Caption, Choice, Search, Segmented, Select, SelectOption, Toggle},
    components_settings::{
        MenuGroup, MenuItem, PageHead, SettingsPane, ThemeSwatch, foot, main_column, menu,
        page_column, page_head, pane, section, settings_row, settings_tab as tab, theme_swatches,
        wide_row,
    },
    declarations::declarations,
    shell::Draw,
};

/// settings_tab draws the settings tab with the page of the model in its pane.
pub fn settings_tab(draw: &Draw) -> impl IntoElement {
    let model = draw.model;
    let look = SettingsPane::declared(&draw.applied.theme, &draw.applied.scheme, draw.look.size)
        .unwrap_or_else(|error| panic!("the settings pane: {error}"));
    let page = declared_page(&model.settings.page);
    let groups = declarations()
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
                .unwrap_or_default(),
        })
        .collect();
    let find = Search::new(
        draw.binder,
        "core.settings-tab.find",
        draw.fields.settings_find.state(),
        draw.look,
    );
    let sections = page["sections"].as_array().cloned().unwrap_or_default();
    let count = sections.len();
    let body = sections
        .iter()
        .enumerate()
        .map(|(index, declared)| page_section(draw, &look, declared, index + 1 == count));
    let column = main_column(
        page_head(
            draw.binder,
            &look,
            PageHead::page(text(&page["title"]), text(&page["description"])),
        ),
        pane(
            draw.binder,
            &look,
            &draw.fields.settings_scroll,
            model.settings.page.clone(),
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

/// declared_page returns the declaration of the settings page id, which the model holds only when it is declared.
fn declared_page(id: &str) -> Value {
    declarations()
        .settings_pages()
        .iter()
        .find(|page| page["id"] == id)
        .cloned()
        .unwrap_or_else(|| panic!("workbench.json declares no settings page {id}"))
}

/// text returns value as text, empty when it is none.
fn text(value: &Value) -> &str {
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
    .selected(draw.model.settings.page == id)
}

/// page_section draws a section of the shown page with a row for each item that a plain control of the component set shows, a
/// Toggle, a Segmented or a Select, at the value of its default, and the row of the theme swatches; the items of the other special
/// components of the tab have no row yet.
fn page_section(
    draw: &Draw,
    look: &SettingsPane,
    declared: &Value,
    last: bool,
) -> impl IntoElement {
    let row = |item: &Value| {
        let key = text(&item["key"]).to_string();
        let name = text(&item["label"]);
        let description = text(&item["description"]);
        if text(&item["component"]) == "Theme" {
            return theme_row(draw, look, name, description).map(IntoElement::into_any_element);
        }
        let value = default_value(draw, item)?;
        let change =
            |value: Value| draw.press("core.settings.change", json!({"key": key, "value": value}));
        let choices: Vec<(String, String)> = item["values"]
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
            .unwrap_or_default();
        let now = value_text(&value);
        let chosen = choices.iter().any(|(choice, _)| *choice == now);
        let control = match text(&item["component"]) {
            "Toggle" => {
                let on = value.as_bool()?;
                let press = change(json!(!on));
                Toggle::new(
                    draw.binder,
                    "core.settings-tab.set",
                    name.to_string(),
                    on,
                    draw.look,
                )
                .key(key.clone())
                .on_change(Rc::new(move |_, window, cx| press(window, cx)))
                .into_any_element()
            }
            "Segmented" if chosen => Segmented::new(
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
                now,
                draw.look,
            )
            .key(key.clone())
            .label(name.to_string())
            .into_any_element(),
            "Select" if chosen => Select::new(
                draw.binder,
                "core.settings-tab.choice",
                choices
                    .into_iter()
                    .map(|(value, label)| SelectOption {
                        value: SharedString::from(value),
                        text: label.into(),
                        hint: None,
                    })
                    .collect(),
                now,
                draw.look,
            )
            .key(key.clone())
            .label(name.to_string())
            .into_any_element(),
            _ => return None,
        };
        Some(settings_row(look, name, description, control).into_any_element())
    };
    let rows: Vec<_> = declared["items"]
        .as_array()
        .map(|items| items.iter().filter_map(row).collect())
        .unwrap_or_default();
    section(
        look,
        text(&declared["label"]),
        text(&declared["description"]),
        rows,
        None::<Caption>,
        last,
    )
}

/// theme_row draws the row of the Theme item: the theme swatches of the catalog, each in the colors of its theme in the scheme of the
/// common mode, with the swatch of the common theme selected, whose press runs `core.settings.theme` with its theme and the common
/// scope, the scope that the tab shows ([theme](../../../docs/spec/settings.md#theme)). While the common mode is `system` and the host
/// has not reported the appearance of the system, the scheme is unknown and the row is not drawn; the report draws the tab again.
fn theme_row(
    draw: &Draw,
    look: &SettingsPane,
    name: &str,
    description: &str,
) -> Option<impl IntoElement> {
    let model = draw.model;
    let common = |key: &str| {
        model
            .common
            .get(key)
            .unwrap_or_else(|| model.default(key))
            .clone()
    };
    let shown = common("theme");
    let scheme = match common("mode").as_str() {
        Some("system") => model.appearance.clone()?,
        Some(mode) => mode.to_string(),
        None => panic!("the common setting mode is no text"),
    };
    let swatches = declarations()
        .setting_choices("theme")
        .unwrap_or_else(|| panic!("workbench.json declares no choices of the setting theme"))
        .into_iter()
        .map(|theme| {
            let theme = value_text(&theme);
            ThemeSwatch {
                palette: Palette::declared(&theme, &scheme)
                    .unwrap_or_else(|error| panic!("the swatch of {theme}: {error}")),
                on: shown == theme.as_str(),
                press: draw.press(
                    "core.settings.theme",
                    json!({"name": theme, "scope": "common"}),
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
    ))
}

/// default_value returns the default of the setting of item, which declares one: the default of the window, where the default of a
/// shape setting is the shape of the default theme, whatever theme is applied ([scope of a
/// control](../../../docs/spec/settings.md#scope-of-a-control)).
fn default_value(draw: &Draw, item: &Value) -> Option<Value> {
    item.get("default")?;
    Some(draw.model.default(text(&item["key"])).clone())
}

/// value_text returns the text of a declared value: a text as it is, any other value as JSON.
fn value_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}
