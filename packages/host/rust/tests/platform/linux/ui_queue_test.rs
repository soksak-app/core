//! The UI queue of the Linux module (src/platform/linux/ui_queue.rs) against the UI queue of the native library on the default GLib
//! main context, which the main thread of the test runs.

use std::sync::{Arc, Mutex};

use super::gtk_window::wait_until;

// The work that another thread enqueues runs once on the main thread, in the order of the enqueues.
// contract: platform.linux.ui-queue-runs-on-the-main-thread-in-order
pub fn enqueued_work_runs_on_the_main_thread_in_its_order() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let main = std::thread::current().id();
    let ran: Arc<Mutex<Vec<(usize, bool)>>> = Arc::default();
    let record = Arc::clone(&ran);
    std::thread::spawn(move || {
        for index in 0..3 {
            let record = Arc::clone(&record);
            platform.enqueue_ui(Box::new(move || {
                let on_main = std::thread::current().id() == main;
                record.lock().unwrap().push((index, on_main));
            }))?;
        }
        Ok::<(), String>(())
    })
    .join()
    .map_err(|_| "the enqueuing thread panicked".to_string())??;
    let ran = wait_until(|| {
        let ran = ran.lock().unwrap();
        (ran.len() == 3).then(|| ran.clone())
    });
    if ran != [(0, true), (1, true), (2, true)] {
        return Err(format!(
            "the work ran as {ran:?}, want the three enqueues in order on the main thread"
        ));
    }
    Ok(())
}
