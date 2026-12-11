//! Checks that the window events of the host reach the workbench of a window without a main page, as they reach the main page of a
//! window with one: a quit asks the workbench of each ready window to close (docs/spec/hosts.md#process-lifecycle, F2154).

use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};

use crate::framework::Manager;
use crate::test_framework::FixtureFrontend;

use super::{WindowData, Windows, quit, register_records};

// contract: window.quit.asks-the-workbench-without-a-main-page
#[test]
fn a_quit_asks_the_workbench_of_a_ready_window_without_a_main_page_to_close() {
    let (app, framework) = crate::test_framework::application_without_main_page_held();
    let (events, received) = mpsc::channel();
    framework.add_window(Arc::new(FixtureFrontend::with_workbench_events(
        "workbench-probe",
        events,
    )));
    let records = Arc::new(WindowData::default());
    records.ready.store(true, Ordering::Relaxed);
    let windows = Windows::default();
    register_records(&windows, "workbench-probe", records);
    app.manage(windows);
    let api = crate::ExitRequestApi::default();
    quit(&app, api.clone());
    assert!(api.prevented(), "a quit with a ready window waits for its answer");
    assert_eq!(
        received.try_recv().map(|(name, _)| name),
        Ok("project-close-request".to_string()),
        "the workbench of the window is asked to close"
    );
}
