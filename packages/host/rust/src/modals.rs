//! Display, placement, content update, ready check, choice delivery and close of native modals.
//!
//! The [data-native-modal] element of the page is drawn by a child webview inside the main window.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};

use crate::framework::Color;
use crate::framework::{LogicalPosition, LogicalSize, Webview, WebviewBuilder, WebviewUrl, Window};
use serde::{Deserialize, Serialize};

use crate::application_log::{log_error, log_failure};
use crate::documents;
use crate::exposure;
use crate::platform;
use crate::surfaces::{PageFocus, Rect, aligned, isolate_webview};
use crate::top_layer::TopLayerItem;
use crate::windows::{
    NativeFailure, emit_window, open_owner, root_view, window_data, with_native_owner,
};

/// The values that are needed to show a [data-native-modal] element in the main DOM.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayRequest {
    mode: String,
    card: Rect,
    /// The id of the element. It is used as the name of the view that draws the element.
    id: String,
    /// The accessibility name of the modal document.
    title: String,
    rect: Rect,
    class_name: String,
    html: String,
    css: String,
    /// The border color of the element composed over the backdrop. It looks the same regardless of the brightness of
    /// the surface below.
    border: String,
    /// The corner radius of the card, which bounds the points where a menu takes the pointer.
    radius: f64,
}

/// The content that the modal webview requests after it loads.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OverlayContent {
    mode: String,
    card: Rect,
    title: String,
    css: String,
    class_name: String,
    html: String,
    border: String,
}

/// The modal that the modal webview draws now.
///
/// The page shows one [data-native-modal] element at a time and closes it before it shows the next, so one record
/// stores the modal id too.
#[derive(Debug, Clone, Default)]
struct Modal {
    instance: u64,
    /// The id of the element. The main DOM callback sends this value with every call.
    id: String,
    content: OverlayContent,
    /// It increases whenever the content or the position changes. The modal page discards a value older than this.
    revision: u64,
    radius: f64,
    /// The rectangle of the webview in page coordinates.
    at: Rect,
    /// Shows whether the webview is shown and passed the keyboard focus. host.window reports this value.
    visible: bool,
    /// Shows whether the revealed webview presented its first frame on the screen. host.window.presented waits for it,
    /// so the time it reports is a time at which the modal is on the screen.
    painted: bool,
}

/// The modal webview inside the main window and the modal that the webview shows.
/// What a placement changed of the dialog surface (Overlay::placed_dialog): whether the shown dialog changed, and
/// `Some(true)` when the key wait of the dialog starts or `Some(false)` when it ends.
pub(crate) struct DialogPlacement {
    pub changed: bool,
    pub keys: Option<bool>,
}

#[derive(Default)]
pub(crate) struct Overlay {
    pub view: Mutex<Option<Webview>>,
    open: Mutex<Option<Modal>>,
    next: AtomicU64,
    /// Wakes the waits of host.window.presented for the first paint of the open modal at every change of the modal
    /// state and at every end of the requests that wait. The waits and the changes hold `open`.
    paint_changed: Condvar,
    /// The instance of the open modal whose WebContent process ended: its first frame cannot come, so its paint wait ends
    /// with a failure. It is read and written while `open` is held.
    process_ended: Mutex<Option<u64>>,
    /// The dialog surface that the last placement shows (placed_dialog).
    dialog_surface: Mutex<Option<String>>,
    /// Whether the keys of the window wait for the dialog surface to take the keyboard.
    dialog_keys: Mutex<bool>,
    /// Whether a dialog that the workbench draws itself is open (set_dialog_background).
    workbench_dialog: Mutex<bool>,
    /// The radius in px of the blur behind a dialog that the workbench reported last (set_dialog_background).
    dialog_radius: Mutex<Option<f64>>,
}

impl Overlay {
    /// Records whether a dialog that the workbench draws itself is open. It is a claim of its own beside the modal and the
    /// dialog surface, so its end keeps the dialog of another owner.
    pub fn set_workbench_dialog(&self, enabled: bool) {
        *self
            .workbench_dialog
            .lock()
            // default: a lock that a panicking thread poisoned still holds the claim, which this call replaces; the panic
            // hook records the panic.
            .unwrap_or_else(PoisonError::into_inner) = enabled;
    }

    /// Records the radius in px of the blur behind a dialog, the chrome metric scrim-blur that the workbench reported.
    pub fn set_dialog_radius(&self, radius: f64) {
        *self
            .dialog_radius
            .lock()
            // default: a lock that a panicking thread poisoned still holds the radius, which this call replaces; the panic
            // hook records the panic.
            .unwrap_or_else(PoisonError::into_inner) = Some(radius);
    }

    /// The radius in px of the blur behind a dialog: the one that the workbench reported last, else scrim-blur of the embedded
    /// declaration, the same chrome metric, for a dialog that a modal web view or a dialog surface opened before any report.
    pub fn dialog_radius(&self) -> Result<f64, String> {
        let reported = *self
            .dialog_radius
            .lock()
            // default: a lock that a panicking thread poisoned still holds the radius, which is only read; the panic hook
            // records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        match reported {
            Some(radius) => Ok(radius),
            None => declared_dialog_radius(),
        }
    }

    fn workbench_dialog(&self) -> bool {
        *self
            .workbench_dialog
            .lock()
            // default: a lock that a panicking thread poisoned still holds the claim, which is only read; the panic hook
            // records the panic.
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Records that the webview of the modal id and instance presented its frame, and wakes the paint waits.
    pub fn mark_painted(&self, id: &str, instance: u64) {
        // default: a lock that a panicking thread poisoned still holds the modal record, which this call amends; the
        // panic hook records the panic.
        let mut held = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(modal) = held
            .as_mut()
            .filter(|m| m.id == id && m.instance == instance)
        {
            modal.painted = true;
        }
        self.paint_changed.notify_all();
    }

    /// Wakes the paint waits so that each reads the end of its request again. The caller records the end before it wakes
    /// the waits; the wake holds `open`, so a wait that reads the end before it waits sees the end or the wake.
    pub fn wake_paint_waits(&self) {
        // default: a lock that a panicking thread poisoned still holds the modal record, which this wake only orders;
        // the panic hook records the panic.
        let _held = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        self.paint_changed.notify_all();
    }

    /// Records that the WebContent process of the open modal ended, which ends its paint wait.
    fn end_modal_process(&self) {
        // default: a lock that a panicking thread poisoned still holds the modal record, which this call only reads;
        // the panic hook records the panic.
        let held = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(modal) = held.as_ref() {
            *self
                .process_ended
                .lock()
                // default: a lock that a panicking thread poisoned still holds the ended instance, which this call
                // replaces; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner) = Some(modal.instance);
        }
        self.paint_changed.notify_all();
    }

    /// Blocks until the open modal presented its first frame, the modal closes or is replaced by one that painted, or no
    /// modal is open. It has no time limit: `ended`, the end of the request that waits, ends it with its reason, read at
    /// each wake, and the end of the WebContent process of the modal ends it with a failure. A modal that is still loading
    /// holds the wait, because the screen that presented reports comes after the paint of the modal it opens.
    pub fn wait_for_paint(&self, ended: &dyn Fn() -> Option<String>) -> Result<(), String> {
        // default: a lock that a panicking thread poisoned still holds the modal record, which this call only reads;
        // the panic hook records the panic.
        let mut held = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            let Some((id, instance)) = held
                .as_ref()
                .filter(|m| !m.painted)
                .map(|m| (m.id.clone(), m.instance))
            else {
                return Ok(());
            };
            if let Some(reason) = ended() {
                return Err(reason);
            }
            if *self
                .process_ended
                .lock()
                // default: a lock that a panicking thread poisoned still holds the ended instance, which is only read;
                // the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner)
                == Some(instance)
            {
                return Err(format!(
                    "the WebContent process of the modal {id} ended before its first frame"
                ));
            }
            held = self
                .paint_changed
                .wait(held)
                // default: a panicking wait leaves the modal record held; the panic hook records the panic and the next
                // lock takes the record through its poison recovery.
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Returns the element id, the mode and the visibility of the open modal.
    pub fn open_state(&self) -> Option<(String, String, bool)> {
        // default: a lock that a panicking thread poisoned still holds the modal record, which is only read; the panic
        // hook records the panic.
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        open.as_ref()
            .map(|modal| (modal.id.clone(), modal.content.mode.clone(), modal.visible))
    }

    /// The dialog surface that the last placement shows, a view whose held start value `dialog` is not null, or `None`.
    pub fn dialog_surface(&self) -> Option<String> {
        self.dialog_surface
            .lock()
            // default: a lock that a panicking thread poisoned still holds the dialog surface, which is only read; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Ends the key wait of the dialog surface when surface, which took the keyboard, is that dialog surface, and returns
    /// whether it ended: the workbench gives the dialog the keyboard after the placement that shows it has presented, so the
    /// keys that waited go to the dialog in their order.
    pub fn dialog_keys_focused(&self, surface: &str) -> bool {
        self.dialog_surface().as_deref() == Some(surface) && self.take_dialog_keys()
    }

    /// Ends the dialog that a workbench whose main page ended drew itself and its dialog surface, and returns whether the key
    /// wait of the dialog surface was open.
    pub fn end_dialog(&self) -> bool {
        self.set_workbench_dialog(false);
        *self
            .dialog_surface
            .lock()
            // default: a lock that a panicking thread poisoned still holds the dialog surface, which this call clears;
            // the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner) = None;
        self.take_dialog_keys()
    }

    /// Ends the key wait of the dialog surface and returns whether one was open.
    fn take_dialog_keys(&self) -> bool {
        std::mem::take(
            &mut *self
                .dialog_keys
                .lock()
                // default: a lock that a panicking thread poisoned still holds the key wait, which this call ends; the
                // panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner),
        )
    }

    /// Records the dialog surface that the placement shows and returns whether it changed. The dialog state of the host
    /// derives it from the placed surfaces, because the workbench reports no other state of a dialog surface
    /// (docs/spec/plugins.md#dialogs). is_dialog tells whether a surface is a dialog surface by the start value `dialog` of its
    /// view that the host holds (ViewLifecycle::is_dialog), never by the form of its id (docs/spec/exposure.md#surface-ids).
    pub fn placed_dialog(
        &self,
        placed: &[crate::surfaces::Placement],
        is_dialog: impl Fn(&str) -> bool,
    ) -> DialogPlacement {
        let shown = placed
            .iter()
            .rfind(|placement| placement.visible && is_dialog(&placement.id))
            .map(|placement| placement.id.clone());
        let mut held = self
            .dialog_surface
            .lock()
            // default: a lock that a panicking thread poisoned still holds the dialog surface, which this call replaces;
            // the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        let changed = *held != shown;
        let starts = shown.is_some();
        *held = shown;
        drop(held);
        if !changed {
            return DialogPlacement {
                changed,
                keys: None,
            };
        }
        // The placement that first shows the dialog starts a key wait of the window, so a key that the person presses as
        // the dialog opens waits for the dialog; a dialog that ends before it took the keyboard ends the wait.
        let mut keys = self
            .dialog_keys
            .lock()
            // default: a lock that a panicking thread poisoned still holds the key wait, which this call amends; the panic
            // hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        let change = if starts && !*keys {
            Some(true)
        } else if !starts && *keys {
            Some(false)
        } else {
            None
        };
        *keys = starts && (*keys || change == Some(true));
        DialogPlacement {
            changed,
            keys: change,
        }
    }

    /// Returns whether the regions of surface are blurred: while a dialog is open, every region but those of the dialog
    /// surface.
    pub fn background_of(&self, surface: &str) -> bool {
        self.dialog() && self.dialog_surface().as_deref() != Some(surface)
    }

    /// Returns whether a dialog is open: a dialog that the workbench draws itself, a modal in dialog mode or a shown dialog
    /// surface.
    pub fn dialog(&self) -> bool {
        // default: a lock that a panicking thread poisoned still holds the modal record, which is only read; the panic
        // hook records the panic.
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        self.workbench_dialog()
            || open.as_ref().is_some_and(|m| m.content.mode == "dialog")
            || self.dialog_surface().is_some()
    }

    /// Removes the modal record and the modal webview.
    pub fn discard(&self) -> Result<(), String> {
        // default: a lock that a panicking thread poisoned still holds the modal record, which this call removes; the
        // panic hook records the panic.
        let mut held = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        *held = None;
        self.paint_changed.notify_all();
        drop(held);
        let view = self
            .view
            .lock()
            // default: a lock that a panicking thread poisoned still holds the modal webview, which this call removes;
            // the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(view) = view {
            // Ending the modal keeps the blur of a dialog that another owner holds.
            set_background(&view.window(), self.dialog())?;
            close_view(
                || end_input(&view),
                || view.close().map_err(|e| e.to_string()),
            )?;
        }
        Ok(())
    }
}

/// Ends the input registration of the modal webview on the main thread, before the webview is closed.
fn end_input(view: &Webview) -> Result<(), String> {
    let platform = platform::current()?;
    exposure::with_view(view, move |native| platform.unregister_input(native))
}

/// Closes a modal webview after its input registration ended. The registration is attached to the native webview, which the
/// framework releases after the close at a time of its own, so a registration that only that release ended would outlive the
/// closed modal; the Wails host ends it in the same step of its native close (`nativeWebviewCloseOnMain`). The webview is
/// closed also when the end failed, and the failures are answered.
fn close_view(
    end_input: impl FnOnce() -> Result<(), String>,
    close: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let failures: Vec<String> = [
        end_input().map_err(|error| {
            format!("ending the input registration of the modal web view failed: {error}")
        }),
        close(),
    ]
    .into_iter()
    .filter_map(Result::err)
    .collect();
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("; "))
    }
}

/// The new position of an open modal webview. The card decides the position, and this request is passed by the handle
/// drag.
#[derive(Debug, Deserialize)]
pub struct PlaceRequest {
    id: String,
    rect: Rect,
    card: Rect,
}

#[derive(Clone, Serialize)]
struct ModalPosition {
    id: String,
    instance: u64,
    revision: u64,
    card: Rect,
}

/// The new content of an open modal. It holds only the element content that the page measured. An open modal keeps its
/// position and size. The content fields are in the same object as id.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRequest {
    id: String,
    mode: String,
    card: Rect,
    title: String,
    css: String,
    class_name: String,
    html: String,
    border: String,
}

/// The new content of one modal that the modal page receives.
#[derive(Clone, Serialize)]
struct ModalContentEvent {
    instance: u64,
    id: String,
    revision: u64,
    content: OverlayContent,
}

/// The content of a modal and the change number of that content.
#[derive(Debug, Default, Serialize)]
pub struct RevisedContent {
    revision: u64,
    content: OverlayContent,
}

/// The control that the modal page reports and its value. It uses named fields instead of a pair. Reading a pair by
/// index once read the first character of a string as the whole answer.
#[derive(Debug, Clone, Serialize)]
struct Picked {
    id: String,
    key: String,
    value: String,
}

/// Sets the modal backdrop state on the main webview and the surface webviews of a window.
pub(crate) fn set_background(window: &Window, enabled: bool) -> Result<(), String> {
    documents::set_background(window, enabled);
    // The drawing of a workbench below the window composition, which draws no filter itself, is blurred by the host
    // (docs/spec/hosts.md#gpuikit-decisions). The step does not wait, as the blur of the documents does not, and a window
    // that closed before it is left alone.
    let platform = platform::current()?;
    // The radius that the workbench reported, scrim-blur; a window without its data is reported by the step, as a closed one.
    let radius = window_data(window).and_then(|data| data.overlay.dialog_radius());
    let held = window.clone();
    crate::framework::Manager::post(window, move || {
        let blurred = open_owner(&held).and_then(|owner| match owner {
            Some(owner) => platform.set_window_dialog_background(owner, enabled, radius.clone()?),
            None => Ok(()),
        });
        log_failure("dialog background", blurred);
    })
    .map_err(|e| e.to_string())?;
    for view in window.webviews() {
        let script = format!("window.__soksakBackground = {enabled}");
        if view.label() == window.label() {
            window.call_workbench(script).map_err(|e| e.to_string())?;
        } else if view.label().starts_with("surface-") {
            view.eval(script).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Opens a modal of mode in the overlay of a test.
#[cfg(test)]
pub(crate) fn open_for_test(overlay: &Overlay, mode: &str) {
    // default: no test poisons this lock.
    *overlay.open.lock().unwrap_or_else(PoisonError::into_inner) = Some(Modal {
        id: "probe".to_string(),
        content: OverlayContent {
            mode: mode.to_string(),
            ..Default::default()
        },
        ..Default::default()
    });
}

/// Returns where the webview of a modal takes the pointer: the card of a menu, whose webview is larger than the card by its shadow,
/// so a press on the shadow reaches the view below and is a press outside the menu. It is None for a dialog, whose webview takes
/// every point (docs/spec/native-modals.md).
fn modal_input(mode: &str, card: Rect, radius: f64) -> Option<TopLayerItem> {
    (mode != "dialog").then(|| TopLayerItem {
        id: "card".to_string(),
        rect: card,
        radius,
        input: None,
    })
}

/// Places the modal webview at content coordinates and gives it its input area.
fn place_overlay(view: &Webview, at: Rect, input: Option<TopLayerItem>) -> Result<(), String> {
    let platform = platform::current()?;
    view.with_webview(move |webview| {
        log_failure(
            "modal place",
            platform.place_webview(&webview, at.x, at.y, at.w, at.h),
        );
        if let Some(card) = input {
            log_failure(
                "modal input",
                platform
                    .view_id(&webview)
                    .and_then(|view| platform.set_top_layer_items(view, &[card])),
            );
        }
    })
    .map_err(|e| e.to_string())
}

/// Opens or ends the wait of the input of window for its modal on the main thread (docs/spec/native-modals.md#keyboard). A
/// window that closed takes no input, so a call that arrives after the close does nothing.
fn modal_hold(window: &Window, open: bool) -> Result<(), String> {
    let platform = platform::current()?;
    match with_native_owner(window, move |handle| {
        if open {
            platform.modal_hold(handle)
        } else {
            platform.modal_hold_end(handle)
        }
    }) {
        Ok(()) | Err(NativeFailure::Closed) => Ok(()),
        Err(NativeFailure::Failed(error)) => Err(error),
    }
}

/// Tells whether label names a modal webview of the window labelled window: `modal-{window}-{instance}`, with a decimal
/// instance.
pub(crate) fn is_modal_of(label: &str, window: &str) -> bool {
    label
        .strip_prefix("modal-")
        .and_then(|rest| rest.strip_prefix(window))
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(|instance| {
            !instance.is_empty() && instance.bytes().all(|byte| byte.is_ascii_digit())
        })
}

/// Ends the wait of the keys of window for its modal when the process of the modal document ended, because that document
/// no longer takes the keyboard (docs/spec/native-modals.md#keyboard).
pub(crate) fn modal_process_ended(window: &Window) -> Result<(), String> {
    window_data(window)?.overlay.end_modal_process();
    modal_hold(window, false)
}

/// Shows a modal while the input of the window waits for it. The wait opens before the previous modal is removed, so no
/// input reaches the view behind the modals between them; a show that fails removes its modal and ends the wait.
fn show_holding<T>(
    hold: impl FnOnce() -> Result<(), String>,
    show: impl FnOnce() -> Result<T, String>,
    discard: impl FnOnce() -> Result<(), String>,
    end: impl FnOnce() -> Result<(), String>,
) -> Result<T, String> {
    hold()?;
    let error = match show() {
        Ok(shown) => return Ok(shown),
        Err(error) => error,
    };
    let mut failures = vec![error];
    if let Err(error) = discard() {
        failures.push(format!("modal discard failed: {error}"));
    }
    if let Err(error) = end() {
        failures.push(format!("ending the modal key wait failed: {error}"));
    }
    Err(failures.join("; "))
}

/// Ends the wait of the input after the modal took the keyboard, so the input that waited reaches the modal in its order. A
/// focus that fails leaves the wait for the next ready request.
fn take_keyboard(
    focus: impl FnOnce() -> Result<(), String>,
    end: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    focus()?;
    end()
}

/// Removes the modal and ends the wait of the input for it, also when the removal fails, so the input goes where the
/// keyboard is.
fn close_holding(
    discard: impl FnOnce() -> Result<(), String>,
    end: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let failures: Vec<String> = [
        discard(),
        end().map_err(|error| format!("ending the modal key wait failed: {error}")),
    ]
    .into_iter()
    .filter_map(Result::err)
    .collect();
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("; "))
    }
}

/// Removes the modal of the window and ends the wait of the input for it. A main page that starts removes the modals of
/// the previous page with it.
pub(crate) fn discard(window: &Window, overlay: &Overlay) -> Result<(), String> {
    close_holding(|| overlay.discard(), || modal_hold(window, false))
}

/// The argument of [`set_dialog_background`]: whether the dialog is open and the radius of the blur in px, the chrome metric
/// scrim-blur of the design, which an open dialog needs (docs/spec/hosts.md#gpuikit-decisions).
#[derive(Debug, Deserialize)]
pub struct DialogBackground {
    pub enabled: bool,
    #[serde(default)]
    pub radius: Option<f64>,
}

impl DialogBackground {
    /// Returns the request, or an error for an open dialog without a positive finite radius.
    pub fn validated(self) -> Result<Self, String> {
        match (self.enabled, self.radius) {
            (true, Some(radius)) if radius > 0. && radius.is_finite() => Ok(self),
            (true, radius) => Err(format!(
                "setDialogBackground: an open dialog needs a positive radius in px, not {radius:?}"
            )),
            (false, _) => Ok(self),
        }
    }
}

/// scrim-blur of the embedded declaration in px.
fn declared_dialog_radius() -> Result<f64, String> {
    let declaration: serde_json::Value =
        serde_json::from_str(crate::workspace::WORKBENCH_DECLARATION)
            .map_err(|error| format!("workbench.json: {error}"))?;
    declaration["chrome"]["scrim-blur"]
        .as_str()
        .and_then(|text| text.strip_suffix("px"))
        // silent: a number that does not parse becomes the error of ok_or_else below, which names the declaration.
        .and_then(|number| number.parse::<f64>().ok())
        .ok_or_else(|| "workbench.json: chrome scrim-blur is not a length in px".to_string())
}

/// Records whether a dialog that the workbench of window draws itself is open, and blurs the document and image regions as a
/// modal of the mode dialog does. A workbench that draws its dialogs itself calls it (docs/spec/hosts.md#gpuikit-decisions,
/// K2), as the mygo workbench calls it on the Go language host library.
pub fn set_dialog_background(window: &Window, request: DialogBackground) -> Result<(), String> {
    let request = request.validated()?;
    let data = window_data(window)?;
    if let Some(radius) = request.radius.filter(|_| request.enabled) {
        data.overlay.set_dialog_radius(radius);
    }
    data.overlay.set_workbench_dialog(request.enabled);
    documents::set_background(window, data.overlay.dialog());
    Ok(())
}

/// Draws one modal element in a webview inside the main window. The view stays hidden until the document reports that
/// it drew the content. The input of the window waits from the show until the modal takes the keyboard, so a key pressed as
/// the modal opens reaches the modal and not the view behind it (docs/spec/native-modals.md#keyboard).
pub fn show(window: &Window, request: OverlayRequest) -> Result<Rect, String> {
    let context = window_data(window)?;
    let state = &context.overlay;
    show_holding(
        || modal_hold(window, true),
        || show_modal(window, state, request),
        || state.discard(),
        || modal_hold(window, false),
    )
}

/// Creates the hidden child webview of the element of request in window after it removed the previous modal.
fn show_modal(window: &Window, state: &Overlay, request: OverlayRequest) -> Result<Rect, String> {
    // Removes the previous native view. A unique number is assigned to every display, so a message that the previous
    // document of the same id sent late does not affect the next display.
    state.discard()?;
    let instance = state.next.fetch_add(1, Ordering::Relaxed) + 1;
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let (x, y, w, h) = aligned(
        request.rect.x,
        request.rect.y,
        request.rect.w.max(1.0),
        request.rect.h.max(1.0),
        scale,
    );
    let at = Rect { x, y, w, h };
    let mut target = root_view(window)
        .ok_or("the main webview is gone")?
        .url()
        .map_err(|e| e.to_string())?;
    target.set_path("/overlay.html");
    target.set_query(None);
    target
        .query_pairs_mut()
        .append_pair("id", &request.id)
        .append_pair("instance", &instance.to_string());
    // default: a lock that a panicking thread poisoned still holds the modal record, which this call replaces; the
    // panic hook records the panic.
    *state.open.lock().unwrap_or_else(PoisonError::into_inner) = Some(Modal {
        id: request.id.clone(),
        instance,
        content: OverlayContent {
            mode: request.mode.clone(),
            card: request.card,
            title: request.title,
            css: request.css,
            class_name: request.class_name,
            html: request.html,
            border: request.border,
        },
        revision: 1,
        radius: request.radius,
        at,
        visible: false,
        painted: false,
    });
    let built = window.add_child(
        WebviewBuilder::new(
            format!("modal-{}-{instance}", window.label()),
            WebviewUrl::External("about:blank".parse().unwrap()),
        )
        .background_color(Color(0, 0, 0, 0))
        .focused(false),
        LogicalPosition::new(x, y),
        LogicalSize::new(0.0, 0.0),
    );
    let view = match built {
        Ok(view) => view,
        Err(error) => {
            // default: a lock that a panicking thread poisoned still holds the modal record, which this removal
            // clears; the panic hook records the panic.
            *state.open.lock().unwrap_or_else(PoisonError::into_inner) = None;
            return Err(error.to_string());
        }
    };
    isolate_webview(&view, PageFocus::Ignored)?;
    // The modal renders while the window is occluded: it is raised only after it renders, and a still capture of a covered
    // window shows it.
    let platform = platform::current()?;
    exposure::with_view(&view, move |native| platform.render_occluded(native, true))?;
    view.hide().map_err(|e| e.to_string())?;
    let input = modal_input(&request.mode, request.card, request.radius);
    place_overlay(&view, at, input)?;
    view.set_auto_resize(request.mode == "dialog")
        .map_err(|e| e.to_string())?;
    // default: a lock that a panicking thread poisoned still holds the modal webview, which this call stores; the
    // panic hook records the panic.
    *state.view.lock().unwrap_or_else(PoisonError::into_inner) = Some(view.clone());
    state.paint_changed.notify_all();
    if let Err(error) = view.navigate(target) {
        let close_error = close_view(
            || end_input(&view),
            || view.close().map_err(|e| e.to_string()),
        )
        .err();
        // default: a lock that a panicking thread poisoned still holds the modal webview, which this removal clears;
        // the panic hook records the panic.
        *state.view.lock().unwrap_or_else(PoisonError::into_inner) = None;
        // default: a lock that a panicking thread poisoned still holds the modal record, which this removal clears; the
        // panic hook records the panic.
        *state.open.lock().unwrap_or_else(PoisonError::into_inner) = None;
        return Err(match close_error {
            Some(close_error) => format!("{error}; modal close failed: {close_error}"),
            None => error.to_string(),
        });
    }
    Ok(at)
}

/// Moves and resizes the open modal webview and returns the rectangle that was applied.
///
/// The applied rectangle is the page rectangle fitted to display pixels. The two values differ, so the difference is
/// reported to the page.
pub fn place(window: &Window, request: PlaceRequest) -> Result<Rect, String> {
    let context = window_data(window)?;
    let state = &context.overlay;

    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let input = state
        .open
        .lock()
        // default: a lock that a panicking thread poisoned still holds the modal record, which is only read; the panic
        // hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .filter(|m| m.id == request.id)
        .map(|m| modal_input(&m.content.mode, request.card, m.radius));
    let Some(view) = state
        .view
        .lock()
        // default: a lock that a panicking thread poisoned still holds the modal webview, which is only read; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .filter(|_| input.is_some())
    else {
        return Ok(Rect::default());
    };
    let (x, y, w, h) = aligned(
        request.rect.x,
        request.rect.y,
        request.rect.w.max(1.0),
        request.rect.h.max(1.0),
        scale,
    );
    let at = Rect { x, y, w, h };
    place_overlay(&view, at, input.flatten())?;
    if let Some(modal) = state
        .open
        .lock()
        // default: a lock that a panicking thread poisoned still holds the modal record, which this call amends; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .as_mut()
        .filter(|m| m.id == request.id)
    {
        modal.at = at;
        modal.content.card = request.card;
        modal.revision += 1;
        let position = ModalPosition {
            id: modal.id.clone(),
            instance: modal.instance,
            revision: modal.revision,
            card: request.card,
        };
        emit_window(window, "modal-position", position).map_err(|e| e.to_string())?;
    }
    Ok(at)
}

/// Returns the modal content when id and instance equal the current modal. For another modal it returns empty content
/// with number 0, and the modal page discards it.
pub fn content(window: &Window, id: String, instance: u64) -> Result<RevisedContent, String> {
    let context = window_data(window)?;
    let state = &context.overlay;

    let content = state
        .open
        .lock()
        // default: a lock that a panicking thread poisoned still holds the modal record, which is only read; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .filter(|modal| modal.id == id && modal.instance == instance)
        .map(|modal| RevisedContent {
            revision: modal.revision,
            content: modal.content.clone(),
        })
        // default: a request of another modal is answered with empty content of number 0, and the modal page discards
        // it (the description above).
        .unwrap_or_default();
    // When a check holds the response, it is not sent until it is released.
    #[cfg(feature = "diagnostics")]
    crate::diagnostics::hold_modal_content(window.label());
    Ok(content)
}

/// What a ready request of a modal does, decided from the open modal record.
#[derive(Debug, PartialEq)]
enum ReadyStep {
    /// No open modal has the id and instance, so the request came from a document that was removed. It changes nothing.
    Stale,
    /// The open modal is visible already, and the request reports a new render of its document.
    Visible,
    /// The open modal is not visible yet, so it is shown with this mode.
    Show { dialog: bool },
}

/// Decides what a ready request of the modal of id and instance does.
fn ready_step(overlay: &Overlay, id: &str, instance: u64) -> Result<ReadyStep, String> {
    // default: a lock that a panicking thread poisoned still holds the modal record, which is only read; the panic
    // hook records the panic.
    let held = overlay.open.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(modal) = held
        .as_ref()
        .filter(|m| m.id == id && m.instance == instance)
    else {
        return Ok(ReadyStep::Stale);
    };
    if modal.visible {
        return Ok(ReadyStep::Visible);
    }
    Ok(ReadyStep::Show {
        dialog: modal.content.mode == "dialog",
    })
}

/// Sets the visible flag of the open modal of id and instance. It is an error when that modal is no longer open.
fn mark_visible(overlay: &Overlay, id: &str, instance: u64) -> Result<(), String> {
    // default: a lock that a panicking thread poisoned still holds the modal record, which this call amends; the
    // panic hook records the panic.
    let mut held = overlay.open.lock().unwrap_or_else(PoisonError::into_inner);
    let modal = held
        .as_mut()
        .filter(|m| m.id == id && m.instance == instance)
        .ok_or_else(|| {
            format!("modal ready: {id} instance {instance} is no longer the open modal")
        })?;
    modal.visible = true;
    Ok(())
}

/// Records that the webview of the modal id and instance presented its frame, and wakes the waits of
/// host.window.presented.
fn mark_painted(window: &Window, id: &str, instance: u64) {
    if let Ok(context) = window_data(window) {
        context.overlay.mark_painted(id, instance);
    }
}

/// Shows the modal webview when the document of this display has rendered. The webview is shown, focused and marked
/// visible on the main thread before the request is answered, so a window status read after the answer reports the
/// modal as visible. A request for a modal that is not open is stale: it changes nothing, answers ok and writes
/// `host.trace.modal.stale-ready`. It is an error when showing the modal fails.
pub fn ready(window: &Window, id: String, instance: u64) -> Result<(), String> {
    let context = window_data(window)?;
    let state = &context.overlay;

    let dialog = match ready_step(state, &id, instance)? {
        ReadyStep::Stale => {
            crate::event_record::emit_host(
                soksak_sok::event_log::Level::Debug,
                "host.trace.modal.stale-ready",
                serde_json::json!({"modal": id, "instance": instance}),
            );
            return Ok(());
        }
        ReadyStep::Visible => {
            emit_window(window, "modal-rendered", &id).map_err(|e| e.to_string())?;
            exposure::note(window, &format!("observe: modal rendered {id}"));
            return Ok(());
        }
        ReadyStep::Show { dialog } => dialog,
    };
    let view = state
        .view
        .lock()
        // default: a lock that a panicking thread poisoned still holds the modal webview, which is only read; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .ok_or("modal webview is gone")?;
    let platform = platform::current()?;
    set_background(window, dialog)?;
    exposure::with_view(&view, move |webview| {
        log_failure("modal raise", platform.raise_webview(webview));
        Ok(())
    })?;
    view.show().map_err(|e| e.to_string())?;
    take_keyboard(
        || exposure::with_view(&view, move |webview| platform.focus_webview(webview)),
        || modal_hold(window, false),
    )?;
    // The revealed view presents its first frame next; host.window.presented waits for that paint, so its time is a
    // time at which the modal is on the screen. A view that closes before it presents calls nothing, and the wait of
    // presented ends at its limit.
    let painted_window = window.clone();
    let painted_id = id.clone();
    let paint = move || mark_painted(&painted_window, &painted_id, instance);
    let paint_started = exposure::with_view(&view, move |webview| {
        Ok(platform
            .after_presentation(webview, Box::new(paint))
            .is_ok())
    });
    mark_visible(state, &id, instance)?;
    if paint_started == Ok(false) {
        mark_painted(window, &id, instance);
    }
    if let Err(error) = emit_window(window, "modal-rendered", &id) {
        log_error("modal-rendered", error);
    }
    exposure::note(window, &format!("observe: modal rendered {id}"));
    exposure::window_changed(window);
    Ok(())
}

/// Closes the modal of id if it is open and returns the keyboard to the last surface or workbench that a keyboard call of
/// the window named (docs/spec/exposure.md#the-keyboard-follows-the-focus-ring).
pub fn hide(window: &Window, id: String) -> Result<(), String> {
    let context = window_data(window)?;
    let state = &context.overlay;

    {
        // default: a lock that a panicking thread poisoned still holds the modal record, which this call removes; the
        // panic hook records the panic.
        let mut held = state.open.lock().unwrap_or_else(PoisonError::into_inner);
        if !matches!(held.as_ref(), Some(modal) if modal.id == id) {
            return Ok(());
        }
        *held = None;
        state.paint_changed.notify_all();
    }
    // `discard` also clears the open record. It is not called while holding the same mutex. Otherwise the main thread
    // waits for its own lock and stops the handling of every endpoint request. A modal that closes before it took the
    // keyboard gives the input that waited for it back where the keyboard is.
    discard(window, state)?;
    exposure::window_changed(window);
    // An image region reports `resignFirstResponder` synchronously. Moving the keyboard here re-enters the
    // main WebView while the current Tauri invoke still owns the WebKit dispatch lock, so the focus callback can
    // deadlock the event loop. The focus is restored in the next AppKit turn after the hide command returns. A
    // replacement modal may have opened before that turn. In that case the earlier restoration must not take the focus
    // of the replacement child WebView.
    let host = window.clone();
    platform::current()?
        .enqueue_ui(Box::new(move || {
            let has_modal = window_data(&host)
                // default: a closed window has no overlay state and no root view to focus, so the restoration finds no
                // modal.
                .ok()
                .and_then(|context| context.overlay.open_state())
                .is_some();
            if has_modal {
                return;
            }
            // A window that closed before this turn takes no keyboard.
            let restored = platform::current().and_then(|platform| match open_owner(&host)? {
                Some(handle) => platform.keyboard_after_modal(handle),
                None => Ok(()),
            });
            if let Err(error) = restored {
                log_error("modal focus restoration", error);
            }
        }))
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Passes the choice of the current modal document to the page. The previous document can send its answer even after
/// its view was removed, so id and instance are checked.
pub fn pick(
    window: &Window,
    id: String,
    instance: u64,
    key: String,
    value: String,
) -> Result<(), String> {
    let context = window_data(window)?;
    let state = &context.overlay;

    let open = state
        .open
        .lock()
        // default: a lock that a panicking thread poisoned still holds the modal record, which is only read; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .map(|m| OpenModal {
            id: m.id.clone(),
            instance: m.instance,
        });
    if let Some(fields) = dropped_pick(open.as_ref(), &id, instance, &key) {
        crate::event_record::emit_host(
            soksak_sok::event_log::Level::Info,
            "host.overlay.dropped",
            fields,
        );
        return Ok(());
    }
    if root_view(window).is_none() {
        return Err(format!(
            "overlay pick: the window {} has no page",
            window.label()
        ));
    }
    emit_window(window, "overlay-pick", Picked { id, key, value }).map_err(|e| e.to_string())?;
    Ok(())
}

/// Names the modal that a window shows: the id of its element and its instance.
pub struct OpenModal {
    pub id: String,
    pub instance: u64,
}

/// Tells whether the reply of the modal `id` and `instance` is dropped because that modal is not the open one (a closing
/// modal still sends its last state report), and returns the fields of its record `host.overlay.dropped`.
pub fn dropped_pick(
    open: Option<&OpenModal>,
    id: &str,
    instance: u64,
    key: &str,
) -> Option<serde_json::Value> {
    if open.is_some_and(|modal| modal.id == id && modal.instance == instance) {
        return None;
    }
    let shown = open.map_or("", |modal| modal.id.as_str());
    Some(serde_json::json!({"id": id, "instance": instance, "key": key, "open": shown}))
}

/// Changes the content of an open modal without recreating the view. A modal with a control that changes the page state
/// is redrawn while it is open, and recreating the view would make it flicker.
pub fn update(window: &Window, request: UpdateRequest) -> Result<(), String> {
    let context = window_data(window)?;
    let overlay = &context.overlay;

    let content = OverlayContent {
        mode: request.mode,
        card: request.card,
        title: request.title,
        css: request.css,
        class_name: request.class_name,
        html: request.html,
        border: request.border,
    };
    let (instance, revision) = {
        // default: a lock that a panicking thread poisoned still holds the modal record, which this call amends; the
        // panic hook records the panic.
        let mut held = overlay.open.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(modal) = held.as_mut().filter(|m| m.id == request.id) else {
            return Ok(());
        };
        modal.content = content.clone();
        modal.revision += 1;
        (modal.instance, modal.revision)
    };
    // Every page receives the event, so it includes id, and each modal page uses only its own event.
    emit_window(
        window,
        "modal-content",
        ModalContentEvent {
            instance,
            id: request.id,
            revision,
            content,
        },
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::{Modal, Overlay, OverlayContent};
    use crate::event_record::buffered_fields;
    use std::sync::PoisonError;

    fn placement(id: &str, visible: bool) -> crate::surfaces::Placement {
        crate::surfaces::Placement {
            id: id.to_string(),
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
            visible,
            scale: None,
        }
    }

    // A dialog surface that a placement shows is a dialog of the window, which blurs every region but its own, and a
    // placement without it ends the dialog (docs/spec/plugins.md#dialogs).
    // contract: modal.dialog-surface-blurs-the-other-documents
    #[test]
    fn a_placed_dialog_surface_is_a_dialog_that_blurs_the_other_surfaces() {
        let views = held_views(&[("tab-1", None), ("dialog/main/probe/edit", Some("edit"))]);
        let is_dialog = |surface: &str| views.is_dialog(surface);
        let overlay = Overlay::default();
        assert!(!overlay.dialog(), "no dialog before a placement");
        assert!(
            overlay
                .placed_dialog(
                    &[
                        placement("tab-1", true),
                        placement("dialog/main/probe/edit", true)
                    ],
                    &is_dialog
                )
                .changed,
            "the first placement of the dialog changes the state"
        );
        assert!(overlay.dialog(), "the shown dialog surface is a dialog");
        assert!(
            overlay.background_of("tab-1"),
            "a region of another surface is blurred"
        );
        assert!(
            !overlay.background_of("dialog/main/probe/edit"),
            "a region of the dialog is not blurred"
        );
        assert!(
            !overlay
                .placed_dialog(&[placement("dialog/main/probe/edit", true)], &is_dialog)
                .changed,
            "a placement of the same dialog changes nothing"
        );
        assert!(
            overlay
                .placed_dialog(&[placement("dialog/main/probe/edit", false)], &is_dialog)
                .changed,
            "a hidden dialog surface ends the dialog"
        );
        assert!(
            !overlay.dialog() && !overlay.background_of("tab-1"),
            "no dialog after it"
        );
    }

    // The placement that first shows a dialog surface starts a key wait of the window, which the keyboard of the dialog
    // surface ends, so the keys that waited go to the dialog; a placement that hides the dialog before it took the keyboard
    // ends the wait too (docs/spec/plugins.md#dialogs).
    // contract: keyboard.dialog-surface-key-wait
    #[test]
    fn the_keys_wait_for_the_dialog_surface_until_it_takes_the_keyboard() {
        let views = held_views(&[("tab-1", None), ("dialog/main/probe/edit", Some("edit"))]);
        let is_dialog = |surface: &str| views.is_dialog(surface);
        let overlay = Overlay::default();
        let shown = [
            placement("tab-1", true),
            placement("dialog/main/probe/edit", true),
        ];
        assert_eq!(
            overlay.placed_dialog(&shown, &is_dialog).keys,
            Some(true),
            "the first placement of the dialog starts the key wait"
        );
        assert_eq!(
            overlay.placed_dialog(&shown, &is_dialog).keys,
            None,
            "a later placement keeps it"
        );
        assert!(
            !overlay.dialog_keys_focused("tab-1"),
            "the keyboard of another surface keeps it"
        );
        assert!(
            overlay.dialog_keys_focused("dialog/main/probe/edit"),
            "the keyboard of the dialog ends it"
        );
        assert!(
            !overlay.dialog_keys_focused("dialog/main/probe/edit"),
            "an ended wait ends once"
        );
        assert_eq!(
            overlay.placed_dialog(&[], &is_dialog).keys,
            None,
            "the end of a dialog that took the keyboard has no wait to end"
        );
        assert_eq!(overlay.placed_dialog(&shown, &is_dialog).keys, Some(true));
        assert_eq!(
            overlay.placed_dialog(&[], &is_dialog).keys,
            Some(false),
            "the end of a dialog that did not take the keyboard ends its wait"
        );
        overlay.placed_dialog(&shown, &is_dialog);
        assert!(
            overlay.end_dialog(),
            "the start of a main page ends the dialog and its wait"
        );
        assert!(
            !overlay.dialog(),
            "no dialog after the start of a main page"
        );
    }

    // The views of a sync of the surfaces: each surface with the name of its dialog, whose start value dialog is {name, opener}, or
    // None for a view whose start value dialog is null.
    fn held_views(views: &[(&str, Option<&str>)]) -> crate::view_lifecycle::ViewLifecycle {
        let lifecycle = crate::view_lifecycle::ViewLifecycle::default();
        for (surface, dialog) in views {
            let start = crate::surfaces::ViewStart {
                dialog: Some(dialog.map_or(
                    serde_json::Value::Null,
                    |name| serde_json::json!({"name": name, "opener": "tab-1"}),
                )),
                ..Default::default()
            };
            lifecycle.track(surface, 7, "probe", "ui/page.html", true, start.into());
        }
        lifecycle
    }

    // The host takes a placed surface as the dialog surface of the window by the start value dialog of its view, never by the form
    // of its id (docs/spec/exposure.md#surface-ids): a shown surface whose start value dialog is set blurs and starts the key wait
    // whatever its id, and a shown tab whose id starts with dialog/ and whose start value dialog is null does neither.
    // contract: modal.dialog-surface-is-keyed-by-its-start-value
    #[test]
    fn the_host_keys_a_dialog_surface_by_its_start_value() {
        let views = held_views(&[("dialog/x/y/z", None), ("tab-dialog", Some("@modal"))]);
        let is_dialog = |surface: &str| views.is_dialog(surface);
        let overlay = Overlay::default();
        let tab = overlay.placed_dialog(&[placement("dialog/x/y/z", true)], &is_dialog);
        assert!(
            !tab.changed && tab.keys.is_none() && !overlay.dialog(),
            "a tab of the form of a dialog id is no dialog"
        );
        assert_eq!(overlay.dialog_surface(), None);
        let shown = overlay.placed_dialog(
            &[
                placement("dialog/x/y/z", true),
                placement("tab-dialog", true),
            ],
            &is_dialog,
        );
        assert!(
            shown.changed && shown.keys == Some(true) && overlay.dialog(),
            "a surface whose start value dialog is set is the dialog"
        );
        assert_eq!(overlay.dialog_surface().as_deref(), Some("tab-dialog"));
        assert!(
            overlay.background_of("dialog/x/y/z") && !overlay.background_of("tab-dialog"),
            "the tab behind the dialog is blurred and the dialog is not"
        );
        overlay.placed_dialog(&[placement("dialog/x/y/z", true)], &is_dialog);
        assert!(!overlay.dialog(), "a placement without the dialog ends it");
    }

    // contract: modal.state.poisoned-lock-is-recovered, host.locks.poisoned-state-is-recovered
    #[test]
    fn a_poisoned_modal_record_is_recovered_when_it_is_read() {
        let lifecycle = crate::view_lifecycle::ViewLifecycle::default();
        let surface = "modal-recovery-unrelated-view";
        lifecycle.track(
            surface,
            7,
            "probe",
            "ui/page.html",
            true,
            Default::default(),
        );
        lifecycle.record_end(surface, "test-end");
        let overlay = Overlay::default();
        // default: the test poisons the lock afterwards, so the read recovers the poisoned state; the panic hook
        // records the panic.
        *overlay.open.lock().unwrap_or_else(PoisonError::into_inner) = Some(Modal {
            id: "ask".to_string(),
            content: OverlayContent {
                mode: "dialog".to_string(),
                ..Default::default()
            },
            ..Default::default()
        });
        std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    // default: the test holds the lock while its thread panics, which poisons the lock for the
                    // operation under test.
                    let _held = overlay.open.lock().unwrap_or_else(PoisonError::into_inner);
                    panic!("modal record holder panicked");
                })
                .join()
                .unwrap_err();
        });
        let state = overlay.open_state();
        assert_eq!(
            state.map(|(id, mode, _)| (id, mode)),
            Some(("ask".to_string(), "dialog".to_string())),
            "the open modal was lost while the modal record lock was poisoned"
        );
        assert!(
            overlay.dialog(),
            "the mode of the open modal was lost while the modal record lock was poisoned"
        );
        let errors: Vec<_> = buffered_fields("host.record.error")
            .into_iter()
            .filter(|fields| fields.to_string().contains("modal state"))
            .collect();
        assert!(errors.is_empty(), "modal state errors: {errors:?}");
        let unrelated: Vec<_> = buffered_fields("host.view.killed")
            .into_iter()
            .filter(|fields| fields["surface"] == surface)
            .collect();
        assert_eq!(
            unrelated,
            vec![serde_json::json!({
                "caller": "test-end", "plugin": "probe", "surface": surface, "unsent": true,
            })],
            "modal recovery must preserve unrelated lifecycle records"
        );
    }
}

#[cfg(test)]
#[path = "modals_readiness_test.rs"]
mod readiness_test;

#[cfg(test)]
#[path = "modals_workbench_test.rs"]
mod workbench_test;
