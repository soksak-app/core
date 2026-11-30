//! Checks that a placed event follows every event that its source stored before it (docs/spec/logging.md#test-marks): the writer
//! takes the events of the pulled source before it places the event, also while it is awake between two drains, so the position
//! of a test mark bounds the records of the test.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;

use super::lock_test::folder::Folder;
use super::{EventLog, Fields, Level, Options, RelayedEvent};

type Stored = Arc<Mutex<Vec<RelayedEvent>>>;

// A writer whose pulled source gives the events that the test stored. An interval of an hour keeps the end of an interval out of
// the order.
fn writer(directory: &Folder) -> (EventLog, Stored) {
    let stored: Stored = Arc::new(Mutex::new(Vec::new()));
    let source = stored.clone();
    let log = EventLog::start(Options {
        directory: directory.path().to_path_buf(),
        role: "probe".into(),
        boot: "placed".into(),
        layer: "sok",
        clock: || 42,
        spawn: |body| {
            std::thread::Builder::new()
                .name("probe-writer".into())
                .spawn(body)
                .map_err(|error| error.to_string())
        },
        queue_events: 64,
        queue_bytes: 1 << 20,
        batch_interval: Duration::from_secs(3600),
        rotate_bytes: 0,
        pull: Some(Box::new(move |sink| {
            for event in source.lock().unwrap().drain(..) {
                sink.accept(event);
            }
        })),
        wake: Some(Box::new(|_| Ok(()))),
        policy_path: None,
        prune: None,
    })
    .unwrap();
    (log, stored)
}

fn relayed(event: &str) -> RelayedEvent {
    RelayedEvent {
        ts_us: 1,
        mono_ns: 1,
        layer: "native".into(),
        page: None,
        start: None,
        level: Level::Error,
        event: event.into(),
        cids: Vec::new(),
        fields: Fields::of(&json!({})).unwrap(),
    }
}

// contract: log.test-marks.placed-after-earlier-records
#[test]
fn a_placed_event_follows_the_pulled_events_stored_before_it_while_the_writer_is_awake() {
    let directory = Folder::new("event-log-placed");
    let (log, stored) = writer(&directory);
    // The first event wakes the writer, which stays awake for the interval; the flush returns after it was written.
    assert!(log.emit(Level::Info, "sok.probe.first", &json!({})));
    log.flush().unwrap();

    stored.lock().unwrap().push(relayed("sok.probe.native"));
    let placed = log
        .emit_placed(
            Level::Info,
            "sok.probe.placed",
            serde_json::value::to_raw_value(&json!({})).unwrap(),
        )
        .unwrap();
    log.close();

    let text = std::fs::read_to_string(log.path()).unwrap();
    let seq_of = |event: &str| {
        text.lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
            .find(|line| line["event"] == event)
            .and_then(|line| line["seq"].as_u64())
            .unwrap_or_else(|| panic!("{event} was not stored: {text}"))
    };
    let native = seq_of("sok.probe.native");
    assert_eq!(seq_of("sok.probe.placed"), placed);
    assert!(
        native < placed,
        "the pulled event stored before the placed event has seq {native}, after the placed event at {placed}: {text}"
    );
}
