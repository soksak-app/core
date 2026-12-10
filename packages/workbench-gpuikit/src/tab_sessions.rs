//! The tab sessions of a window, `tab-sessions/<tab>.json` ([memory saver](../../../docs/spec/plugins.md#memory-saver),
//! [persistence](../../../docs/spec/projects.md#persistence)): the session history (`interactionState`) of the document regions of
//! each tab, which the workspace operations `tabSession` and `tabSessionPut` of the host read and write. A navigation commit of a
//! region writes the session of its tab after [DELAY], an unload and the close of the window write it before the regions close, a
//! restore reads it when it begins, and the first attach of a region after a restore or a restart passes the stored session once.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
    time::Duration,
};

use serde_json::{Map, Value, json};

use crate::{events::Event, shell::Model};

/// DELAY is the time between a navigation commit and the write of the session of its tab, so the session of a tab is written at most
/// once per second; it is a timer, because the passing of time has no event source.
pub const DELAY: Duration = Duration::from_secs(1);

/// LIMIT is the largest decoded size of the session of one region that the store keeps, 1 MiB.
pub const LIMIT: usize = 1 << 20;

/// Stored holds the sessions that the files of the tabs stored, by tab and region, for the tabs whose file the window read: an attach
/// takes the session of its region, so each session restores once. The calls of the views read it in their order on another thread.
pub type Stored = Arc<Mutex<BTreeMap<String, BTreeMap<String, String>>>>;

/// TabSessions is what the window keeps of the tab sessions: the stored sessions that no attach took yet, the history of the last
/// document state of each region, by tab and region, and the tabs whose navigation waits for the write of their session.
#[derive(Debug, Default)]
pub struct TabSessions {
    pub stored: Stored,
    histories: BTreeMap<(String, String), Value>,
    pending: BTreeSet<String>,
}

/// Attached is the result of the attach of a document region: the reply of the host, whether the region restored a stored session,
/// the refusal of that session by the region, and the failure of the read of the file.
#[derive(Debug)]
pub struct Attached {
    pub reply: Result<Value, String>,
    pub history: bool,
    pub refused: Option<String>,
    pub unread: Option<String>,
}

/// Captured is the result of a read of the regions of a tab and the write of its session: the regions whose session exceeds [LIMIT],
/// each with its decoded size, and the size of the written file, None when no region had a session; an error ends the capture.
#[derive(Debug)]
pub struct Captured {
    pub dropped: Vec<(String, usize)>,
    pub stored: Option<u64>,
}

/// navigation returns the part of the history of a document state that a navigation commit changes, the index and the addresses of the
/// entries, so a changed title alone is no navigation; None for a state without a history.
fn navigation(state: &Value) -> Option<Value> {
    let history = state.get("history")?;
    let urls: Vec<Value> = history["entries"]
        .as_array()?
        .iter()
        .map(|entry| entry["url"].clone())
        .collect();
    Some(json!({"index": history["index"], "urls": urls}))
}

/// decoded returns the decoded size of the base64 text session.
fn decoded(session: &str) -> usize {
    let padding = session
        .bytes()
        .rev()
        .take_while(|byte| *byte == b'=')
        .count();
    (session.len() / 4 * 3).saturating_sub(padding)
}

/// read reads the file of the tab tab through calls and returns the session of each of its regions; a tab without a file has none.
fn read(calls: &crate::host_calls::Calls, tab: &str) -> Result<BTreeMap<String, String>, String> {
    let document = calls("workspace", json!({"kind": "tabSession", "tab": tab}))?;
    let Some(regions) = document.get("regions") else {
        return Ok(BTreeMap::new());
    };
    let regions = regions
        .as_object()
        .ok_or_else(|| format!("tab session of {tab}: regions is not an object"))?;
    regions
        .iter()
        .map(|(name, region)| {
            region["session"]
                .as_str()
                .map(|session| (name.clone(), session.to_string()))
                .ok_or_else(|| format!("tab session of {tab}: region {name} has no session"))
        })
        .collect()
}

/// seed reads the file of the tab tab through calls when the restore of the tab begins and keeps its sessions for the attaches of its
/// regions, in place of what an earlier read kept, and returns whether the file stores a session; a file that does not read keeps no
/// session, and its error is returned.
pub fn seed(stored: &Stored, calls: &crate::host_calls::Calls, tab: &str) -> Result<bool, String> {
    let (sessions, read) = match read(calls, tab) {
        Ok(sessions) => (sessions, Ok(())),
        Err(error) => (BTreeMap::new(), Err(error)),
    };
    let history = !sessions.is_empty();
    stored
        .lock()
        // default: a lock that a panic of another call poisoned still holds the sessions, which stay valid.
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(tab.to_string(), sessions);
    read.map(|()| history)
}

/// attach attaches the document region document of the surface surface through calls: the first attach of a region of a tab reads
/// the file of the tab once, and a region whose session the file stores attaches with it as `interactionState`; a region that
/// refuses it attaches again without it. A file that does not read attaches the region without a session.
pub fn attach(
    stored: &Stored,
    calls: &crate::host_calls::Calls,
    surface: &str,
    document: &str,
) -> Attached {
    // default: a lock that a panic of another call poisoned still holds the sessions, which stay valid.
    let known = stored
        .lock()
        // default: a lock poisoned by a panic still holds sessions that stay valid.
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .contains_key(surface);
    let mut unread = None;
    if !known {
        // silent: a failed read is kept in unread and reported by the attach result.
        let sessions = read(calls, surface).unwrap_or_else(|error| {
            unread = Some(error);
            BTreeMap::new()
        });
        stored
            .lock()
            // default: a lock poisoned by a panic still holds sessions that stay valid.
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .entry(surface.to_string())
            .or_insert(sessions);
    }
    let session = stored
        .lock()
        // default: a lock poisoned by a panic still holds sessions that stay valid.
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get_mut(surface)
        .and_then(|sessions| sessions.remove(document));
    let plain = json!({"surface": surface, "document": document});
    let Some(session) = session else {
        return Attached {
            reply: calls("documentAttach", plain),
            history: false,
            refused: None,
            unread,
        };
    };
    let restoring = json!({"surface": surface, "document": document, "interactionState": session});
    match calls("documentAttach", restoring) {
        Ok(reply) => Attached {
            reply: Ok(reply),
            history: true,
            refused: None,
            unread,
        },
        Err(refused) => Attached {
            reply: calls("documentAttach", plain),
            history: false,
            refused: Some(format!("document region {document}: {refused}")),
            unread,
        },
    }
}

/// capture reads the `interactionState` of each document region documents of the tab tab through calls and writes the session of the
/// tab with `tabSessionPut`; a region without a state and a region above [LIMIT] are left out, and a tab without a session writes
/// nothing. A read or a write that fails ends the capture with its error.
pub fn capture(
    calls: &crate::host_calls::Calls,
    tab: &str,
    documents: &[String],
) -> Result<Captured, String> {
    let mut regions = Map::new();
    let mut dropped = Vec::new();
    for document in documents {
        let state = calls(
            "documentInteractionState",
            json!({"surface": tab, "document": document}),
        )
        .map_err(|error| format!("document region {document}: {error}"))?;
        let Some(session) = state.as_str().filter(|session| !session.is_empty()) else {
            continue;
        };
        match decoded(session) {
            bytes if bytes > LIMIT => dropped.push((document.clone(), bytes)),
            _ => {
                regions.insert(document.clone(), json!({"session": session}));
            }
        }
    }
    if regions.is_empty() {
        return Ok(Captured {
            dropped,
            stored: None,
        });
    }
    let put = calls(
        "workspace",
        json!({"kind": "tabSessionPut", "tab": tab, "regions": regions}),
    )?;
    let bytes = put
        .as_u64()
        .ok_or_else(|| format!("tabSessionPut of {tab} answered no size"))?;
    Ok(Captured {
        dropped,
        stored: Some(bytes),
    })
}

impl TabSessions {
    /// navigated takes the document state of a region of a tab, `{surface, document, state}`, and returns whether its history is a
    /// navigation commit, a changed index or address list, which makes the session of the tab wait for its write.
    pub fn navigated(&mut self, event: &Value) -> bool {
        let (Some(tab), Some(document), Some(navigation)) = (
            event["surface"].as_str(),
            event["document"].as_str(),
            navigation(&event["state"]),
        ) else {
            return false;
        };
        let key = (tab.to_string(), document.to_string());
        if self.histories.get(&key) == Some(&navigation) {
            return false;
        }
        self.histories.insert(key, navigation);
        self.pending.insert(tab.to_string());
        true
    }

    /// take_pending returns the tabs whose session waits for its write, and ends their wait.
    pub fn take_pending(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pending).into_iter().collect()
    }

    /// written forgets the stored sessions of the tab tab that no attach took: a write replaced its file, so the next restore reads it
    /// again.
    pub fn written(&mut self, tab: &str) {
        self.stored
            .lock()
            // default: a lock poisoned by a panic still holds sessions that stay valid.
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(tab);
    }

    /// forget forgets the histories and the waits of the regions of each tab that keep does not hold.
    pub fn forget(&mut self, keep: impl Fn(&str) -> bool) {
        self.histories.retain(|(tab, _), _| keep(tab));
        self.pending.retain(|tab| keep(tab));
    }
}

impl Model {
    /// session_captured takes the capture of the session of the tab tab: each region above [LIMIT] is the event
    /// `workbench.tab.session.dropped` at level `warn`, and a written file the event `workbench.tab.session.stored` at level `debug`.
    pub(crate) fn session_captured(&mut self, tab: &str, captured: &Captured) {
        for (region, bytes) in &captured.dropped {
            self.events.push(Event::now(
                "warn",
                "workbench.tab.session.dropped",
                json!({"tab": tab, "region": region, "bytes": bytes}),
            ));
        }
        if let Some(bytes) = captured.stored {
            self.events.push(Event::now(
                "debug",
                "workbench.tab.session.stored",
                json!({"tab": tab, "bytes": bytes}),
            ));
        }
    }
}
