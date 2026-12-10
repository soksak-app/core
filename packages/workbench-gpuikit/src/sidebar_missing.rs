//! The warnings of the missing plugins of a sidebar: each plugin of the missing sections of a drawn sidebar gives one notice whose
//! source is the sidebar, as the page's reconcileMissing and mygo's missingNotices give it
//! ([missing plugins](../../../docs/spec/plugins.md#missing-plugins), [sidebar notice](../../../docs/spec/notifications.md#sidebar-notice)).

use std::collections::{BTreeMap, BTreeSet};

use gpui_kit::{Pixels, Size};
use serde_json::{Value, json};

use crate::{notices::SideNotice, shell::Model, sidebar_sections::DrawnSidebar};

/// MissingLine is the warning of one plugin of the missing sections of a sidebar: its plugin, its title and its text, whether its
/// state is an error that the error path shows in place of a warning, and its action `{label, command, params}` or None.
#[derive(Clone, Debug, PartialEq)]
pub struct MissingLine {
    pub plugin: String,
    pub title: String,
    pub text: String,
    pub error: bool,
    pub action: Option<Value>,
}

/// missing_lines returns one line for each plugin of the missing sections of sidebar, in the order of its first section, with the
/// number of its sections; rows are the rows of `core.plugins`. A section id is `<plugin id>.<name>`, and a plugin in a state without a
/// remedy (loaded, reload) has no line.
pub fn missing_lines(sidebar: &DrawnSidebar, rows: &[Value]) -> Vec<MissingLine> {
    let mut plugins: Vec<(String, usize)> = Vec::new();
    for id in &sidebar.order {
        if sidebar.sections.iter().any(|drawn| drawn.section.id == *id) {
            continue;
        }
        // silent: a section id without a dot is shown as its own plugin, as mygo shows it.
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
            // default: a plugin that neither the catalog nor the installed plugins hold has no row, no state and its id as its name.
            let state = row.and_then(|row| row["state"].as_str()).unwrap_or_default();
            let name = row
                .and_then(|row| row["name"].as_str())
                .filter(|name| !name.is_empty())
                // default: a plugin without a name in its row is named by its id.
                .unwrap_or(plugin.as_str())
                .to_string();
            let title = match name == plugin {
                true => plugin.clone(),
                false => format!("{name}({plugin})"),
            };
            let params = json!({"plugin": plugin});
            let (text, error, action) = match state {
                "" => (format!("플러그인이 없어 섹션 {count}개를 못 보여 준다."), false, None),
                "available" => (
                    format!("플러그인이 없어 섹션 {count}개를 못 보여 준다."),
                    false,
                    Some(json!({"label": format!("{name} 설치"), "command": "core.plugins.install", "params": params})),
                ),
                "disabled" => (
                    format!("플러그인이 꺼져 있어 섹션 {count}개를 못 보여 준다."),
                    false,
                    Some(json!({"label": "켜기", "command": "core.plugins.enable", "params": params})),
                ),
                "refused" | "requires" => (
                    format!("플러그인을 불러오지 못해 섹션 {count}개를 못 보여 준다."),
                    true,
                    None,
                ),
                _ => return None,
            };
            Some(MissingLine {
                plugin,
                title,
                text,
                error,
                action,
            })
        })
        .collect()
}

/// Missing holds, for each sidebar, the notice id and the content of the warning of each origin `missing-plugin:<sidebar>:<plugin>`
/// that it shows, and the error places of its refused and requires plugins, so a redraw of the same warning keeps one notice.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Missing {
    pub shown: BTreeMap<String, BTreeMap<String, (String, Value)>>,
    pub errors: BTreeMap<String, BTreeSet<String>>,
}

impl Model {
    /// show_missing_sidebar_notices gives the warning of each missing plugin of each sidebar that the plane of the size plane draws
    /// as a notice of that sidebar, shows the error of a refused or requires plugin at the place `sidebar <sidebar> plugin <id>`, and
    /// withdraws the warnings and the errors that no longer apply. A redraw with the same warning gives no occurrence. It returns
    /// whether the shown notices or errors changed ([missing plugins](../../../docs/spec/plugins.md#missing-plugins)).
    pub fn show_missing_sidebar_notices(&mut self, plane: Option<Size<Pixels>>) -> bool {
        // silent: a plane that does not lay out draws no sidebar, and its error shows where the frame draws the plane.
        let Ok(sidebars) = self.drawn_sidebars(plane) else {
            return false;
        };
        let rows = self.plugin_rows();
        let mut changed = false;
        for sidebar in sidebars.iter().filter(|sidebar| sidebar.set.is_some()) {
            let key = sidebar.sidebar.clone();
            // A window sidebar's notice has no card.
            let card = sidebar.card.clone().filter(|_| !sidebar.window);
            // default: a sidebar that showed no missing notice before has none to withdraw.
            let before = self.missing_sidebars.shown.remove(&key).unwrap_or_default();
            let mut next = BTreeMap::new();
            let mut errors = BTreeSet::new();
            for line in missing_lines(sidebar, &rows) {
                if line.error {
                    let place = format!("sidebar {key} plugin {}", line.plugin);
                    if !self.failures.iter().any(|failure| failure.place == place) {
                        self.fail(&place, line.text.clone());
                        changed = true;
                    }
                    errors.insert(place);
                    continue;
                }
                let origin = format!("missing-plugin:{key}:{}", line.plugin);
                let content =
                    json!({"title": line.title, "text": line.text, "action": line.action});
                if let Some((id, shown)) = before.get(&origin)
                    && *shown == content
                {
                    next.insert(origin, (id.clone(), content));
                    continue;
                }
                let given = self.give_sidebar_notice(SideNotice {
                    sidebar: key.clone(),
                    card: card.clone(),
                    plugin: line.plugin.clone(),
                    kind: "warning".to_string(),
                    title: line.title.clone(),
                    text: line.text.clone(),
                    actions: line.action.clone().into_iter().collect(),
                });
                match given {
                    Ok(id) => {
                        next.insert(origin, (id, content));
                    }
                    Err(error) => {
                        self.fail(&format!("sidebar {key} plugin {}", line.plugin), error)
                    }
                }
                changed = true;
            }
            for (origin, (id, _)) in &before {
                if !next.contains_key(origin) {
                    self.withdraw_sidebar_notice(id);
                    changed = true;
                }
            }
            self.missing_sidebars.shown.insert(key.clone(), next);
            let gone: Vec<String> = self
                .missing_sidebars
                .errors
                .remove(&key)
                // default: a sidebar without recorded errors has none that are gone.
                .unwrap_or_default()
                .into_iter()
                .filter(|place| !errors.contains(place))
                .collect();
            if !gone.is_empty() {
                self.withdraw(|failure| gone.contains(&failure.place));
                changed = true;
            }
            self.missing_sidebars.errors.insert(key, errors);
        }
        changed
    }
}
