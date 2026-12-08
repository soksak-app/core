use super::*;

use std::sync::atomic::AtomicU64;

use ::windows::Win32::UI::WindowsAndMessaging::{IsWindowVisible, WS_OVERLAPPEDWINDOW};
use serde_json::Value;

use super::super::capture::frame_bounds;
use super::super::capture::tests::{
    TEST_RED, client_point, colour_window, destroy, in_test_time, on_ui, show_colour_windows,
    start_test_ui_thread, within_deadline,
};
use super::super::capture::union;
use super::super::capture_frame::tests::read_frame;
use super::super::show_windows::show_window;

use crate::platform::windows::window::tests::{DesktopHold, hold_desktop};

/// Gives each capture call of a test a new, larger token, as the host does.
static TEST_TOKENS: AtomicU64 = AtomicU64::new(1 << 40);

fn token() -> u64 {
    TEST_TOKENS.fetch_add(1, Ordering::SeqCst)
}

/// The recordings and the hold of a new window are one state of the process and capture windows on the screen, so the tests of
/// this module run one at a time, under the desktop lock that every test of the desktop holds.
fn serial() -> DesktopHold {
    hold_desktop()
}

/// The rows of stills.jsonl of a recording folder.
fn still_rows(folder: &std::path::Path) -> Vec<Value> {
    std::fs::read_to_string(folder.join("stills.jsonl"))
        .expect("stills.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).expect("a row"))
        .collect()
}

/// Whether window is shown.
fn visible(window: Handle) -> bool {
    unsafe { IsWindowVisible(HWND(window as *mut c_void)) }.as_bool()
}

// A recording of a window writes one frame per planned still, which the reader of recordings reads, with increasing request times,
// each holding the pixels of the window, and stills.jsonl names each frame; no still is missed.
// contract: platform.windows.capture.recording-writes-its-frames
#[test]
fn a_recording_writes_a_frame_of_the_window_for_each_planned_still() {
    let _serial = serial();
    within_deadline(move || {
        let shown = show_colour_windows();
        let folder = tempfile::tempdir().expect("a test folder");
        open(shown.window as isize, false).expect("the open");
        let begun = clock().expect("the clock");
        in_test_time(token(), |token| {
            start(&folder.path().to_string_lossy(), 20.0, 0.0, 5, token)
        })
        .expect("the start");
        // The stop waits for a still requested at or after the plan of still 4, 80 ms after the start.
        assert_eq!(
            in_test_time(token(), |token| stop(begun + 80.0, token)),
            Ok(5)
        );
        assert_eq!(missed(), 0);
        let (window, owned) = (shown.window, shown.owned);
        let (area, red) = on_ui(move || {
            let area = union(
                &frame_bounds(window).expect("the window bounds"),
                &frame_bounds(owned).expect("the owned bounds"),
            );
            (area, client_point(window, 60, 200))
        });
        let rows = still_rows(folder.path());
        assert_eq!(rows.len(), 5);
        let mut previous = 0.0;
        for (index, row) in rows.iter().enumerate() {
            let name = format!("frame-{index:04}.bgra");
            assert_eq!(row["outcome"], "written", "row {index}");
            assert_eq!(row["frame"], name.as_str(), "row {index}");
            let data = std::fs::read(folder.path().join(&name)).expect("the frame file");
            let frame = read_frame(&data).expect("the frame is read");
            let requested = frame.values[6];
            assert!(
                requested > previous && frame.values[7] >= requested,
                "{name} is requested at {requested} ms and completed at {} ms after a still requested at {previous} ms",
                frame.values[7]
            );
            previous = requested;
            let ticks: u64 = row["requested"]
                .as_str()
                .expect("a request time")
                .parse()
                .expect("nanoseconds");
            assert_eq!(ticks as f64 / 1e6, requested, "row {index}");
            let at = (red.y - area.top) as usize * frame.stride + (red.x - area.left) as usize * 4;
            assert_eq!(
                frame.pixels[at..at + 4],
                [0, 0, 255, 255],
                "{name} at the client area"
            );
        }
        let profile = rows[0]["colorProfile"].as_str().expect("a profile");
        assert!(
            folder.path().join(profile).exists(),
            "the colour profile of the frames"
        );
    });
}

// A stop that comes before the planned time of the later stills requests none of them: they are missed and none is late.
// contract: platform.windows.capture.recording-counts-missed-and-late-stills
#[test]
fn a_stop_before_the_plan_counts_the_stills_that_were_not_requested() {
    let _serial = serial();
    within_deadline(move || {
        let shown = show_colour_windows();
        let folder = tempfile::tempdir().expect("a test folder");
        open(shown.window as isize, false).expect("the open");
        in_test_time(token(), |token| {
            start(&folder.path().to_string_lossy(), 1000.0, 10.0, 0, token)
        })
        .expect("the start");
        assert_eq!(in_test_time(token(), |token| stop(0.0, token)), Ok(1));
        assert_eq!((missed(), late()), (9, 0));
        let rows = still_rows(folder.path());
        assert_eq!(rows.len(), 10);
        assert_eq!(rows[1]["outcome"], "not-requested");
        assert_eq!(rows[1]["requested"], Value::Null);
    });
}

// The clock of the recordings is the monotonic clock of the records in milliseconds.
// contract: platform.windows.capture.recording-writes-its-frames
#[test]
fn the_capture_clock_is_the_clock_of_the_records() {
    let _serial = serial();
    let before = monotonic_ns().expect("the clock") as f64 / 1e6;
    let now = clock().expect("the capture clock");
    let after = monotonic_ns().expect("the clock") as f64 / 1e6;
    assert!(
        before <= now && now <= after,
        "{now} is outside {before}..{after}"
    );
}

// The hold of a new window leaves its show off the screen, the wait answers that window, and the start of its recording shows it and
// takes still 0 of it.
// contract: platform.windows.capture.recording-holds-a-new-window
#[test]
fn the_recording_of_a_new_window_shows_the_held_window() {
    let _serial = serial();
    within_deadline(move || {
        start_test_ui_thread();
        hold_new_window().expect("the hold");
        let window = on_ui(|| {
            let window = colour_window(TEST_RED, WS_OVERLAPPEDWINDOW, None, (140, 140, 320, 240));
            show_window(window).expect("the show");
            window
        });
        assert!(
            !visible(window),
            "the held show put the window on the screen"
        );
        assert_eq!(in_test_time(token(), wait_new_window), Ok(window as isize));
        let folder = tempfile::tempdir().expect("a test folder");
        open(window as isize, false).expect("the open");
        let begun = clock().expect("the clock");
        in_test_time(token(), |token| {
            start(&folder.path().to_string_lossy(), 20.0, 0.0, 2, token)
        })
        .expect("the start");
        assert!(
            visible(window),
            "the start of the recording showed the held window"
        );
        assert_eq!(
            in_test_time(token(), |token| stop(begun + 20.0, token)),
            Ok(2)
        );
        let rows = still_rows(folder.path());
        on_ui(move || destroy(window));
        assert_eq!(rows[0]["windows"], serde_json::json!([window]));
    });
}

// The end of the wait for a held window ends the hold: the wait fails with that end, and a later show is not held.
// contract: platform.windows.capture.recording-holds-a-new-window
#[test]
fn the_end_of_the_wait_for_a_new_window_ends_the_hold() {
    let _serial = serial();
    within_deadline(move || {
        start_test_ui_thread();
        hold_new_window().expect("the hold");
        let ended = token();
        end_wait(ended, "the end of the test");
        assert_eq!(
            wait_new_window(ended),
            Err("no new window was shown before the end of the test".to_string())
        );
        // The release runs as a step of the UI thread, so a later step finds the hold ended.
        on_ui(|| ());
        let window = on_ui(|| {
            let window = colour_window(TEST_RED, WS_OVERLAPPEDWINDOW, None, (140, 140, 320, 240));
            show_window(window).expect("the show");
            window
        });
        let shown = visible(window);
        on_ui(move || destroy(window));
        assert!(shown, "a show after the end of the hold was held");
    });
}
