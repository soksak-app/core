//! The tab files of the surfaces of a window, `tab-files/<surface>/` ([data files](../../../docs/spec/native-surfaces.md#data-files),
//! [persistence](../../../docs/spec/projects.md#persistence)): the data files that a view names with `tab: true` live as long as the tab
//! state of its surface, so the window removes the folder of a surface on the paths that remove the entry of its tab state: after the
//! layout write that drops its tab, with the folders of the tab overlays of that tab, at the end of a modal, and by the reconciliation at
//! load. `core.modal.place` moves the folder of a modal to its new tab. The model queues these operations, and the shell sends them in
//! [ORDER], in which the tab file calls of the views run too, so a call of the files of a placed modal reaches the host after the move.

use std::collections::HashSet;

use serde_json::{Value, json};

use crate::{
    events::Event,
    placement::{SurfaceKind, declared_overlay},
    shell::Model,
    tab_state::stored_surface_kept,
};

/// ORDER is the order of the calls of the folders of the tab files and of the tab file calls of the views.
pub const ORDER: &str = "tab-files";

/// Operation is one operation of the folders of the tab files that the window queued for the host.
#[derive(Clone, Debug, PartialEq)]
pub enum Operation {
    /// Reconcile lists the folders and removes those of the surfaces that the layouts of the workspace do not keep, each after its
    /// event `workbench.tab.files.orphan`.
    Reconcile,
    /// Dropped lists the folders and removes those of the tabs and of their tab overlays.
    Dropped(Vec<String>),
    /// Remove removes the folder of a surface, the end of a modal.
    Remove(String),
    /// Move moves the folder of a modal to the tab that `core.modal.place` made of it.
    Move { from: String, to: String },
}

/// TabFiles holds the operations that the window queued and whether it reconciled the folders at load.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TabFiles {
    pending: Vec<Operation>,
    reconciled: bool,
}

impl TabFiles {
    /// take_pending returns the queued operations in their order and empties the queue.
    pub fn take_pending(&mut self) -> Vec<Operation> {
        std::mem::take(&mut self.pending)
    }
}

/// listed reads the answer of `workspace {kind: "tabFiles"}`, the surface ids that have a folder.
pub fn listed(answer: &Value) -> Result<Vec<String>, String> {
    answer
        .as_array()
        .and_then(|items| {
            items
                .iter()
                .map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .ok_or_else(|| format!("workspace tabFiles answered {answer}, not a list of surface ids"))
}

/// dropped returns the listed surfaces that are one of tabs or a tab overlay `overlay/<tab>/<overlay>` of one, whose last `/` ends the
/// tab id.
pub fn dropped(listed: &[String], tabs: &[String]) -> Vec<String> {
    let tabs: HashSet<&str> = tabs.iter().map(String::as_str).collect();
    listed
        .iter()
        .filter(|surface| {
            tabs.contains(surface.as_str())
                || surface
                    .strip_prefix("overlay/")
                    .and_then(|rest| rest.rsplit_once('/'))
                    .is_some_and(|(tab, _)| tabs.contains(tab))
        })
        .cloned()
        .collect()
}

/// remove_call is the host call that removes the folder of surface.
pub fn remove_call(surface: &str) -> Value {
    json!({"kind": "tabFilesRemove", "tab": surface})
}

impl Model {
    /// queue_tab_files_reconcile queues the reconcile of the folders once, when the window holds the projects of the workspace, as the tab state
    /// store is reconciled ([reconcile_tab_states](Model::reconcile_tab_states)).
    pub fn queue_tab_files_reconcile(&mut self) {
        if self.tab_files.reconciled || !(self.projects_read || !self.projects.is_empty()) {
            return;
        }
        self.tab_files.reconciled = true;
        self.tab_files.pending.push(Operation::Reconcile);
    }

    /// drop_tab_files queues the removal of the folders of the tabs and of their tab overlays after the layout write that dropped them.
    pub fn drop_tab_files(&mut self, tabs: &[String]) {
        if !tabs.is_empty() {
            self.tab_files
                .pending
                .push(Operation::Dropped(tabs.to_vec()));
        }
    }

    /// end_tab_files queues the removal of the folder of a modal that ended, or its move to the tab to that `core.modal.place` made of
    /// it, which starts with its tab state.
    pub fn end_tab_files(&mut self, modal: &str, to: Option<&str>) {
        let operation = match to {
            Some(to) => Operation::Move {
                from: modal.to_string(),
                to: to.to_string(),
            },
            None => Operation::Remove(modal.to_string()),
        };
        self.tab_files.pending.push(operation);
    }

    /// tab_files_removals queues the removal of the folder of each surface, which a listing found.
    pub fn tab_files_removals(&mut self, surfaces: Vec<String>) {
        self.tab_files
            .pending
            .extend(surfaces.into_iter().map(Operation::Remove));
    }

    /// keeps_tab_files returns whether the view of the surface of call keeps tab files: a surface that keeps an entry in the tab state
    /// store, a tab or a modal of a plugin that declares `surface.unload` and a tab overlay that declares state; a dialog and a service
    /// keep neither ([data files](../../../docs/spec/native-surfaces.md#data-files)).
    pub fn keeps_tab_files(&self, call: &crate::view_calls::Call) -> bool {
        let unload = self.keeps_label(&call.plugin);
        if self.modals.iter().any(|modal| modal.tab == call.surface) {
            return unload;
        }
        match self.surface_kind(&call.surface) {
            SurfaceKind::Tab => unload,
            SurfaceKind::Overlay => self
                .overlay_parts(&call.surface)
                .and_then(|(_, name)| declared_overlay(self, name))
                .is_some_and(|(_, overlay)| overlay.state.is_some()),
            SurfaceKind::Dialog | SurfaceKind::Service => false,
        }
    }

    /// orphan_tab_files returns the listed surfaces that the layouts of the workspace do not keep, by the rule of the tab state store
    /// ([stored_surface_kept]), each with its event `workbench.tab.files.orphan`; a layout that the window cannot read keeps every folder
    /// and fails at the place `tab files`.
    pub fn orphan_tab_files(&mut self, listed: &[String]) -> Result<Vec<String>, String> {
        let (tabs, cards) = self.held_surfaces()?;
        let orphans: Vec<String> = listed
            .iter()
            .filter(|surface| !stored_surface_kept(&tabs, &cards, surface))
            .cloned()
            .collect();
        for surface in &orphans {
            self.events.push(Event::now(
                "info",
                "workbench.tab.files.orphan",
                json!({"surface": surface}),
            ));
        }
        Ok(orphans)
    }
}
