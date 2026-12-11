use std::collections::HashSet;

use super::*;

/// A watch that starts after the watch of the window ended receives the value of the window that changed while no
/// connection watched it. The value sent before the watch ended is not sent again to the new watch.
// contract: status.window.rewatch-notifies
#[test]
fn a_new_watch_receives_the_next_window_value_after_a_stale_record() {
    let mut reported = HashMap::new();
    let open = json!({"modal": "open"});
    let closed = json!({"modal": "closed"});
    assert_eq!(
        decide_window_notify(&mut reported, "main", true, &open),
        WindowNotify::Sent(open.clone()),
        "the first value of a watched window is sent"
    );
    // The last watch of the window ends.
    forget_window_notify(&mut reported, "main");
    assert_eq!(
        decide_window_notify(&mut reported, "main", false, &closed),
        WindowNotify::Unwatched,
        "a value of a window that no connection watches is not sent"
    );
    assert_eq!(
        decide_window_notify(&mut reported, "main", true, &open),
        WindowNotify::Sent(open.clone()),
        "a new watch receives the value of the window after the earlier watch ended"
    );
}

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

/// Returns the waiting requests of a relay, whether or not its lock is poisoned.
fn waiting(relay: &Relay) -> usize {
    relay
        .pending
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .len()
}

// contract: host.locks.poisoned-state-is-recovered
#[test]
fn abandon_answers_the_waiting_request_of_a_poisoned_lock() {
    let relay = Relay::default();
    let (tx, rx) = mpsc::channel();
    relay.pending.lock().unwrap().insert(
        1,
        (
            Held {
                target: "main".to_string(),
                origin: None,
            },
            tx,
        ),
    );
    poison(&relay.pending);
    relay.abandon("main");
    let answered = matches!(
        rx.try_recv(),
        Ok(Err(failure)) if failure.code == MISSING_DOCUMENT
    );
    assert!(
        answered,
        "abandon did not answer the request of a poisoned lock"
    );
    assert_eq!(
        waiting(&relay),
        0,
        "abandon kept the request of a poisoned lock"
    );
}

// contract: host.locks.poisoned-state-is-recovered
#[test]
fn forget_removes_the_request_of_a_poisoned_lock() {
    let relay = Relay::default();
    let (tx, _rx) = mpsc::channel();
    relay.pending.lock().unwrap().insert(
        1,
        (
            Held {
                target: "main".to_string(),
                origin: None,
            },
            tx,
        ),
    );
    poison(&relay.pending);
    relay.forget(1);
    assert_eq!(waiting(&relay), 0, "forget kept the request that ended");
}

// contract: host.locks.poisoned-state-is-recovered
#[test]
fn a_poisoned_pending_lock_still_answers_a_request() {
    let relay = Arc::new(Relay::default());
    poison(&relay.pending);
    let (started, started_rx) = mpsc::channel::<u64>();
    let answering = Arc::clone(&relay);
    let handle = std::thread::spawn(move || {
        let id = started_rx.recv().unwrap();
        let payload = serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": 7
        }))
        .unwrap();
        answering
            .reply("main", &RawValue::from_string(payload).unwrap())
            .expect("the reply failed while the pending lock was poisoned");
    });
    let answer = relay.request("main", move |id| {
        started.send(id).unwrap();
        Ok(())
    });
    handle.join().unwrap();
    assert!(
        answer.is_ok(),
        "the request failed while the pending lock was poisoned"
    );
}
// contract: host.locks.poisoned-state-is-recovered
#[cfg(feature = "diagnostics")]
#[test]
fn the_pending_count_is_read_when_the_pending_lock_is_poisoned() {
    let relay = Relay::default();
    let (tx, _rx) = mpsc::channel();
    relay.pending.lock().unwrap().insert(
        1,
        (
            Held {
                target: "main".to_string(),
                origin: None,
            },
            tx,
        ),
    );
    poison(&relay.pending);
    assert_eq!(
        relay.pending_count("main"),
        1,
        "the waiting requests of a poisoned lock were not counted"
    );
}

/// The view of a view surface is registered as the document "" of its surface, and a first responder in it is the owner
/// surface with that surface and no document; a first responder in a document region is the owner document, and a first
/// responder in the main web view, which draws the workbench, is the owner workbench.
// contract: window.responder.view-is-owner-surface
#[test]
fn the_first_responder_in_the_view_of_a_view_surface_is_owner_surface() {
    let named = HashMap::from([(10, "tab-view".to_string())]);
    let documents = HashMap::from([
        (
            20,
            (
                "tab-view".to_string(),
                crate::documents::VIEW_NAME.to_string(),
            ),
        ),
        (30, ("tab-view".to_string(), "page".to_string())),
    ]);
    assert_eq!(
        responder_of("WKWebView", 20, 10, false, &named, &documents, None),
        json!({"class": "WKWebView", "owner": "surface", "surface": "tab-view", "document": null})
    );
    assert_eq!(
        responder_of("WKWebView", 30, 10, false, &named, &documents, None),
        json!({"class": "WKWebView", "owner": "document", "surface": "tab-view", "document": "page"})
    );
    assert_eq!(
        responder_of("WKWebView", 40, 0, true, &named, &documents, None),
        json!({"class": "WKWebView", "owner": "workbench", "surface": null, "document": null})
    );
}

/// Sends a request to a surface from another thread and returns the channel of its outcome after the relay holds it.
fn pending_surface(
    relay: &std::sync::Arc<Relay>,
    reloading: &std::sync::Arc<AtomicBool>,
    label: &'static str,
) -> mpsc::Receiver<Result<Box<RawValue>, Failure>> {
    let (outcome, received) = mpsc::channel();
    let (sent, wait) = mpsc::channel();
    let (relay, reloading) = (relay.clone(), reloading.clone());
    std::thread::spawn(move || {
        let reply = request_surface(&relay, &reloading, label, |_| {
            sent.send(()).map_err(|error| error.to_string())
        });
        outcome.send(reply).expect("the test holds the receiver");
    });
    wait.recv()
        .expect("the request to the surface was not sent");
    received
}

/// Sends a request to a surface whose document answers it at once.
fn relay_answers_surface(relay: &Relay, reloading: &AtomicBool) -> Result<Box<RawValue>, Failure> {
    request_surface(relay, reloading, "surface-main-tab", |id| {
        let value = RawValue::from_string("1".to_string()).map_err(|error| error.to_string())?;
        let pending = relay.pending.lock().map_err(|error| error.to_string())?;
        let (_, reply) = pending.get(&id).ok_or("the relay holds no request")?;
        reply.send(Ok(value)).map_err(|error| error.to_string())
    })
}

/// The end of the WebContent process of a surface page ends the requests to that surface with 1003 in its turn, and the later
/// reply of the surface settles nothing; the requests to another surface and to the surface of another window keep waiting.
// contract: exposure.relay.surface-process-end-ends-its-requests
#[test]
fn the_end_of_the_process_of_a_surface_page_ends_the_requests_to_that_surface() {
    let relay = std::sync::Arc::new(Relay::default());
    let reloading = std::sync::Arc::new(AtomicBool::new(false));
    let (outcome, mine) = mpsc::channel();
    let (sent, sent_id) = mpsc::channel();
    let asking = relay.clone();
    let asking_reload = reloading.clone();
    std::thread::spawn(move || {
        let reply = request_surface(&asking, &asking_reload, "surface-main-tab", |id| {
            sent.send(id).map_err(|error| error.to_string())
        });
        outcome.send(reply).expect("the test holds the receiver");
    });
    let id = sent_id
        .recv()
        .expect("the request to the surface was not sent");
    let sibling = pending_surface(&relay, &reloading, "surface-main-other-tab");
    let theirs = pending_surface(&relay, &reloading, "surface-second-tab");
    end_surface_process_requests(&relay, "main", "main");
    assert_eq!(
        waiting(&relay),
        3,
        "the end of the main page process ended a request to a surface"
    );
    end_surface_process_requests(&relay, "main", "surface-main-tab");
    let ended = mine
        .recv()
        .expect("the request to the surface of the ended process answers");
    assert!(
        matches!(ended, Err(failure) if failure.code == MISSING_DOCUMENT),
        "the request to the surface of the ended process did not end with the closed-document code"
    );
    let late = RawValue::from_string(format!(r#"{{"id":{id},"result":1}}"#))
        .expect("the late reply is JSON");
    assert_eq!(
        relay.reply("surface-main-tab", &late),
        Ok(()),
        "the late reply of the surface was not taken as an observation"
    );
    assert_eq!(waiting(&relay), 2, "the late reply settled another request");
    assert!(
        sibling.try_recv().is_err(),
        "the request to another surface ended"
    );
    assert!(
        theirs.try_recv().is_err(),
        "the request to the surface of another window ended"
    );
    relay.abandon("surface-main-other-tab");
    relay.abandon("surface-second-tab");
    assert!(
        sibling
            .recv()
            .expect("the abandoned request answers")
            .is_err(),
        "the abandoned request did not fail"
    );
    assert!(
        theirs
            .recv()
            .expect("the abandoned request answers")
            .is_err(),
        "the abandoned request did not fail"
    );
}

// contract: exposure.relay.page-reload-ends-surface-requests
#[test]
fn a_reload_asked_of_a_page_ends_the_requests_to_its_surfaces() {
    let relay = std::sync::Arc::new(Relay::default());
    let reloading = std::sync::Arc::new(AtomicBool::new(false));
    let other_reloading = std::sync::Arc::new(AtomicBool::new(false));
    let mine = pending_surface(&relay, &reloading, "surface-main-tab");
    let theirs = pending_surface(&relay, &other_reloading, "surface-second-tab");
    ask_page_to_reload(&relay, &reloading, "main", || {
        assert!(
            mine.try_recv().is_err(),
            "the request ended before the page received the reload request"
        );
        Ok(())
    })
    .expect("the reload request is sent");
    let ended = mine
        .recv()
        .expect("the request to a surface of the reloading page answers");
    assert!(
        matches!(ended, Err(failure) if failure.code == MISSING_DOCUMENT),
        "the request to a surface of the reloading page did not end with the closed-document code"
    );
    // The reload ends the requests that it ends before it returns, so the relay still holds the request of the other window.
    assert_eq!(
        relay.pending_count("surface-second-tab"),
        1,
        "the requests to a surface of another window that the relay holds after the reload"
    );
    relay.abandon("surface-second-tab");
    assert!(
        theirs
            .recv()
            .expect("the abandoned request answers")
            .is_err(),
        "the abandoned request did not fail"
    );
}

// contract: exposure.relay.page-reload-ends-surface-requests
#[test]
fn a_request_after_the_reload_is_refused_until_the_new_page_starts() {
    let relay = Relay::default();
    let reloading = AtomicBool::new(false);
    ask_page_to_reload(&relay, &reloading, "main", || Ok(())).expect("the reload request is sent");
    let mut sent = false;
    let refused = request_surface(&relay, &reloading, "surface-main-tab", |_| {
        sent = true;
        Ok(())
    });
    assert!(
        !sent,
        "a request sent after the reload request reached the document"
    );
    assert!(
        matches!(refused, Err(failure) if failure.code == MISSING_DOCUMENT),
        "a request after the reload request was not refused with the closed-document code"
    );
    end_page_reload(&reloading);
    let accepted = relay_answers_surface(&relay, &reloading);
    assert!(
        accepted.is_ok(),
        "a request after the new page started was not sent"
    );
}

/// A run held open. runs records each value with the thread it ran on, each run sends on begins when it begins and waits for a
/// message on release.
struct HeldWork {
    work: LatestWork<u32>,
    runs: Arc<Mutex<Vec<(u32, std::thread::ThreadId)>>>,
    release: std::sync::mpsc::Sender<()>,
    begins: std::sync::mpsc::Receiver<()>,
}

fn held_latest_work() -> HeldWork {
    let runs = Arc::new(Mutex::new(Vec::new()));
    let recording = Arc::clone(&runs);
    let (release, released) = std::sync::mpsc::channel::<()>();
    let released = Mutex::new(released);
    let (began, begins) = std::sync::mpsc::channel::<()>();
    let work = LatestWork::new("latest-work-test", move |value| {
        recording
            .lock()
            .unwrap()
            .push((value, std::thread::current().id()));
        began.send(()).unwrap();
        released.lock().unwrap().recv().unwrap();
    });
    HeldWork {
        work,
        runs,
        release,
        begins,
    }
}

/// The requests that arrive during a run join into one further run on the same thread, so a burst of changes holds one thread
/// and the last value of the burst is the last one that runs.
// contract: status.window.latest-value-last
#[test]
fn a_burst_of_window_changes_is_one_more_read_on_one_thread() {
    let HeldWork {
        work,
        runs,
        release,
        begins,
    } = held_latest_work();
    work.ask("main", 0);
    begins.recv().unwrap();
    for value in 1..=100 {
        work.ask("main", value);
    }
    // The first run ends, and the requests of the burst begin one further run.
    release.send(()).unwrap();
    begins.recv().unwrap();
    // While that run is held no request waits, so it is the last run: none begins after it until a new request.
    let waiting = work.shared.0.lock().unwrap().asked.len();
    release.send(()).unwrap();
    assert_eq!(
        waiting, 0,
        "the requests that wait during the run after the burst"
    );
    let runs = runs.lock().unwrap();
    let values: Vec<u32> = runs.iter().map(|run| run.0).collect();
    assert_eq!(values, [0, 100], "the runs of the burst");
    let threads: HashSet<_> = runs.iter().map(|run| run.1).collect();
    assert_eq!(threads.len(), 1, "the threads of the burst");
}

/// Two keys both run, and a later request after the burst ended runs on the thread that the first request started.
// contract: status.window.latest-reads-run-on-one-thread
#[test]
fn each_window_keeps_its_own_latest_read_on_the_same_thread() {
    let HeldWork {
        work,
        runs,
        release,
        begins,
    } = held_latest_work();
    work.ask("main", 1);
    begins.recv().unwrap();
    work.ask("second", 2);
    work.ask("third", 3);
    release.send(()).unwrap();
    begins.recv().unwrap();
    release.send(()).unwrap();
    begins.recv().unwrap();
    release.send(()).unwrap();
    // The queue is empty now; the thread waits and takes the next request.
    work.ask("main", 4);
    begins.recv().unwrap();
    release.send(()).unwrap();
    let runs = runs.lock().unwrap();
    let mut values: Vec<u32> = runs.iter().map(|run| run.0).collect();
    values.sort_unstable();
    assert_eq!(values, [1, 2, 3, 4]);
    let threads: HashSet<_> = runs.iter().map(|run| run.1).collect();
    assert_eq!(threads.len(), 1, "the threads of the requests");
}

/// A workbench without a main page answers the `exposure-request` of its window through its host calls: its reply reaches the
/// request that waits for it, and a change that it sends of a host status is refused, as a change of the main page is.
// contract: exposure.request.no-main-page-goes-to-the-workbench
#[test]
fn the_workbench_of_a_window_without_a_main_page_answers_its_requests() {
    let app = crate::test_framework::application();
    app.manage(Exposure::default());
    let window = app.window_of(Arc::new(crate::test_framework::FixtureFrontend::named(
        "main",
    )));
    let replying = window.clone();
    let answer = window.state::<Exposure>().relay.request("main", move |id| {
        workbench_reply(
            &replying,
            json!({"id": id, "result": {"cards": []}}).to_string(),
        )
    });
    assert_eq!(
        answer.map(|text| text.get().to_string()).ok(),
        Some(r#"{"cards":[]}"#.to_string())
    );
    let change = |name: &str| {
        serde_json::from_value::<Changed>(json!({"name": name, "value": "{}"})).unwrap()
    };
    assert_eq!(workbench_changed(&window, change("core.grid")), Ok(()));
    assert_eq!(
        workbench_changed(&window, change("host.window")),
        Err("the page cannot change host status host.window".to_string())
    );
}

/// A request of the endpoint to a window without a main page goes to the workbench of that window: the host sends
/// `exposure-request` through the Frontend without asking for a main web view, and the reply of the workbench answers it.
// contract: exposure.request.no-main-page-goes-to-the-workbench
#[test]
fn a_request_to_a_window_without_a_main_page_goes_to_its_workbench() {
    let app = crate::test_framework::application_without_main_page();
    app.manage(Exposure::default());
    let (events, received) = mpsc::channel();
    // The request answers on the channel of the events, so a request that ends before the workbench receives it ends the wait.
    let answers = events.clone();
    let window = app.window_of(Arc::new(
        crate::test_framework::FixtureFrontend::with_events("workbench-probe", events),
    ));
    let records = Arc::new(crate::windows::WindowData::default());
    records.ready.store(true, Ordering::Relaxed);
    let windows = crate::windows::Windows::default();
    crate::windows::register_records(&windows, "workbench-probe", records);
    app.manage(windows);
    let (asking, host) = (window.clone(), app.clone());
    std::thread::spawn(move || {
        let params = Map::from_iter([("name".to_string(), json!("core.grid"))]);
        let answer = match Host(host).page(&asking, "status.get", params, None) {
            Ok(text) => json!({"result": text.get()}),
            Err(failure) => json!({"error": failure.message}),
        };
        answers.send(("answer".to_string(), answer)).unwrap();
    });
    let (name, request) = received.recv().unwrap();
    assert_eq!(
        (name.as_str(), &request["method"], &request["params"]),
        (
            "exposure-request",
            &json!("status.get"),
            &json!({"name": "core.grid"})
        ),
        "the workbench receives the request: {request}"
    );
    workbench_reply(
        &window,
        json!({"id": request["id"], "result": {"cards": []}}).to_string(),
    )
    .unwrap();
    assert_eq!(
        received.recv().unwrap(),
        ("answer".to_string(), json!({"result": r#"{"cards":[]}"#}))
    );
}

/// A window without a main page answers core.surfaces, element.rect, exposure.snapshot and core.layout.plan from its workbench, which
/// states them in window points already, so the host sends the reply as received and reads no main web view of the window facts
/// (F2153; the Go host does the same).
// contract: exposure.request.no-main-page-replies-in-window-points
#[test]
fn a_window_without_a_main_page_answers_in_window_points_as_received() {
    for (method, name, reply) in [
        ("status.get", "core.surfaces", json!([{"surface": "tab-1", "kind": "tab", "frame": {"x": 10, "y": 20, "w": 30, "h": 40}}])),
        ("element.rect", "core.grid.card", json!({"document": {"x": 5, "y": 6}, "w": 7, "h": 8})),
        ("exposure.snapshot", "", json!({"groups": []})),
        ("command.run", "core.layout.plan", json!({"cards": []})),
    ] {
        let app = crate::test_framework::application_without_main_page();
        app.manage(Exposure::default());
        let (events, received) = mpsc::channel();
        let answers = events.clone();
        let window = app.window_of(Arc::new(
            crate::test_framework::FixtureFrontend::with_events("workbench-probe", events),
        ));
        let records = Arc::new(crate::windows::WindowData::default());
        records.ready.store(true, Ordering::Relaxed);
        let windows = crate::windows::Windows::default();
        crate::windows::register_records(&windows, "workbench-probe", records);
        app.manage(windows);
        let (asking, host) = (window.clone(), app.clone());
        std::thread::spawn(move || {
            let params = if name.is_empty() {
                Map::new()
            } else {
                Map::from_iter([("name".to_string(), json!(name))])
            };
            let answer = match Host(host).dispatch(&asking, method, params, None) {
                Ok(text) => json!({"result": text.get()}),
                Err(failure) => json!({"error": failure.message}),
            };
            answers.send(("answer".to_string(), answer)).unwrap();
        });
        let (event, request) = received.recv().unwrap();
        assert_eq!(event, "exposure-request", "{method} {name}: {request}");
        workbench_reply(
            &window,
            json!({"id": request["id"], "result": reply}).to_string(),
        )
        .unwrap();
        assert_eq!(
            received.recv().unwrap(),
            ("answer".to_string(), json!({"result": reply.to_string()})),
            "{method} {name} answers the reply of the workbench as received"
        );
    }
}
