use soksak_host_test_support::folder;

// The switch of the performance trace of the host (docs/spec/performance-trace.md): the process holds it, the page turns it
// on and off, an observation is an event of the event log while it is on, and its markers are events too. No file holds the
// switch and no flag reaches a service. The writer of the records and the switch belong to the process, so the checks that
// store events run in a child process that nothing else writes in.
use std::process::{Command, Stdio};

use serde_json::json;
use soksak_host::event_log::Level;
use soksak_host::event_record;
use soksak_host::performance;

use soksak_host_test_support::records;
use soksak_host_test_support::sidecar_recorder;

const CHILD: &str = "SOKSAK_PERFORMANCE_CHILD";

/// Runs the test `name` again in a child process with a fresh configuration folder and returns that folder.
fn in_child(name: &str) -> folder::Folder {
    let config = folder::Folder::new();
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env(CHILD, config.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "child ended with {:?}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    config
}

fn trace_events(config: &std::path::Path) -> Vec<String> {
    records::read_events(&records::event_log_path(config))
        .into_iter()
        .filter_map(|event| event["event"].as_str().map(str::to_string))
        .filter(|name| name.starts_with("host.trace."))
        .collect()
}

// contract: performance.trace.switch-accepts-on-and-off-only
#[test]
fn the_switch_accepts_on_and_off_only() {
    for request in [
        json!({}),
        json!({"action": 7}),
        json!({"action":"line","line":{"event":"focus"}}),
        json!({"action":"toggle"}),
    ] {
        let error = performance::command(request.clone()).unwrap_err();
        assert!(
            error.contains("action must be on or off"),
            "request {request}: {error}"
        );
    }
    assert!(
        !performance::enabled(),
        "a refused request turned the trace on"
    );
}

// contract: performance.trace.switch-is-held-by-the-process
#[test]
fn the_process_holds_the_switch_and_no_file_does() {
    if let Some(config) = std::env::var_os(CHILD) {
        let config = std::path::PathBuf::from(config);
        std::fs::create_dir_all(config.join("services/fixture-service")).unwrap();
        let writer = records::start_writer(&config);
        let observe = || performance::observe("host", || json!({"event": "probe", "n": 1}));
        observe();
        performance::command(json!({"action": "on"})).unwrap();
        assert!(performance::enabled(), "the trace is off after on");
        observe();
        performance::command(json!({"action": "off"})).unwrap();
        assert!(!performance::enabled(), "the trace is on after off");
        observe();
        writer.flush().unwrap();
        return;
    }
    let config = in_child("the_process_holds_the_switch_and_no_file_does");
    // Only the observation made while the trace was on is stored, between the markers.
    assert_eq!(
        trace_events(config.path()),
        ["host.trace.on", "host.trace.probe", "host.trace.off"]
    );
    // The switch is not a file, the trace is not a file, and a service directory holds no flag.
    for path in [
        "performance",
        "logs/performance.ndjson",
        "services/fixture-service/performance",
    ] {
        assert!(
            !config.path().join(path).exists(),
            "{path} exists after the switch"
        );
    }
}

// contract: performance.trace.switch-gates-every-host-trace-event
#[test]
fn the_switch_gates_every_host_trace_event() {
    if let Some(config) = std::env::var_os(CHILD) {
        let writer = records::start_writer(std::path::Path::new(&config));
        let emit = |n: u64| {
            event_record::emit_host(
                Level::Debug,
                "host.trace.exposure.reply",
                json!({"id": n, "from": "main"}),
            );
            event_record::emit_host_cids(
                Level::Debug,
                "host.trace.exposure.request",
                &["1-2.3".to_string()],
                json!({"id": n, "surface": "s", "method": "status.get"}),
            );
        };
        emit(1);
        performance::command(json!({"action": "on"})).unwrap();
        emit(2);
        performance::command(json!({"action": "off"})).unwrap();
        emit(3);
        writer.flush().unwrap();
        return;
    }
    let config = in_child("the_switch_gates_every_host_trace_event");
    // Only the events written while the switch was on are stored, between the markers.
    assert_eq!(
        trace_events(config.path()),
        [
            "host.trace.on",
            "host.trace.exposure.reply",
            "host.trace.exposure.request",
            "host.trace.off"
        ]
    );
}

// contract: performance.trace.already-off-writes-nothing
#[test]
fn already_off_writes_nothing() {
    if let Some(config) = std::env::var_os(CHILD) {
        let writer = records::start_writer(std::path::Path::new(&config));
        performance::command(json!({"action": "off"})).unwrap();
        writer.flush().unwrap();
        return;
    }
    let config = in_child("already_off_writes_nothing");
    assert_eq!(trace_events(config.path()), Vec::<String>::new());
}

// contract: performance.sampler.failed-reading-is-explicit
#[test]
fn sampler_reports_a_failed_reading() {
    // The resident size of a pid that does not exist cannot be read. It is recorded as an error and not converted to 0.
    let record = performance::memory_record(1 << 30);
    assert!(
        record.get("rss_host_kb").is_none(),
        "a failed reading was recorded as a size: {record}"
    );
    // The resident size is read with the footprint in one reading of the system, so the failure names that reading and starts
    // no process.
    let want = soksak_host_test_support::test_system::footprint_failure_prefix(1 << 30);
    assert!(
        record["error"]
            .as_str()
            .is_some_and(|text| text.starts_with(&want)),
        "a failed reading names {}, want the failed reading {want:?}",
        record["error"]
    );
    let own = performance::memory_record(std::process::id());
    assert!(
        own["rss_host_kb"].as_u64().is_some_and(|size| size > 0),
        "the current process has no resident size: {own}"
    );
}

// contract: performance.clock.before-epoch-is-explicit
#[test]
fn a_clock_before_the_epoch_is_reported() {
    let before = std::time::UNIX_EPOCH - std::time::Duration::from_secs(1);
    assert!(
        performance::timestamp(before).is_err(),
        "a time before the epoch was written as the epoch"
    );
    assert_eq!(
        performance::timestamp(
            std::time::UNIX_EPOCH + std::time::Duration::from_millis(1_790_000_000_123)
        ),
        Ok("2026-09-21T14:13:20.123Z".to_string())
    );
}

// contract: performance.sampler.ends-with-the-switch
#[test]
fn the_sampler_ends_when_the_trace_turns_off() {
    if std::env::var_os(CHILD).is_some() {
        assert!(
            !performance::sampler_running(),
            "a sampler runs while the trace is off"
        );
        performance::command(json!({"action": "on"})).unwrap();
        assert!(
            performance::sampler_running(),
            "no sampler runs while the trace is on"
        );
        performance::command(json!({"action": "off"})).unwrap();
        assert!(
            !performance::sampler_running(),
            "the sampler runs after the trace turned off"
        );
        performance::command(json!({"action": "on"})).unwrap();
        assert!(
            performance::sampler_running(),
            "no sampler runs after the trace turned on again"
        );
        performance::command(json!({"action": "off"})).unwrap();
        return;
    }
    in_child("the_sampler_ends_when_the_trace_turns_off");
}

/// The `fields` of the stored events named `name`.
fn trace_fields(config: &std::path::Path, name: &str) -> Vec<serde_json::Value> {
    records::read_events(&records::event_log_path(config))
        .into_iter()
        .filter(|event| event["event"] == name)
        .map(|event| event["fields"].clone())
        .collect()
}

// contract: performance.sampler.reads-every-registered-process
#[test]
fn the_sampler_reads_every_registered_process() {
    if let Some(config) = std::env::var_os(CHILD) {
        let writer = records::start_writer(std::path::Path::new(&config));
        performance::command(json!({"action": "on"})).unwrap();
        records::wait_for_first_sample(std::path::Path::new(&config), &writer);
        let mut sleeper = Command::new("sleep").arg("30").spawn().unwrap();
        performance::process_add("sidecar", "fixture", sleeper.id());
        performance::sample();
        performance::process_remove(sleeper.id());
        // A removed process is not read again.
        performance::sample();
        // A registered process whose size cannot be read is reported with its error.
        performance::process_add("sidecar", "ended", 1 << 30);
        performance::sample();
        performance::process_remove(1 << 30);
        sleeper.kill().unwrap();
        sleeper.wait().unwrap();
        performance::command(json!({"action": "off"})).unwrap();
        writer.flush().unwrap();
        return;
    }
    let config = in_child("the_sampler_reads_every_registered_process");
    let samples = trace_fields(config.path(), "host.sampler.memory");
    let fixture: Vec<_> = samples.iter().filter(|s| s["name"] == "fixture").collect();
    assert_eq!(
        fixture.len(),
        1,
        "the registered process was sampled {} times, want 1: {samples:?}",
        fixture.len()
    );
    assert_eq!(fixture[0]["role"], "sidecar");
    assert!(
        fixture[0]["rss_kb"].as_u64().is_some_and(|size| size > 0),
        "the sample holds no resident size: {}",
        fixture[0]
    );
    let named = trace_fields(config.path(), "host.trace.process");
    let named: Vec<_> = named.iter().filter(|p| p["name"] == "fixture").collect();
    assert_eq!(named.len(), 1, "process events of the fixture: {named:?}");
    assert_eq!(named[0]["role"], "sidecar");
    assert!(named[0]["pid"].as_u64().is_some_and(|pid| pid > 0));
    let ended: Vec<_> = samples.iter().filter(|s| s["name"] == "ended").collect();
    assert_eq!(ended.len(), 1, "samples of the ended process: {ended:?}");
    assert!(ended[0].get("rss_kb").is_none() && ended[0]["pid"] == (1u64 << 30));
    assert!(
        ended[0]["error"]
            .as_str()
            .is_some_and(|text| !text.is_empty()),
        "a failed reading has no error: {}",
        ended[0]
    );
}

// contract: performance.surface.lifecycle-events-hold-the-geometry
#[test]
fn surface_lifecycle_events_hold_the_geometry() {
    if let Some(config) = std::env::var_os(CHILD) {
        let writer = records::start_writer(std::path::Path::new(&config));
        performance::command(json!({"action": "on"})).unwrap();
        performance::surface("created", "s1", None);
        performance::surface(
            "placed",
            "s1",
            Some(([1.0, 2.0, 30.0, 40.0], true, Some(2.0))),
        );
        performance::surface("destroyed", "s1", None);
        performance::command(json!({"action": "off"})).unwrap();
        writer.flush().unwrap();
        return;
    }
    let config = in_child("surface_lifecycle_events_hold_the_geometry");
    let events = trace_fields(config.path(), "host.trace.surface");
    let phases: Vec<_> = events
        .iter()
        .map(|e| e["phase"].as_str().unwrap())
        .collect();
    assert_eq!(phases, ["created", "placed", "destroyed"]);
    let placed = &events[1];
    assert_eq!(placed["surface"], "s1");
    assert_eq!(
        [
            &placed["x"],
            &placed["y"],
            &placed["w"],
            &placed["h"],
            &placed["visible"],
            &placed["scale"]
        ],
        [
            &json!(1.0),
            &json!(2.0),
            &json!(30.0),
            &json!(40.0),
            &json!(true),
            &json!(2.0)
        ]
    );
}

// contract: performance.sampler.reads-every-window-process
#[test]
fn the_sampler_reads_the_processes_of_every_window() {
    if let Some(config) = std::env::var_os(CHILD) {
        let config = std::path::PathBuf::from(config);
        let writer = records::start_writer(&config);
        performance::command(json!({"action": "on"})).unwrap();
        records::wait_for_first_sample(&config, &writer);
        let mut page = Command::new("sleep").arg("30").spawn().unwrap();
        let mut document = Command::new("sleep").arg("30").spawn().unwrap();
        let (page_pid, document_pid) = (page.id(), document.id());
        performance::window_add(
            "window-a",
            std::sync::Arc::new(move || {
                Ok(performance::WindowProcesses {
                    page: Some(page_pid),
                    graphics: None,
                    documents: vec![
                        performance::DocumentProcess {
                            surface: "surface-a".into(),
                            document: "page".into(),
                            process: document_pid,
                        },
                        performance::DocumentProcess {
                            surface: "surface-b".into(),
                            document: "page".into(),
                            process: 0,
                        },
                    ],
                })
            }),
        );
        performance::window_add(
            "window-b",
            std::sync::Arc::new(|| Err("window facts unavailable".to_string())),
        );
        performance::sample();
        performance::window_remove("window-a");
        performance::window_remove("window-b");
        performance::command(json!({"action": "off"})).unwrap();
        page.kill().unwrap();
        page.wait().unwrap();
        document.kill().unwrap();
        document.wait().unwrap();
        writer.flush().unwrap();
        let samples = trace_fields(&config, "host.sampler.memory");
        let page_record = samples
            .iter()
            .find(|s| s["role"] == "page" && s["window"] == "window-a")
            .expect("a page sample names window-a");
        assert_eq!(page_record["pid"], json!(page_pid), "{page_record}");
        let document_record = samples
            .iter()
            .find(|s| s["role"] == "document" && s["surface"] == "surface-a")
            .expect("a document sample names surface-a");
        assert_eq!(
            document_record["pid"],
            json!(document_pid),
            "{document_record}"
        );
        assert_eq!(document_record["window"], "window-a", "{document_record}");
        assert_eq!(document_record["document"], "page", "{document_record}");
        return;
    }
    let config = in_child("the_sampler_reads_the_processes_of_every_window");
    let samples = trace_fields(config.path(), "host.sampler.memory");
    let page: Vec<_> = samples
        .iter()
        .filter(|s| s["role"] == "page" && s["window"] == "window-a")
        .collect();
    assert_eq!(page.len(), 1, "page samples of window-a: {samples:?}");
    assert!(
        page[0]["rss_kb"].as_u64().is_some_and(|size| size > 0),
        "the page sample holds no resident size: {}",
        page[0]
    );
    assert!(
        page[0]["footprint_kb"]
            .as_u64()
            .is_some_and(|size| size > 0),
        "the page sample holds no footprint: {}",
        page[0]
    );
    let document: Vec<_> = samples
        .iter()
        .filter(|s| s["role"] == "document" && s["surface"] == "surface-a")
        .collect();
    assert_eq!(
        document.len(),
        1,
        "document samples of surface-a: {samples:?}"
    );
    assert!(
        document[0]["footprint_kb"]
            .as_u64()
            .is_some_and(|size| size > 0),
        "the document sample holds no footprint: {}",
        document[0]
    );
    let not_started: Vec<_> = samples
        .iter()
        .filter(|s| s["role"] == "document" && s["surface"] == "surface-b")
        .collect();
    assert_eq!(not_started.len(), 1, "samples of surface-b: {samples:?}");
    assert_eq!(not_started[0]["window"], "window-a");
    assert!(
        not_started[0].get("rss_kb").is_none()
            && not_started[0]["error"]
                .as_str()
                .is_some_and(|text| !text.is_empty()),
        "a web view whose process has not started has no error: {}",
        not_started[0]
    );
    let unreadable: Vec<_> = samples
        .iter()
        .filter(|s| s["role"] == "page" && s["window"] == "window-b")
        .collect();
    assert_eq!(unreadable.len(), 1, "samples of window-b: {samples:?}");
    assert!(
        unreadable[0]["error"]
            .as_str()
            .is_some_and(|text| !text.is_empty()),
        "a window whose facts cannot be read has no error: {}",
        unreadable[0]
    );
}

/// The fields of a process reading that divide footprint_kb (docs/spec/performance-trace.md).
const FOOTPRINT_PARTS: [&str; 7] = [
    "internal_kb",
    "compressed_kb",
    "purgeable_kb",
    "graphics_kb",
    "media_kb",
    "network_kb",
    "neural_kb",
];

// contract: performance.sampler.reads-the-graphics-process
#[test]
fn the_sampler_reads_the_graphics_process_once() {
    if let Some(config) = std::env::var_os(CHILD) {
        let config = std::path::PathBuf::from(config);
        let writer = records::start_writer(&config);
        performance::command(json!({"action": "on"})).unwrap();
        records::wait_for_first_sample(&config, &writer);
        let mut graphics = Command::new("sleep").arg("30").spawn().unwrap();
        let graphics_pid = graphics.id();
        // Two windows name the one GPU process of the application, and a third names none.
        for window in ["window-a", "window-b"] {
            performance::window_add(
                window,
                std::sync::Arc::new(move || {
                    Ok(performance::WindowProcesses {
                        page: None,
                        graphics: Some(graphics_pid),
                        documents: Vec::new(),
                    })
                }),
            );
        }
        performance::window_add(
            "window-c",
            std::sync::Arc::new(|| {
                Ok(performance::WindowProcesses {
                    page: None,
                    graphics: None,
                    documents: Vec::new(),
                })
            }),
        );
        performance::sample();
        for window in ["window-a", "window-b", "window-c"] {
            performance::window_remove(window);
        }
        performance::command(json!({"action": "off"})).unwrap();
        graphics.kill().unwrap();
        graphics.wait().unwrap();
        writer.flush().unwrap();
        return;
    }
    let config = in_child("the_sampler_reads_the_graphics_process_once");
    let samples = trace_fields(config.path(), "host.sampler.memory");
    let graphics: Vec<_> = samples.iter().filter(|s| s["role"] == "graphics").collect();
    assert_eq!(graphics.len(), 1, "graphics samples: {samples:?}");
    assert!(
        graphics[0]["pid"].as_u64().is_some_and(|pid| pid > 0)
            && graphics[0].get("window").is_none(),
        "the graphics sample names its process and no window: {}",
        graphics[0]
    );
    assert!(
        graphics[0]["footprint_kb"]
            .as_u64()
            .is_some_and(|size| size > 0)
            && graphics[0]["rss_kb"].as_u64().is_some_and(|size| size > 0),
        "the graphics sample holds no footprint: {}",
        graphics[0]
    );
}

// contract: performance.sampler.divides-the-footprint
#[test]
fn the_sampler_divides_the_footprint_of_each_process() {
    if let Some(config) = std::env::var_os(CHILD) {
        let config = std::path::PathBuf::from(config);
        let writer = records::start_writer(&config);
        performance::command(json!({"action": "on"})).unwrap();
        records::wait_for_first_sample(&config, &writer);
        let mut page = Command::new("sleep").arg("30").spawn().unwrap();
        let page_pid = page.id();
        performance::window_add(
            "window-a",
            std::sync::Arc::new(move || {
                Ok(performance::WindowProcesses {
                    page: Some(page_pid),
                    graphics: None,
                    documents: vec![performance::DocumentProcess {
                        surface: "surface-b".into(),
                        document: "page".into(),
                        process: 0,
                    }],
                })
            }),
        );
        performance::sample();
        performance::window_remove("window-a");
        performance::command(json!({"action": "off"})).unwrap();
        page.kill().unwrap();
        page.wait().unwrap();
        writer.flush().unwrap();
        return;
    }
    let config = in_child("the_sampler_divides_the_footprint_of_each_process");
    let samples = trace_fields(config.path(), "host.sampler.memory");
    let page = samples
        .iter()
        .find(|s| s["role"] == "page" && s["window"] == "window-a")
        .expect("a page sample names window-a");
    let own = samples
        .iter()
        .find(|s| s.get("rss_host_kb").is_some())
        .expect("a sample of the host");
    for (name, fields) in [("page", page), ("host", own)] {
        for part in FOOTPRINT_PARTS {
            assert!(
                fields[part].as_u64().is_some(),
                "the {name} sample holds no {part}: {fields}"
            );
        }
        // Every running process holds anonymous memory, so its internal ledger is above zero.
        assert!(
            fields["internal_kb"].as_u64().is_some_and(|size| size > 0),
            "the {name} sample holds no internal memory: {fields}"
        );
    }
    let not_started = samples
        .iter()
        .find(|s| s["role"] == "document" && s["surface"] == "surface-b")
        .expect("a document sample names surface-b");
    for part in FOOTPRINT_PARTS {
        assert!(
            not_started.get(part).is_none(),
            "a web view whose process has not started was recorded with {part}: {not_started}"
        );
    }
}

// contract: performance.sampler.attributes-the-work-of-the-routines
#[test]
fn the_sampler_attributes_the_work_of_the_routines() {
    let lines = concat!(
        r#"{"ts_us":1000,"mono_ns":1,"seq":1,"level":"info","layer":"host","event":"log.open","fields":{"schema":3,"pid":1,"role":"host","boot":"a"}}"#,
        "\n",
        r#"{"ts_us":1001,"mono_ns":2,"seq":2,"level":"debug","layer":"host","event":"host.x.y","fields":{"n":2}}"#,
        "\n"
    );
    if let Some(config) = std::env::var_os(CHILD) {
        let config = std::path::Path::new(&config);
        let writer = records::start_writer(config);
        performance::command(json!({"action": "on"})).unwrap();
        records::wait_for_first_sample(config, &writer);
        // The sample that the switch stored at once starts the interval; the work below falls into the next sample.
        let file = config.join("indexed").join("host-a.jsonl");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, lines).unwrap();
        let (updated, update) = std::sync::mpsc::channel();
        let (observe, stop) = soksak_host::log_query::start_log_indexer(move |_path, result| {
            let _ = updated.send(result);
        });
        observe(&file, lines.len() as u64);
        update.recv().unwrap().unwrap();
        stop();
        performance::sample();
        performance::command(json!({"action": "off"})).unwrap();
        writer.flush().unwrap();
        return;
    }
    let config = in_child("the_sampler_attributes_the_work_of_the_routines");
    let samples = trace_fields(config.path(), "host.sampler.routines");
    assert!(
        samples.len() >= 2,
        "the sampler stored {} records of the routines, want one at each sample",
        samples.len()
    );
    let last = samples.last().unwrap();
    let wall = last["wall_us"].as_i64().unwrap_or(0);
    assert!(
        wall > 0 && last["cpu_us"].as_i64().is_some_and(|cpu| cpu >= 0),
        "the record holds no wall time or processor time: {last}"
    );
    let index = last["routines"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|entry| entry["name"] == "log-index");
    assert!(
        index.is_some_and(|entry| entry["wakes"] == 1 && entry["bytes"] == lines.len()),
        "the record does not count one wake of log-index that read {} bytes: {last}",
        lines.len()
    );
    let micros = index.unwrap()["micros"].as_i64().unwrap_or(-1);
    assert!(
        (0..=wall).contains(&micros),
        "the work of log-index took {micros} microseconds of {wall}: {last}"
    );
}

// A wake of service-messages also counts as the routine of the kind of its line: a message for the owning window as
// service-messages.message and an image message as service-messages.image, so the sampler attributes the work of the lines to
// the kinds of messages. The service echoes each line that the host sends.
// contract: performance.sampler.attributes-the-kinds-of-service-messages
#[test]
fn the_sampler_attributes_the_kinds_of_service_messages() {
    use sidecar_recorder::SendAsRecorder;
    use std::io::{BufRead, BufReader, Write};
    if let Some(config) = std::env::var_os(CHILD) {
        let config = std::path::Path::new(&config);
        let writer = records::start_writer(config);
        performance::command(json!({"action": "on"})).unwrap();
        records::wait_for_first_sample(config, &writer);
        let executable_directory = folder::Folder::new();
        let config_directory = folder::Folder::new();
        let service_directory = config_directory.path().join("services/echo");
        std::fs::create_dir_all(&service_directory).unwrap();
        let socket_path = service_directory.join("kinds.sock");
        let listener = soksak_host_test_support::test_system::bind_listener(&socket_path).unwrap();
        let endpoint = json!({"protocol": 1, "pid": std::process::id(), "socket": socket_path, "token": "kinds-token"});
        std::fs::write(
            service_directory.join("endpoint.json"),
            serde_json::to_vec(&endpoint).unwrap(),
        )
        .unwrap();
        // The service answers hello and echoes each other line.
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 0 {
                let request: serde_json::Value = serde_json::from_str(&line).unwrap();
                let reply = if request["operation"] == "hello" {
                    json!({"operation": "hello", "protocol": 1, "ok": true}).to_string()
                } else {
                    line.trim_end().to_string()
                };
                if writeln!(stream, "{reply}").is_err() {
                    return;
                }
                line.clear();
            }
        });
        let declarations = vec![soksak_host::sidecars::SidecarDeclaration {
            name: "@fixture/sidecar-echo".to_string(),
            folder: executable_directory.path().to_path_buf(),
            data: br#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#.to_vec(),
            error: None,
            version: "0.0.1".to_string(),
            dependents: Vec::new(),
        }];
        let sidecars = soksak_host::sidecars::Sidecars::new(
            &declarations,
            config_directory.path().to_path_buf(),
        )
        .unwrap();
        let (owner, events) = sidecar_recorder::owner("kinds", "/projects/kinds");
        let raw = |text: &str| serde_json::value::RawValue::from_string(text.to_string()).unwrap();
        for body in [r#"{"operation":"open"}"#, r#"{"operation":"output"}"#] {
            sidecars
                .send_as(&owner, "@fixture/sidecar-echo", "surface", &raw(body))
                .unwrap();
            events.recv().unwrap();
        }
        // The detach acknowledgement is an image message that the window does not receive; the echo of the message after it
        // shows that the reader handled it. The stop ends the reader after its last wake, so every wake has counted before
        // the sample.
        for body in [r#"{"image":{"detached":5}}"#, r#"{"operation":"output"}"#] {
            sidecars
                .send_as(&owner, "@fixture/sidecar-echo", "surface", &raw(body))
                .unwrap();
        }
        events.recv().unwrap();
        sidecars.stop();
        performance::sample();
        performance::command(json!({"action": "off"})).unwrap();
        writer.flush().unwrap();
        return;
    }
    let config = in_child("the_sampler_attributes_the_kinds_of_service_messages");
    let mut wakes = std::collections::BTreeMap::<String, u64>::new();
    for sample in trace_fields(config.path(), "host.sampler.routines") {
        for entry in sample["routines"].as_array().into_iter().flatten() {
            *wakes
                .entry(entry["name"].as_str().unwrap_or_default().to_string())
                .or_default() += entry["wakes"].as_u64().unwrap_or(0);
        }
    }
    for (name, count) in [
        ("service-messages.message", 3),
        ("service-messages.image", 1),
    ] {
        assert_eq!(
            wakes.get(name).copied().unwrap_or(0),
            count,
            "the samples count the wakes of {name}: {wakes:?}"
        );
    }
}
