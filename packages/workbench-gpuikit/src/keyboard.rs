//! The keyboard of a window of the gpuikit workbench
//! ([the keyboard follows the focus ring](../../../docs/spec/exposure.md#the-keyboard-follows-the-focus-ring)): the surface that
//! holds the keyboard is the active surface of the card with the focus ring, the overlay that its active tab shows or that tab, and
//! the workbench holds it while the window shows no work screen or the focused card shows no view
//! ([keyboard of a surface](../../../docs/spec/native-surfaces.md#keyboard-of-a-surface)).

use crate::shell::{Model, Screen};

/// Keyboard is the state of the keyboard calls of a window: sent, the surface of the last call `surfaceFocus`, None for the workbench;
/// after, the surface that the host did not hold when the focus ring moved to it, whose call follows the placements that show it;
/// and running, whether a keyboard call runs, while which the window starts no placement.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keyboard {
    pub sent: Option<String>,
    pub after: Option<String>,
    pub running: bool,
}

impl Model {
    /// keyboard_surface returns the surface that holds the keyboard of the window: the first surface of the seat of the active tab of
    /// the focused card of the shown space, the overlay that the tab shows before the tab, when that tab is a tab of a loaded plugin
    /// with a surface; None, the workbench, while the window shows the project home or the settings tab, while the space has no
    /// focused card and for a card whose active tab shows no view.
    pub fn keyboard_surface(&self) -> Option<String> {
        if self.screen() != Screen::Work {
            return None;
        }
        let seat = match self.focused_seat() {
            Ok(seat) => seat,
            // silent: the reader of the project refused a space whose state does not read and showed that error, so no card holds
            // the focus ring.
            Err(_) => return None,
        };
        let tab = seat.last()?;
        // A tab whose stored params do not match its plugin shows the placeholder `params` and has no view to take the keys.
        let viewed = self.held_tabs().iter().any(|held| {
            held["id"] == tab.as_str()
                && held["plugin"].as_str().is_some_and(|plugin| {
                    self.plugins
                        .iter()
                        .any(|loaded| loaded.surface && loaded.id == plugin)
                })
                && self.stored_params_problem(held).is_none()
        });
        match viewed {
            true => seat.first().cloned(),
            false => None,
        }
    }

    /// keyboard_modal returns the open dialog, or else the shown modal, a dialog surface, which keeps the keyboard while it is open, so
    /// a move of the focus ring moves no keyboard and the decided call of a release names it
    /// ([dialogs](../../../docs/spec/plugins.md#dialogs)).
    pub fn keyboard_modal(&self) -> Option<String> {
        match &self.dialog {
            Some(dialog) => Some(dialog.surface.clone()),
            None => self.modals.first().map(|modal| modal.tab.clone()),
        }
    }
}
