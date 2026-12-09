//! The route of the input of a window between the platform and the framework that draws the workbench of a window without a main
//! page (docs/spec/exposure.md#methods).

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock, PoisonError};

use serde_json::Value;

/// The receiver of an input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Route {
    /// The framework, which gives the input to the workbench that it draws.
    Framework,
    /// The platform, which delivers the input as a native event.
    Platform,
}

/// The pointer phases of `input.pointer` that the route reads.
const DOWN: i32 = 1;
const DRAG: i32 = 2;
const UP: i32 = 3;

/// The open presses that the framework received: the window, the pointer and the button of each, from the delivered press to its
/// delivered release. A later press of the same pointer and button replaces it wherever that press goes.
#[derive(Default)]
pub(crate) struct FrameworkPresses(Mutex<HashSet<(String, String, i32)>>);

impl FrameworkPresses {
    fn held(&self) -> std::sync::MutexGuard<'_, HashSet<(String, String, i32)>> {
        // default: a lock that a panicking thread poisoned still holds the presses, which each section only inserts or removes; the
        // panic hook records the panic.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The route of a pointer input of window. A window with a main page gives every input to the platform. A drag and a release
    /// follow the open press of their pointer and button that the framework received, and go to the platform without one; a move,
    /// a press and a scroll go to the framework when workbench, the hit of their point, answers that the point is on the workbench.
    /// A press ends the open press of its pointer and button in the framework, because the press that follows owns the button.
    pub(crate) fn pointer_route<E>(
        &self,
        main_page: bool,
        window: &str,
        pointer: &str,
        phase: i32,
        button: i32,
        workbench: impl FnOnce() -> Result<bool, E>,
    ) -> Result<Route, E> {
        if main_page {
            return Ok(Route::Platform);
        }
        let key = (window.to_string(), pointer.to_string(), button);
        match phase {
            DRAG | UP => {
                return Ok(if self.held().contains(&key) {
                    Route::Framework
                } else {
                    Route::Platform
                });
            }
            DOWN => {
                self.held().remove(&key);
            }
            _ => {}
        }
        Ok(if workbench()? {
            Route::Framework
        } else {
            Route::Platform
        })
    }

    /// Records a pointer input that the framework received: a press opens the press of its pointer and button, and a release ends it.
    pub(crate) fn delivered(&self, window: &str, pointer: &str, phase: i32, button: i32) {
        let key = (window.to_string(), pointer.to_string(), button);
        match phase {
            DOWN => {
                self.held().insert(key);
            }
            UP => {
                self.held().remove(&key);
            }
            _ => {}
        }
    }
}

/// The open presses of the framework in the process.
pub(crate) fn framework_presses() -> &'static FrameworkPresses {
    static PRESSES: OnceLock<FrameworkPresses> = OnceLock::new();
    PRESSES.get_or_init(FrameworkPresses::default)
}

/// The route of a key or a step of `input.text` of a window whose first responder is responder `{owner, surface, document}` of
/// `host.window`: the framework of a window without a main page while the first responder lies outside every web view and every
/// surface host, and the platform otherwise.
pub(crate) fn key_route(main_page: bool, responder: &Value) -> Route {
    if !main_page && responder["owner"] == "native" && responder["surface"].is_null() {
        Route::Framework
    } else {
        Route::Platform
    }
}

/// The route of a key or a step of `input.text` of a window from the responder owner that the host keeps for it: the platform
/// before the first read of the responder.
pub(crate) fn key_route_of(main_page: bool, owner: &crate::responder::ResponderOwner) -> Route {
    match owner.current() {
        Some(responder) => key_route(main_page, &responder),
        None => Route::Platform,
    }
}

#[cfg(test)]
#[path = "workbench_input_test.rs"]
mod workbench_input_test;
