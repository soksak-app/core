//! The GPU process of `host.window` and of the sampler: the native value passes through, a platform that does not report it and a
//! GPU process that does not exist give null, and a value that is not a positive process id is refused. The same cases run in the
//! Go host.
use super::*;

// contract: window.facts.graphics-process
#[test]
fn host_window_reports_the_graphics_process() {
    assert_eq!(
        window_graphics_process(&json!({"graphicsProcess": 4201})).unwrap(),
        Some(4201)
    );
    // A platform whose facts do not report it, and a GPU process that does not exist yet.
    assert_eq!(window_graphics_process(&json!({})).unwrap(), None);
    assert_eq!(
        window_graphics_process(&json!({"graphicsProcess": null})).unwrap(),
        None
    );
    for invalid in [
        json!({"graphicsProcess": 0}),
        json!({"graphicsProcess": -1}),
        json!({"graphicsProcess": "4201"}),
        json!({"graphicsProcess": 4_294_967_296u64}),
    ] {
        assert!(
            window_graphics_process(&invalid).is_err(),
            "{invalid} was accepted"
        );
    }
    let declarations = host_declarations();
    let window = declarations["status"]
        .as_array()
        .unwrap()
        .iter()
        .find(|status| status["name"] == "host.window")
        .expect("the host.window declaration");
    assert_eq!(
        window["schema"]["properties"]["graphicsProcess"],
        json!({"type": ["integer", "null"]})
    );
}
