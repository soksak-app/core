//! Checks the dialog that a workbench draws itself and reports with setDialogBackground: it is a claim of the workbench beside
//! the modal web view and the dialog surface, the start of a new workbench ends it, and its end keeps the dialog of another
//! owner (docs/spec/native-surfaces.md#regions).

use super::{Overlay, open_for_test};
use crate::surfaces::Rect;
use crate::top_layer::holds;

// A workbench's dialog claim belongs to that workbench, not to the persistent native window, so its successor does not inherit
// a claim that no longer exists: the regions lose the blur and a region made afterwards starts without it.
// contract: modal.workbench-dialog.new-workbench-ends-the-claim
#[test]
fn a_workbench_starting_ends_its_predecessors_dialog_background() {
    let overlay = Overlay::default();
    overlay.set_workbench_dialog(true);
    assert!(
        overlay.dialog() && overlay.background_of("tab-old"),
        "the dialog of the workbench blurs the regions of the window"
    );
    // The start of a main page ends the dialogs of the earlier workbench (windows::page_started).
    overlay.end_dialog();
    assert!(
        !overlay.dialog(),
        "the successor inherited its predecessor's dialog claim"
    );
    assert!(
        !overlay.background_of("tab-old"),
        "the regions of the earlier workbench keep the blur"
    );
    assert!(
        !overlay.background_of("tab-new"),
        "a region made after the start is blurred without a dialog"
    );
}

// contract: modal.workbench-dialog.end-keeps-a-modal-dialog-background
#[test]
fn ending_a_workbench_dialog_preserves_a_current_native_dialog_background() {
    let overlay = Overlay::default();
    open_for_test(&overlay, "dialog");
    overlay.set_workbench_dialog(true);
    overlay.set_workbench_dialog(false);
    assert!(
        overlay.dialog(),
        "the native dialog lost its independent background claim"
    );
    assert!(
        overlay.background_of("tab-current"),
        "ending the workbench dialog unblurred the region under a current native dialog"
    );
}

// setDialogBackground carries the radius of the blur, scrim-blur of the design in px: an open dialog needs a positive radius, and
// the overlay keeps the last radius for the native blur of the window (docs/spec/hosts.md#gpuikit-decisions).
// contract: modal.workbench-dialog.background-carries-the-radius
#[test]
fn a_dialog_background_carries_the_radius() {
    let request: super::DialogBackground =
        serde_json::from_value(serde_json::json!({"enabled": true, "radius": 3}))
            .expect("the request");
    assert_eq!(request.radius, Some(3.));
    assert!(
        request.validated().is_ok(),
        "a dialog of radius 3 is refused"
    );
    for radius in [None, Some(-1.), Some(f64::NAN)] {
        let refused = super::DialogBackground {
            enabled: true,
            radius,
        };
        assert!(
            refused.validated().is_err(),
            "an open dialog of radius {radius:?} is taken"
        );
    }
    let end = super::DialogBackground {
        enabled: false,
        radius: None,
    };
    assert!(
        end.validated().is_ok(),
        "the end of a dialog needs no radius"
    );
    let overlay = Overlay::default();
    overlay.set_dialog_radius(5.);
    assert_eq!(overlay.dialog_radius(), Ok(5.));
}

// The webview of a menu holds the shadow of its card, so it takes the pointer only on the card; a dialog takes every point.
// contract: modal.menu-takes-the-pointer-on-its-card
#[test]
fn a_menu_takes_the_pointer_only_on_its_card() {
    let card = Rect {
        x: 16.,
        y: 10.,
        w: 173.5,
        h: 92.,
    };
    let input = super::modal_input("menu", card, 8.).expect("a menu has an input area");
    assert!(holds(&input, 100., 50.), "the card takes no press");
    assert!(
        !holds(&input, 8., 50.),
        "the shadow beside the card takes a press"
    );
    assert!(
        !holds(&input, 100., 110.),
        "the shadow below the card takes a press"
    );
    assert!(
        !holds(&input, 16.5, 10.5),
        "the round corner of the card takes a press outside it"
    );
    assert!(
        super::modal_input("dialog", card, 0.).is_none(),
        "a dialog is limited to its card"
    );
}
