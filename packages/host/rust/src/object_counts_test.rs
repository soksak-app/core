use std::sync::Mutex;

use crate::platform::Handle;
use crate::surfaces::Views;

/// Poisons the lock by panicking while its guard is held.
fn poison<T>(lock: &Mutex<T>) {
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = lock.lock().unwrap();
            panic!("the test poisons the lock");
        }))
        .is_err(),
        "the closure must panic"
    );
    assert!(lock.is_poisoned(), "the lock was not poisoned");
}

/// The surface count of diagnostics.objects is the number of native views of the surfaces of the window, and it falls
/// back when a view is removed.
// contract: diagnostics.objects.counts-host-objects
#[test]
fn the_surface_count_follows_the_views_of_the_window() {
    let views = Views::default();
    assert_eq!(views.count().unwrap(), 0);
    views
        .0
        .lock()
        .unwrap()
        .insert(1 as Handle, "tab-1".to_string());
    views
        .0
        .lock()
        .unwrap()
        .insert(2 as Handle, "tab-2".to_string());
    assert_eq!(views.count().unwrap(), 2);
    views.0.lock().unwrap().remove(&(1 as Handle));
    assert_eq!(views.count().unwrap(), 1);
}

// contract: host.locks.poisoned-state-is-recovered
#[test]
fn the_surface_count_is_read_when_the_views_lock_is_poisoned() {
    let views = Views::default();
    views
        .0
        .lock()
        .unwrap()
        .insert(1 as Handle, "tab-1".to_string());
    poison(&views.0);
    assert_eq!(
        views.count().ok(),
        Some(1),
        "the surface count was not read while the views lock was poisoned"
    );
}

/// A counter that answers the counts it holds.
#[cfg(feature = "diagnostics")]
struct Fixed(super::ObjectCounts);

#[cfg(feature = "diagnostics")]
impl super::ObjectCounter for Fixed {
    fn object_counts(
        &self,
        _window: &str,
    ) -> Result<super::ObjectCounts, crate::endpoint::Failure> {
        Ok(self.0.clone())
    }
}

/// A window without a main page has no page to count: diagnostics.objects counts the objects of the host and answers `page`
/// as null, and it asks the platform for no count.
#[cfg(feature = "diagnostics")]
// contract: diagnostics.objects.page-is-null-without-a-main-page
#[test]
fn a_window_without_a_main_page_counts_its_host_objects() {
    use crate::framework::Manager;
    use std::sync::Arc;

    let app = crate::test_framework::application_without_main_page();
    let window = app.window_of(Arc::new(crate::test_framework::FixtureFrontend::named(
        "window-objects",
    )));
    let windows = crate::windows::Windows::default();
    crate::windows::register_records(
        &windows,
        "window-objects",
        Arc::new(crate::windows::WindowData::default()),
    );
    app.manage(windows);
    app.manage(crate::exposure::Exposure::default());
    let directory = std::env::temp_dir().join(format!("soksak-objects-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    app.manage(crate::sidecars::WindowSidecars::new(&[], directory.clone()).unwrap());
    let counts = crate::diagnostics::objects(&window);
    std::fs::remove_dir_all(&directory).unwrap();
    let counts = counts.unwrap();
    assert_eq!(counts.page, None);
    assert!(
        counts.sessions.is_empty(),
        "the sessions are {:?}",
        counts.sessions
    );
    assert_eq!(
        crate::object_counts::objects_reply(&Fixed(counts), "window-objects").unwrap()["page"],
        serde_json::Value::Null
    );
}
