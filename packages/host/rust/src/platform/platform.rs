//! The interface of the platform functions that the host uses and the selection of the implementation of the current
//! operating system.
//!
//! Operating-system-specific code is placed only in `<os>/` under this directory. Other files call native functions
//! only through the [`Platform`] that [`current`] returns.

use std::fs::Metadata;
use std::io::{Read, Write};
use std::path::Path;

use serde_json::Value;

use crate::framework::PlatformWebview;
use crate::framework::Window;

/// An authenticated persistent sidecar stream that the active platform provides.
pub trait PersistentStream: Read + Write + Send {
    fn try_clone(&self) -> Result<Box<dyn PersistentStream>, String>;
    /// Reads the next bytes of the connection into buffer, with the transfer image that came with them. A transport that carries
    /// no transfer image reads the bytes alone (docs/spec/native-surfaces.md#image-frames-on-linux).
    fn receive(&mut self, buffer: &mut [u8]) -> std::io::Result<(usize, Option<TransferImage>)> {
        self.read(buffer).map(|read| (read, None))
    }
    /// Opens the process of the service at the other end of the connection as the supplier of its transfer images, for the life
    /// of the connection. A transport whose token names no handle of the supplier has none
    /// (docs/spec/native-surfaces.md#image-frames-on-windows).
    fn image_supplier(&self) -> Result<Option<ImageSupplier>, String> {
        Ok(None)
    }
    /// Closes both directions of the connection. The io error is returned as it is so that the caller can tell an
    /// unconnected socket (ENOTCONN).
    fn shutdown(&self) -> std::io::Result<()>;
}

/// The stop of the sidecars, which ends the waits that no time limit ends: the start of a service, its hello and a
/// replacement (docs/spec/sidecars.md#declaration-and-startup). A wait registers a wake with [`StopSignal::watch`]; the stop
/// calls each registered wake once under its lock, so a wake does not run after its watch is dropped.
#[derive(Default)]
pub struct StopSignal {
    state: std::sync::Arc<std::sync::Mutex<StopState>>,
}

type StopWake = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct StopState {
    stopped: bool,
    next: u64,
    wakes: std::collections::HashMap<u64, StopWake>,
}

/// The registration of a wake with a [`StopSignal`]. Dropping it removes the wake.
pub struct StopWatch {
    state: std::sync::Arc<std::sync::Mutex<StopState>>,
    key: u64,
}

impl StopSignal {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> std::sync::MutexGuard<'_, StopState> {
        self.state
            .lock()
            // default: a wake that panicked leaves the stop state whole: the flag and the wakes that remain.
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Stops the signal and calls every registered wake. A second stop does nothing.
    pub fn stop(&self) {
        let mut state = self.state();
        if state.stopped {
            return;
        }
        state.stopped = true;
        for (_, wake) in state.wakes.drain() {
            wake();
        }
    }

    /// Whether the signal is stopped.
    pub fn stopped(&self) -> bool {
        self.state().stopped
    }

    /// Registers wake, which the stop calls once, and answers the watch that keeps it registered. A stopped signal
    /// registers nothing and answers None: the caller is stopped already.
    pub fn watch(&self, wake: impl FnOnce() + Send + 'static) -> Option<StopWatch> {
        let mut state = self.state();
        if state.stopped {
            return None;
        }
        let key = state.next;
        state.next += 1;
        state.wakes.insert(key, Box::new(wake));
        Some(StopWatch {
            state: std::sync::Arc::clone(&self.state),
            key,
        })
    }
}

impl Drop for StopWatch {
    fn drop(&mut self) {
        self.state
            .lock()
            // default: a wake that panicked leaves the stop state whole: the flag and the wakes that remain.
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .wakes
            .remove(&self.key);
    }
}

#[cfg(target_os = "macos")]
#[path = "darwin/darwin.rs"]
mod darwin;

#[cfg(windows)]
#[path = "windows/windows.rs"]
mod windows;

#[cfg(target_os = "linux")]
#[path = "linux/linux.rs"]
mod linux;

// `current` returns the implementation of the current operating system. `end_on_exception` runs body where a thread, a
// main-thread step or a blocking task of the host starts; on macOS an Objective-C exception that leaves body ends the process
// with the record of an uncaught exception (docs/spec/diagnostics.md), and the other platforms throw no such exception.
#[cfg(target_os = "macos")]
pub use darwin::{current, end_on_exception};

#[cfg(windows)]
pub use windows::{current, end_on_exception};

#[cfg(target_os = "linux")]
pub use linux::{current, end_on_exception};

// The transfer image that a persistent connection carries with the line of an image envelope, and the token kind of the images
// that the platform presents (docs/spec/sidecars.md#image-envelope).
#[cfg(target_os = "macos")]
pub use darwin::{IMAGE_TOKEN_KIND, ImageSupplier, TransferImage};

#[cfg(windows)]
pub use windows::{IMAGE_TOKEN_KIND, ImageSupplier, TransferImage};

#[cfg(target_os = "linux")]
pub use linux::{IMAGE_TOKEN_KIND, ImageSupplier, TransferImage};

/// The refusal of a transfer image: `reason` is the answer of the image envelope, and `text` names what the platform found
/// (docs/spec/sidecars.md#image-envelope).
#[derive(Debug)]
pub struct ImageRefusal {
    pub reason: &'static str,
    pub text: String,
}

// The facts of a window that window_facts_begin read in a main-thread step, without the order of the window, which
// window_facts_finish reads after the step. What a read holds is a type of the platform module that reads it.
#[cfg(target_os = "macos")]
pub use darwin::WindowFactsRead;

#[cfg(windows)]
pub use windows::Checked;
#[cfg(windows)]
pub use windows::WindowFactsRead;

#[cfg(target_os = "linux")]
pub use linux::WindowFactsRead;

#[cfg(windows)]
pub use windows::keep_front_on_show;

// The framework adapter selects the X11 backend of GDK before the start of GTK and checks after it that the display is an X11
// display, or has the library start GTK on the X11 display when its framework does not start GTK
// (docs/spec/hosts.md#x11-display).
#[cfg(target_os = "linux")]
pub use linux::{check_display, select_display_backend, start_display};

// The framework adapter observes the end of the web process of each web view that it creates, because no framework on Linux
// reports it (docs/spec/hosts.md#linux-state).
#[cfg(target_os = "linux")]
pub use linux::observe_web_process_end;

// The gpuikit framework adapter shows the application menu through the menu bar of the library, because GPUI shows no menu on Linux
// (docs/spec/hosts.md#linux-state).
#[cfg(target_os = "linux")]
pub use linux::set_menu_bar;

#[cfg(any(windows, test))]
#[path = "windows/devtools_input.rs"]
mod devtools_input;

#[cfg(any(windows, test))]
#[path = "windows/foreground_wait.rs"]
mod foreground_wait;

#[cfg(any(windows, test))]
#[path = "windows/layer_shadow.rs"]
mod layer_shadow;

#[cfg(any(windows, test))]
#[path = "windows/mouse_watch.rs"]
mod mouse_watch;

#[cfg(any(windows, test))]
#[path = "windows/process_failure.rs"]
pub mod process_failure;

#[cfg(any(windows, test))]
#[path = "windows/show.rs"]
mod show;

#[cfg(any(windows, test))]
#[path = "windows/ui_queue.rs"]
mod ui_queue;

#[cfg(feature = "diagnostics")]
/// Ends a native wait that has not answered; the library then answers it. Call it on the main thread.
pub type WaitEnd = Box<dyn FnOnce() + Send>;

#[cfg(feature = "diagnostics")]
/// Ends an input source selection that has not completed, naming the reason in its failure. Call it on the main thread.
pub type InputSourceEnd = Box<dyn FnOnce(&str) + Send>;

/// The number of live objects, among those that the shared library attached to windows and webviews, whose lifetime
/// shows the release of the window and the webview. When a closed window and its webviews are released, the object
/// count of that window decreases.
#[cfg(feature = "diagnostics")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WindowObjects {
    /// The number of composite views that hold the main webview in the content view of the window.
    pub window_compositions: i64,
    /// The number of logical surfaces and containers of the webviews attached to the surfaces.
    pub surface_hosts: i64,
    /// The number of registrations of webviews that registered input (main, modal and surface webviews).
    pub input_registrations: i64,
}

/// The native result of diagnostics.document.viewport-marker.
#[cfg(feature = "diagnostics")]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DocumentViewportMarker {
    pub enabled: bool,
    pub color: [u8; 3],
    pub border_width_pt: f64,
}

#[cfg(feature = "diagnostics")]
impl DocumentViewportMarker {
    pub fn payload(&self) -> Value {
        serde_json::json!({
            "enabled": self.enabled,
            "kind": "native",
            "markerColor": self.color,
            "borderWidthPt": self.border_width_pt,
        })
    }
}

#[cfg(feature = "diagnostics")]
impl WindowObjects {
    /// The response of diagnostics.native.objects.
    pub fn payload(&self) -> Value {
        serde_json::json!({
            "windowCompositions": self.window_compositions,
            "surfaceHosts": self.surface_hosts,
            "inputRegistrations": self.input_registrations,
        })
    }

    /// Reads equal of diagnostics.native.objects. A name other than the three names, a missing name, and a value that
    /// is not an integer or is negative are rejected.
    pub fn from_equal(value: &Value) -> Result<Self, String> {
        const INVALID: &str = "equal must be an object of windowCompositions, surfaceHosts and inputRegistrations, each a non-negative integer";
        let fields = value
            .as_object()
            .filter(|fields| fields.len() == 3)
            .ok_or(INVALID)?;
        let read = |name: &str| {
            fields
                .get(name)
                .and_then(Value::as_i64)
                .filter(|n| *n >= 0)
                .ok_or_else(|| INVALID.to_string())
        };
        Ok(Self {
            window_compositions: read("windowCompositions")?,
            surface_hosts: read("surfaceHosts")?,
            input_registrations: read("inputRegistrations")?,
        })
    }
}

/// Reads the pid of diagnostics.process.exit. It is rejected when it is missing, is not a JSON integer, or is not
/// between 1 and 2147483647.
#[cfg(feature = "diagnostics")]
pub fn parse_process_id(value: Option<&Value>) -> Result<i32, String> {
    value
        .and_then(Value::as_i64)
        .filter(|pid| (1..=i64::from(i32::MAX)).contains(pid))
        .map(|pid| pid as i32)
        .ok_or_else(|| "pid must be a positive integer".to_string())
}

/// The notation of a number used in an error message.
#[cfg(feature = "diagnostics")]
impl std::fmt::Display for WindowObjects {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "windowCompositions {}, surfaceHosts {}, inputRegistrations {}",
            self.window_compositions, self.surface_hosts, self.input_registrations
        )
    }
}

/// An address that points to a native window, view or input monitor.
pub type Handle = usize;

/// Ends a view join without its presentation. join_view returns it.
pub type ViewAbandon = Box<dyn FnOnce() -> Result<(), String> + Send>;

/// The answer of one presentation of a window without a main web view: the content of the window presented, or the failure.
pub type Presented = Box<dyn FnOnce(Result<(), String>)>;

/// The function of the presentation of a window without a main web view: it brings the content of the window to the screen and
/// answers presented once, or returns the failure that keeps it from asking for a frame.
pub type Present = Box<dyn Fn(Presented) -> Result<(), String>>;

/// Receives the generation, raster and sequence of each surface that an image region in the lease mode stops holding;
/// None keeps the copy mode.
pub type ImageReleased = Option<Box<dyn Fn(u64, u64, i32)>>;

/// A rectangle in the order x, y, width, height.
pub type Frame = (f64, f64, f64, f64);

/// One connection of the local endpoint.
pub trait Connection: Read + Write + Send {
    /// Returns another value that points to the same connection. It is used when reading and writing run on different
    /// threads.
    fn try_clone(&self) -> Result<Box<dyn Connection>, String>;
    /// Closes both reading and writing of the connection.
    fn close(&self) -> Result<(), String>;
    /// The process that made the connection, read from the socket and not from a value of the peer
    /// (docs/spec/sidecars.md#process-identity).
    fn peer_process(&self) -> Result<u32, String>;
}

/// The parent and the start time of a process in the process table. `started` is in milliseconds since the Unix epoch, the
/// form of the `started` of a process query answer (docs/spec/sidecars.md#messages).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProcessEntry {
    pub parent: u32,
    pub started: i64,
}

/// The listening address of the local endpoint.
pub trait Listener: Send + Sync {
    /// Waits for the next connection.
    fn accept(&self) -> Result<Box<dyn Connection>, String>;
    /// The transport value of endpoint.json.
    fn transport(&self) -> &'static str;
    /// The address value of endpoint.json.
    fn address(&self) -> String;
    /// Removes the file that the address created.
    fn remove(&self);
}

/// A pointer action that is delivered as native input. Coordinates are values in points relative to the upper left of
/// the content area.
#[derive(Debug, Clone, PartialEq)]
pub struct Pointer {
    /// The name of the pointer. Each pointer holds its own open presses (docs/spec/exposure.md#named-pointers).
    pub pointer: String,
    pub x: f64,
    pub y: f64,
    /// 0 move, 1 press, 2 drag, 3 release, 4 scroll.
    pub phase: i32,
    /// 0 left, 1 right.
    pub button: i32,
    pub delta_x: f64,
    pub delta_y: f64,
    /// The click count of the event of a press or a release, from 1 to 3.
    pub clicks: i32,
    /// Activates the application and makes the window the key window before the move. It is true only when phase is 0.
    pub activate: bool,
}

/// The state that AppKit reported in the attempt that was rejected with Delivery::ButtonHeld.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonHeld {
    /// The NSEvent.pressedMouseButtons value.
    pub mask: u64,
    /// The frontmost application. It is None when AppKit reports no frontmost application.
    pub frontmost: Option<FrontmostApplication>,
}

/// The open press of another pointer that rejected an input with Delivery::PointerHeld.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PointerHeld {
    /// The pointer that holds the press.
    pub pointer: String,
    /// The state that the press of that pointer holds.
    pub reason: String,
}

/// The frontmost application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontmostApplication {
    /// The bundle identifier. It is None when there is none.
    pub bundle_identifier: Option<String>,
    pub pid: i32,
}

/// How a full screen change ended. The values are those of window_fullscreen.h in packages/native/src/platform/darwin/ and
/// packages/native/src/platform/linux/.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullscreenResult {
    /// The transition ended in the asked state, or the window was already in it.
    Done,
    /// The window is minimized, not shown or showing a sheet, macOS did not start the transition, or a later request
    /// replaced the request.
    Refused,
    /// The window closed during the transition.
    Closed,
    /// macOS failed a started transition.
    Failed,
}

/// The result of delivering pointer input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Delivery {
    /// It was delivered to the window.
    Delivered,
    /// The window, coordinates or phase are not valid. The value is the reason that the platform names, empty on a platform that
    /// names none.
    Rejected(String),
    /// A move without a button, and the window is not the key window.
    Inactive,
    /// A press or a release was delivered, but the document did not receive it within the time limit.
    Unreceived,
    /// AppKit reports a pressed mouse button, so a synthetic press or release was not delivered. The value is the state
    /// of the rejected attempt.
    ButtonHeld(ButtonHeld),
    /// The press of that button of the pointer is still open, so the press was not delivered.
    PressOpen,
    /// An open press of another pointer would share the state that the input changes, so it was not delivered.
    PointerHeld(PointerHeld),
    /// The press lies on a resize edge of the window, where AppKit tracks a press as a window resize, so it was not delivered.
    /// The value is the message of the refusal, which names the point and the edge.
    ResizeEdge(String),
    /// The press of a person ended the gesture of that pointer and button, so the drag or release was not delivered. The value
    /// is the message of the interruption, which names the press of the person and the point where the gesture was released.
    Interrupted(String),
}

/// One step of a composition of `input.text`, as the input method of the system gives it to the text input client of the key
/// responder. Ranges count UTF-16 code units, and `replacement_start` -1 is no range, which replaces the marked text or the
/// selection.
#[derive(Debug, Clone, PartialEq)]
pub struct TextInput {
    pub phase: TextPhase,
    pub text: Option<String>,
    pub selection_start: i64,
    pub selection_length: i64,
    pub replacement_start: i64,
    pub replacement_length: i64,
}

/// The step of a composition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextPhase {
    /// The marked text and the selection in it (setMarkedText).
    Mark = 0,
    /// The inserted text, which ends the composition (insertText).
    Insert = 1,
    /// The commit of the marked text as it is (unmarkText).
    Unmark = 2,
}

/// A key action that is delivered as native input.
#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    /// A key name or one character.
    pub key: String,
    /// The string to type. When it is None, key is used.
    pub text: Option<String>,
    /// A bit sum: 1 Shift, 2 Control, 4 Option, 8 Command.
    pub modifiers: u32,
    pub down: bool,
}

/// The view at a point in window coordinates. chain is the addresses from the leaf view to the content view, and
/// identifier is the identifier of the leaf view. view_class and view_frame are the actual class and the
/// content-coordinate frame of that leaf. On macOS and Linux chain holds only the web view that contains the point, the view that the host
/// looks for in it, because the hit result of the native library names that web view and the leaf, not the widgets between them.
pub struct Hit {
    pub chain: Vec<Handle>,
    pub identifier: String,
    pub view_class: Option<String>,
    pub view_frame: Option<Frame>,
}

/// The physical footprint of one process (KB) with the ledgers that the system divides it into
/// (docs/spec/performance-trace.md). The parts do not sum to total exactly: the footprint also counts mapped IOKit memory and
/// page tables, which the system does not report per process, and subtracts the internal memory that it also counts as mapped
/// IOKit memory.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProcessFootprint {
    pub total: u64,
    pub internal: u64,
    pub compressed: u64,
    pub purgeable: u64,
    pub graphics: u64,
    pub media: u64,
    pub network: u64,
    pub neural: u64,
    /// The resident size of the process from the same reading.
    pub resident: u64,
}

/// The creation values of a document web view: a document region or a view (docs/spec/native-surfaces.md#document-regions).
#[derive(Clone, Copy, Debug)]
pub struct DocumentOptions<'a> {
    /// The absolute path at which the persistent data store keeps the site data.
    pub directory: &'a str,
    /// The installed folder of the plugin whose surface owns the region; the region serves soksak://<plugin>/<path> from it.
    pub folder: &'a str,
    /// The id of that plugin.
    pub plugin: &'a str,
    /// The display label of the WebContent process (docs/spec/plugin-processes.md#operating-system-display-labels).
    pub label: &'a str,
    /// None for a document region. A view surface passes the text of the view channel script, and its configuration is the
    /// only one that serves the core root and runs the script (docs/spec/native-surfaces.md#view-surfaces).
    pub channel: Option<&'a str>,
    /// Makes a view use the WebContent process of the open sharing views of its plugin and directory
    /// (docs/spec/plugin-processes.md#view-processes). A document region does not share a process.
    pub shares_process: bool,
}

/// The CSS pixel insets of the surface viewport (left, top, right, bottom).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// The CSS pixel insets and the visibility of a declared DOM overlay, relative to the surface viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DOMOverlay {
    pub insets: Insets,
    pub visible: bool,
}

/// The record of one placement transaction in a layout trace. The times are ms on the same clock as the presentation time
/// of the recorded frames, and a stage that did not happen is NaN.
#[cfg(feature = "diagnostics")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutRecord {
    pub ticket: u64,
    pub begun: f64,
    pub requested: f64,
    pub presented: f64,
    pub committed: f64,
    /// What committed the transaction: "present" (the presentation of the host), "start" (the start transaction of a new
    /// page), "view-join" (the presentation of the last joined view), "view-abandon" (the abandon of the last joined view)
    /// or "cancel". None when the transaction did not commit.
    pub commit_path: Option<&'static str>,
    /// The number of the other CATransaction pairs of the native code that were open at the commit. NaN when the
    /// transaction did not commit.
    pub open_at_commit: f64,
    /// The time at which the outermost Core Animation transaction of the thread that carried the commit had been sent to
    /// the render server: not later than committed when the commit closed the outermost transaction, later when it was
    /// nested in another open one. NaN when the transaction did not commit or the send was not observed.
    pub flushed: f64,
    /// The display refresh that carried the commit to the screen: the refresh that follows `refreshed`. NaN when the
    /// transaction did not commit, its window was on no screen, or the trace ended before the first refresh callback of the
    /// display of the window after `flushed`.
    pub displayed: f64,
    /// The first display refresh at or after `flushed`, on the refresh grid of that first callback (CADisplayLink timestamp
    /// plus whole periods), whenever the callback was delivered, so `flushed` against it tells how close to that refresh the
    /// commit was sent. NaN when `displayed` is.
    pub refreshed: f64,
}

/// A global overlay of the main DOM plane and its CSS coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowOverlay {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub visible: bool,
    /// Whether the container of the surface hosts leaves the rectangle out, so the main web view shows through it
    /// (docs/spec/native-modals.md#toast-overlay).
    pub cut: bool,
}

/// A value read from the system clipboard of the user. `Absent` is not an error.
#[derive(Debug, Clone, PartialEq)]
pub enum ClipboardValue {
    Absent,
    Text(String),
    Png(Vec<u8>),
    FileUrls(Vec<String>),
}

pub fn visible_window_overlay_rects(overlays: &[WindowOverlay]) -> Vec<f64> {
    overlays
        .iter()
        .filter(|overlay| overlay.visible)
        .flat_map(|overlay| {
            [
                overlay.x,
                overlay.y,
                overlay.w,
                overlay.h,
                if overlay.cut { 1.0 } else { 0.0 },
            ]
        })
        .collect()
}

/// The device pixel size of an applied image region and the device pixels per CSS pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub scale: f64,
}

/// The source identity and geometry of one image-region presentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImagePresentation {
    /// The global IOSurface identifier.
    pub token_id: u32,
    /// The 16-byte nonce checked against the IOSurface.
    pub nonce: [u8; 16],
    /// The source image width in device pixels.
    pub width: f64,
    /// The source image height in device pixels.
    pub height: f64,
    /// The scale at which the source image was created.
    pub scale: f64,
    /// The source generation.
    pub generation: u64,
    /// The source raster identity.
    pub raster: u64,
    /// The source frame sequence.
    pub sequence: i32,
}

/// Resolves a request of the core root of a view of plugin for url_path (docs/spec/plugin-processes.md, rule 4). It returns
/// None for a path that is not served.
pub type CoreRootResolver =
    Box<dyn Fn(&str, &str) -> Option<crate::installed::CoreRootFile> + Send + Sync>;

/// The native top layer of a window above its surface hosts
/// ([top layer](../../../../../docs/spec/native-surfaces.md#top-layer)). The main thread calls it inside the layout transaction
/// of the frame.
pub trait TopLayerPlatform {
    /// Creates the native top layer of the window and returns its handle, or the reason why the platform has none.
    fn create_top_layer(&self, window: Handle) -> Result<Handle, String>;
    /// Gives the layer the items of an applied request, back to front: their shapes and, of the items that take input
    /// ([`crate::top_layer::input_area`]), its hit region. An empty list leaves the layer without a drawing and without a point.
    fn set_top_layer_items(
        &self,
        layer: Handle,
        items: &[crate::top_layer::TopLayerItem],
    ) -> Result<(), String>;
    /// Answers whether the system shows the alpha of the layer.
    fn top_layer_blended(&self, layer: Handle) -> bool;
    /// Removes the layer when its window closes.
    fn destroy_top_layer(&self, layer: Handle) -> Result<(), String>;
    /// The place in window coordinates of the origin of the items of the layer, the coordinates of `host.hit`: the place where
    /// the layer draws the point (0, 0) of its items. The layer and the hit test read this one origin, so a point names the item
    /// that the person sees under it. A window whose items start at its own origin answers (0, 0).
    fn top_layer_origin(&self, _layer: Handle) -> (f64, f64) {
        (0.0, 0.0)
    }
    /// Answers whether the platform draws the top layer of a page host in its layer web view
    /// ([top layer](../../../../../docs/spec/native-surfaces.md#top-layer)); the host states `top-layer-ready` to the main page only
    /// then.
    fn draws_page_top_layer(&self) -> bool {
        false
    }
    /// Makes view, the transparent layer web view of the window, its top layer: above every view of the window, sized to it,
    /// taking no point until the items come. Returns the handle of the layer, which the other operations take.
    fn adopt_top_layer(&self, _window: Handle, _view: Handle) -> Result<Handle, String> {
        Err(NO_TOP_LAYER.to_string())
    }
}

/// The refusal of a platform whose native top layer does not exist yet.
pub const NO_TOP_LAYER: &str = "the platform draws no native top layer";

/// Registers the core root resolver of the application.
pub trait CoreRootHost {
    /// Receives the resolver. The native scheme of each view calls it on the main thread for each request of soksak://core/<path>,
    /// and the view receives the file with the header Access-Control-Allow-Origin of its plugin when the resolver serves it.
    fn set_core_root(&self, resolve: CoreRootResolver) -> Result<(), String>;
    /// Sets the view import map of the application to the JSON text of the staged view-imports.json. The native view handler
    /// inserts it into each view page (docs/spec/plugin-processes.md, rule 4). The application calls it once at its start.
    fn set_view_import_map(&self, map: &str) -> Result<(), String>;
}

/// The start of a declared program.
pub struct ProgramStart<'a> {
    /// The file of the program.
    pub path: &'a Path,
    /// The name that the program receives as its first argument.
    pub name: &'a str,
    /// The arguments after the name.
    pub args: &'a [String],
    /// The working directory.
    pub directory: &'a Path,
    /// The complete environment of the program.
    pub environment: &'a [(std::ffi::OsString, std::ffi::OsString)],
}

/// A started program in its own process group.
pub struct StartedProgram {
    /// The process identifier, which leads the process group.
    pub id: u32,
    /// The read end of its standard output.
    pub stdout: Box<dyn std::io::Read + Send>,
    /// The read end of its standard error.
    pub stderr: Box<dyn std::io::Read + Send>,
    /// Waits for the end of the process and answers its status.
    pub wait: Box<dyn FnOnce() -> std::io::Result<std::process::ExitStatus> + Send>,
}

/// How the receipt of the deep links of later starts ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeepLinkStart {
    /// This process receives the deep links of later starts.
    Received,
    /// Another process of the application identifier receives them, and this start carries no address.
    Elsewhere,
    /// Another process of the application identifier received the address of this start, which ends.
    Delivered,
}

/// The window, webview, surface placement, shape, input, capture, Dock, directory identification and endpoint functions
/// that the operating system provides.
///
/// A function that is not implemented returns a "not implemented" error.
pub trait Platform: CoreRootHost + TopLayerPlatform + Send + Sync {
    /// Runs work once on the main queue after the current framework event callback ends.
    fn enqueue_ui(&self, work: Box<dyn FnOnce() + Send>) -> Result<(), String>;

    // Window

    /// Returns the native address of the window.
    fn window_handle(&self, window: &Window) -> Result<Handle, String>;
    fn set_main_webview(&self, window: Handle, main: Handle) -> Result<(), String>;
    /// Keeps the window transparent, and makes it opaque when the next presentation ends after the first load of the
    /// main webview ended. The caller puts the window on the screen after this call
    /// (packages/native/src/platform/darwin/window_reveal.h). Call it on the UI thread.
    fn reveal_after_load(&self, window: Handle) -> Result<(), String>;
    /// Centers a new window, before it shows, in the work area of the display of the frontmost window of the application,
    /// or of the main screen when the application shows no other window (packages/native/src/platform/darwin/window_reveal.h). Call it on
    /// the UI thread.
    fn place_new_window(&self, window: Handle) -> Result<(), String>;
    /// Puts the window on the screen without taking the front from another application: it comes to the front of an
    /// active application, and an application that is not active keeps it behind the front window
    /// (docs/spec/hosts.md#launch-activation). Call it on the main thread.
    fn show_window(&self, window: Handle) -> Result<(), String>;
    fn set_main_appearance(&self, view: &PlatformWebview, dark: bool) -> Result<(), String>;
    /// Changes the window to full screen or back, and calls done once on the UI thread with the result of the change and
    /// its native message. A request that arrives during a transition is handled after that transition ends.
    fn fullscreen(
        &self,
        window: Handle,
        on: bool,
        done: Box<dyn Fn(FullscreenResult, String)>,
    ) -> Result<(), String>;
    /// Calls changed on the UI thread with whether the window is on screen whenever the occlusion state of the window changes. The observation ends with the
    /// window.
    fn observe_occlusion(&self, window: Handle, changed: Box<dyn Fn(bool)>) -> Result<(), String>;
    /// Calls changed on the UI thread each time the first responder of the window changes, and returns the observation. An
    /// existing observation of the window stops calling back, and its owner still ends it. Call it on the UI thread.
    fn observe_responder(&self, window: Handle, changed: Box<dyn Fn()>) -> Result<Handle, String>;
    /// Ends an observation of observe_responder once, so its changed is not called again. It does not use the window, so it
    /// may run after the window was released. Call it on the UI thread.
    fn end_responder_observation(&self, observation: Handle);
    /// Calls changed on the UI thread each time the cursor that the application set for the window as the virtual key window
    /// changes (docs/spec/exposure.md#virtual-key-window), and returns the observation. Call it on the UI thread.
    fn observe_cursor(&self, window: Handle, changed: Box<dyn Fn()>) -> Result<Handle, String>;
    /// Ends an observation of observe_cursor once, so its changed is not called again. It does not use the window, so it may
    /// run after the window was released. Call it on the UI thread.
    fn end_cursor_observation(&self, observation: Handle);
    /// Calls changed on the UI thread each time a sheet begins on the window or ends, after the begin attached the sheet, and
    /// returns the observation. Call it on the UI thread.
    fn observe_sheet(&self, window: Handle, changed: Box<dyn Fn()>) -> Result<Handle, String>;
    /// Ends an observation of observe_sheet once, so its changed is not called again. It does not use the window, so it may
    /// run after the window was released. Call it on the UI thread.
    fn end_sheet_observation(&self, observation: Handle);
    /// Holds the dialogs of the pages of the window (docs/spec/exposure.md#dialogs): the open panel of a file input and the
    /// place of a download of a page of the window show no panel and go to requested on the UI thread, as the number and the
    /// JSON {kind, suggestedName, directory, multiple, directories, url} of the request, until release_dialogs. Call it on
    /// the UI thread.
    fn hold_dialogs(
        &self,
        window: Handle,
        requested: Box<dyn Fn(u64, String)>,
    ) -> Result<Handle, String>;
    /// Ends a hold of hold_dialogs once: each of its requests that waits is answered as cancelled. Call it on the UI thread.
    fn release_dialogs(&self, hold: Handle);
    /// Answers request with paths, or cancels it, and calls answered on the UI thread with Ok when the answer was applied,
    /// for a download when the file was written, or with the reason it was not. A cancel of a request that waits no more,
    /// which the end of its hold cancelled, is applied. Call it on the UI thread.
    fn answer_dialog(
        &self,
        request: u64,
        paths: Vec<String>,
        cancel: bool,
        answered: Box<dyn FnOnce(Result<(), String>) + Send>,
    );

    /// Returns the title bar height (pt) of the window. It is 0 while the title bar is not shown, as in full screen,
    /// and it returns an error when the window has no buttons. Call it on the UI thread.
    fn titlebar_height(&self, window: Handle) -> Result<f64, String>;
    /// Creates the title bar of the window with height (pt). AppKit places the window buttons at the vertical center of
    /// that height, so the host does not move the buttons. It returns an error when the window has no buttons. A window
    /// in full screen does not show a title bar, and AppKit restores the height when it leaves or enters full screen,
    /// so it succeeds without changing the height. Call it on the UI thread.
    fn set_titlebar_height(&self, window: Handle, height: f64) -> Result<(), String>;
    /// Returns the area that the window buttons occupy in page coordinates.
    fn window_controls(&self, window: Handle) -> Result<Frame, String>;
    #[cfg(feature = "diagnostics")]
    /// Returns the number that the window server assigned to the window and the windows attached to it.
    fn window_numbers(&self, window: &Window) -> Result<Vec<isize>, String>;
    /// Returns the view at a point in window coordinates. Call it on the main thread.
    fn hit(&self, window: Handle, x: f64, y: f64) -> Result<Hit, String>;
    /// Reads the facts of the window but its order, as sp_window_facts_begin of packages/native/include/window_facts.h. Call it on
    /// the main thread, and window_facts_finish with its read after the main-thread step.
    fn window_facts_begin(&self, window: Handle) -> Result<WindowFactsRead, String>;
    /// Reads the order of the window from the window server on the calling thread and returns the frame, the active state,
    /// the window buttons and the webviews of the window as JSON, the form of sp_window_facts of
    /// packages/native/include/window_facts.h. Call it outside a main-thread step, so the main thread does not wait for the window
    /// server.
    fn window_facts_finish(&self, read: WindowFactsRead) -> Result<Value, String>;
    /// Returns whether some part of the window is visible on screen, the same as sp_window_on_screen of
    /// packages/native/include/window_facts.h. Call it on the main thread.
    fn window_on_screen(&self, window: Handle) -> Result<bool, String>;
    /// Returns the maximum frame rate of the screen that holds the window, the refreshRate of window_facts, or None when the
    /// window is on no screen; the same as sp_window_refresh_rate of packages/native/include/window_facts.h, which asks the window server
    /// nothing. Call it on the main thread.
    fn window_refresh_rate(&self, window: Handle) -> Result<Option<u64>, String>;
    /// Reads the AppKit backing color space and ICC fingerprint for one diagnostic query.
    #[cfg(feature = "diagnostics")]
    fn window_color_space(&self, window: Handle) -> Result<Value, String>;
    /// Returns the physical footprint of the process pid and its parts, which count the pages that no other process shares. It
    /// is an error when the process cannot be read, such as a process that has ended.
    fn process_footprint(&self, pid: u32) -> Result<ProcessFootprint, String>;
    /// Returns the path of the application bundle that the person keeps for the bundle at path: the original path when macOS runs
    /// the bundle from a copy of App Translocation, and path itself otherwise (docs/spec/installation.md#application-update). It
    /// runs on the calling thread.
    fn bundle_original_path(&self, path: &std::path::Path) -> Result<std::path::PathBuf, String>;
    /// Returns the processor time, user and system, that this process used since it started
    /// (docs/spec/performance-trace.md).
    fn processor_time(&self) -> Result<std::time::Duration, String>;
    /// Returns the login shell of the user of this process, as the user database (getpwuid_r) names it, and on Windows the
    /// command interpreter that ComSpec names (docs/spec/cli.md#agents-in-the-application).
    fn login_shell(&self) -> Result<String, String>;
    /// Returns the environment that a new logon of the user of this process gets, when the system holds it apart from the
    /// start files of a shell; the read of the login shell environment then starts `sok setup environment` with it and no
    /// shell. On Windows it is the environment block of the profile of the user (`CreateEnvironmentBlock`), which merges the
    /// system and user variables of the registry and expands them. On Linux and macOS the start files of the login shell set
    /// the environment, so it is None (docs/spec/cli.md#agents-in-the-application).
    fn logon_environment(
        &self,
    ) -> Result<Option<Vec<(std::ffi::OsString, std::ffi::OsString)>>, String>;
    /// Writes the value of the secret setting of service and account as one keychain generic password, replacing an earlier value
    /// (docs/spec/settings.md#secret-settings). Not implemented on Windows.
    fn secret_set(&self, service: &str, account: &str, value: &[u8]) -> Result<(), String>;
    /// Returns the value of the secret setting of service and account, or None when no item exists.
    fn secret_get(&self, service: &str, account: &str) -> Result<Option<Vec<u8>>, String>;
    /// Removes the secret setting of service and account. Removing a missing item succeeds.
    fn secret_delete(&self, service: &str, account: &str) -> Result<(), String>;
    /// Moves the upper left of the window frame to the screen coordinates (x, y). Call it on the main thread.
    fn move_window(&self, window: Handle, x: f64, y: f64) -> Result<(), String>;
    /// Orders the window in front of every window of its window level, of this and of other applications, without activating the
    /// application or making the window key (host.window.raise). Call it on the main thread.
    fn raise_window(&self, window: Handle) -> Result<(), String>;
    /// Orders the window behind every window of its window level, of this and of other applications, without changing the active
    /// application or the key window (host.window.lower). Call it on the main thread.
    fn lower_window(&self, window: Handle) -> Result<(), String>;
    /// Returns the displays [{x, y, width, height, scale}] in screen coordinates. Call it on the main thread.
    fn screens(&self) -> Result<Value, String>;
    /// Returns whether the application stays alive when all windows are closed.
    fn stays_open_without_windows(&self) -> bool;

    // Webview

    /// Converts a rectangle in window coordinates into the parent coordinates of the webview and places it.
    fn place_webview(
        &self,
        view: &PlatformWebview,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    ) -> Result<(), String>;
    /// With render, keeps the document of a webview shown and its rendering running while its window is occluded, as a modal
    /// webview needs, which is raised only after it renders and which a still capture of a covered window shows; without,
    /// gives the webview back the occlusion detection of WebKit. Call it on the main thread.
    fn render_occluded(&self, view: &PlatformWebview, render: bool) -> Result<(), String>;
    /// Creates a logical SurfaceHost in the window composition of the window. This call does not create a DOM webview.
    fn create_surface(&self, window: Handle) -> Result<Handle, String>;
    /// Gives the surface host the layer of the seat of its surface, 10, 20 or 30: the hosts of a window stand in the order of their
    /// layers and the hosts of one layer in the order in which they took it, so a new layer puts the host at the top of that layer
    /// (docs/spec/native-surfaces.md#surface-host-container). Call it on the main thread right after create_surface and at each
    /// change of the layer of the surface.
    fn set_surface_layer(&self, surface: Handle, layer: u8) -> Result<(), String>;
    /// Puts the surface host at the top of its layer, as the raise of a pressed layer does
    /// (docs/spec/native-surfaces.md#surface-host-container). Call it on the main thread. A host of layer 20 has rounded corners and a
    /// shadow host directly below it, which set_surface_layer gives and takes.
    fn raise_surface(&self, surface: Handle) -> Result<(), String>;
    /// Keeps view, a surface host or a web view of the library, alive until release_view, so a native view element of a window
    /// without a main page can name it after its surface closed (docs/spec/hosts.md#native-views).
    fn retain_view(&self, view: Handle) -> Result<(), String>;
    /// Ends a retain_view of view.
    fn release_view(&self, view: Handle) -> Result<(), String>;
    fn close_surface(&self, surface: Handle) -> Result<(), String>;
    fn place_surface(&self, surface: Handle, x: f64, y: f64, w: f64, h: f64) -> Result<(), String>;
    fn surface_frame(&self, surface: Handle) -> Result<[f64; 4], String>;
    fn set_surface_hidden_handle(&self, surface: Handle, hidden: bool) -> Result<(), String>;
    fn set_surface_alpha_handle(&self, surface: Handle, alpha: f64) -> Result<(), String>;
    /// Gives the keyboard of its window to the surface (docs/spec/native-surfaces.md#keyboard-of-a-surface). Call it on the main
    /// thread.
    fn focus_surface(&self, surface: Handle) -> Result<(), String>;
    /// Gives the keyboard to a surface that declared an image region, which keeps the keys until the region shows.
    fn focus_surface_for_region(&self, surface: Handle) -> Result<(), String>;
    /// Gives the keyboard of window to the workbench. Call it on the main thread.
    fn focus_workbench(&self, window: Handle) -> Result<(), String>;
    /// keys_decided gives the keys of window that waited for the decision of the workbench, after the keyboard calls before
    /// it, and keys_page_ended gives them when the workbench of window ended
    /// (docs/spec/native-surfaces.md#keyboard-of-a-surface). Call them on the main thread.
    fn keys_decided(&self, window: Handle) -> Result<(), String>;
    fn keys_page_ended(&self, window: Handle) -> Result<(), String>;
    /// Returns the keyboard of window, after its modal closed, to the last surface or workbench that a keyboard call named
    /// (docs/spec/exposure.md#the-keyboard-follows-the-focus-ring). Call it on the main thread.
    fn keyboard_after_modal(&self, window: Handle) -> Result<(), String>;
    /// Lets the keys of window wait from the show of a modal web view until modal_hold_end, which the host calls when the
    /// modal took the keyboard or closed (docs/spec/native-modals.md#keyboard). The keys wait while this wait or the
    /// decision of the workbench waits. Call them on the main thread.
    fn modal_hold(&self, window: Handle) -> Result<(), String>;
    fn modal_hold_end(&self, window: Handle) -> Result<(), String>;
    /// Gives the window overlays of window to its window composition (docs/spec/native-surfaces.md#surface-host-container).
    fn set_window_overlays(&self, window: Handle, overlays: &[WindowOverlay])
    -> Result<(), String>;
    /// Blurs the drawing of the framework below the window composition of window while its dialog state is open (enabled) and
    /// removes the blur when it ends, for a window without a main page whose composition lies above the view of the framework
    /// (docs/spec/hosts.md#gpuikit-decisions). A window with a main page blurs its page itself and is left unchanged. Call it on
    /// the main thread.
    fn set_window_dialog_background(
        &self,
        window: Handle,
        enabled: bool,
        radius: f64,
    ) -> Result<(), String>;
    /// Receives the files dropped on the window of the main webview. receive receives {"urls":[...],"x":..,"y":..}
    /// (page coordinates).
    fn file_drop(&self, main: Handle, receive: Box<dyn Fn(String)>) -> Result<(), String>;
    /// Sets the declared DOM overlays that are handled before native input.
    fn set_surface_overlays(&self, surface: Handle, overlays: &[DOMOverlay]) -> Result<(), String>;
    /// Writes the stacks of the threads of this process, sampled for one second, into the file `path`. The watch of the
    /// main thread calls it for a stall (docs/spec/logging.md, stalls).
    fn sample_threads(&self, path: &std::path::Path) -> Result<(), String>;
    /// Sends a heartbeat that a C function answers on the main thread and returns the time of the call and the time of
    /// the last answer on the clock of `monotonic_ns`; while no heartbeat was answered, the time of the answer is the
    /// time of the first heartbeat. While the main run loop waits for an event it sends nothing and returns the start of
    /// that wait as both times. The watch of the main thread calls it (docs/spec/logging.md, stalls).
    fn stall_heartbeat(&self) -> Result<(u64, u64), String>;
    /// Blocks the calling thread while the main run loop waits for an event, and returns at once while it does not.
    /// Windows reports the wait of a message loop to no other thread, so there it returns at once and the heartbeat is a
    /// message that the UI thread answers. The watch of the main thread calls it (docs/spec/logging.md, stalls).
    fn stall_await_awake(&self) -> Result<(), String>;
    /// The scheduling priority of this process, which is 4 while the system runs it in the background, and the CPU time that
    /// its threads used, in nanoseconds. The watch of the main thread records them with a stall (docs/spec/logging.md, stalls).
    fn stall_schedule(&self) -> Result<(i32, u64), String>;
    /// The state of the main thread at this moment as JSON {waits, turn_ms, frames}: whether its run loop waits, the time since
    /// the wake that started its running turn and its frames. The watch of the main thread calls it on its own thread when it
    /// finds a stall (docs/spec/logging.md, stalls).
    fn stall_main_stack(&self) -> Result<String, String>;
    /// Holds the activity of the process that keeps the system from running it in the background while held is true, and
    /// releases it while held is false; a call that requests the current state changes nothing. The endpoint holds it while a
    /// connection is open (docs/spec/endpoint.md#transport). Any thread may call it.
    fn hold_connection_activity(&self, held: bool) -> Result<(), String>;
    /// Makes the WebContent processes of view collect JavaScript objects. The memory measurement of a diagnostic build
    /// uses it.
    fn collect_garbage(&self, view: &PlatformWebview) -> Result<(), String>;
    /// Raises the webview above another view of the same parent.
    fn raise_webview(&self, view: &PlatformWebview) -> Result<(), String>;
    /// Clips the corners of the webview so that they are rounded by radius logical pixels.
    fn round_corners(&self, view: &PlatformWebview, radius: f64) -> Result<(), String>;
    /// Makes the webview the first responder of the window so that it receives keyboard input. On Linux it returns an error
    /// when the window refuses; on macOS the native library writes that refusal to the application log, as it does for the Go
    /// host.
    fn focus_webview(&self, view: &PlatformWebview) -> Result<(), String>;

    // Document region

    /// Creates a hidden external document webview inside the surface webview surface, with the values of options.
    /// changed receives the state JSON ({url, title, loading, progress, canGoBack, canGoForward, error, scroll,
    /// navigations}) on the main thread. Call it on the main thread.
    fn create_document(
        &self,
        surface: Handle,
        options: DocumentOptions<'_>,
        changed: Box<dyn Fn(String)>,
    ) -> Result<Handle, String>;
    /// Receives {"message": value} for each message of the sok-view handler of a view and {"error": reason} for a message from
    /// another frame. It must be set before the view loads a page.
    fn set_view_message(
        &self,
        document: Handle,
        message: Box<dyn Fn(String) + Send>,
    ) -> Result<(), String>;
    /// Receives the end of the WebContent process of a view, before the host closes the view. A closed view receives no call.
    fn set_view_ended(&self, document: Handle, ended: Box<dyn Fn() + Send>) -> Result<(), String>;
    /// Takes the bytes that the binary store of the document keeps under id, and releases the id. The error is the text of the native layer
    /// when the document is closed or the id is not stored (docs/spec/native-surfaces.md#document-regions).
    /// The caller must run this operation on the main thread.
    fn take_document_binary(&self, document: Handle, id: &str) -> Result<Vec<u8>, String>;
    /// Stores bytes with their content type in the binary store of the document under an id that it mints, with the bounds of an upload,
    /// and returns the id. The error is the text of the native layer when the document is closed or the bytes are empty or over a bound
    /// (docs/spec/native-surfaces.md#document-regions). The caller must run this operation on the main thread.
    fn put_document_binary(
        &self,
        document: Handle,
        bytes: &[u8],
        content_type: &str,
    ) -> Result<String, String>;
    /// Adds a user script that runs at document start in the page world, before any page script, for each load of the document from
    /// now on. The host adds the theme script of a view before it loads the page (docs/spec/native-surfaces.md#view-surfaces).
    fn add_document_script(&self, document: Handle, source: &str) -> Result<(), String>;
    /// Receives the responsiveness notices of a view: false when its WebContent process stops answering its responsiveness check,
    /// and true when it answers again. A closed view receives no call (docs/spec/native-surfaces.md#view-surfaces).
    fn set_view_responsiveness(
        &self,
        document: Handle,
        responsiveness: Box<dyn Fn(bool) + Send>,
    ) -> Result<(), String>;
    fn set_document_event(
        &self,
        document: Handle,
        event: Box<dyn Fn(String) + Send>,
    ) -> Result<(), String>;
    /// Receives {"message": value} for each message of a plugin document and {"error": reason}.
    fn set_document_message(
        &self,
        document: Handle,
        message: Box<dyn Fn(String) + Send>,
    ) -> Result<(), String>;
    /// Receives {"stream", "message"} for each stream message of the document. Call it before a stream turns on.
    fn set_document_stream(
        &self,
        document: Handle,
        stream: Box<dyn Fn(String) + Send>,
    ) -> Result<(), String>;
    /// Turns the stream elements or requests on or off. It is false for another stream or a closed document.
    fn set_document_stream_on(
        &self,
        document: Handle,
        stream: &str,
        on: bool,
    ) -> Result<bool, String>;
    /// Acknowledges the element snapshot seq. It is false for a seq that native has not sent.
    fn ack_document_stream(&self, document: Handle, seq: u64) -> Result<bool, String>;
    /// Posts the JSON value json to the current plugin document; false when there is none.
    fn post_document(&self, document: Handle, json: &str) -> Result<bool, String>;
    /// Opens an http, https, file or sok address; returns false for another address. Called on the main thread.
    fn load_document(&self, document: Handle, url: &str) -> Result<bool, String>;
    /// Sets the page zoom of the document. It is false when the value is not a finite positive number.
    fn zoom_document(&self, document: Handle, zoom: f64) -> Result<bool, String>;
    /// Runs back 0, forward 1, reload 2 and stop 3, and returns whether it ran. Call it on the main thread.
    fn go_document(&self, document: Handle, action: i32, offset: i32) -> Result<bool, String>;
    /// Asks the region for its media, capture and form state; reply receives the JSON reply of native once, as
    /// {media, capture, form} or {error}. Call it on the main thread.
    fn query_document(
        &self,
        document: Handle,
        reply: Box<dyn FnOnce(String) + Send>,
    ) -> Result<(), String>;
    /// Writes the capture of the region as a PNG file at path, with options the JSON object of the capture options; reply receives
    /// the JSON reply of native once, as {path} or {error}. Call it on the main thread.
    fn capture_document(
        &self,
        document: Handle,
        options: &str,
        path: &str,
        reply: Box<dyn FnOnce(String) + Send>,
    ) -> Result<(), String>;
    /// Measures the elements of the region that match selector with the named CSS properties; reply receives the JSON reply of native
    /// once, as {total, truncated, boxes} or {error}. Call it on the main thread.
    fn box_document(
        &self,
        document: Handle,
        selector: &str,
        properties: &str,
        reply: Box<dyn FnOnce(String) + Send>,
    ) -> Result<(), String>;
    /// The interactionState of the region as base64, empty when the web view yields none, or None for a closed region.
    fn document_interaction_state(&self, document: Handle) -> Result<Option<String>, String>;
    /// Restores the base64 interactionState into a region that has loaded nothing; the error is the refusal of native.
    fn restore_document(&self, document: Handle, state: &str) -> Result<(), String>;
    /// Sets the document region with the CSS pixel insets of the surface viewport. Call it on the main thread.
    fn place_document(&self, document: Handle, insets: Insets, visible: bool)
    -> Result<(), String>;
    /// Makes the document regions of the window show their documents and render while the window is occluded, or ends that
    /// (docs/spec/native-surfaces.md#document-regions). Call it on the main thread.
    #[cfg(feature = "diagnostics")]
    fn draw_documents_covered(&self, window: Handle, draw: bool) -> Result<(), String>;
    #[cfg(feature = "diagnostics")]
    /// Sets the diagnostic marker on an attached native document view. `None` is allowed only for an idempotent stop.
    /// Returns the marker style reported by the native view. Call it on the main thread.
    fn document_viewport_marker(
        &self,
        document: Option<Handle>,
        enabled: bool,
    ) -> Result<DocumentViewportMarker, String>;
    /// Dims the document while a dialog is open. Call it on the main thread.
    fn set_document_background(&self, document: Handle, enabled: bool) -> Result<(), String>;
    /// Sets the appearance of the native document webview to the current host scheme.
    fn set_document_appearance(&self, document: Handle, dark: bool) -> Result<(), String>;
    /// Removes the document webview. changed is not called afterwards. Call it on the main thread.
    fn close_document(&self, document: Handle) -> Result<(), String>;
    /// Returns the view address that identifies the webview in the input chain.
    fn view_id(&self, view: &PlatformWebview) -> Result<Handle, String>;

    // Image region

    /// Opens the sidecar process pid that the host started as the supplier of the transfer images of its image envelopes, for
    /// the life of the process; none on a platform whose token names no handle of the supplier
    /// (docs/spec/native-surfaces.md#image-frames-on-windows).
    fn child_image_supplier(&self, pid: u32) -> Result<Option<ImageSupplier>, String>;
    /// Takes the section handle of supplier for a frame of width × height pixels as a transfer image of this process, or answers
    /// the refusal of the frame (docs/spec/native-surfaces.md#image-frames-on-windows).
    fn take_image_section(
        &self,
        supplier: &ImageSupplier,
        handle: u64,
        width: u32,
        height: u32,
    ) -> Result<TransferImage, ImageRefusal>;

    /// Creates an external image display region inside the surface webview surface. name is the region name. event
    /// receives keyboard, IME and input events as a JSON string ({key, insert, compose, focus, size, error}) on the
    /// main thread. A released receiver puts the region in the lease mode and receives, on the main thread, the generation,
    /// raster and sequence of each surface that the region stops holding; None keeps the copy mode. Call it on the main
    /// thread.
    fn create_image(
        &self,
        surface: Handle,
        name: &str,
        event: Box<dyn Fn(String)>,
        released: ImageReleased,
    ) -> Result<Handle, String>;
    /// Sets the image region with the CSS pixel insets of the surface viewport. Call it on the main thread.
    fn place_image(&self, image: Handle, insets: Insets, visible: bool) -> Result<(), String>;
    /// Returns the raster geometry of the applied image region. It is None when there is no valid size yet.
    fn image_raster(&self, image: Handle) -> Result<Option<Raster>, String>;
    /// Whether the surface of the region has a native size. The region of a surface that is not placed yet has no
    /// raster size.
    fn image_surface_placed(&self, image: Handle) -> Result<bool, String>;
    /// Blurs the image region while a dialog is open. Call it on the main thread.
    fn set_image_background(&self, image: Handle, enabled: bool) -> Result<(), String>;
    /// Returns the current frame, the displayed raster and the error of the image region as JSON. Call it on the main
    /// thread.
    fn image_facts(&self, image: Handle) -> Result<String, String>;
    /// Displays an external IOSurface. token_id is the global ID of the IOSurface, nonce is the 16 bytes of data to
    /// check the nonce, width and height are the size in device pixels, and scale is the scale at which the image was
    /// created. generation, raster and sequence identify the source transfer retained by the native snapshot; they do
    /// not report physical display presentation. It returns true on success, and false when it was not found or the
    /// size does not match. Call it on the main thread.
    fn present_image(&self, image: Handle, presentation: ImagePresentation)
    -> Result<bool, String>;
    /// Makes the region the first responder and sends the focus event. Call it on the main thread.
    fn focus_image(&self, image: Handle) -> Result<(), String>;
    /// Stores the caret (text cursor) position. Call it on the main thread.
    fn caret_image(&self, image: Handle, x: f64, y: f64, w: f64, h: f64) -> Result<(), String>;
    /// Stores the string that is shown as the accessibility value. Call it on the main thread.
    fn text_image(&self, image: Handle, utf8: &str) -> Result<(), String>;
    /// Removes the image region. event is not called afterwards. Call it on the main thread.
    fn close_image(&self, image: Handle) -> Result<(), String>;
    /// Asks for the next display frame of the window of the image region, which the region reports to its event as
    /// {"type":"frame","refreshRate":N}, or with a null refreshRate at once for a window on no screen. A request while one
    /// waits asks nothing more (docs/spec/native-surfaces.md#copy-path-frames). Call it on the main thread.
    fn want_image_frame(&self, image: Handle) -> Result<(), String>;

    // Surface placement

    /// Starts the surface placement transaction ticket of the window and passes to ready whether the start is allowed.
    fn begin_layout(
        &self,
        window: Handle,
        ticket: u64,
        ready: Box<dyn Fn(bool)>,
    ) -> Result<(), String>;
    /// Settles the surface placement transaction ticket and returns whether it was settled.
    fn commit_layout(&self, window: Handle, ticket: u64) -> Result<bool, String>;
    /// Cancels the surface placement transaction in progress of the window.
    fn cancel_layout(&self, window: Handle) -> Result<(), String>;
    /// Cancels only the queued or active surface placement transaction identified by ticket.
    fn cancel_layout_ticket(&self, window: Handle, ticket: u64) -> Result<(), String>;
    /// Joins the view document to the open layout transaction of window with ticket, so that the commit waits until the view
    /// presents. presented runs on the UI thread when the view presents, and ended with its reason when the join ends without a
    /// presentation and without the returned abandon: "input" when a press or key event ended the hold, "closed" when the view
    /// closed; a cancel runs neither. The returned function ends the join without the presentation; it is None when no
    /// transaction of ticket is open (docs/spec/native-surfaces.md#layout-transaction).
    fn join_view(
        &self,
        window: Handle,
        ticket: u64,
        view: Handle,
        presented: Box<dyn FnOnce() + Send>,
        ended: Box<dyn FnOnce(&str) + Send>,
    ) -> Result<Option<ViewAbandon>, String>;
    /// Registers the observer of the layout transactions of the process in place of the earlier one: started runs on the UI
    /// thread with the window when a preparation of the window starts, and ended when the transaction of the window ends. A
    /// framework adapter whose frames join the transactions registers it, because the library keeps one observer of the
    /// process (`surfaceLayoutObserve`). Call it on the UI thread.
    fn observe_layout(
        &self,
        started: Box<dyn Fn(Handle) + Send + Sync>,
        ended: Box<dyn Fn(Handle) + Send + Sync>,
    ) -> Result<(), String>;
    /// Calls ended on the UI thread with the window each time a layout transaction of a window ends, beside the observer of
    /// observe_layout, so a wait inside a presentation request ends with the transaction it belongs to. Call it once, on the UI
    /// thread.
    fn watch_layout_ends(&self, ended: Box<dyn Fn(Handle) + Send + Sync>) -> Result<(), String>;
    /// Sets the title bar of the window to height (pt) when a new page starts. A visible window is set inside the start
    /// transaction of ticket and committed together with the first presentation of the new page
    /// (surfaceLayoutStartPage). ready is called on the UI thread after the title bar is set or after a failure. Call
    /// it on the UI thread.
    fn start_page_titlebar(
        &self,
        window: Handle,
        ticket: u64,
        height: f64,
        ready: Box<dyn Fn(Result<(), String>)>,
    ) -> Result<(), String>;
    /// Checks the presentation readiness of the app document before the open placement is committed.
    fn after_presentation(&self, view: &PlatformWebview, done: Box<dyn Fn()>)
    -> Result<(), String>;
    /// Calls done on the UI thread after the main page of window presented the rendering update that shows the drawing of
    /// the preparation ticket, or with the failure of the wait (docs/spec/native-surfaces.md#drawing-presentation). Call it
    /// on the UI thread.
    fn after_drawn(
        &self,
        window: Handle,
        ticket: u64,
        done: Box<dyn Fn(Result<(), String>)>,
    ) -> Result<(), String>;
    /// Makes the block of the main web view, which reads the document and waits for the presentation update after that
    /// read. The caller owns the block until it passes the block to `after_settled`.
    fn main_presentation(&self, view: &PlatformWebview) -> Result<Handle, String>;
    /// Makes the block of a window without a main web view, whose workbench the framework draws: the settled wait calls present
    /// on the main thread to bring the content of the window to the screen. The caller owns the block until it passes the block
    /// to `after_settled`. Call it on the main thread.
    fn function_presentation(&self, present: Present) -> Result<Handle, String>;
    /// Takes the block present and, when the window has no open surface placement transaction, calls done after the block
    /// and the shown document ended. The argument is the time (ms, mach absolute time) at which that screen is presented.
    fn after_settled(
        &self,
        window: Handle,
        present: Handle,
        done: Box<dyn Fn(Result<f64, String>)>,
    ) -> Result<(), String>;
    /// Calls done once at the next refresh of the display of window with the target time of the refresh after it (ms, mach
    /// absolute time), so a caller paces work by the display frames of the window; a window on no screen answers an error. Call
    /// it on the main thread.
    fn after_refresh(
        &self,
        window: Handle,
        done: Box<dyn Fn(Result<f64, String>)>,
    ) -> Result<(), String>;
    /// Makes the next wait for a settled presentation fail once, for diagnostic purposes.
    fn inject_settled_failure(&self) -> Result<(), String>;

    // Shape

    /// Creates a shape view over the content of the window and returns the address, or the reason it could not create
    /// it. The frame is in the coordinates of the page of the main webview, from the top left of the content.
    fn create_shape(&self, window: Handle, frame: Frame) -> Result<Handle, String>;
    /// Places the shape view and raises it above its sibling views. The frame is in the coordinates of create_shape.
    fn place_shape(&self, shape: Handle, frame: Frame) -> Result<(), String>;
    /// Sets the corner radius, line width, fill color and line color of the shape. The colors are RGBA in the range
    /// 0-1.
    fn style_shape(
        &self,
        shape: Handle,
        radius: f64,
        line_width: f64,
        fill: [f64; 4],
        line: [f64; 4],
    ) -> Result<(), String>;
    /// Removes the shape view.
    fn destroy_shape(&self, shape: Handle) -> Result<(), String>;

    // Input

    /// Registers a webview in the common pointer routing and returns whether it was registered.
    fn register_input(&self, view: &PlatformWebview) -> Result<bool, String>;
    /// Ends the input registration of a webview that register_input registered: the pointer routing forgets the webview and
    /// the objects attached to the registration are released in this turn, not when the webview is released. Call it on the
    /// main thread.
    fn unregister_input(&self, view: &PlatformWebview) -> Result<(), String>;
    /// Keeps the page of a webview from moving the keyboard focus of the window, and returns whether it was applied.
    fn ignore_page_focus(&self, view: &PlatformWebview) -> Result<bool, String>;
    /// Watches the input of the window and returns the address of the monitor.
    ///
    /// pressed receives a list of view addresses and returns true when the input is in a view of this application: on macOS
    /// and Linux the native library reports only a press of the left button over a surface host, and the list holds that
    /// surface host. pointed receives the phases of a left-button drag that started in that view (0 press, 1 move, 2 release)
    /// and the coordinates relative to the top of the content view.
    fn watch_input(
        &self,
        window: Handle,
        pressed: Box<dyn Fn(Vec<Handle>) -> bool>,
        pointed: Box<dyn Fn(u8, f64, f64)>,
    ) -> Result<Handle, String>;
    /// Removes an input monitor.
    fn unwatch_input(&self, monitor: Handle) -> Result<(), String>;
    /// Delivers pointer input to the window and returns the result. activate is not used. Call it on the main thread.
    /// For a press and a release, done is called on the main thread after the document at the coordinates received the
    /// event, or with Delivery::Unreceived at the event that ended the wait without the receipt; no wait has a limit
    /// (docs/spec/exposure.md#methods). For the other phases it is called as soon as the input is delivered. The handle with the
    /// delivery is the native web view that a delivered press or release reached, which can differ from the web view at the
    /// coordinates when the call was made, because a press waits for an open layout to reach the screen; it is None for other
    /// input, for another result and on a platform without native web views of surfaces.
    fn input_pointer(
        &self,
        window: Handle,
        pointer: Pointer,
        done: Box<dyn FnOnce(Delivery, Option<Handle>) + Send>,
    ) -> Result<(), String>;
    /// Makes the window the key window of an application that answers as active, as activating the application does, without
    /// activating it (docs/spec/exposure.md#methods). On the main thread it calls done(Ok) when the
    /// webview of the window reflects the active state, and done(Err) that states the stopped stage at the event that
    /// ended that stage; no stage has a limit. Call it on the main thread.
    fn input_activate(
        &self,
        window: Handle,
        x: f64,
        y: f64,
        done: Box<dyn FnOnce(Result<(), String>) + Send>,
    ) -> Result<(), String>;
    /// Delivers key input to the window and returns whether it was delivered. Call it on the main thread.
    fn input_key(&self, window: Handle, key: &Key) -> Result<Delivery, String>;
    /// Ends the virtual key window with the reason of its ender; it is idempotent (docs/spec/exposure.md#virtual-key-window).
    fn virtual_key_end(&self, reason: &str) -> Result<(), String>;
    /// Gives one step of a composition to the text input client of the key responder of the window and returns whether it was
    /// delivered. Call it on the main thread.
    fn input_text(&self, window: Handle, text: &TextInput) -> Result<Delivery, String>;

    // Capture
    //
    // A recording is a series of stills: each still is the image of the window that the window server composited,
    // requested at its planned time. Every capture operation that waits for a still takes token, a number that the caller
    // gives no earlier operation and that is larger than the token of every earlier one. No limit ends such a wait: it
    // ends when its still comes or when `capture_end_wait` ends the wait of its token, and an ended wait fails with
    // `<what did not come> before <reason>`.

    #[cfg(feature = "diagnostics")]
    /// Prepares the window with the window number as a capture target. When display is set, it captures the windows of
    /// this application on the display that holds the window.
    fn capture_open(&self, window_number: isize, display: bool) -> Result<(), String>;
    #[cfg(feature = "diagnostics")]
    /// Starts the recording of the prepared window in directory and returns once still 0 is written; a failed still 0
    /// fails the start and ends the recording. gap is the time in ms between the requests of two stills, and the length
    /// is seconds or frames, the other 0.
    fn capture_start(
        &self,
        directory: &str,
        gap: f64,
        seconds: f64,
        frames: i32,
        token: u64,
    ) -> Result<(), String>;
    #[cfg(feature = "diagnostics")]
    /// Ends the recording and returns the number of written frames. With after above 0 (ms, on the clock of
    /// `capture_clock`), the recording continues until a still requested at or after after has completed; with 0 it
    /// requests no later still. The stop ends the recording also when it fails.
    fn capture_stop(&self, after: f64, token: u64) -> Result<i32, String>;
    #[cfg(feature = "diagnostics")]
    /// Ends the wait of the capture operation of token with reason, from any thread. An end that comes before the
    /// operation waits ends it when it waits; an end for an operation that returned changes nothing and is dropped.
    fn capture_end_wait(&self, token: u64, reason: &str);
    #[cfg(feature = "diagnostics")]
    /// Makes token take an end before its operation starts; call it before the end of the wait can come.
    fn capture_begin_wait(&self, token: u64);
    #[cfg(feature = "diagnostics")]
    /// Ends token once its operation returned, also when the operation never reached the library, so the library keeps no
    /// token of an operation that returned.
    fn capture_finish_wait(&self, token: u64);
    #[cfg(feature = "diagnostics")]
    /// Holds the next show of a window that is not on screen, for the recording of a new window from its first frame
    /// (docs/spec/endpoint.md, diagnostics.capture.start newWindow); the start of the recording of that window puts it on
    /// screen. It fails while a recording runs or a hold is set. Call it on the main thread.
    fn capture_hold_new_window(&self) -> Result<(), String>;
    #[cfg(feature = "diagnostics")]
    /// Waits until a show was held and returns the window server number of that window. The end of the wait of token
    /// (`capture_end_wait`) ends the hold, shows a held window and fails with `no new window was shown before <reason>`.
    fn capture_wait_new_window(&self, token: u64) -> Result<isize, String>;
    #[cfg(feature = "diagnostics")]
    /// Ends the hold of a new window at once, from any thread: a held window goes on screen.
    fn capture_release_new_window(&self) {}
    #[cfg(feature = "diagnostics")]
    /// The number of planned stills of the recording stopped last without a written frame.
    fn capture_missed(&self) -> Result<i32, String>;
    #[cfg(feature = "diagnostics")]
    /// The number of stills of the recording stopped last requested more than one gap after their planned time.
    fn capture_late(&self) -> Result<i32, String>;
    #[cfg(feature = "diagnostics")]
    /// The longest interval (ms) between the request times of two consecutive written frames of the recording stopped
    /// last.
    fn capture_longest_gap(&self) -> Result<f64, String>;
    #[cfg(feature = "diagnostics")]
    /// The current time (ms). It is on the same clock as the request and completion times of the stills.
    fn capture_clock(&self) -> Result<f64, String>;
    #[cfg(feature = "diagnostics")]
    /// Takes one still image of the window with the window number and its child windows, the same image as a still of a
    /// recording, without giving it focus, and writes it as PNG to path. It is observation material. Its wait ends as the
    /// waits of the recording do, by `capture_end_wait` of token.
    fn capture_still(&self, window_number: isize, path: &str, token: u64) -> Result<(), String>;
    #[cfg(feature = "diagnostics")]
    /// Gives done the notifications of this application that the notification center still shows as JSON [{identifier,
    /// title, body}]. Call it on the main thread, and done is called on the main thread too.
    fn delivered_notifications(&self, done: Box<dyn FnOnce(String) + Send>) -> Result<(), String>;
    #[cfg(feature = "diagnostics")]
    /// After the application handled one event and drained the autorelease pool of that event loop iteration, gives
    /// done the count of library objects attached to windows and webviews and true when the count equals expected. When
    /// expected is None, it gives the count after the event and true. No limit ends the wait: the returned end ends a wait
    /// that has not answered, and done then gets the count at that time and false; end after the answer does nothing.
    /// Call it and end on the main thread, and done is called on the main thread too.
    fn window_objects_when(
        &self,
        expected: Option<WindowObjects>,
        done: Box<dyn FnOnce(WindowObjects, bool) + Send>,
    ) -> Result<WaitEnd, String>;
    #[cfg(feature = "diagnostics")]
    /// Evaluates the element and document counts of the web view with the native handle view, in the page content world
    /// or, when document is true, in the content world of document regions. Gives done the counts, or the failure. Call
    /// it on the main thread, and done is called on the main thread too.
    fn count_page_objects(
        &self,
        view: Handle,
        document: bool,
        done: crate::object_counts::PageCountDone,
    ) -> Result<(), String>;
    #[cfg(feature = "diagnostics")]
    /// Gives done true when the process pid ends. A process that no longer exists has ended. No limit ends the wait: the
    /// returned end ends a wait that has not answered, and done then gets false; end after the answer does nothing. Call
    /// it and end on the main thread, and done is called on the main thread too.
    fn when_process_exited(
        &self,
        pid: i32,
        done: Box<dyn FnOnce(bool) + Send>,
    ) -> Result<WaitEnd, String>;
    #[cfg(feature = "diagnostics")]
    /// Starts to record the start, the app DOM presentation check and the commit times of each placement transaction.
    /// Call it on the main thread.
    fn layout_trace_start(&self) -> Result<(), String>;
    #[cfg(feature = "diagnostics")]
    /// Stops the record and returns the record of each transaction. Call it on the main thread.
    fn layout_trace_stop(&self) -> Result<Vec<LayoutRecord>, String>;
    #[cfg(feature = "diagnostics")]
    /// The settle state of the layout transactions as JSON: whether the shared hold is open, the open transaction of each window
    /// and the stage of each settled wait that has not answered. Call it on the main thread.
    fn settle_state(&self) -> Result<String, String>;

    #[cfg(feature = "diagnostics")]
    /// Creates or observes an ordinary text view for native keyboard comparison. Call on the main thread; completion runs once there.
    fn input_reference(
        &self,
        window: Handle,
        action: &str,
        document: Option<&str>,
        done: Box<dyn Fn(Result<Value, String>)>,
    );
    #[cfg(feature = "diagnostics")]
    /// Dispatches in window the event that the window server gives the application for a press, a move or a scroll of a person
    /// at x, y in the content (docs/spec/endpoint.md). Call it on the main thread.
    fn dispatch_person_input(
        &self,
        window: Handle,
        action: &str,
        x: f64,
        y: f64,
    ) -> Result<(), String>;
    #[cfg(feature = "diagnostics")]
    /// Ends the pending wait of the input reference of window, naming reason in its failure. Call it on the main thread.
    fn end_input_reference_wait(&self, window: Handle, reason: &str);

    // Input source

    // A role is one of the input source roles of `diagnostics.input.source` (docs/spec/endpoint.md); the platform owns the
    // input source of each role.
    #[cfg(feature = "diagnostics")]
    /// Returns the role of the currently selected keyboard input source, None for an input source without a role, and its
    /// platform identifier. Call it on the main thread.
    fn input_source(&self) -> Result<(Option<String>, String), String>;
    #[cfg(feature = "diagnostics")]
    /// Selects the input source of role and calls adopted after the active key-view context has adopted it. No limit ends
    /// the wait: the returned end ends a selection that has not completed, and adopted then reports the held source and the
    /// reason. A role without an input source on the platform reports an error. With no active text client, it completes
    /// after global selection. Call it and the end on the main thread.
    fn select_input_source(
        &self,
        role: &str,
        adopted: Box<dyn Fn(Result<(), String>)>,
    ) -> InputSourceEnd;
    #[cfg(feature = "diagnostics")]
    /// Selects the input source whose platform identifier is source, a value that input_source returned, with the adoption
    /// and the end of select_input_source. Call it on the main thread.
    fn restore_input_source(
        &self,
        source: &str,
        adopted: Box<dyn Fn(Result<(), String>)>,
    ) -> InputSourceEnd;

    // Termination request

    /// Makes the first termination signal (SIGTERM, SIGINT, SIGHUP) call quit with its number and the process that sent
    /// it (0 when unknown). The termination signals after it end the process with the default action.
    fn on_termination(&self, quit: Box<dyn Fn(i32, i32) + Send>) -> Result<(), String>;
    /// Makes a termination request of the operating system (quit from the Dock, logout, restart, a quit Apple event
    /// from another program) call quit with the process that sent it (0 when the request names none) and, while that
    /// process runs, its bundle identifier or name (empty otherwise), and does not answer that request until
    /// answer_quit_requests. Call it on the main thread after the application started.
    fn on_quit_request(&self, quit: Box<dyn Fn(i32, String)>) -> Result<(), String>;
    /// The type of the event that the application handles now (NSEventType on macOS), or -1 without one; a quit that the
    /// menu or a key equivalent asked for is named by it. Call it on the main thread.
    fn quit_event_type(&self) -> i32;
    /// Answers the termination request that was received without an error. Call it on the main thread just before the
    /// application ends after the save finished.
    fn answer_quit_requests(&self);
    /// Answers the termination request that was received with userCanceledErr. Call it on the main thread when a window
    /// protects a modified tab and the application does not end.
    fn cancel_quit_requests(&self);

    // Memory pressure

    /// Starts the one memory pressure source of the process, which observes the levels normal, warn and critical
    /// (docs/spec/hosts.md#memory-pressure); report is called on the main thread with the level and the seq of each
    /// change of level. Call it once on the main thread after the application started.
    fn on_memory_pressure(&self, report: crate::memory_pressure::Report) -> Result<(), String>;
    /// Delivers the level normal, warn or critical as the memory pressure source delivers it; it is the fault injection
    /// of the checks. Call it on the main thread after on_memory_pressure.
    fn inject_memory_pressure(&self, level: &str) -> Result<(), String>;

    // Application appearance

    /// Returns whether the effective appearance of the application is dark (docs/spec/hosts.md#application-appearance).
    fn application_appearance_dark(&self) -> Result<bool, String>;
    /// Starts the one observer of the application appearance, which calls changed on the main thread with the dark flag of each
    /// change. Call it once on the main thread after the application started.
    fn watch_appearance(&self, changed: crate::appearance::Changed) -> Result<(), String>;

    // Window behavior

    /// Makes the window zoom and the animated size change finish within one screen update. Call it before the window is
    /// created.
    fn instant_window_resize(&self) -> Result<(), String>;

    // Standard error

    /// Moves whole records of the native event ring into `buffer` and returns the number of bytes written; 0 means the ring
    /// is empty (docs/spec/logging.md#writers).
    fn pull_native_events(&self, buffer: &mut [u8]) -> Result<usize, String>;
    /// Returns what sleeps until the native event ring holds a record, a loss or a count of the gate that no pull took, and then
    /// returns; a native thread must not call into Rust, so this is how a writer that sleeps hears it.
    fn native_event_wake(&self) -> Result<NativeEventWait, String>;
    /// Returns the events and bytes that the native ring refused in a channel (0 for the main file, 1 for the debug file) since
    /// the last call.
    fn take_native_event_loss(&self, channel: u8) -> Result<(u64, u64), String>;
    /// Gives the native library the policy of the event log (docs/spec/logging.md#classes-and-policy): for each class, in the order
    /// lifecycle, input, call, io, frame, the number of the least severe level that is stored (0 error, 1 warn, 2 info, 3 debug, 4
    /// trace) or -1 for none. A value outside -1 to 4 is an error.
    fn set_native_event_policy(&self, levels: [i8; 5]) -> Result<(), String>;
    /// Reads the monotonic clock of the records in nanoseconds (the clock of `mono_ns`, docs/spec/logging.md#event).
    fn monotonic_ns(&self) -> Result<u64, String>;
    /// Gives the native layer the boot identifier of the run, which its correlation identifiers `<boot>.<n>` start with.
    /// The native layer refuses an empty identifier and one with a character other than letters, digits, `-` and `_`.
    fn set_event_boot(&self, boot: &str) -> Result<(), String>;
    /// Installs the observers that record the activity of the application and of its windows as events of the native ring
    /// (docs/spec/logging.md#entrances). A second call installs nothing more.
    fn observe_activity(&self) -> Result<(), String>;
    /// Stores the summary of every counted source of the native observers that has deliveries after its last summary, so the tail of
    /// a source is in the native ring before the last pull (docs/spec/logging.md#entrances).
    fn flush_native_observers(&self) -> Result<(), String>;
    /// Replaces the standard error of the process with file. A child process that starts afterwards also inherits that
    /// descriptor (docs/spec/hosts.md#application-log).
    fn replace_standard_error(&self, file: &std::fs::File) -> Result<(), String>;
    /// Installs the handlers that write a fatal signal or an uncaught exception as an error line before the process ends.
    fn install_fatal_handlers(&self) -> Result<(), String>;

    // Dock

    /// Installs the new window item in the Dock menu of the application identifier, with the title new_window_title that the host
    /// takes from its menu table. When the item is selected, new_window is called. On macOS the Dock menu belongs to the bundle that runs, which the system knows by its identifier; on Linux the
    /// identifier names the desktop entry and the name on the session bus of the launcher actions
    /// (docs/spec/hosts.md#linux-state), whose application passes the address of each deep link of the desktop to open_link
    /// (docs/spec/hosts.md#linux-deep-links). On macOS the framework receives the deep links, and open_link is not read.
    fn install_dock_menu(
        &self,
        identifier: &str,
        new_window_title: &str,
        new_window: Box<dyn Fn()>,
        open_link: Box<dyn Fn(String)>,
    ) -> Result<(), String>;

    // Clipboard. The implementations follow the contract that the caller calls them on the main thread.
    fn clipboard_read(&self, kind: &str) -> Result<ClipboardValue, String>;
    fn clipboard_write_text(&self, text: &str) -> Result<(), String>;
    /// Opens a URL in the default application of the user for its scheme. Call it on the main thread.
    fn open_link(&self, url: &str) -> Result<(), String>;
    /// The folder in which the operating system writes the crash reports of the current user, as the system names it.
    fn diagnostic_reports_directory(&self) -> Result<std::path::PathBuf, String>;
    /// Installs the watch of the mask of the pressed mouse buttons that the operating system reports. At the
    /// installation it reports the current mask, and afterwards at every press or release of a mouse button delivered
    /// to any application it reports the mask of that attempt through changed on the main thread. The same mask is also
    /// reported again. Call it once on the main thread.
    fn watch_buttons(&self, changed: Box<dyn Fn(u64) + Send + Sync>) -> Result<(), String>;
    /// Starts to use the notification center of the operating system and passes its event JSON to receive on the main
    /// thread ({"type":"state",...} and {"type":"activated","identifier":...}). Call it on the main thread.
    fn start_notifications(&self, receive: Box<dyn Fn(String) + Send + Sync>)
    -> Result<(), String>;
    /// Posts or replaces the notification of identifier. Call it on the main thread.
    fn post_notification(&self, identifier: &str, title: &str, body: &str) -> Result<(), String>;
    /// Clears the notification of identifier. Call it on the main thread.
    fn remove_notification(&self, identifier: &str) -> Result<(), String>;
    /// Registers the program for scheme where the system starts a program for each address, and makes this process receive
    /// through opened the deep links of the application identifier that later starts deliver. address is the deep link of this
    /// start. Call it on the main thread before the configuration directory is opened (docs/spec/native-host.md#deep-links).
    fn receive_deep_links(
        &self,
        identifier: &str,
        scheme: &str,
        address: Option<&str>,
        opened: Box<dyn Fn(String)>,
    ) -> Result<DeepLinkStart, String>;
    /// Names the process to the operating system by the application identifier before a window opens: on Windows the
    /// identifier is the AppUserModelID of the process, under which its windows, its jump list and its toasts appear. Call it
    /// once on the main thread before the framework creates a window.
    fn set_application_identifier(&self, identifier: &str) -> Result<(), String>;
    /// Returns the list of titles of the Dock menu items. Call it on the main thread.
    fn dock_items(&self) -> Result<Value, String>;
    /// Returns the application menu. Each submenu is {title, items: [{title, key}]}. Call it on the main thread.
    fn menu_items(&self) -> Result<Value, String>;

    /// The main tag of the system preferred language. The table of the caller decides whether it is supported.
    fn preferred_language(&self) -> Result<String, String>;
    /// The version of the operating system: the product version of macOS, such as "26.6.2", and on Linux PRETTY_NAME of
    /// os-release, such as "Ubuntu 24.04.5 LTS" (docs/spec/debug.md).
    fn os_version(&self) -> Result<String, String>;
    /// Whether the application is the active application of the system (sp_application_active of the native library on macOS
    /// and Linux), which the virtual key window of the application does not change. Call it on the main thread.
    fn application_active(&self) -> Result<bool, String>;
    /// Runs the item with the title title in the submenu with the title menu. Call it on the main thread.
    fn menu_select(&self, window: Handle, menu: &str, title: &str) -> Result<(), String>;
    /// The main window handle of the application. It is 0 when there is none. Call it on the main thread.
    fn main_window(&self) -> Result<Handle, String>;
    /// Runs the Dock menu item with the title title. Call it on the main thread.
    fn dock_select(&self, title: &str) -> Result<(), String>;

    // Directory identification

    /// Returns the same value for paths that point to the same directory.
    fn directory_identity(&self, path: &Path, metadata: &Metadata) -> Result<String, String>;
    /// Names the form that directory_identity returns, for the error of a stored identity of another form.
    fn directory_identity_form(&self) -> &'static str;
    /// Returns whether identity has the form that directory_identity returns.
    fn is_valid_directory_identity(&self, identity: &str) -> bool;
    /// Creates a missing directory at path with permissions for the current user only. The permissions of an existing
    /// directory are not changed.
    fn create_private_directories(&self, path: &Path) -> Result<(), String>;
    /// Makes path, the sok of a configuration directory, start target, the sok of the application
    /// (docs/spec/sidecars.md#processes-of-a-surface): path becomes a symbolic link to target, replacing what path held. The
    /// link is made under a temporary name in the folder of path and renamed over path, so a reader finds the earlier entry or
    /// the new link and never no entry. Windows writes no link and leaves path as it is.
    fn link_sok(&self, path: &Path, target: &Path) -> Result<(), String>;
    /// Makes path a symbolic link to target, as a copied home keeps the links of its source (docs/spec/plugins.md#account-homes).
    fn symbolic_link(&self, target: &Path, path: &Path) -> Result<(), String>;
    /// Opens the file at path for appending. If it does not exist, it is created as a file that only the current user
    /// reads and writes. The permissions of an existing file are not changed.
    fn append_private_file(&self, path: &Path) -> Result<std::fs::File, String>;
    /// Creates a new file at path that only the current user reads and writes, and opens it for writing. It is an
    /// AlreadyExists error when path already exists.
    fn create_private_file(&self, path: &Path) -> std::io::Result<std::fs::File>;
    /// Opens the existing file at path for reading and writing. A missing file is a NotFound error, and its contents
    /// and permissions are not changed.
    fn open_private_file(&self, path: &Path) -> std::io::Result<std::fs::File>;
    /// Reports whether file is the file that path names now, which is the same device and inode.
    fn is_named_file(&self, file: &std::fs::File, path: &Path) -> Result<bool, String>;
    /// Takes an exclusive lock on file without waiting, which other opens of the file do not take until file closes; the
    /// content stays readable by other opens. It reports false when another open file holds the lock.
    fn try_lock_file(&self, file: &std::fs::File) -> std::io::Result<bool>;
    /// Replaces the content of the file at path with data. If it does not exist, it is created as a file that only the
    /// current user reads and writes. The permissions of an existing file are not changed.
    fn write_private_file(&self, path: &Path, data: &[u8]) -> Result<(), String>;
    /// The options that create a file for the current user only. The caller adds how it opens the file.
    fn private_file_options(&self) -> std::fs::OpenOptions;
    /// The permission bits of the file or directory at path, in the form of the Unix mode (`0o7777`); a symbolic link is
    /// followed. On Windows they are read from the access list (docs/spec/hosts.md#windows-state).
    fn file_mode(&self, path: &Path) -> Result<u32, String>;
    /// Sets the permission bits of the file or directory at path to mode, in the form of the Unix mode (`0o7777`). It
    /// changes an existing file or directory as well.
    fn set_file_mode(&self, path: &Path, mode: u32) -> Result<(), String>;
    #[cfg(feature = "diagnostics")]
    /// Creates a directory that only the current user can access, together with its parent directories.
    fn private_directory(&self, path: &Path) -> Result<(), String>;

    // Endpoint

    /// Opens the local endpoint address with the name name in directory. directory must be for the current user only.
    fn endpoint_listen(&self, directory: &Path, name: &str) -> Result<Box<dyn Listener>, String>;
    /// Connects to the persistent sidecar service socket.
    fn connect_service(&self, address: &str) -> Result<Box<dyn PersistentStream>, String>;
    /// Makes the service directory for the current user only.
    fn secure_service_directory(&self, path: &Path) -> Result<(), String>;
    /// Waits until the service process `pid` ends or `stop` stops, and answers whether it ended. A process that does not
    /// exist has ended. No time limit ends the wait. The wait uses the kernel notification of the end of a process, which
    /// also reports a process that stays as a zombie, so it does not poll (docs/spec/persistent-services.md#updates).
    fn wait_service_process_end(&self, pid: u32, stop: &StopSignal) -> Result<bool, String>;
    /// Reads the parent and the start time of `pid` from the process table, or None when the table does not list it. It
    /// describes the processes of every user (docs/spec/sidecars.md#process-identity).
    fn process_entry(&self, pid: u32) -> Result<Option<ProcessEntry>, String>;
    /// Makes command start in a new session. A persistent service belongs to the configuration directory and not to the
    /// application process, so it does not receive the signals of the process group of the application and of the
    /// terminal. Call it before command starts.
    fn new_session(&self, command: &mut std::process::Command) -> Result<(), String>;
    /// Writes the end of an ended process as `exit status <code>` or `signal <number>`. Both hosts write the end of a
    /// sidecar to the log with the same text (docs/spec/sidecars.md#declaration-and-startup).
    fn exit_status(&self, status: std::process::ExitStatus) -> Result<String, String>;
    /// Makes command start as the leader of a new process group, so the processes that it starts belong to that group
    /// unless they leave it (docs/spec/sidecars.md#declaration-and-startup). Call it before command starts, and call
    /// `join_process_group` right after the start.
    fn new_process_group(&self, command: &mut std::process::Command) -> Result<(), String>;
    /// Completes the group of the started child of `new_process_group`. On Windows the group is a job object, which the
    /// standard library cannot name at the start, so the process starts suspended and this assigns it to its job and resumes
    /// it; when that fails, it ends the process, which the caller still reaps. On Linux and macOS the start made the group,
    /// so it changes nothing.
    fn join_process_group(&self, child: &std::process::Child) -> Result<(), String>;
    /// Starts a declared program: the file at its path with its name as the first argument that it receives, its arguments,
    /// its working directory and its complete environment, in a new process group (as `new_process_group` and
    /// `join_process_group` make one), with its standard input on the null device and its output in two pipes.
    fn spawn_program(&self, program: ProgramStart<'_>) -> Result<StartedProgram, String>;
    /// The number of the signal that ended an ended process, or None when the process exited with a code. A system
    /// without signals ends no process by a signal, so it answers None for every process.
    fn exit_signal(&self, status: std::process::ExitStatus) -> Option<i32>;
    /// Sends the force-kill signal to the process group whose leader is `pid`. A group without a process has ended.
    fn end_process_group(&self, pid: u32) -> Result<(), String>;
    /// Sends the terminate signal to the process group whose leader is `pid`, the stop of a sidecar
    /// (docs/spec/sidecars.md#declaration-and-startup). A group without a process has ended.
    fn terminate_process_group(&self, pid: u32) -> Result<(), String>;
    /// Whether an ended process ended by the terminate signal.
    fn exited_by_termination(&self, status: std::process::ExitStatus) -> bool;
    /// Waits until the child process `pid` exits, without reaping it, so its owner still reaps it.
    fn wait_process_exit(&self, pid: u32) -> Result<(), String>;
    /// Makes the reads of an output pipe of a child process end with the function that it returns: a read then takes what
    /// the pipe holds at that moment and returns the end of the output, although another process keeps the pipe open.
    fn exit_output(&self, output: OutputPipe) -> Result<(Box<dyn Read + Send>, OutputEnd), String>;
}

/// An output pipe of a child process.
pub enum OutputPipe {
    Stdout(std::process::ChildStdout),
    Stderr(std::process::ChildStderr),
}

/// Ends the reads of an output pipe that `exit_output` made.
pub type OutputEnd = Box<dyn Fn() + Send + Sync>;

/// What `native_event_wake` returns.
pub type NativeEventWait = Box<dyn FnMut() -> Result<(), String> + Send>;

#[cfg(all(test, feature = "diagnostics"))]
#[path = "platform_test.rs"]
mod platform_test;
