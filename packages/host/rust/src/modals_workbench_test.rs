//! Checks the dialog that a workbench draws itself and reports with setDialogBackground: it is a claim of the workbench beside
//! the modal web view and the dialog surface, the start of a new workbench ends it, and its end keeps the dialog of another
//! owner (docs/spec/native-surfaces.md#regions).

use super::{Overlay, open_for_test};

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
