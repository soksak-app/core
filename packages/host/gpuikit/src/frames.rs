//! The frames of a GPUI window that draws its workbench in native UI: the adapter counts each frame that the window draws in the
//! frame counters of the host library (`WindowFrames`, U7 of docs/spec/hosts.md#framework-changes), as `frames.go` of the mygo
//! framework adapter does, and answers the notices that wait for a frame after it presented (docs/spec/hosts.md#gpui-framework).
//!
//! GPUI draws a frame and presents it in one update of the application, in a frame request of the display, so work that the draw
//! defers runs after the presentation. GPUI has no interface that tells whether a window asks for another frame, so the adapter
//! judges it by the frames that the display delivers: a frame that the next frame request draws again asked for a frame, and a
//! frame after which the next frame request drew none left the window settled. A frame request runs the callbacks of
//! `on_next_frame` before it draws, so the second request after the presentation judges the frame. No time is assumed: each step
//! waits for a frame request of the display of the window.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit as gpui;
use soksak_host::window_frames::{FrameRecord, WindowFrames};

/// A notice that a window answers once after a frame presented, or with the failure that ends its wait.
pub type Notice = Box<dyn FnOnce(Result<(), String>)>;

/// The frame state of one window, which the main thread holds.
pub struct Painted {
    counters: Arc<WindowFrames>,
    /// The number of the last frame that began to draw.
    drawn: u64,
    /// The frame that presented and whose demand for another frame is not judged yet, with its record.
    pending: Option<(u64, FrameRecord)>,
    /// The start time of the frame that draws.
    start: u64,
    /// The notices that wait for the next frame that draws.
    waiting: Vec<Notice>,
    /// The notices that the frame that draws answers once it presented.
    presenting: Vec<Notice>,
}

impl Painted {
    /// The frame state of a window whose frames counters counts.
    pub fn new(counters: Arc<WindowFrames>) -> Self {
        Self {
            counters,
            drawn: 0,
            pending: None,
            start: 0,
            waiting: Vec::new(),
            presenting: Vec::new(),
        }
    }

    /// A frame begins to draw at start, a time of the host event clock or 0, and returns its number. A frame that presented
    /// before it asked for this frame, so its record is counted as a frame that asks for another, and the notices that waited
    /// are answered after this frame presented.
    pub fn begin(&mut self, start: u64) -> u64 {
        if let Some((_, mut record)) = self.pending.take() {
            record.asks_frame = true;
            self.counters.frame(&record);
        }
        self.drawn += 1;
        self.start = start;
        self.presenting.append(&mut self.waiting);
        self.drawn
    }

    /// The frame number presented at end, a time of the host event clock or 0, and returns the notices that it answers. The
    /// frame is counted when the next frame request judged it ([`Painted::judged`]) or the next frame began ([`Painted::begin`]).
    pub fn presented(&mut self, frame: u64, end: u64) -> Vec<Notice> {
        if frame == self.drawn {
            self.pending = Some((
                frame,
                FrameRecord {
                    start: self.start,
                    end,
                    outcome: "immediate",
                    command_buffer: true,
                    ..FrameRecord::default()
                },
            ));
        }
        std::mem::take(&mut self.presenting)
    }

    /// The frame requests after frame drew no frame, so frame left the window settled and is counted. A frame that a later frame
    /// followed was counted when that frame began.
    pub fn judged(&mut self, frame: u64) {
        if let Some((pending, record)) = self.pending
            && pending == frame
        {
            self.pending = None;
            self.counters.frame(&record);
        }
    }

    /// Adds done, which the window answers after the next frame that it draws presented.
    pub fn wait(&mut self, done: Notice) {
        self.waiting.push(done);
    }
}

impl Drop for Painted {
    /// The window that would draw the frame of each notice that waits ended, so each notice ends with that failure.
    fn drop(&mut self) {
        let mut ended = std::mem::take(&mut self.presenting);
        ended.append(&mut self.waiting);
        for done in ended {
            done(Err("the window ended before its next frame".to_string()));
        }
    }
}

/// Counts the frame that window draws now: called in the render of the root view of the window, which GPUI runs once in each
/// frame that it draws. The frame presents in the same update, so the work that it defers runs after the presentation and
/// answers the notices of the frame; the two frame requests that follow judge whether the frame asked for another.
pub fn frame_drawn(painted: &Rc<RefCell<Painted>>, window: &mut gpui::Window, cx: &mut gpui::App) {
    let counters = Arc::clone(&painted.borrow().counters);
    let frame = painted.borrow_mut().begin(counters.clock());
    let painted = Rc::clone(painted);
    window.defer(cx, move |window, _| {
        let answered = painted.borrow_mut().presented(frame, counters.clock());
        for done in answered {
            done(Ok(()));
        }
        window.on_next_frame(move |window, _| {
            window.on_next_frame(move |_, _| painted.borrow_mut().judged(frame));
        });
    });
}

/// Answers done after the next frame of window presented, and asks the window for that frame.
pub fn after_frame(painted: &Rc<RefCell<Painted>>, done: Notice, window: &mut gpui::Window) {
    painted.borrow_mut().wait(done);
    window.refresh();
}

#[cfg(test)]
#[path = "../tests/frames/frames_test.rs"]
mod frames_test;
