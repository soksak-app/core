//! The core statuses of the plugin processes of a window ([plugin processes](../../../docs/spec/plugin-processes.md)): the commands
//! that the views of each plugin have not answered, `core.plugin.open-calls`, the losses of each plugin, `core.plugin.losses`, and the
//! responsiveness of each view, `core.plugin.views`, as `packages/workbench-mygo/src/plugin_processes.go` holds them.

use std::collections::{HashMap, VecDeque};

use serde_json::{Value, json};

/// ENDED_CALLS_KEPT is the number of ended commands of the views whose replies are still recognized as late, as `ENDED_CALLS_KEPT`
/// of `packages/plugin-api/calls.js` holds it.
const ENDED_CALLS_KEPT: usize = 256;

/// OpenCall is a command that the view of surface has not answered: its request id, its plugin and the time of its start in
/// milliseconds since the epoch.
#[derive(Clone, Debug, PartialEq)]
struct OpenCall {
    surface: String,
    id: u64,
    plugin: String,
    started: u64,
}

/// Loss is the row of `core.plugin.losses` of a plugin: the presentation waits that ended without the presentation of its view,
/// the replies that came after their command ended, and the commands whose view ended before it replied.
#[derive(Clone, Debug, PartialEq)]
struct Loss {
    plugin: String,
    abandoned: u64,
    late_replies: u64,
    peer_lost: u64,
}

/// ViewRow is the row of `core.plugin.views` of the view of surface: its plugin and whether it answers the responsiveness check of
/// WebKit.
#[derive(Clone, Debug, PartialEq)]
struct ViewRow {
    plugin: String,
    surface: String,
    responsive: bool,
}

/// PluginProcesses holds the plugin of each view that registered a command, the open commands in the order of their start, the
/// commands that ended last, the losses of each plugin in the order of their first count and the responsiveness of each view in the
/// order of its first notice.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PluginProcesses {
    plugins: HashMap<String, String>,
    calls: Vec<OpenCall>,
    ended: VecDeque<(String, u64, String)>,
    losses: Vec<Loss>,
    views: Vec<ViewRow>,
}

impl PluginProcesses {
    /// view_plugin keeps plugin as the plugin of the view of surface, which registered a command.
    pub fn view_plugin(&mut self, surface: &str, plugin: &str) {
        self.plugins.insert(surface.to_string(), plugin.to_string());
    }

    /// plugin_of returns the plugin of the view of surface that registered a command, or None.
    pub fn plugin_of(&self, surface: &str) -> Option<&str> {
        self.plugins.get(surface).map(String::as_str)
    }

    /// open_call records the command id that the window delivered to the view of surface of plugin at started.
    pub fn open_call(&mut self, surface: &str, id: u64, plugin: &str, started: u64) {
        self.calls.push(OpenCall {
            surface: surface.to_string(),
            id,
            plugin: plugin.to_string(),
            started,
        });
    }

    /// close_call ends the open command id of surface: its reply, its refusal or the end of its view ended it. The window keeps the
    /// last [ENDED_CALLS_KEPT] ended commands, whose replies are late.
    pub fn close_call(&mut self, surface: &str, id: u64) {
        let Some(at) = self
            .calls
            .iter()
            .position(|call| call.surface == surface && call.id == id)
        else {
            return;
        };
        let call = self.calls.remove(at);
        self.ended.push_back((call.surface, call.id, call.plugin));
        if self.ended.len() > ENDED_CALLS_KEPT {
            self.ended.pop_front();
        }
    }

    /// peer_lost ends the open command id of surface whose view ended before it replied, and counts it as a loss of its plugin.
    pub fn peer_lost(&mut self, surface: &str, id: u64) {
        let plugin = self
            .calls
            .iter()
            .find(|call| call.surface == surface && call.id == id)
            .map(|call| call.plugin.clone());
        if let Some(plugin) = plugin {
            self.loss(&plugin).peer_lost += 1;
            self.close_call(surface, id);
        }
    }

    /// late_reply counts the reply to the ended command id of surface as a late reply of its plugin and returns true, or returns
    /// false for a command that the window does not know as ended.
    pub fn late_reply(&mut self, surface: &str, id: u64) -> bool {
        let plugin = self
            .ended
            .iter()
            .find(|(ended, at, _)| ended == surface && *at == id)
            .map(|(_, _, plugin)| plugin.clone());
        match plugin {
            Some(plugin) => {
                self.loss(&plugin).late_replies += 1;
                true
            }
            None => false,
        }
    }

    /// abandoned counts a presentation wait of the view of plugin that ended without its presentation.
    pub fn abandoned(&mut self, plugin: &str) {
        self.loss(plugin).abandoned += 1;
    }

    /// responsive records whether the view of surface of plugin answers the responsiveness check.
    pub fn responsive(&mut self, surface: &str, plugin: &str, responsive: bool) {
        match self.views.iter_mut().find(|row| row.surface == surface) {
            Some(row) => row.responsive = responsive,
            None => self.views.push(ViewRow {
                plugin: plugin.to_string(),
                surface: surface.to_string(),
                responsive,
            }),
        }
    }

    /// keep_views keeps the view of each surface for which placed is true and forgets the others, whose surface closed.
    pub fn keep_views(&mut self, placed: impl Fn(&str) -> bool) {
        self.views.retain(|row| placed(&row.surface));
        self.plugins.retain(|surface, _| placed(surface));
    }

    /// loss returns the row of plugin, which its first count adds.
    fn loss(&mut self, plugin: &str) -> &mut Loss {
        let at = match self.losses.iter().position(|row| row.plugin == plugin) {
            Some(at) => at,
            None => {
                self.losses.push(Loss {
                    plugin: plugin.to_string(),
                    abandoned: 0,
                    late_replies: 0,
                    peer_lost: 0,
                });
                self.losses.len() - 1
            }
        };
        &mut self.losses[at]
    }

    /// open_calls returns `core.plugin.open-calls`: `{plugin, count, oldestStartedAt}` of each plugin with an open command, in the
    /// order of the start of its oldest one.
    pub fn open_calls(&self) -> Value {
        let mut rows: Vec<(String, u64, u64)> = Vec::new();
        for call in &self.calls {
            match rows
                .iter_mut()
                .find(|(plugin, _, _)| *plugin == call.plugin)
            {
                Some(row) => row.1 += 1,
                None => rows.push((call.plugin.clone(), 1, call.started)),
            }
        }
        Value::Array(
            rows.into_iter()
                .map(|(plugin, count, started)| {
                    json!({"plugin": plugin, "count": count, "oldestStartedAt": started})
                })
                .collect(),
        )
    }

    /// losses returns `core.plugin.losses`: `{plugin, abandoned, lateReplies, peerLost}` of each plugin with a loss.
    pub fn losses(&self) -> Value {
        Value::Array(
            self.losses
                .iter()
                .map(|row| {
                    json!({"plugin": row.plugin, "abandoned": row.abandoned, "lateReplies": row.late_replies, "peerLost": row.peer_lost})
                })
                .collect(),
        )
    }

    /// views returns `core.plugin.views`: `{plugin, surface, responsive}` of each view that the host reported.
    pub fn views(&self) -> Value {
        Value::Array(
            self.views
                .iter()
                .map(|row| json!({"plugin": row.plugin, "surface": row.surface, "responsive": row.responsive}))
                .collect(),
        )
    }
}
