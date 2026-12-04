//! The tasks of the UI thread. It holds no system call, so it also runs where Windows does not exist.

use std::sync::{Mutex, MutexGuard, PoisonError};

pub type Task = Box<dyn FnOnce() + Send>;
/// Asks the UI thread to run the queue later. It must not run a task itself.
pub type Wake = Box<dyn Fn() -> Result<(), String> + Send + Sync>;

struct State {
    tasks: Vec<Task>,
    wake: Option<Wake>,
}

/// The queue of the UI thread.
pub struct UiQueue {
    state: Mutex<State>,
}

impl UiQueue {
    pub const fn new() -> Self {
        Self {
            state: Mutex::new(State {
                tasks: Vec::new(),
                wake: None,
            }),
        }
    }

    fn locked(&self) -> MutexGuard<'_, State> {
        // default: a lock that a panicking thread poisoned still holds whole tasks; the panic hook records the panic.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Lets the queue take tasks. Call it when the UI thread starts.
    pub fn start(&self, wake: Wake) {
        self.locked().wake = Some(wake);
    }

    /// Queues task as a later step of the UI thread. A task that it refuses never runs. The task enters under the lock of
    /// the wake, so a run that the wake causes finds it.
    pub fn add(&self, task: Task) -> Result<(), String> {
        let mut state = self.locked();
        let Some(wake) = &state.wake else {
            return Err("the UI thread has not started".to_string());
        };
        wake().map_err(|failure| format!("UI task message: {failure}"))?;
        state.tasks.push(task);
        Ok(())
    }

    /// Runs the tasks that were queued when it started, in order. A task that a task queues waits for a later step.
    pub fn run(&self) {
        let tasks = std::mem::take(&mut self.locked().tasks);
        for task in tasks {
            task();
        }
    }
}

impl Default for UiQueue {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "ui_queue_test.rs"]
mod tests;
