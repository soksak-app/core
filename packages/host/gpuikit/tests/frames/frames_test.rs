//! The frame state of a window that draws its workbench in GPUI (docs/spec/hosts.md#gpui-framework): each drawn frame is counted
//! once, as a frame that asks for another when the next frame request draws again and as a settled frame when it draws none, and a
//! notice is answered after a frame that began after the notice presented.

use std::sync::{Arc, Mutex};

use soksak_host::window_frames::{WindowFrameCounters, WindowFrames};

use super::{Notice, Painted};

/// A notice that records each answer into answers under name.
fn notice(answers: &Arc<Mutex<Vec<String>>>, name: &'static str) -> Notice {
    let answers = Arc::clone(answers);
    Box::new(move |answer| {
        answers
            .lock()
            .expect("a test holds the answers alone")
            .push(format!("{name}: {answer:?}"))
    })
}

/// The frame state of a window with new counters, and the counters.
fn painted() -> (Painted, Arc<WindowFrames>) {
    let counters = Arc::new(WindowFrames::new("main"));
    (Painted::new(Arc::clone(&counters)), counters)
}

/// The counters with frames and settled.
fn counted(frames: u64, settled: bool) -> WindowFrameCounters {
    WindowFrameCounters {
        frames,
        command_buffers: frames,
        settled,
    }
}

// A frame after which the next frame request draws none is counted once as a frame that left the window settled, and no frame is
// counted before the request judged it.
// contract: gpuikit.frames.counts-each-drawn-frame
#[test]
fn a_frame_that_no_frame_follows_is_counted_as_settled() {
    let (mut painted, counters) = painted();
    let frame = painted.begin(0);
    assert!(painted.presented(frame, 0).is_empty());
    assert_eq!(counters.counters(), counted(0, false));
    painted.judged(frame);
    assert_eq!(counters.counters(), counted(1, true));
    painted.judged(frame);
    assert_eq!(counters.counters(), counted(1, true));
}

// A frame that the next frame request draws again asked for a frame, so the window is not settled until the last frame of the burst
// is judged, and the judgement of the earlier frame counts nothing more.
// contract: gpuikit.frames.counts-each-drawn-frame
#[test]
fn a_frame_that_another_frame_follows_asks_for_a_frame() {
    let (mut painted, counters) = painted();
    let first = painted.begin(0);
    painted.presented(first, 0);
    let second = painted.begin(0);
    assert_eq!(counters.counters(), counted(1, false));
    painted.judged(first);
    assert_eq!(counters.counters(), counted(1, false));
    painted.presented(second, 0);
    painted.judged(second);
    assert_eq!(counters.counters(), counted(2, true));
}

// A notice waits for a frame that begins after it: the frame that draws while it arrives does not answer it, the next frame answers
// it after its presentation, and a window that ends ends each notice that waits with that failure.
// contract: gpuikit.frames.notice-after-the-next-frame
#[test]
fn a_notice_is_answered_after_the_next_frame_presented() {
    let (mut painted, _) = painted();
    let answers = Arc::new(Mutex::new(Vec::new()));
    let drawing = painted.begin(0);
    painted.wait(notice(&answers, "input"));
    assert!(painted.presented(drawing, 0).is_empty());
    let next = painted.begin(0);
    assert!(answers.lock().expect("one thread").is_empty());
    for done in painted.presented(next, 0) {
        done(Ok(()));
    }
    assert_eq!(*answers.lock().expect("one thread"), ["input: Ok(())"]);
    painted.wait(notice(&answers, "closed"));
    drop(painted);
    assert_eq!(
        *answers.lock().expect("one thread"),
        [
            "input: Ok(())",
            "closed: Err(\"the window ended before its next frame\")"
        ]
    );
}
