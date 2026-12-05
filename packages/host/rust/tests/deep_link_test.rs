use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError, mpsc};

use soksak_host::deep_link::{DeepLinkQueue, parse_deep_link};

fn params(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

// contract: deep-link.parse.accepts-core-and-plugin-owners
#[test]
fn deep_link_parse_accepts_core_and_plugin_owners() {
    let link = parse_deep_link("soksak://core/tab.move?tab=a&x=1").expect("core link was refused");
    assert_eq!(link.owner, "core");
    assert_eq!(link.command, "tab.move");
    assert_eq!(link.name(), "core.tab.move");
    assert_eq!(link.params, params(&[("tab", "a"), ("x", "1")]));
    let plugin = parse_deep_link("soksak://sample/open").expect("plugin link was refused");
    assert_eq!(plugin.name(), "sample.open");
    assert!(plugin.params.is_empty());
}

// contract: deep-link.parse.decodes-percent-encoded-params
#[test]
fn deep_link_parse_decodes_percent_encoded_params() {
    let link = parse_deep_link("soksak://core/x?q=a+b%20c&%E2%82%A9=%EA%B0%80&path=%2Ftmp%2Fa.hwp")
        .expect("encoded link was refused");
    assert_eq!(
        link.params,
        params(&[("q", "a b c"), ("₩", "가"), ("path", "/tmp/a.hwp")])
    );
}

// contract: deep-link.parse.rejects-other-scheme
#[test]
fn deep_link_parse_rejects_other_scheme() {
    assert_eq!(
        parse_deep_link("https://core/x").unwrap_err(),
        r#"scheme "https" is not soksak"#
    );
}

// contract: deep-link.parse.rejects-missing-owner-or-command
#[test]
fn deep_link_parse_rejects_missing_owner_or_command() {
    for (value, want) in [
        ("soksak:///x", "owner is missing"),
        ("soksak://core", "command is missing"),
        ("soksak://core/", "command is missing"),
        ("soksak://core/a/b", "command has more than one segment"),
    ] {
        assert_eq!(parse_deep_link(value).unwrap_err(), want, "{value}");
    }
}

// contract: deep-link.parse.rejects-bad-query
#[test]
fn deep_link_parse_rejects_bad_query() {
    for (value, want) in [
        ("soksak://core/x?a=%zz", "invalid percent-encoding"),
        ("soksak://core/x?a=%", "invalid percent-encoding"),
        ("soksak://core/x?a=1&a=2", "parameter a is repeated"),
    ] {
        assert_eq!(parse_deep_link(value).unwrap_err(), want, "{value}");
    }
}

// contract: deep-link.parse.rejects-long-url
#[test]
fn deep_link_parse_rejects_long_url() {
    let long = format!("soksak://core/x?a={}", "a".repeat(8192));
    assert_eq!(
        parse_deep_link(&long).unwrap_err(),
        "URL is longer than 8192 characters"
    );
    assert_eq!(
        parse_deep_link("soksak://[::1/x").unwrap_err(),
        "URL does not parse"
    );
}

// contract: deep-link.parse.rejects-empty-param-name
#[test]
fn deep_link_parse_rejects_empty_param_name() {
    assert_eq!(
        parse_deep_link("soksak://core/x?=x").unwrap_err(),
        "parameter name is empty"
    );
}

// contract: deep-link.launch.kept-links-run-in-order-when-window-ready
#[test]
fn deep_link_queue_runs_kept_links_in_order_when_window_is_ready() {
    let queue = Arc::new(DeepLinkQueue::new());
    let (sender, received) = mpsc::channel();
    let run = move |value: &str| {
        sender
            .send(value.to_string())
            .expect("the test receives the links");
    };
    queue.keep("soksak://core/a".to_string(), run.clone());
    queue.keep("soksak://core/b".to_string(), run.clone());
    assert!(
        received.try_recv().is_err(),
        "kept links ran before the window was ready"
    );
    queue.ready(run);
    let ran = [
        received.recv().expect("the queue runs link a"),
        received.recv().expect("the queue runs link b"),
    ];
    assert_eq!(ran, ["soksak://core/a", "soksak://core/b"]);
}

// contract: deep-link.launch.later-link-runs-at-once
#[test]
fn deep_link_queue_runs_later_link_at_once() {
    let queue = Arc::new(DeepLinkQueue::new());
    let (sender, received) = mpsc::channel();
    let run = move |value: &str| {
        sender
            .send(value.to_string())
            .expect("the test receives the links");
    };
    queue.ready(run.clone());
    queue.keep("soksak://core/c".to_string(), run.clone());
    assert_eq!(
        received.recv().expect("the queue runs link c"),
        "soksak://core/c"
    );
    queue.ready(run.clone());
    queue.keep("soksak://core/d".to_string(), run);
    assert_eq!(
        received.recv().expect("the queue runs link d"),
        "soksak://core/d",
        "a second ready notification ran a link again"
    );
}

// contract: deep-link.launch.links-run-in-arrival-order
// The function of the links holds the first link until every link was handed to the queue, so each handoff returns before a
// link runs, and the links that wait run one at a time in arrival order.
#[test]
fn deep_link_queue_runs_links_in_arrival_order_without_waiting_for_them() {
    let queue = Arc::new(DeepLinkQueue::new());
    let links: Vec<String> = (0..64)
        .map(|index| format!("soksak://core/open?index={index}"))
        .collect();
    let (release, released) = mpsc::channel::<()>();
    let released = Arc::new(Mutex::new(released));
    let (sender, received) = mpsc::channel();
    let run = move |value: &str| {
        // The test releases the links by dropping the sender, and a closed channel answers at once.
        assert!(
            released
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .recv()
                .is_err(),
            "the release sends no message"
        );
        sender
            .send(value.to_string())
            .expect("the test receives the links");
    };
    queue.ready(run.clone());
    for link in &links {
        queue.keep(link.clone(), run.clone());
    }
    drop(release);
    for (index, want) in links.iter().enumerate() {
        assert_eq!(
            &received.recv().expect("the queue runs every link"),
            want,
            "link {index} of the queue"
        );
    }
}
