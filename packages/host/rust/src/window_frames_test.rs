//! The frame counters and records of a window whose workbench the host draws. The same cases run in the Go host.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

use super::{FrameRecord, WindowFrames};
use crate::event_record::buffered_fields;

/// The fields of each buffered record of event name that belongs to window.
fn records(name: &str, window: &str) -> Vec<Value> {
    buffered_fields(name)
        .into_iter()
        .filter(|fields| fields["window"] == window)
        .collect()
}

// contract: window.frames.counts-frames-and-reports-settled
#[test]
fn the_frames_count_each_frame_and_each_command_buffer() {
    let frames = WindowFrames::new("count-probe");
    let counters = frames.counters();
    assert_eq!(
        (counters.frames, counters.command_buffers, counters.settled),
        (0, 0, false),
        "a window that drew nothing"
    );
    frames.frame(&FrameRecord {
        outcome: "transaction",
        command_buffer: true,
        nodes: 5,
        ..FrameRecord::default()
    });
    frames.frame(&FrameRecord {
        outcome: "stashed",
        asks_frame: true,
        nodes: 6,
        ..FrameRecord::default()
    });
    frames.commit("stashed", 0);
    frames.frame(&FrameRecord {
        outcome: "undamaged",
        nodes: 7,
        ..FrameRecord::default()
    });
    let counters = frames.counters();
    assert_eq!(
        (counters.frames, counters.command_buffers, counters.settled),
        (3, 2, true)
    );
    assert_eq!(frames.nodes(), 7, "the nodes of the last frame");
}

// contract: window.frames.counts-frames-and-reports-settled
/// The status of a window changes with each frame, so a watcher hears of a frame when the window settles and when it stops
/// settling, and not of each frame of an animation.
#[test]
fn the_frames_notify_when_a_frame_leaves_the_window_settled_or_ends_its_rest() {
    let frames = WindowFrames::new("settled-probe");
    let notices = Arc::new(AtomicUsize::new(0));
    frames.on_settled({
        let notices = Arc::clone(&notices);
        move || {
            notices.fetch_add(1, Ordering::Relaxed);
        }
    });
    let moving = FrameRecord {
        outcome: "immediate",
        animates: true,
        ..FrameRecord::default()
    };
    let settled = FrameRecord {
        outcome: "immediate",
        ..FrameRecord::default()
    };
    let steps = [
        (&moving, 1),
        (&moving, 1),
        (&settled, 2),
        (&settled, 3),
        (
            &FrameRecord {
                timer: true,
                ..FrameRecord::default()
            },
            4,
        ),
        (
            &FrameRecord {
                repaints: true,
                ..FrameRecord::default()
            },
            4,
        ),
        (
            &FrameRecord {
                asks_frame: true,
                ..FrameRecord::default()
            },
            4,
        ),
        (&settled, 5),
    ];
    for (record, want) in steps {
        frames.frame(record);
        assert_eq!(
            notices.load(Ordering::Relaxed),
            want,
            "notices after {record:?}"
        );
    }
}

// contract: window.frames.records-reach-the-class-frame
#[test]
fn the_frame_records_reach_the_class_frame() {
    let window = "record-probe";
    let frames = WindowFrames::new(window);
    frames.frame(&FrameRecord {
        start: 10,
        end: 40,
        damage: 12,
        nodes: 3,
        outcome: "undamaged",
        ..FrameRecord::default()
    });
    frames.frame(&FrameRecord {
        start: 50,
        request: 60,
        end: 70,
        drawable_wait: 5,
        damage: 12,
        nodes: 3,
        outcome: "immediate",
        command_buffer: true,
        committed: 61,
        timer: true,
        ..FrameRecord::default()
    });
    frames.commit("stashed", 80);
    frames.complete(61, 90);
    frames.complete(80, 95);
    let written = records("host.frame.record", window);
    assert_eq!(written.len(), 2, "the frame records: {written:?}");
    let first = &written[0];
    assert!(
        first["request_ns"].is_null()
            && first["commit_ns"].is_null()
            && first["start_ns"] == "10"
            && first["outcome"] == "undamaged",
        "the record of a frame without a presentation: {first}"
    );
    let second = &written[1];
    assert!(
        second["request_ns"] == "60"
            && second["end_ns"] == "70"
            && second["drawable_wait_ns"] == "5"
            && second["command_buffer"] == true
            && second["commit_ns"] == "61"
            && second["timer"] == true,
        "the record of a frame that presented: {second}"
    );
    let commits = records("host.frame.commit", window);
    assert!(
        commits.len() == 1 && commits[0]["kind"] == "stashed" && commits[0]["commit_ns"] == "80",
        "the commits: {commits:?}"
    );
    // A completion names the commit of its frame or the commit outside a frame, so a reader joins it to its command buffer.
    let completes = records("host.frame.complete", window);
    assert!(
        completes.len() == 2
            && completes[0]["commit_ns"] == "61"
            && completes[0]["complete_ns"] == "90"
            && completes[1]["commit_ns"] == "80"
            && completes[1]["complete_ns"] == "95",
        "the completions: {completes:?}"
    );
}

// contract: window.frames.native-views-of-the-last-placement
#[test]
fn the_frames_hold_the_native_view_elements_of_the_last_placement() {
    let frames = WindowFrames::new("native-views-probe");
    assert_eq!(frames.native_views(), 0, "a window that placed nothing");
    frames.set_native_views(2);
    frames.set_native_views(1);
    assert_eq!(frames.native_views(), 1, "the count of the last placement");
}
