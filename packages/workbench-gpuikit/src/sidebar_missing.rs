//! The warnings of the missing plugins of the sidebars ([missing plugins](../../../docs/spec/plugins.md#missing-plugins)): a section
//! of a set whose plugin is not loaded is not drawn, and each such plugin of a drawn sidebar gives one notice whose source is the
//! sidebar, which the notification path shows ([sidebar notice](../../../docs/spec/notifications.md#sidebar-notice)). A refused or
//! requires plugin is an error at the place `sidebar <sidebar> plugin <id>` instead.

use std::collections::{BTreeMap, BTreeSet};

use gpui_kit::{Pixels, Size};
use serde_json::{Value, json};

use crate::{
    notices::SideNotice,
    plugin_state::{self, Loaded},
    shell::Model,
    sidebar_sections::DrawnSidebar,
};

/// MissingLine is the warning of one plugin of the missing sections of a sidebar: the plugin id, the number of its sections in the
/// set, the title, the text, whether it is an error (refused, requires) that the error path shows, and the action of its state.
#[derive(Clone, Debug, PartialEq)]
pub struct MissingLine {
    pub plugin: String,
    pub count: usize,
    pub title: String,
    pub text: String,
    pub error: bool,
    pub action: Option<Value>,
}

/// MissingNotices holds what the window shows for the missing plugins of each sidebar: the notice id and the line of each plugin
/// of a warning, and the text of each error place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MissingNotices {
    shown: BTreeMap<String, BTreeMap<String, (String, MissingLine)>>,
    errors: BTreeMap<String, BTreeMap<String, String>>,
}

/// missing_lines returns one line for each plugin of the missing sections of sidebar, in the order of its first section in the
/// set, from rows, the plugin rows of `core.plugins`. A plugin without a row is absent; a plugin in a state without a remedy
/// (loaded, reload) has no line.
pub fn missing_lines(sidebar: &DrawnSidebar, rows: &[Value]) -> Vec<MissingLine> {
    // The plugins of the missing sections in the order of their first section, each with the number of its sections.
    let mut plugins: Vec<(String, usize)> = Vec::new();
    let missing = sidebar.order.iter().filter(|id| {
        !sidebar
            .sections
            .iter()
            .any(|drawn| &drawn.section.id == *id)
    });
    for id in missing {
        // silent: a section id is `<plugin id>.<name>`, and an id without a dot names its own plugin.
        let plugin = id.split_once('.').map_or(id.as_str(), |(plugin, _)| plugin);
        match plugins.iter_mut().find(|(known, _)| known == plugin) {
            Some((_, count)) => *count += 1,
            None => plugins.push((plugin.to_string(), 1)),
        }
    }
    plugins
        .into_iter()
        .filter_map(|(plugin, count)| {
            let row = rows.iter().find(|row| row["id"] == plugin.as_str());
            // default: a plugin without a row is absent, named by its id, and the catalog does not list it.
            let state = row.and_then(|row| row["state"].as_str()).unwrap_or("absent");
            // default: see the line above.
            let name = row.and_then(|row| row["name"].as_str()).unwrap_or(&plugin).to_string();
            let listed = row.is_some_and(|row| !row["latest"].is_null());
            let phrase = match state {
                "absent" | "available" => "플러그인이 없어",
                "disabled" => "플러그인이 꺼져 있어",
                "refused" | "requires" => "플러그인을 불러오지 못해",
                // A loaded or reloading plugin has no remedy in a line, and its plugin page names its state.
                _ => return None,
            };
            let action = match state {
                "available" if listed => Some(json!({
                    "label": format!("{name} 설치"), "command": "core.plugins.install", "params": {"plugin": plugin},
                })),
                "disabled" => Some(json!({
                    "label": "켜기", "command": "core.plugins.enable", "params": {"plugin": plugin},
                })),
                _ => None,
            };
            Some(MissingLine {
                title: format!("{name}({plugin})"),
                text: format!("{phrase} 섹션 {count}개를 못 보여 준다."),
                error: matches!(state, "refused" | "requires"),
                plugin,
                count,
                action,
            })
        })
        .collect()
}

impl Model {
    /// missing_tip returns the tooltip of the chip of a section of the plugin plugin that is not loaded, `<name>(<id>) 플러그인 필요`,
    /// where the name is that of the plugin row of `core.plugins`, or the id when no row lists the plugin
    /// ([missing plugins](../../../docs/spec/plugins.md#missing-plugins)).
    pub fn missing_tip(&self, plugin: &str) -> String {
        let rows = plugin_state::rows(
            self.plugin_state.as_ref(),
            &Loaded {
                plugins: &self.plugins,
                releases: &self.releases,
                left: &self.left,
            },
        );
        let name = rows
            .iter()
            .flatten()
            .find(|row| row["id"] == plugin)
            .and_then(|row| row["name"].as_str().map(str::to_string))
            // default: a plugin that no row lists, or whose rows the window cannot read, is named by its id; the error of the rows
            // shows where the window reads them for `core.plugins`.
            .unwrap_or_else(|| plugin.to_string());
        format!("{name}({plugin}) 플러그인 필요")
    }

    /// reconcile_missing shows the warning of each missing plugin of each sidebar that the shown space draws on the plane of the size
    /// plane, updates a warning whose line changed, and withdraws each warning and error of a plugin that has no line now or of a
    /// sidebar that no longer draws its sections. A window sidebar that the frame hides keeps what it shows, as the page keeps the
    /// set of a hidden sidebar. It returns whether it changed what the window shows.
    pub fn reconcile_missing(&mut self, plane: Option<Size<Pixels>>) -> Result<bool, String> {
        let sidebars = self.space_sidebars(plane)?;
        let rows = plugin_state::rows(
            self.plugin_state.as_ref(),
            &Loaded {
                plugins: &self.plugins,
                releases: &self.releases,
                left: &self.left,
            },
        )?;
        let mut changed = false;
        let mut kept = BTreeSet::new();
        for sidebar in &sidebars {
            kept.insert(sidebar.sidebar.clone());
            if !sidebar.drawn {
                continue;
            }
            // default: a window sidebar has no card, whatever card its sections follow.
            let card = (!sidebar.window).then(|| sidebar.card.clone()).flatten();
            changed |= self.show_missing(&sidebar.sidebar, card, missing_lines(sidebar, &rows))?;
        }
        let gone: BTreeSet<String> = self
            .missing
            .shown
            .keys()
            .chain(self.missing.errors.keys())
            .filter(|sidebar| !kept.contains(*sidebar))
            .cloned()
            .collect();
        for sidebar in gone {
            changed |= self.show_missing(&sidebar, None, Vec::new())?;
        }
        Ok(changed)
    }

    /// show_missing shows lines for the sidebar sidebar of the card card: a new line gives its notice or its error, a changed line
    /// renews the text of its notice or shows its error again, and a line that is gone withdraws its notice or its error. It returns
    /// whether it changed what the window shows.
    fn show_missing(
        &mut self,
        sidebar: &str,
        card: Option<String>,
        lines: Vec<MissingLine>,
    ) -> Result<bool, String> {
        // default: a sidebar that showed nothing has no notice and no error.
        let mut shown = self.missing.shown.remove(sidebar).unwrap_or_default();
        // default: see the line above.
        let mut errors = self.missing.errors.remove(sidebar).unwrap_or_default();
        let (mut next_shown, mut next_errors) = (BTreeMap::new(), BTreeMap::new());
        let mut changed = false;
        for line in lines {
            if line.error {
                let place = format!("sidebar {sidebar} plugin {}", line.plugin);
                if errors.remove(&place).as_ref() != Some(&line.text) {
                    self.withdraw(|failure| failure.place == place);
                    self.fail(&place, line.text.clone());
                    changed = true;
                }
                next_errors.insert(place, line.text);
                continue;
            }
            let notice = SideNotice {
                sidebar: sidebar.to_string(),
                card: card.clone(),
                plugin: line.plugin.clone(),
                kind: "warning".to_string(),
                title: line.title.clone(),
                text: line.text.clone(),
                actions: line.action.iter().cloned().collect(),
                cause: None,
            };
            let id = match shown.remove(&line.plugin) {
                Some((id, before)) if before == line => id,
                Some((id, _)) => {
                    self.renew_sidebar_notice(&id, &notice);
                    changed = true;
                    id
                }
                None => {
                    changed = true;
                    self.give_sidebar_notice(notice)?
                }
            };
            next_shown.insert(line.plugin.clone(), (id, line));
        }
        for (id, _) in shown.into_values() {
            self.withdraw_card_notice(&id);
            changed = true;
        }
        for place in errors.into_keys() {
            self.withdraw(|failure| failure.place == place);
            changed = true;
        }
        if !next_shown.is_empty() {
            self.missing.shown.insert(sidebar.to_string(), next_shown);
        }
        if !next_errors.is_empty() {
            self.missing.errors.insert(sidebar.to_string(), next_errors);
        }
        Ok(changed)
    }
}
