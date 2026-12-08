//! The recovery of the owned sessions at the start of a window ([owned sessions](../../../docs/spec/persistent-services.md#owned-sessions)):
//! the window reads the sessions that each persistent sidecar of a plugin with `sessions` holds with `sidecarSessions`, adopts each
//! session whose owner surface is a surface of the window, ends each other session with the reason `plugin-absent` or
//! `owner-absent`, leaves the sessions of the services of other windows to those windows, and then sends the retain snapshot
//! `sidecarsRetain` of the surfaces of every layout. The window sends the snapshot again after a tab leaves its last layout, after
//! it closes a space and after a project leaves the registry
//! ([closing and recovery](../../../docs/spec/persistent-services.md#closing-and-recovery)).

use std::collections::{BTreeSet, HashSet};

use serde_json::{Value, json};

use crate::{
    events::Event,
    layout::spaces::{space_tab_ids, space_tabs},
    owned_sessions::{OwnedSession, SessionInput, SessionSend, Taken},
    placement::{SERVICE, SurfaceKind, overlay_id},
    shell::Model,
};

/// Recovery is what the window sends after it took the listings of the sidecars: the pairs of a sidecar and an owner surface whose
/// messages the window starts to receive for an adopted session, the end of each session that it does not adopt with its reason,
/// and whether the listings were taken, after which the retain follows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recovery {
    pub listens: Vec<(String, String)>,
    pub ends: Vec<(SessionSend, String)>,
    pub due: bool,
}

impl Model {
    /// session_sidecars returns the sidecars of the plugins that declare `sessions`, in name order, each once.
    pub fn session_sidecars(&self) -> Vec<String> {
        self.sessions
            .plugins
            .values()
            .flatten()
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    /// adopt_sessions takes listed, the answer `{sessions}` of `sidecarSessions` of sidecar, entry by entry in order. An entry whose
    /// plugin is not an installed plugin that declares sessions of the sidecar ends with `plugin-absent`. An entry whose owner is
    /// the service of another window is neither adopted nor ended. An entry whose owner is a tab of a layout of a project of the
    /// workspace, the surface of an overlay that such a tab stores, or the service of a loaded plugin in this window, is adopted as a session of its plugin with the program state,
    /// the params, the input and the flags `deferred` and `started` of the entry; each other entry ends with `owner-absent`. A session that the
    /// window holds already is left as it is. An answer of another form is refused with what it holds.
    pub fn adopt_sessions(&mut self, sidecar: &str, listed: &Value) -> Result<(), String> {
        let entries = listed["sessions"].as_array().ok_or_else(|| {
            format!("sidecarSessions {sidecar} answered {listed}, not {{sessions}}")
        })?;
        let surfaces = self.layout_surfaces()?;
        for entry in entries {
            let text = |member: &str| {
                entry[member]
                    .as_str()
                    .filter(|text| !text.is_empty())
                    .map(str::to_string)
                    .ok_or_else(|| {
                        format!("sidecarSessions {sidecar}: the {member} of {entry} is no text")
                    })
            };
            let (session, owner, plugin) = (text("session")?, text("surface")?, text("plugin")?);
            if self
                .sessions
                .open
                .iter()
                .any(|open| open.session == session)
            {
                continue;
            }
            let declares = self
                .sessions
                .plugins
                .get(&plugin)
                .is_some_and(|sidecars| sidecars.iter().any(|name| name == sidecar));
            let owned = match SurfaceKind::of(&owner) {
                SurfaceKind::Service => {
                    let (window, of) = owner[SERVICE.len()..]
                        .split_once('/')
                        // default: a service id without a window and a plugin names no service of a loaded plugin.
                        .unwrap_or_default();
                    if declares && window != self.window {
                        continue;
                    }
                    self.plugins
                        .iter()
                        .any(|loaded| loaded.id == of && loaded.service.is_some())
                }
                // An overlay that a tab of a layout stores returns with its tab.
                SurfaceKind::Overlay | SurfaceKind::Tab => surfaces.contains(&owner),
            };
            let reason = match (declares, owned) {
                (false, _) => "plugin-absent",
                (true, false) => "owner-absent",
                (true, true) => {
                    let pair = (sidecar.to_string(), owner.clone());
                    if !self.sessions.listened.contains(&pair)
                        && !self.sessions.recovery.listens.contains(&pair)
                    {
                        self.sessions.recovery.listens.push(pair);
                    }
                    // default: the host refuses an entry whose deferred or started is no boolean, so each entry has both.
                    let flag = |member: &str| entry[member].as_bool().unwrap_or_default();
                    self.sessions.open.push(OwnedSession {
                        session,
                        plugin,
                        sidecar: sidecar.to_string(),
                        owner,
                        program: entry["program"].as_str().map(str::to_string),
                        params: entry["params"].clone(),
                        input: match entry.get("input") {
                            // default: the service lists input only for a session whose open declared it, so an entry without it
                            // has the default input.
                            None => SessionInput::default(),
                            Some(input) => SessionInput::of(input).ok_or_else(|| {
                                format!("sidecarSessions {sidecar}: the input of {entry} is not {{steer, sendNow?}} with non-empty texts")
                            })?,
                        },
                        deferred: flag("deferred"),
                        started: flag("started"),
                    });
                    continue;
                }
            };
            let end = SessionSend {
                sidecar: sidecar.to_string(),
                owner,
                bodies: vec![(
                    json!({"operation": "end", "session": session}),
                    self.session_cid()?,
                )],
                listen: false,
                taken: Taken::End { session },
            };
            self.sessions.recovery.ends.push((end, reason.to_string()));
        }
        Ok(())
    }

    /// recovered_end publishes `workbench.session.end` with reason for session, a session that the recovery ended.
    pub fn recovered_end(&mut self, session: &str, reason: &str) {
        self.events.push(Event::now(
            "info",
            "workbench.session.end",
            json!({"session": session, "reason": reason}),
        ));
    }

    /// retained_surfaces returns the retain snapshot `{surface, root, plugin}` of each tab of every space of every project of the
    /// workspace, with the root of its project, each followed by the surface of each overlay that the tab stores in its member
    /// `overlays` or `overlay`, once, with the plugin whose id the overlay name holds before its last `.`
    /// ([owned sessions](../../../docs/spec/persistent-services.md#owned-sessions)). It refuses a layout that it cannot read,
    /// because a partial snapshot would close the sessions of the surfaces that it leaves out.
    pub fn retained_surfaces(&self) -> Result<Vec<Value>, String> {
        let mut surfaces = Vec::new();
        for project in &self.projects {
            let mut tabs = space_tabs(&project.record)
                .map_err(|error| format!("project {}: {error}", project.id))?;
            // The tab of a layer is a tab of its space that no card holds while it is a layer ([layers](crate::layers)).
            tabs.extend(
                self.layers
                    .iter()
                    .filter(|layer| layer.project == project.id)
                    .map(|layer| layer.tab.clone()),
            );
            for tab in tabs {
                surfaces.push(
                    json!({"surface": tab["id"], "root": project.root, "plugin": tab["plugin"]}),
                );
                let id = tab["id"].as_str().ok_or_else(|| {
                    format!("project {}: the tab {tab} has no text id", project.id)
                })?;
                let mut stored: Vec<&str> = Vec::new();
                let names = tab["overlays"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .chain(tab.get("overlay"));
                for name in names {
                    // The stored layout refuses a member overlay or overlays that is not an overlay name
                    // (`tab <id> member overlay is invalid`), so each name is a text `<plugin id>.<id>`.
                    let Some((name, plugin)) = name
                        .as_str()
                        .and_then(|name| name.rsplit_once('.').map(|(plugin, _)| (name, plugin)))
                    else {
                        return Err(format!(
                            "project {}: tab {id} stores the overlay {name}, which is no overlay name",
                            project.id
                        ));
                    };
                    if !stored.contains(&name) {
                        stored.push(name);
                        surfaces.push(json!({"surface": overlay_id(id, name), "root": project.root, "plugin": plugin}));
                    }
                }
            }
        }
        Ok(surfaces)
    }

    /// leave_projects makes a retain due when one of the projects that the window held, by their ids held, is not among the projects
    /// of the workspace: the tabs of its layouts left every layout.
    pub fn leave_projects(&mut self, held: &[String]) {
        if held
            .iter()
            .any(|id| !self.projects.iter().any(|project| &project.id == id))
        {
            self.sessions.retain = true;
        }
    }

    /// layout_surfaces returns the ids of the surfaces of the retain snapshot: the tabs of every space of every project of the
    /// workspace and the overlays that they store.
    fn layout_surfaces(&self) -> Result<HashSet<String>, String> {
        Ok(self
            .retained_surfaces()?
            .into_iter()
            .filter_map(|surface| surface["surface"].as_str().map(str::to_string))
            .collect())
    }
}

/// left_layouts returns whether the layout write after drops a tab or a space that the layout write before of the same project
/// holds ([Model::layout_write](crate::shell::Model::layout_write)): a tab that left its last layout or a closed space. A layout
/// that cannot be read counts as dropping, because the retain that follows reads every layout and shows its error.
pub fn left_layouts(before: &Value, after: &Value) -> bool {
    let spaces = |write: &Value| -> Option<Vec<Value>> {
        let spaces = write["patch"]["spaces"].as_array()?;
        Some(spaces.iter().map(|space| space["id"].clone()).collect())
    };
    let (Ok(held), Ok(kept), Some(held_spaces), Some(kept_spaces)) = (
        space_tab_ids(&before["patch"]),
        space_tab_ids(&after["patch"]),
        spaces(before),
        spaces(after),
    ) else {
        return true;
    };
    held.iter().any(|tab| !kept.contains(tab))
        || held_spaces.iter().any(|space| !kept_spaces.contains(space))
}
