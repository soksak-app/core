//! The native view elements of the surfaces of a window without a main page, whose workbench shows each surface through an element
//! of its own frame (docs/spec/hosts.md#native-views), and the title bar step of the start of such a workbench.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, PoisonError};

use crate::application_log::{log_error, log_failure};
use crate::framework::{Manager, Window};
use crate::platform::{self, Handle};
use crate::windows::{NativeFailure, window_data, window_data_if_registered};

/// The views of a surface that the workbench of a window without a main page shows through a native view element: the surface host,
/// and the web view of the view page, which takes the keyboard, or 0 while the surface has no view page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SurfaceElement {
    pub surface: Handle,
    pub key: Handle,
}

impl SurfaceElement {
    /// The element that names no view, which a surface that left the window has.
    pub const NONE: SurfaceElement = SurfaceElement { surface: 0, key: 0 };

    fn views(self) -> impl Iterator<Item = Handle> {
        [self.surface, self.key]
            .into_iter()
            .filter(|view| *view != 0)
    }
}

/// The elements of the surfaces of a window by surface id. A frame reads them while it draws and places them later on the main thread,
/// where a surface can close in between, so an element holds its views: a surface that leaves keeps them until the next settled frame,
/// which started after it left.
#[derive(Default)]
pub(crate) struct SurfaceElements(Mutex<HashMap<String, SurfaceElement>>);

impl SurfaceElements {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, SurfaceElement>> {
        // default: a lock that a panicking thread poisoned still holds the elements, which each change keeps whole; the panic hook
        // records the panic.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Makes next the element of the surface id, or removes the element when next names no view, and returns the element it replaced.
    fn swap(&self, id: &str, next: SurfaceElement) -> SurfaceElement {
        let mut elements = self.lock();
        let last = if next == SurfaceElement::NONE {
            elements.remove(id)
        } else {
            elements.insert(id.to_string(), next)
        };
        // default: a surface without an element replaced none.
        last.unwrap_or_default()
    }

    /// The element of the surface id.
    pub(crate) fn get(&self, id: &str) -> Option<SurfaceElement> {
        self.lock().get(id).copied()
    }

    /// The surface host of the element whose surface host is view.
    fn surface(&self, view: Handle) -> Option<Handle> {
        self.lock()
            .values()
            .find(|element| element.surface == view)
            .map(|element| element.surface)
    }
}

/// The operations through which an element holds its views: the retain and the release of a view, and the run of work after the next
/// settled frame of the window, which the platform and the window give and a test records.
pub(crate) trait ElementViews {
    fn retain(&self, view: Handle) -> Result<(), String>;
    fn release(&self, view: Handle) -> Result<(), String>;
    /// Runs done on the main thread after the window presented a frame that started after this call, or fails when the window can
    /// present none.
    fn after_next_frame(&self, done: Box<dyn FnOnce()>) -> Result<(), String>;
}

/// Makes next the element of the surface id and retains its views, and releases the views of the element it replaced after the next
/// settled frame of the window, at once when no frame can follow. Call it on the main thread, before the views of the replaced element
/// close.
pub(crate) fn publish(
    elements: &SurfaceElements,
    id: &str,
    next: SurfaceElement,
    views: std::rc::Rc<dyn ElementViews>,
) {
    for view in next.views() {
        log_failure("surface element", views.retain(view));
    }
    let last = elements.swap(id, next);
    if last == SurfaceElement::NONE {
        return;
    }
    let releasing = std::rc::Rc::clone(&views);
    let release = move || {
        for view in last.views() {
            log_failure("surface element", releasing.release(view));
        }
    };
    let pending = std::rc::Rc::new(std::cell::Cell::new(Some(release)));
    let later = std::rc::Rc::clone(&pending);
    if let Err(error) = views.after_next_frame(Box::new(move || {
        if let Some(release) = later.take() {
            release();
        }
    })) {
        log_error("surface element", error);
        if let Some(release) = pending.take() {
            release();
        }
    }
}

/// Removes every element of a window whose workbench ends, as when the window closes, and releases their views after the next settled
/// frame of the window that views runs. Call it on the main thread, before the views close.
pub(crate) fn end_elements(elements: &SurfaceElements, views: std::rc::Rc<dyn ElementViews>) {
    let ids: Vec<String> = elements.lock().keys().cloned().collect();
    for id in ids {
        publish(
            elements,
            &id,
            SurfaceElement::NONE,
            std::rc::Rc::clone(&views),
        );
    }
}

/// The views of the elements of a window that closed, through the platform: no frame of the window can follow, so the release runs
/// at once.
pub(crate) struct ClosedViews(pub(crate) &'static dyn platform::Platform);

impl ElementViews for ClosedViews {
    fn retain(&self, view: Handle) -> Result<(), String> {
        self.0.retain_view(view)
    }

    fn release(&self, view: Handle) -> Result<(), String> {
        self.0.release_view(view)
    }

    fn after_next_frame(&self, done: Box<dyn FnOnce()>) -> Result<(), String> {
        done();
        Ok(())
    }
}

/// The views of the elements of window through the platform: the retain and the release of the library and the settled wait of the
/// window with its settled presentation.
struct WindowViews {
    window: Window,
    platform: &'static dyn platform::Platform,
}

impl ElementViews for WindowViews {
    fn retain(&self, view: Handle) -> Result<(), String> {
        self.platform.retain_view(view)
    }

    fn release(&self, view: Handle) -> Result<(), String> {
        self.platform.release_view(view)
    }

    fn after_next_frame(&self, done: Box<dyn FnOnce()>) -> Result<(), String> {
        let frontend = self.window.frontend();
        let owner = frontend
            .native_window()
            .map_err(|error| error.to_string())?;
        let present = frontend
            .settled_presentation()
            .map_err(|error| error.to_string())?;
        let done = std::cell::Cell::new(Some(done));
        self.platform.after_settled(
            owner as Handle,
            present as Handle,
            Box::new(move |_| {
                if let Some(done) = done.take() {
                    done();
                }
            }),
        )
    }
}

/// Makes next the element of the surface id of window when the window has no main page, whose workbench draws its surfaces as
/// elements; a window with a main page has no elements. Call it on the main thread, before the views of the replaced element close.
pub(crate) fn set_element(window: &Window, id: &str, next: SurfaceElement) {
    if window.app_handle().framework().main_page() {
        return;
    }
    let Some(data) = window_data_if_registered(window) else {
        return;
    };
    match platform::current() {
        Ok(platform) => publish(
            &data.elements,
            id,
            next,
            std::rc::Rc::new(WindowViews {
                window: window.clone(),
                platform,
            }),
        ),
        Err(error) => log_error("surface element", error),
    }
}

/// The element of the surface id of window. A frame calls it, so it takes no step of the main thread.
pub fn element_of(window: &Window, id: &str) -> Option<SurfaceElement> {
    window_data_if_registered(window)?.elements.get(id)
}

/// The surface host of the element of window whose surface host is view, which a framework names by the integer of its address.
pub fn element_surface(window: &Window, view: Handle) -> Option<Handle> {
    window_data_if_registered(window)?.elements.surface(view)
}

/// The surfaces of window whose image detach is pending, which a workbench without a page reads in place of `pendingSurfaces` of the
/// start document.
pub fn detaching_surfaces(window: &Window) -> Vec<String> {
    window_data_if_registered(window)
        .map(|data| data.images.pending_detach_surfaces())
        // default: a window whose record is gone was destroyed, and a destroyed window detaches no surface.
        .unwrap_or_default()
}

/// Opens the surface layout transaction of window for the frame that its workbench draws and returns its ticket. A frame whose native
/// view elements move a surface host sets its frame in the transaction of the frame, so the frame opens the transaction before it
/// presents, and the next preparation of the window takes it over (`surfaces::sync`); a preparation that fails cancels it. Call it on
/// the main thread while no layout transaction of the window is open.
pub fn open_layout(window: &Window) -> Result<u64, String> {
    let data = window_data(window)?;
    let platform = platform::current()?;
    let owner = match crate::windows::open_owner(window)? {
        Some(owner) => owner,
        None => return Err(NativeFailure::Closed.to_string()),
    };
    let ticket = data.running.prepared.fetch_add(1, Ordering::Relaxed) + 1;
    // The next preparation of the window takes the transaction over, and a frame that makes none leaves it to the next press.
    platform.begin_layout(owner, ticket, Box::new(|_| {}))?;
    data.running.opened.store(ticket, Ordering::Relaxed);
    Ok(ticket)
}

/// The title bar step of the start of a window: a window with a main page sets the first row of the common settings inside the start
/// transaction of the page (start_page), and a window without one has no first row to wait for: one that shows no frame yet takes the
/// row at once (set_now), and one that shows the last frame of its previous workbench (shown) keeps the title bar of that frame until
/// the first screen of the new workbench, which gives its row with its layout. The setting is checked either way. A step that reaches
/// a closed window leaves the native window alone and fails with the error that names no start window.
pub(crate) fn start_titlebar_step(
    common: &serde_json::Value,
    main_page: bool,
    shown: bool,
    set_now: impl FnOnce(f64) -> Result<(), NativeFailure>,
    start_page: impl FnOnce(f64) -> Result<(), NativeFailure>,
) -> Result<(), String> {
    let height = crate::windows::start_titlebar_height(common)?;
    let step = if main_page {
        start_page(height)
    } else if shown {
        return Ok(());
    } else {
        set_now(height)
    };
    step.map_err(|failure| match failure {
        NativeFailure::Closed => crate::start::NO_WINDOW.to_string(),
        NativeFailure::Failed(error) => error,
    })
}

#[cfg(test)]
#[path = "surface_elements_test.rs"]
mod surface_elements_test;
