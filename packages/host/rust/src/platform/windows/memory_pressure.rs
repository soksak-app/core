//! The memory pressure owner of the process (docs/spec/hosts.md#memory-pressure) on Windows: the low and the high memory resource
//! notifications of the system (CreateMemoryResourceNotification). The low one is signaled while the available physical memory
//! is low and the high one while it is high, so a signaled low notification is the level critical, a signaled high one the
//! level normal, and neither the level warn. A notification signals only the entry into its state, and no event reports its
//! end, so the watch waits for the notifications that are not signaled at its level: normal ends at the low notification,
//! critical at the high one, and warn at either.

use std::cell::RefCell;

use ::windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use ::windows::Win32::System::Memory::{
    CreateMemoryResourceNotification, HighMemoryResourceNotification,
    LowMemoryResourceNotification, MEMORY_RESOURCE_NOTIFICATION_TYPE,
    QueryMemoryResourceNotification,
};
use ::windows::Win32::System::Threading::{INFINITE, WaitForMultipleObjects};
use ::windows::core::BOOL;

use super::application_log::log_error;
use super::ui_thread::post;

/// The level of the states of the low and the high notification.
pub(super) fn memory_level(low: bool, high: bool) -> &'static str {
    if low {
        "critical"
    } else if high {
        "normal"
    } else {
        "warn"
    }
}

/// Which notifications end level, as (low, high): the ones that are not signaled while level holds.
pub(super) fn memory_waits(level: &str) -> (bool, bool) {
    (level != "critical", level != "normal")
}

/// The low and the high notification of the system, as handle values, which a thread of its own waits for.
pub(super) struct Notifications {
    low: isize,
    high: isize,
}

impl Drop for Notifications {
    fn drop(&mut self) {
        for handle in [self.low, self.high] {
            // SAFETY: the handle is a notification that this value created and closes once.
            if let Err(error) = unsafe { CloseHandle(HANDLE(handle as *mut _)) } {
                log_error("memory pressure", format!("CloseHandle: {error}"));
            }
        }
    }
}

fn create(kind: MEMORY_RESOURCE_NOTIFICATION_TYPE, name: &str) -> Result<isize, String> {
    // SAFETY: the call takes a notification type and returns a handle that the caller owns.
    unsafe { CreateMemoryResourceNotification(kind) }
        .map(|handle| handle.0 as isize)
        .map_err(|error| {
            format!(
                "memory pressure: CreateMemoryResourceNotification of the {name} notification: {error}"
            )
        })
}

fn signaled(handle: isize, name: &str) -> Result<bool, String> {
    let mut state = BOOL(0);
    // SAFETY: the handle is a notification of this process, and the call writes its state.
    unsafe { QueryMemoryResourceNotification(HANDLE(handle as *mut _), &mut state) }.map_err(
        |error| {
            format!(
                "memory pressure: QueryMemoryResourceNotification of the {name} notification: {error}"
            )
        },
    )?;
    Ok(state.as_bool())
}

/// Creates the two notifications and returns the level of their states.
pub(super) fn open_notifications() -> Result<(Notifications, &'static str), String> {
    let low = create(LowMemoryResourceNotification, "low")?;
    let notifications = Notifications {
        low,
        high: match create(HighMemoryResourceNotification, "high") {
            Ok(high) => high,
            Err(error) => {
                // SAFETY: the low notification was created above and is closed once.
                if let Err(close) = unsafe { CloseHandle(HANDLE(low as *mut _)) } {
                    log_error("memory pressure", format!("CloseHandle: {close}"));
                }
                return Err(error);
            }
        },
    };
    let level = memory_level(
        signaled(notifications.low, "low")?,
        signaled(notifications.high, "high")?,
    );
    Ok((notifications, level))
}

impl Notifications {
    /// Waits for the notifications that end each level and gives each new level to the source on the UI thread. A failed wait
    /// ends the watch with an error record, because no level can be observed after it.
    fn watch(&self, mut level: &'static str) {
        loop {
            let (low, high) = memory_waits(level);
            let mut handles = Vec::new();
            let mut levels = Vec::new();
            if low {
                handles.push(HANDLE(self.low as *mut _));
                levels.push("critical");
            }
            if high {
                handles.push(HANDLE(self.high as *mut _));
                levels.push("normal");
            }
            // SAFETY: the handles are notifications that live while this value lives.
            let signaled = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
            let Some(next) = signaled
                .0
                .checked_sub(WAIT_OBJECT_0.0)
                .and_then(|index| levels.get(index as usize).copied())
            else {
                log_error(
                    "memory pressure",
                    format!(
                        "WaitForMultipleObjects: {:#x}: {}",
                        signaled.0,
                        ::windows::core::Error::from_thread()
                    ),
                );
                return;
            };
            level = next;
            if let Err(error) = post(Box::new(move || receive(next))) {
                log_error("memory pressure", format!("level {next}: {error}"));
            }
        }
    }
}

/// The level in force and the reports of the source.
pub(super) struct Source {
    report: Option<crate::memory_pressure::Report>,
    level: &'static str,
    seq: u64,
}

impl Default for Source {
    /// A source that has not started. It assumes the level normal before its first report, as on the other systems.
    fn default() -> Self {
        Self {
            report: None,
            level: "normal",
            seq: 0,
        }
    }
}

impl Source {
    /// Keeps report for the source. A second source is refused.
    pub(super) fn start(&mut self, report: crate::memory_pressure::Report) -> Result<(), String> {
        if self.report.is_some() {
            return Err("the memory pressure source is already started".into());
        }
        self.report = Some(report);
        Ok(())
    }

    /// Reports level with the next seq when it is not the level in force.
    pub(super) fn receive(&mut self, level: &'static str) {
        if self.level == level {
            return;
        }
        let Some(report) = &self.report else {
            panic!("the memory pressure level {level} arrived before the start of the source");
        };
        self.level = level;
        self.seq += 1;
        report(level, self.seq);
    }

    /// Delivers a level of the contract as the notifications deliver it.
    pub(super) fn inject(&mut self, level: &str) -> Result<(), String> {
        let known = ["normal", "warn", "critical"]
            .into_iter()
            .find(|known| *known == level);
        match known {
            Some(level) if self.report.is_some() => {
                self.receive(level);
                Ok(())
            }
            _ => Err(format!(
                "the memory pressure source did not accept the level {level}"
            )),
        }
    }
}

thread_local! {
    /// The one source of the process, held on the UI thread, which starts it and receives its levels.
    static SOURCE: RefCell<Source> = RefCell::default();
}

fn receive(level: &'static str) {
    SOURCE.with(|source| source.borrow_mut().receive(level));
}

/// Starts the source of the process; report runs on the UI thread with each change of level. The level of the notifications at
/// the start is a change when it is not normal. Call it on the UI thread.
pub fn start(report: crate::memory_pressure::Report) -> Result<(), String> {
    SOURCE.with(|source| source.borrow_mut().start(report))?;
    let (notifications, level) = match open_notifications() {
        Ok(opened) => opened,
        Err(error) => {
            SOURCE.with(|source| source.borrow_mut().report = None);
            return Err(format!(
                "failed to start the memory pressure source: {error}"
            ));
        }
    };
    receive(level);
    crate::routine::spawn_named("memory-pressure", move || notifications.watch(level));
    Ok(())
}

/// Delivers the level as the memory pressure source delivers it. Call it on the UI thread.
pub fn inject(level: &str) -> Result<(), String> {
    SOURCE.with(|source| source.borrow_mut().inject(level))
}

#[cfg(test)]
#[path = "memory_pressure_test.rs"]
mod tests;
