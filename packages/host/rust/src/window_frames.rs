//! The frame counters and records of a window whose workbench the host draws (docs/spec/hosts.md#framework-changes, U7). Each
//! report runs on the thread that drew the frame, and status reads, notifications and diagnostics read on threads of their own.

use std::sync::atomic::{AtomicI64, AtomicU8, AtomicU64, Ordering};
use std::sync::{PoisonError, RwLock};

use serde_json::{Value, json};

use crate::event_log::Level;
use crate::log_policy::{Class, gate_event};

/// What the last frame of a window reported.
const SETTLED_UNKNOWN: u8 = 0;
const SETTLED_NO: u8 = 1;
const SETTLED_YES: u8 = 2;

/// The record of one frame. The times are nanoseconds of the host event clock; a `request` of 0 tells that the frame requested
/// no presentation, and a `committed` of 0 that it committed no command buffer.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameRecord {
    pub start: u64,
    pub request: u64,
    pub end: u64,
    pub drawable_wait: u64,
    pub committed: u64,
    pub damage: i64,
    pub nodes: i64,
    pub outcome: &'static str,
    pub command_buffer: bool,
    pub asks_frame: bool,
    pub animates: bool,
    pub repaints: bool,
    pub timer: bool,
}

/// The frame counters of `host.window`: the frames and the command buffers that the window counted, and whether the window
/// settled after its last frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowFrameCounters {
    pub frames: u64,
    pub command_buffers: u64,
    pub settled: bool,
}

/// The notice of a frame that changes the counters of the status of the window.
type Settled = Box<dyn Fn() + Send + Sync>;

/// Counts the frames and the command buffers of one window and writes their records to the event log.
pub struct WindowFrames {
    window: String,
    frames: AtomicU64,
    command_buffers: AtomicU64,
    settled: AtomicU8,
    nodes: AtomicI64,
    native_views: AtomicI64,
    on_settled: RwLock<Option<Settled>>,
}

/// A frame time as the decimal string of a record, or null for 0, which tells that the frame has no such time.
fn optional_time(time: u64) -> Value {
    if time == 0 {
        Value::Null
    } else {
        Value::String(time.to_string())
    }
}

impl WindowFrames {
    /// The counters of the window named window.
    pub fn new(window: impl Into<String>) -> Self {
        Self {
            window: window.into(),
            frames: AtomicU64::new(0),
            command_buffers: AtomicU64::new(0),
            settled: AtomicU8::new(SETTLED_UNKNOWN),
            nodes: AtomicI64::new(0),
            native_views: AtomicI64::new(0),
            on_settled: RwLock::new(None),
        }
    }

    /// The time of a record, or 0 while the class `frame` stores no record.
    pub fn clock(&self) -> u64 {
        if !gate_event(Class::Frame, Level::Debug) {
            return 0;
        }
        match crate::platform::current().and_then(|system| system.monotonic_ns()) {
            Ok(time) => time,
            Err(error) => {
                crate::application_log::log_error("frame record clock", error);
                0
            }
        }
    }

    /// Counts one frame and writes its record. A record of a frame that began while the class stored nothing has no start, and
    /// is not written.
    pub fn frame(&self, record: &FrameRecord) {
        self.frames.fetch_add(1, Ordering::Relaxed);
        if record.command_buffer {
            self.command_buffers.fetch_add(1, Ordering::Relaxed);
        }
        self.nodes.store(record.nodes, Ordering::Relaxed);
        let state = if record.asks_frame || record.animates || record.repaints || record.timer {
            SETTLED_NO
        } else {
            SETTLED_YES
        };
        let previous = self.settled.swap(state, Ordering::Relaxed);
        if previous != state || state == SETTLED_YES {
            let notice = self
                .on_settled
                .read()
                // default: a lock that a panicking thread poisoned still holds the notice, which is only read; the panic hook
                // records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            if let Some(notify) = notice.as_ref() {
                notify();
            }
        }
        if record.start == 0 || !gate_event(Class::Frame, Level::Debug) {
            return;
        }
        crate::event_record::emit_host(
            Level::Debug,
            "host.frame.record",
            json!({
                "window": self.window,
                "start_ns": record.start.to_string(),
                "request_ns": optional_time(record.request),
                "end_ns": record.end.to_string(),
                "damage": record.damage,
                "nodes": record.nodes,
                "drawable_wait_ns": record.drawable_wait.to_string(),
                "outcome": record.outcome,
                "command_buffer": record.command_buffer,
                "commit_ns": optional_time(record.committed),
                "asks_frame": record.asks_frame,
                "animates": record.animates,
                "repaints": record.repaints,
                "timer": record.timer,
            }),
        );
    }

    /// Counts one command buffer committed outside a frame and writes its record. kind is stashed, offscreen or pixels.
    pub fn commit(&self, kind: &str, at: u64) {
        self.command_buffers.fetch_add(1, Ordering::Relaxed);
        if at == 0 || !gate_event(Class::Frame, Level::Debug) {
            return;
        }
        crate::event_record::emit_host(
            Level::Debug,
            "host.frame.commit",
            json!({"window": self.window, "kind": kind, "commit_ns": at.to_string()}),
        );
    }

    /// Writes the record of a command buffer that completed: committed is the `committed` of its frame or the time of its commit
    /// outside a frame, and completed the time its completed handler ran.
    pub fn complete(&self, committed: u64, completed: u64) {
        if committed == 0 || !gate_event(Class::Frame, Level::Debug) {
            return;
        }
        crate::event_record::emit_host(
            Level::Debug,
            "host.frame.complete",
            json!({
                "window": self.window,
                "commit_ns": committed.to_string(),
                "complete_ns": completed.to_string(),
            }),
        );
    }

    /// Runs notify after a frame that leaves the window settled and after a frame that ends its rest: each frame changes the
    /// counters of the status of the window, and a watcher hears of them when a burst of frames ends, not at each frame.
    pub fn on_settled(&self, notify: impl Fn() + Send + Sync + 'static) {
        let mut notice = self
            .on_settled
            .write()
            // default: a lock that a panicking thread poisoned holds a notice that this one replaces; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        *notice = Some(Box::new(notify));
    }

    /// The counters of `host.window`. A window that drew no frame has counted none, and has not settled.
    pub fn counters(&self) -> WindowFrameCounters {
        WindowFrameCounters {
            frames: self.frames.load(Ordering::Relaxed),
            command_buffers: self.command_buffers.load(Ordering::Relaxed),
            settled: self.settled.load(Ordering::Relaxed) == SETTLED_YES,
        }
    }

    /// The number of nodes of the last build pass of the window.
    pub fn nodes(&self) -> i64 {
        self.nodes.load(Ordering::Relaxed)
    }

    /// Stores the number of native view elements that the last placement of the window showed. The placement runs on the thread
    /// of the frame, and a diagnostic read reads the number on a thread of its own.
    pub fn set_native_views(&self, count: i64) {
        self.native_views.store(count, Ordering::Relaxed);
    }

    /// The number of native view elements that the last placement of the window showed.
    pub fn native_views(&self) -> i64 {
        self.native_views.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
#[path = "window_frames_test.rs"]
mod window_frames_test;
