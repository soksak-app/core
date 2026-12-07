//! The callbacks of the layout transactions give each start and each end to the observer of observe_layout, and each end also
//! to the watch of watch_ends, because the library keeps one observer of the process.

use std::sync::{Arc, Mutex};

use super::{ended, observe, started, watch};

// contract: platform.darwin.layout-callbacks-reach-the-observer-and-the-watch
#[test]
fn the_layout_callbacks_give_each_start_and_end_to_the_observer_and_each_end_to_the_watch() {
    let reports = Arc::new(Mutex::new(Vec::new()));
    let report = |what: &'static str| {
        let reports = Arc::clone(&reports);
        Box::new(move |window: usize| reports.lock().unwrap().push((what, window)))
    };
    observe(report("started"), report("ended"));
    watch(report("watched")).unwrap();
    started(7);
    ended(7);
    assert_eq!(
        *reports.lock().unwrap(),
        [("started", 7), ("ended", 7), ("watched", 7)],
        "the observer receives the start and the end of the window, and the watch its end"
    );
}
