//! The activities of a window ([activity](../../../docs/spec/activity.md)): the activity of each tab from the statuses of its plugin
//! that declare activity or from the event `activity` of its background session, the highest activity of each card, group card and
//! space, which the window publishes to the record of the project activities of the host with `projectActivity`, the record that the
//! host sends with the event `project-activity`, and the status `core.activity`. The shared cases `tabs`, `backgrounds` and `windows`
//! of `docs/spec/cases/activity.json` state them, and `packages/workbench/activity.js` and `packages/workbench-mygo/src/activity.go`
//! meet the same cases.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde_json::{Map, Value, json};

use crate::{
    layout::state::{Node, read_state},
    program_state::value_text,
    shell::Model,
};

/// ACTIVITIES are the activities from the highest to the lowest ([activities](../../../docs/spec/activity.md#activities)).
pub const ACTIVITIES: [&str; 4] = ["attention", "running", "failed", "idle"];

/// highest returns the higher of the activities one and other, None standing for no activity.
pub fn highest(one: Option<&'static str>, other: Option<&'static str>) -> Option<&'static str> {
    match (one, other) {
        (Some(one), Some(other)) => {
            let rank = |activity| ACTIVITIES.iter().position(|known| *known == activity);
            Some(if rank(other) < rank(one) { other } else { one })
        }
        (one, None) => one,
        (None, other) => other,
    }
}

/// activity returns the declared activity that value names, or None for a value that names none.
fn activity(value: &Value) -> Option<&'static str> {
    let text = value.as_str()?;
    ACTIVITIES.into_iter().find(|known| *known == text)
}

/// tab_activity returns the activity of the tab tab of plugin from the statuses of the plugin that declare activity, each its name
/// and the value that the surface of the tab reports, None while the surface has not registered it: a value that is an activity
/// gives it, and null gives none. The error is the text of the first status in the order of statuses whose value is neither an
/// activity nor null, which gives no activity ([activity of a tab](../../../docs/spec/activity.md#activity-of-a-tab)).
pub fn tab_activity(
    plugin: &str,
    tab: &str,
    statuses: &[(&str, Option<&Value>)],
) -> (Option<&'static str>, Option<String>) {
    let mut found = None;
    let mut error = None;
    for (name, value) in statuses {
        let Some(value) = value.filter(|value| !value.is_null()) else {
            continue;
        };
        match activity(value) {
            Some(activity) => found = highest(found, Some(activity)),
            None => {
                error.get_or_insert_with(|| {
                    value_text(value)
                        .map(|text| {
                            format!(
                                "{plugin} exposes {name} on tab {tab}: activity value {text} is not one of {}",
                                ACTIVITIES.join(", ")
                            )
                        })
                        // default: the error text of a value that has no text is itself the error of the activity.
                        .unwrap_or_else(|error| error)
                });
            }
        }
    }
    (found, error)
}

/// background_activity returns the activity of the tab tab that holds a background session from value, the value of the event
/// `activity` that the sidecar sidecar of the session sent: an activity gives it, and null gives none. The error is the text of any
/// other value, which gives no activity ([activity of a tab](../../../docs/spec/activity.md#activity-of-a-tab)).
pub fn background_activity(
    sidecar: &str,
    tab: &str,
    value: &Value,
) -> (Option<&'static str>, Option<String>) {
    if value.is_null() {
        return (None, None);
    }
    match activity(value) {
        Some(activity) => (Some(activity), None),
        None => (
            None,
            Some(
                value_text(value)
                    .map(|text| {
                        format!(
                            "{sidecar} reports activity on tab {tab}: activity value {text} is not one of {}",
                            ACTIVITIES.join(", ")
                        )
                    })
                    // default: the error text of a value that has no text is itself the error of the activity.
                    .unwrap_or_else(|error| error),
            ),
        ),
    }
}

/// WindowActivities are the activities that a window derives: for each project that has a space with an activity the activities of
/// its spaces, each `{activity, cards, groups}`, which the window publishes with `projectActivity`, and the activity of each tab of the
/// layouts that has one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindowActivities {
    pub spaces: Map<String, Value>,
    pub tabs: Map<String, Value>,
}

/// window_activity returns the activities of projects, each its id and its spaces, each a space of the stored record with its id and
/// its layout in the stored form ([storage](../../../docs/spec/groups.md#storage)), from the activity of each tab by tab id
/// ([activity of a card, a group card and a space](../../../docs/spec/activity.md#activity-of-a-card-a-group-card-and-a-space)).
/// Each holder is listed only with an activity, and a layout that the layout model refuses fails with its project, its space and
/// the reason.
pub fn window_activity(
    projects: &[(&str, &[Value])],
    tabs: &BTreeMap<String, &'static str>,
) -> Result<WindowActivities, String> {
    let mut out = WindowActivities::default();
    for (project, spaces) in projects {
        let mut held = Map::new();
        for space in *spaces {
            // default: the error names a space without an id by the empty id, which the space reader refuses before.
            let id = space["id"].as_str().unwrap_or_default();
            let root = read_state(&space["layout"]["state"])
                .map_err(|error| format!("project {project} space {id}: {error}"))?;
            let mut cards = Map::new();
            let mut groups = Map::new();
            held_activity(&root, tabs, (&mut cards, &mut groups), &mut out.tabs);
            let mut space_activity = cards
                .values()
                .filter_map(activity)
                .fold(None, |found, activity| highest(found, Some(activity)));
            // A layer without a home is a tab of the space and no tab of a card, so it counts in the space only
            // ([layers](../../../docs/spec/plugins.md#layers)).
            let loose = space["layout"]["layers"].as_array().into_iter().flatten();
            for tab in loose {
                let Some((id, found)) = tab["id"]
                    .as_str()
                    .and_then(|id| tabs.get(id).map(|found| (id, *found)))
                else {
                    continue;
                };
                out.tabs.insert(id.to_string(), json!(found));
                space_activity = highest(space_activity, Some(found));
            }
            if let Some(space_activity) = space_activity {
                held.insert(
                    id.to_string(),
                    json!({"activity": space_activity, "cards": cards, "groups": groups}),
                );
            }
        }
        if !held.is_empty() {
            out.spaces.insert(project.to_string(), Value::Object(held));
        }
    }
    Ok(out)
}

/// held_activity returns the highest activity of the cards under node and records the activity of each content card in cards, of
/// each group card in groups and of each tab that has one in listed. A window sidebar and a seat card hold no tabs.
fn held_activity(
    node: &Node,
    tabs: &BTreeMap<String, &'static str>,
    (cards, groups): (&mut Map<String, Value>, &mut Map<String, Value>),
    listed: &mut Map<String, Value>,
) -> Option<&'static str> {
    match node {
        Node::Box { id, inner, .. } => {
            let found = held_activity(inner, tabs, (cards, groups), listed);
            if let Some(found) = found {
                groups.insert(id.clone(), json!(found));
            }
            found
        }
        Node::Cut { kids, .. } => kids.iter().fold(None, |found, (_, kid)| {
            highest(
                found,
                held_activity(kid, tabs, (&mut *cards, &mut *groups), listed),
            )
        }),
        Node::Card(card) => {
            let mut found = None;
            let held = card
                .data
                .as_ref()
                .and_then(|data| data["tabs"].as_array())
                .into_iter()
                .flatten();
            for tab in held {
                let Some((id, activity)) = tab["id"]
                    .as_str()
                    .and_then(|id| tabs.get(id).map(|activity| (id, *activity)))
                else {
                    continue;
                };
                listed.insert(id.to_string(), json!(activity));
                found = highest(found, Some(activity));
            }
            if let Some(found) = found {
                cards.insert(card.id.clone(), json!(found));
            }
            found
        }
    }
}

/// ProjectRecord is the record of the project activities of the application that the host sends with the event `project-activity`,
/// `{revision, projects}` ([activity of a project](../../../docs/spec/activity.md#activity-of-a-project)).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProjectRecord {
    pub revision: u64,
    pub projects: Map<String, Value>,
}

/// Activities is what a window keeps of the activities: the value of each followed status of each tab by tab and status name, the
/// activity of each tab that its background session reported, the record of the host, and the published activities of the spaces
/// of each project of the window.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Activities {
    statuses: BTreeMap<String, BTreeMap<String, Value>>,
    background: BTreeMap<String, &'static str>,
    pub record: ProjectRecord,
    published: BTreeMap<String, Value>,
}

impl Model {
    /// activity_status takes value, the value that the watch of the status status of the surface of the tab delivered, null while
    /// the surface has not registered it, and shows the error of the activity values of the tab with the source `activity <tab>`, or
    /// withdraws it ([activity of a tab](../../../docs/spec/activity.md#activity-of-a-tab)). A tab that no space of the projects of
    /// the window holds, or whose plugin does not declare the status with `activity`, has no follow of it, so a value for it crossed
    /// the end of its follow: the window drops it and records `workbench.status.late`.
    pub fn activity_status(&mut self, tab: &str, status: &str, value: &Value) {
        let followed = self
            .activity_source(tab)
            .is_some_and(|(_, names)| names.iter().any(|name| name == status));
        if !followed {
            self.status_late(tab, status);
            return;
        }
        self.activities
            .statuses
            .entry(tab.to_string())
            .or_default()
            .insert(status.to_string(), value.clone());
        let (_, error) = self.surface_activity(tab);
        self.show_activity_error(tab, error);
    }

    /// activity_follows returns each status that the window follows on the surface of a tab, as the tab and the status name: each
    /// status that the plugin of a tab of the projects of the window declares with `activity` and that the surface of the tab
    /// registered ([activity of a tab](../../../docs/spec/activity.md#activity-of-a-tab)). A status that the surface has not
    /// registered gives no activity, so it needs no follow until the surface registers it.
    pub fn activity_follows(&self) -> BTreeSet<(String, String)> {
        let mut follows = BTreeSet::new();
        for tab in self.held_tabs() {
            let (Some(id), Some(plugin)) = (tab["id"].as_str(), tab["plugin"].as_str()) else {
                continue;
            };
            let Some(loaded) = self.plugins.iter().find(|loaded| loaded.id == plugin) else {
                continue;
            };
            for name in &loaded.activities {
                let registered = self.registrations.iter().any(|entry| {
                    entry.surface == id && entry.kind == "status" && entry.name == *name
                });
                if registered {
                    follows.insert((id.to_string(), name.clone()));
                }
            }
        }
        follows
    }

    /// end_activity_follow ends the follow of the status status on the surface of the tab, which stays in the window while its
    /// surface ended or no longer registers the status: the status gives no activity, as for null, and the error of the values of
    /// the tab shows or withdraws again ([activity of a tab](../../../docs/spec/activity.md#activity-of-a-tab)).
    pub fn end_activity_follow(&mut self, tab: &str, status: &str) {
        let Some(values) = self.activities.statuses.get_mut(tab) else {
            return;
        };
        if values.remove(status).is_none() {
            return;
        }
        if values.is_empty() {
            self.activities.statuses.remove(tab);
        }
        let (_, error) = self.surface_activity(tab);
        self.show_activity_error(tab, error);
    }

    /// activity_event takes value, the value of the event `activity` that the sidecar sidecar sent for the background session of the
    /// tab: an activity becomes the activity of the tab while no status of its surface gives one, and a value that is neither an
    /// activity nor null gives none and shows its error with the source `background activity <tab>`, which a valid value withdraws
    /// ([activity of a tab](../../../docs/spec/activity.md#activity-of-a-tab)).
    pub fn activity_event(&mut self, tab: &str, sidecar: &str, value: &Value) {
        let (found, error) = background_activity(sidecar, tab, value);
        match found {
            Some(found) => self.activities.background.insert(tab.to_string(), found),
            None => self.activities.background.remove(tab),
        };
        self.show_failure_once(&format!("background activity {tab}"), error);
    }

    /// activity_end ends the activity of the background session of the tab, which ended because the surface of the tab mounted or
    /// the tab left the window, and withdraws the error of its value.
    pub fn activity_end(&mut self, tab: &str) {
        self.activities.background.remove(tab);
        self.show_failure_once(&format!("background activity {tab}"), None);
    }

    /// take_project_activity takes the record `{revision, projects}` that the host sent with the event `project-activity` and keeps
    /// it when its revision is higher than that of the kept record; a value of another form fails with that value.
    pub fn take_project_activity(&mut self, published: &Value) -> Result<(), String> {
        let (Some(revision), Some(projects), Some(2)) = (
            published["revision"].as_u64(),
            published["projects"].as_object(),
            published.as_object().map(Map::len),
        ) else {
            return Err(format!(
                "project-activity: the event is not {{revision, projects}}: {published}"
            ));
        };
        if revision > self.activities.record.revision {
            self.activities.record = ProjectRecord {
                revision,
                projects: projects.clone(),
            };
        }
        Ok(())
    }

    /// forget_left_activities ends the followed values and the background activity of each tab that left every space of the
    /// projects of the window and withdraws the error of its values.
    pub fn forget_left_activities(&mut self) {
        let held: HashSet<String> = self.held_tab_ids().into_iter().collect();
        self.activities.statuses.retain(|tab, _| held.contains(tab));
        self.activities
            .background
            .retain(|tab, _| held.contains(tab));
        self.withdraw(|failure| {
            ["activity ", "background activity "]
                .iter()
                .find_map(|source| failure.place.strip_prefix(source))
                .is_some_and(|tab| !held.contains(tab))
        });
    }

    /// window_activities returns the activities of the projects of the window from the activity of each of their tabs
    /// ([activity of a card, a group card and a space](../../../docs/spec/activity.md#activity-of-a-card-a-group-card-and-a-space)).
    pub fn window_activities(&self) -> Result<WindowActivities, String> {
        let mut tabs = BTreeMap::new();
        for tab in self.activities.statuses.keys() {
            if let (Some(found), _) = self.surface_activity(tab) {
                tabs.insert(tab.clone(), found);
            }
        }
        // A tab of a background session has no mounted surface, so no status gives it an activity; its sidecar reports it.
        for (tab, found) in &self.activities.background {
            tabs.entry(tab.clone()).or_insert(*found);
        }
        let projects: Vec<(&str, &[Value])> = self
            .open
            .iter()
            .filter_map(|id| self.project(id))
            .map(|project| {
                (
                    project.id.as_str(),
                    project.record["spaces"]
                        .as_array()
                        .map_or(&[][..], Vec::as_slice),
                )
            })
            .collect();
        window_activity(&projects, &tabs)
    }

    /// activity_publications returns each publication `{id, spaces}` of the host call `projectActivity` that the activities of the
    /// projects of the window need since the last publication, and keeps them as published: a project whose spaces changed publishes
    /// them, an empty `spaces` withdraws a project that has none, and a project that was never published and has none publishes
    /// nothing. A project that left the window is not published again, since the host removes its entry with its release
    /// ([activity of a project](../../../docs/spec/activity.md#activity-of-a-project)).
    pub fn activity_publications(&mut self) -> Result<Vec<Value>, String> {
        let derived = self.window_activities()?;
        let open = self.open.clone();
        self.activities.published.retain(|id, _| open.contains(id));
        let mut publications = Vec::new();
        let held: Vec<String> = open
            .into_iter()
            .filter(|id| self.project(id).is_some())
            .collect();
        for id in &held {
            // default: a project without derived activities has the empty object of spaces.
            let spaces = derived.spaces.get(id).cloned().unwrap_or_else(|| json!({}));
            let published = self
                .activities
                .published
                .get(id)
                .cloned()
                // default: a project that was not published has published the empty object of spaces.
                .unwrap_or_else(|| json!({}));
            if spaces == published {
                continue;
            }
            self.activities.published.insert(id.clone(), spaces.clone());
            publications.push(json!({"id": id, "spaces": spaces}));
        }
        Ok(publications)
    }

    /// activity_state returns the value of `core.activity`, `{projects, tabs}`: the record of the project activities that the host
    /// sent and the activities of the tabs of the window ([status](../../../docs/spec/activity.md#status)).
    pub fn activity_state(&self) -> Result<Value, String> {
        Ok(json!({
            "projects": self.activities.record.projects,
            "tabs": self.window_activities()?.tabs,
        }))
    }

    /// project_activity returns the activity of the project id in the record of the host, None when it has none.
    pub fn project_activity(&self, id: &str) -> Option<&str> {
        self.activities.record.projects.get(id)?["activity"].as_str()
    }

    /// space_activity returns the activity of the space space of the project id in the record of the host, None when it has none.
    pub fn space_activity(&self, id: &str, space: &str) -> Option<&str> {
        self.activities.record.projects.get(id)?["spaces"][space]["activity"].as_str()
    }

    /// group_activity returns the activity of the group card group of the space space of the project id in the record of the host,
    /// None when it has none.
    pub fn group_activity(&self, id: &str, space: &str, group: &str) -> Option<&str> {
        self.activities.record.projects.get(id)?["spaces"][space]["groups"][group].as_str()
    }

    /// surface_activity returns the activity of the tab from the values of the statuses of its surface in the order of their
    /// declaration and the error of a value that is neither an activity nor null.
    fn surface_activity(&self, tab: &str) -> (Option<&'static str>, Option<String>) {
        let (Some((plugin, names)), Some(values)) =
            (self.activity_source(tab), self.activities.statuses.get(tab))
        else {
            return (None, None);
        };
        let statuses: Vec<(&str, Option<&Value>)> = names
            .iter()
            .map(|name| (name.as_str(), values.get(name)))
            .collect();
        tab_activity(&plugin, tab, &statuses)
    }

    /// tab_activity_of returns the activity of the tab, the activity of the statuses of its surface or else the activity of its
    /// background session, None when it has none ([activity of a tab](../../../docs/spec/activity.md#activity-of-a-tab)).
    pub fn tab_activity_of(&self, tab: &str) -> Option<&'static str> {
        self.surface_activity(tab)
            .0
            .or_else(|| self.activities.background.get(tab).copied())
    }

    /// activity_source returns the plugin of the tab and the statuses that it declares with `activity`, in the order of their
    /// declaration, or None for a tab that no space of the projects of the window holds or whose plugin the window did not load.
    fn activity_source(&self, tab: &str) -> Option<(String, Vec<String>)> {
        let held = self.held_tabs();
        let plugin = held.iter().find(|held| held["id"] == tab)?["plugin"].as_str()?;
        let loaded = self.plugins.iter().find(|loaded| loaded.id == plugin)?;
        Some((plugin.to_string(), loaded.activities.clone()))
    }

    /// held_tab_ids returns the ids of the stored tabs of every space of the projects of the window.
    fn held_tab_ids(&self) -> Vec<String> {
        self.held_tabs()
            .iter()
            .filter_map(|tab| tab["id"].as_str().map(str::to_string))
            .collect()
    }

    /// show_activity_error shows text, the error of the activity values of the statuses of the surface of the tab, with the source
    /// `activity <tab>`, or withdraws it for None.
    fn show_activity_error(&mut self, tab: &str, text: Option<String>) {
        self.show_failure_once(&format!("activity {tab}"), text);
    }

    /// show_failure_once shows text with the source place in place of an earlier one, keeps an error of the same text as it is
    /// shown, and withdraws the error of place for None.
    fn show_failure_once(&mut self, place: &str, text: Option<String>) {
        if let Some(text) = &text
            && self
                .failures
                .iter()
                .any(|failure| failure.place == place && failure.text == *text)
        {
            return;
        }
        self.withdraw(|failure| failure.place == place);
        if let Some(text) = text {
            self.fail(place, text);
        }
    }
}
