//! The external image display region of a surface page. It is related to the "image envelope" of docs/spec/sidecars.md.
//!
//! A surface page requests that an image be displayed in a native region. The host creates an image region inside the
//! surface webview, places it with the insets that the page reported, and shows the image that the sidecar sent in the
//! region. The image region is a subview of the surface webview, so it moves and hides together with the surface. It is
//! closed when the surface is removed or the surface page is loaded again.
//!
//! Commands run outside the main thread and native work runs on the main thread. A cleanup that started on the main
//! thread is not awaited.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::framework::{Manager, Webview};
use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::application_log::{log_error, log_failure};
use crate::exposure::{self, on_main};
use crate::message_body::{Members, MessageBody};
use crate::platform::{self, Handle};
use crate::sidecars::WindowSidecars;
use crate::surfaces::{require_region, surface_handle};
use crate::windows::{emit_window, window_data};

fn image_event_payload(surface: &str, name: &str, event: serde_json::Value) -> serde_json::Value {
    serde_json::json!({ "surface": surface, "name": name, "event": event })
}

/// An image region call of a surface page.
#[derive(Clone, Debug, Deserialize)]
pub struct Request {
    pub surface: String,
    pub name: String,
    pub sidecar: Option<String>,
}

/// A pair of a surface and an image name.
pub type Key = (String, String);

/// The image owner that a page reload must detach from its supplier before reconnecting the surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetachTarget {
    pub surface: String,
    pub name: String,
    pub sidecar: String,
    pub generation: u64,
}

/// A detach that a page start sent and whose acknowledgement has not ended it.
#[derive(Clone, Debug)]
struct PendingDetach {
    generation: u64,
    request: String,
}

/// The sidecar owner that registered the image region.
pub struct Owner {
    pub sidecar_owner: String,
}

/// Checks that the calling surface caller is request.surface and that the image name is valid, and returns the key.
pub fn check(caller: Option<&str>, request: &Request) -> Result<Key, String> {
    if caller != Some(request.surface.as_str()) {
        return Err(format!("this image is not surface {:?}", request.surface));
    }
    let mut chars = request.name.chars();
    let valid = matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit())
        && request.name.len() <= 64
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !valid {
        return Err(format!("invalid image name {:?}", request.name));
    }
    Ok((request.surface.clone(), request.name.clone()))
}

/// The image regions of a window.
#[derive(Clone, Default)]
pub struct Images {
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Shared {
    inner: Mutex<Inner>,
    changed: Condvar,
}

#[derive(Default)]
struct Inner {
    handles: HashMap<Key, Handle>,
    owners: HashMap<Key, String>,
    sidecars: HashMap<Key, String>, // sidecar name of each image
    /// The images whose regions present in the lease mode, which answers leased and released instead of consumed.
    leases: HashSet<Key>,
    states: HashMap<Key, RasterState>,
    generations: HashMap<String, u64>,
    surface_visibility: HashMap<String, bool>,
    /// Whether the window is occluded or minimized; the host reads it from AppKit before it attaches a region and at each
    /// change (docs/spec/native-surfaces.md#image-regions).
    off_screen: bool,
    /// Whether the regions of the window draw while it is not on screen. Only the diagnostic method
    /// diagnostics.window.draw-covered sets it (images_draw_covered.rs); a build without the diagnostics feature has no such
    /// state.
    #[cfg(feature = "diagnostics")]
    draw_covered: bool,
    /// The last (generation, raster) that a detached image region used. A region attached again in the same generation
    /// counts from the next raster, because the sidecar treats a configuration whose (generation, raster) did not grow
    /// as an old configuration and ignores it. It is cleared when the generation of the surface changes.
    detached_rasters: HashMap<Key, (u64, u64)>,
    /// The pending detach of each image, by (sidecar, surface, image name); a window keeps at most one for an image
    /// (docs/spec/sidecars.md).
    pending_detachments: HashMap<(String, String, String), PendingDetach>,
    /// The failures of the ended detaches of each surface that still has a pending detach, by image name.
    detach_failures: HashMap<String, std::collections::BTreeMap<String, String>>,
    /// The image-detach-ended events that wait for the page to report ready.
    ended_detachments: Vec<serde_json::Value>,
    /// Whether the page is ready to receive image-detach-ended events.
    detach_page_ready: bool,
    /// The ends of the layout transactions of the window, and the ends of the connections of the sidecars of its regions with the
    /// name of the last one, so a raster wait ends with the event that ends it (docs/spec/native-surfaces.md#layout-transaction).
    wait_ends: u64,
    ended_sidecars: u64,
    ended_sidecar: String,
}

/// The end of a raster wait by the end of the layout transaction that it belongs to.
pub(crate) const LAYOUT_WAIT_ENDED: &str = "the layout transaction of the window ended";

/// Ends the unanswered screen request of a region and returns an error when the region has no unanswered request with that identifier.
/// An accepted answer makes the rows of the request the baseline of the next screen request of the same generation and raster.
fn answer_screen_locked(
    inner: &mut Inner,
    key: &Key,
    request: &ScreenRequest,
    accepted: bool,
) -> Result<(), String> {
    let answered = inner.states.get_mut(key).filter(|state| {
        state
            .screen_request
            .as_ref()
            .is_some_and(|pending| pending.request == request.request)
    });
    match answered {
        Some(state) => {
            state.screen_request = None;
            if accepted {
                state.screen_baseline = Some((request.generation, request.raster));
            }
            Ok(())
        }
        None => Err(format!(
            "image {:?} of surface {:?} has no unanswered screen request {:?}",
            key.1, key.0, request.request
        )),
    }
}

impl RasterState {
    /// Ends the unanswered screen request of a region without an answer and drops its accepted screen, because no message can answer
    /// the request any more: the generation or the raster of the region changed, or the connection of its supplier ended. The next
    /// request of the region is then full (docs/spec/native-surfaces.md#copy-path-frames).
    fn end_screen(&mut self) {
        self.screen_request = None;
        self.screen_baseline = None;
    }
}

impl Inner {
    /// Records and returns the screen request of a drawing region that has no unanswered request, or None when the region gets none.
    fn new_screen_request(&mut self, key: &Key, cids: Vec<String>) -> Option<ScreenRequest> {
        let sidecar = self.sidecars.get(key)?.clone();
        // default: the address of a region that is not registered is 0, the same as a region that is not attached.
        if self.handles.get(key).copied().unwrap_or_default() == 0 {
            return None;
        }
        let drawing = self.drawing(key, self.states.get(key)?);
        let state = self.states.get_mut(key)?;
        if !drawing || state.screen_request.is_some() {
            return None;
        }
        let request = ScreenRequest {
            request: format!("screen-{}", random_text()),
            name: key.1.clone(),
            generation: state.generation,
            raster: state.raster,
            full: state.screen_baseline != Some((state.generation, state.raster)),
            cids,
            key: key.clone(),
            sidecar,
        };
        state.screen_request = Some(request.clone());
        Some(request)
    }
}

impl Inner {
    /// Whether a region is drawing: it is attached and visible, its outer surface is visible and the window is neither
    /// occluded nor minimized.
    fn drawing(&self, key: &Key, state: &RasterState) -> bool {
        self.shown(key, state) && (!self.off_screen || self.draws_covered())
    }

    /// Reports whether a wait requires a raster of the region: it is drawing, has a raster, and its supplier did not end since
    /// the region last presented a frame.
    fn awaited(&self, key: &Key, state: &RasterState) -> bool {
        self.drawing(key, state) && state.raster != 0 && !state.supplier_ended
    }

    /// Reports whether a region and its outer surface are shown, whatever the state of the window.
    fn shown(&self, key: &Key, state: &RasterState) -> bool {
        // default: the address of a region that is not registered is 0, the same as a region that is not attached.
        let attached = self.handles.get(key).copied().unwrap_or_default() != 0;
        // default: a surface that did not report hiding is visible (it is written to surface_visibility only when it is
        // hidden).
        let outer = self.surface_visibility.get(&key.0).copied().unwrap_or(true);
        attached && state.visible && outer
    }

    /// Clears the raster record of the regions detached from a surface. When the generation of the surface changes, the
    /// new generation is larger than the previous configuration, so the record is not needed.
    fn forget_detached_rasters(&mut self, surface: &str) {
        self.detached_rasters.retain(|key, _| key.0 != surface);
    }

    /// Clears the name of a region and keeps the raster from which to continue counting when it is attached again in
    /// the same generation.
    fn detach(&mut self, key: &Key) -> Option<Handle> {
        let handle = self.handles.remove(key)?;
        self.owners.remove(key);
        self.sidecars.remove(key);
        self.leases.remove(key);
        if let Some(state) = self.states.remove(key) {
            self.detached_rasters
                .insert(key.clone(), (state.generation, state.raster));
        }
        Some(handle)
    }

    fn begin_generation(&mut self, surface: &str) -> u64 {
        let generation = next_image_generation();
        self.generations.insert(surface.to_string(), generation);
        self.forget_detached_rasters(surface);
        for (key, state) in &mut self.states {
            if key.0 == surface {
                state.generation = generation;
                state.configured = false;
                // The drawing state names the generation, so the new generation is sent again.
                state.drawing_sent = None;
                state.presentation_error = None;
                // A new document of the surface opens its supplier sessions again, so its rasters are required again.
                state.supplier_ended = false;
                state.last_sequence = 0;
                state.presented_raster = 0;
                state.presented_sequence = 0;
                state.end_screen();
            }
        }
        generation
    }
}

#[derive(Clone, Debug, Default)]
struct RasterState {
    generation: u64,
    raster: u64,
    width: u32,
    height: u32,
    scale: f64,
    last_sequence: i32,
    configured: bool,
    visible: bool,
    presented_raster: u64,
    presented_sequence: i32,
    /// The frames of the region that the host marked presented since the region was attached. A raster or a generation
    /// change does not reset it, because it counts the frames of the region (host.window presentedFrames).
    presented_frames: u64,
    presentation_error: Option<String>,
    /// True from the end of the supplier connection of the region until the host presents a frame of the region again. The next
    /// connection may hold no session for the region and then sends no raster, so no wait requires a raster of the region
    /// meanwhile (docs/spec/native-surfaces.md#image-regions).
    supplier_ended: bool,
    /// The drawing state and the hiding last sent to the supplier (mark_drawing_sent), or None before one was sent.
    drawing_sent: Option<(bool, bool)>,
    /// The screen request that the region has not had answered, or None when none is unanswered.
    screen_request: Option<ScreenRequest>,
    /// The generation and the raster of the screen that the host accepted last: the baseline of the rows of the next request.
    screen_baseline: Option<(u64, u64)>,
    /// Whether a frame request asked the native region for the display frame that it reports, whether a read request waits for it,
    /// and the ticks of the region (docs/spec/native-surfaces.md#copy-path-frames).
    frame_wanted: bool,
    frame_read: bool,
    frame_sequence: u64,
}

/// The raster, its size and the sequence number to which a frame that a supplier sent belongs.
/// The identity of the frame that an image region presents: the generation, the raster and the sequence of the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresentedFrame {
    pub generation: u64,
    pub raster: u64,
    pub sequence: i32,
}

#[derive(Clone, Copy, Debug)]
struct FrameIdentity {
    generation: u64,
    raster: u64,
    width: u32,
    height: u32,
    scale: f64,
    sequence: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Configure {
    pub name: String,
    pub generation: u64,
    pub raster: u64,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    #[serde(skip)]
    pub sidecar: String,
}

/// The request for the current screen of a drawing region (docs/spec/native-surfaces.md#copy-path-frames). Full is true when
/// the host holds no accepted screen of the same generation and raster, so the supplier sends every row.
#[derive(Clone, Debug, Serialize)]
pub struct ScreenRequest {
    pub request: String,
    pub name: String,
    pub generation: u64,
    pub raster: u64,
    pub full: bool,
    /// The correlation identifiers of the inputs that the request continues, present when the request was sent for an input.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cids: Vec<String>,
    #[serde(skip)]
    pub key: Key,
    #[serde(skip)]
    pub sidecar: String,
}

/// The answer to the frame request of a drawing region at a display frame of its window (docs/spec/native-surfaces.md#copy-path-frames).
/// The sequence counts the ticks of the region from 1 for each attachment, and the refresh rate is that of the screen that showed the
/// window at that display frame.
#[derive(Clone, Debug, Serialize)]
pub struct Tick {
    pub name: String,
    pub generation: u64,
    pub sequence: u64,
    #[serde(rename = "refreshRate")]
    pub refresh_rate: u32,
    #[serde(skip)]
    pub key: Key,
    #[serde(skip)]
    pub sidecar: String,
}

/// The answer of the display frame of a frame request: the tick, or no_screen for a read request of a window on no screen, which has
/// no display frame (docs/spec/native-surfaces.md#copy-path-frames). The tick names the region and its supplier in both cases.
#[derive(Clone, Debug)]
pub struct Frame {
    pub tick: Tick,
    pub no_screen: bool,
}

impl Frame {
    /// Returns the image message of the answer to the supplier; window is the window identifier of the endpoint, which the refusal
    /// noScreen names.
    pub fn body(&self, window: &str) -> serde_json::Value {
        if self.no_screen {
            return serde_json::json!({ "image": { "want": {
                "error": "noScreen", "name": self.tick.name, "generation": self.tick.generation,
                "purpose": FramePurpose::Read.name(), "window": window,
            } } });
        }
        serde_json::json!({ "image": { "tick": &self.tick } })
    }
}

/// The purpose of a frame request: a draw of the region, or a read that counts display frames
/// (docs/spec/native-surfaces.md#copy-path-frames).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FramePurpose {
    Draw,
    Read,
}

impl FramePurpose {
    /// Returns the wire name of the purpose.
    pub fn name(self) -> &'static str {
        match self {
            FramePurpose::Draw => "draw",
            FramePurpose::Read => "read",
        }
    }
}

/// The age of a user input at which its screen request is sent at once (docs/spec/native-surfaces.md#copy-path-frames).
const INPUT_DRAW_WINDOW: Duration = Duration::from_millis(200);

/// The base32 alphabet of RFC 4648, the characters of random_text.
const RANDOM_TEXT_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// Returns 26 characters of the base32 alphabet drawn from the random source of the system, at least 128 random bits, so a request
/// identifier stays unique across restarts as the request identifiers of the Go host (crypto/rand Text) do
/// (docs/spec/native-surfaces.md#copy-path-frames). Go ends the process when the random source fails, and so does this host.
pub(crate) fn random_text() -> String {
    let mut bytes = [0u8; 26];
    getrandom::fill(&mut bytes).expect("the random source of the system gives no bytes");
    bytes
        .iter()
        .map(|byte| char::from(RANDOM_TEXT_ALPHABET[usize::from(byte % 32)]))
        .collect()
}

/// The drawing state of an image region to send to its supplier (docs/spec/native-surfaces.md#image-regions).
#[derive(Clone, Debug, Serialize)]
pub struct Drawing {
    pub name: String,
    pub generation: u64,
    pub drawing: bool,
    /// The outer surface of the region is hidden: the region receives no configuration until it is shown.
    pub hidden: bool,
    /// The configuration that this region waited for while it was not drawing.
    #[serde(skip)]
    pub configure: Option<Configure>,
    #[serde(skip)]
    pub key: Key,
    #[serde(skip)]
    pub sidecar: String,
}

impl Images {
    /// Answers the frame request of sender for a region (docs/spec/native-surfaces.md#copy-path-frames). It returns the refusal reason,
    /// notAttached when sender does not own the attached region and stale when generation is not the current one, or Ok with whether
    /// the caller asks the native region for one display frame: the region waits for no display frame yet, and it is drawing or the
    /// request is a read. A request while one waits and a draw request for a region that is not drawing ask nothing.
    pub fn want_frame(
        &self,
        key: &Key,
        sender: &str,
        generation: u64,
        purpose: FramePurpose,
    ) -> Result<bool, &'static str> {
        let mut guard = self.lock();
        let inner = &mut *guard;
        // default: the address of a region that is not registered is 0, the same as a region that is not attached.
        let attached = inner.handles.get(key).copied().unwrap_or_default() != 0;
        let sender_matches = inner.sidecars.get(key).is_some_and(|owner| owner == sender);
        let Some(state) = inner.states.get(key) else {
            return Err("notAttached");
        };
        if !attached || !sender_matches {
            return Err("notAttached");
        }
        if generation != state.generation {
            return Err("stale");
        }
        let read = purpose == FramePurpose::Read;
        if !read && !inner.drawing(key, state) {
            return Ok(false);
        }
        let Some(state) = inner.states.get_mut(key) else {
            return Err("notAttached");
        };
        state.frame_read |= read;
        if state.frame_wanted {
            return Ok(false);
        }
        state.frame_wanted = true;
        Ok(true)
    }

    /// Ends the frame requests of a region at the display frame that the native region reported, and returns the answer: the tick of
    /// the region when it is drawing or a read request waited, or the refusal noScreen of a waiting read request when refresh_rate is
    /// None. refresh_rate is the refresh rate that the native region read, or None for a window on no screen, which has no display
    /// frame and sends no tick.
    pub fn frame_tick(&self, key: &Key, refresh_rate: Option<u32>) -> Option<Frame> {
        let mut guard = self.lock();
        let inner = &mut *guard;
        let state = inner.states.get_mut(key)?;
        let read = state.frame_read;
        state.frame_wanted = false;
        state.frame_read = false;
        let sidecar = inner.sidecars.get(key)?.clone();
        let state = inner.states.get(key)?;
        if !read && (refresh_rate.is_none() || !inner.drawing(key, state)) {
            return None;
        }
        let state = inner.states.get_mut(key)?;
        let mut tick = Tick {
            name: key.1.clone(),
            generation: state.generation,
            sequence: 0,
            refresh_rate: 0,
            key: key.clone(),
            sidecar,
        };
        let Some(refresh_rate) = refresh_rate else {
            return Some(Frame {
                tick,
                no_screen: true,
            });
        };
        state.frame_sequence += 1;
        tick.sequence = state.frame_sequence;
        tick.refresh_rate = refresh_rate;
        Some(Frame {
            tick,
            no_screen: false,
        })
    }

    /// Returns a screen request for each drawing region that has no unanswered request, sorted by surface and name, and
    /// records each returned request as unanswered. A region with an unanswered request gets no other request.
    pub fn screen_requests(&self) -> Vec<ScreenRequest> {
        let mut guard = self.lock();
        let inner = &mut *guard;
        let keys: Vec<Key> = inner.states.keys().cloned().collect();
        let mut requests: Vec<ScreenRequest> = keys
            .iter()
            .filter_map(|key| inner.new_screen_request(key, Vec::new()))
            .collect();
        requests.sort_by(|a, b| a.key.cmp(&b.key));
        requests
    }

    /// Returns the screen request that a user input sends at once to a drawing region: the input is at most 200 ms old at `now` and
    /// the region has no unanswered request. `cids` are the correlation identifiers of the input. It returns None when the input sends
    /// no request, and the next tick sends the request of the region. An input at a time after `now` is not within the window.
    pub fn input_screen_request(
        &self,
        key: &Key,
        cids: Vec<String>,
        input_at: Instant,
        now: Instant,
    ) -> Option<ScreenRequest> {
        let age = now.checked_duration_since(input_at)?;
        if age > INPUT_DRAW_WINDOW {
            return None;
        }
        let mut guard = self.lock();
        guard.new_screen_request(key, cids)
    }

    /// Ends the unanswered screen request of a region. An accepted answer makes the rows of the request the baseline of the
    /// next screen request of the same generation and raster. It returns an error when the region has no unanswered request
    /// with that identifier.
    pub fn answer_screen(
        &self,
        key: &Key,
        request: &ScreenRequest,
        accepted: bool,
    ) -> Result<(), String> {
        let mut guard = self.lock();
        answer_screen_locked(&mut guard, key, request, accepted)
    }

    /// Answers the screen message of sender for a drawing region. It accepts the message when sender owns the region, its generation
    /// and raster are current, and its request is the unanswered request of the region, and it returns Ok. Otherwise it returns the
    /// refusal reason: notAttached when sender does not own the region, and stale when the generation, the raster or the request is out
    /// of date. A refused message leaves the unanswered request unanswered.
    pub fn receive_screen(
        &self,
        key: &Key,
        sender: &str,
        answer: &ScreenRequest,
    ) -> Result<(), &'static str> {
        let mut guard = self.lock();
        // default: the address of a region that is not registered is 0, the same as a region that is not attached.
        let attached = guard.handles.get(key).copied().unwrap_or_default() != 0;
        let sender_matches = guard.sidecars.get(key).is_some_and(|owner| owner == sender);
        let Some(state) = guard.states.get(key) else {
            return Err("notAttached");
        };
        if !attached || !sender_matches {
            return Err("notAttached");
        }
        let unanswered = state
            .screen_request
            .as_ref()
            .is_some_and(|pending| pending.request == answer.request);
        if answer.generation != state.generation || answer.raster != state.raster || !unanswered {
            return Err("stale");
        }
        answer_screen_locked(&mut guard, key, answer, true).map_err(|_| "stale")
    }

    /// Records whether the window is neither occluded nor minimized.
    pub fn set_on_screen(&self, on_screen: bool) {
        let mut inner = self.lock();
        if inner.off_screen == on_screen {
            inner.off_screen = !on_screen;
            self.changed();
        }
    }

    /// Returns the drawing state of each attached region whose state was not sent yet or changed since it was sent,
    /// sorted by surface and name. It does not record a state as sent: the caller records each state whose send succeeded
    /// with `mark_drawing_sent`, so a state whose send failed is returned again by the next call.
    pub fn drawing_changes(&self) -> Vec<Drawing> {
        let mut guard = self.lock();
        let inner = &mut *guard;
        let mut changes = Vec::new();
        let keys: Vec<Key> = inner.states.keys().cloned().collect();
        for key in keys {
            let Some(sidecar) = inner.sidecars.get(&key).cloned() else {
                continue;
            };
            // default: the address of a region that is not registered is 0, the same as a region that is not attached.
            if inner.handles.get(&key).copied().unwrap_or_default() == 0 {
                continue;
            }
            let drawing = inner.drawing(&key, &inner.states[&key]);
            // A surface that reported no hiding is not hidden: it may not be placed yet, and its placement configures
            // the region.
            let hidden = inner.surface_visibility.get(&key.0) == Some(&false);
            let state = inner
                .states
                .get_mut(&key)
                .expect("the key was read from the states");
            if state.drawing_sent == Some((drawing, hidden)) {
                continue;
            }
            // A raster that changed while the region was hidden has no configuration yet, and no later step sends it
            // when the region is shown without a new layout.
            let configure = (drawing && !state.configured && state.width > 0).then(|| {
                state.configured = true;
                state.presentation_error = None;
                Configure {
                    name: key.1.clone(),
                    generation: state.generation,
                    raster: state.raster,
                    width: state.width,
                    height: state.height,
                    scale: state.scale,
                    sidecar: sidecar.clone(),
                }
            });
            changes.push(Drawing {
                name: key.1.clone(),
                generation: state.generation,
                drawing,
                hidden,
                configure,
                key,
                sidecar,
            });
        }
        changes.sort_by(|a, b| a.key.cmp(&b.key));
        changes
    }
}

#[cfg(feature = "diagnostics")]
impl Images {
    /// Returns the number of image regions, including the regions that are being created.
    pub fn count(&self) -> usize {
        self.lock().handles.len()
    }
}

impl Images {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.shared
            .inner
            .lock()
            // default: a thread that stopped while holding the lock also changed the state only by one insert, remove
            // or read, so the state is consistent, and that stop was already reported as a panic report.
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn changed(&self) {
        self.shared.changed.notify_all();
    }

    /// Creates a generation that distinguishes frames from the previous frames when a new surface document starts.
    pub fn begin_generation(&self, surface: &str) -> u64 {
        let mut inner = self.lock();
        let generation = inner.begin_generation(surface);
        drop(inner);
        self.changed();
        generation
    }

    /// Captures the supplier owner of each image of surface that has no pending detach before advancing the page
    /// generation. A pending detach covers its image, because no newer generation of it can have been attached.
    pub(crate) fn begin_reload(&self, surface: &str) -> Vec<DetachTarget> {
        let mut inner = self.lock();
        let mut targets: Vec<_> = inner
            .states
            .iter()
            .filter(|(key, _)| key.0 == surface)
            .filter_map(|(key, state)| {
                let sidecar = inner.sidecars.get(key)?.clone();
                let pending = (sidecar.clone(), key.0.clone(), key.1.clone());
                (!inner.pending_detachments.contains_key(&pending)).then(|| DetachTarget {
                    surface: key.0.clone(),
                    name: key.1.clone(),
                    sidecar,
                    generation: state.generation,
                })
            })
            .collect();
        targets.sort_by(|left, right| left.name.cmp(&right.name));
        inner.begin_generation(surface);
        drop(inner);
        self.changed();
        targets
    }

    /// Records the sent detach request of target.
    pub(crate) fn add_pending_detach(&self, target: &DetachTarget, request: &str) {
        self.lock().pending_detachments.insert(
            (
                target.sidecar.clone(),
                target.surface.clone(),
                target.name.clone(),
            ),
            PendingDetach {
                generation: target.generation,
                request: request.to_string(),
            },
        );
    }

    /// Ends the pending detach of target when request is still its request. failure is the text of a rejection or of the
    /// supplier end, and session states that the surface session ended with its tab. When the last pending detach of the
    /// surface ends, the image-detach-ended event `{surface, error}` is built; error carries the failures of every
    /// detach of the surface joined in byte-wise image-name order, or null. The event is returned when the page is ready
    /// for it and kept until the page reports ready otherwise; a session end builds none (docs/spec/sidecars.md).
    pub(crate) fn end_pending_detach(
        &self,
        target: &DetachTarget,
        request: &str,
        failure: Option<String>,
        session: bool,
    ) -> Option<serde_json::Value> {
        let mut inner = self.lock();
        let key = (
            target.sidecar.clone(),
            target.surface.clone(),
            target.name.clone(),
        );
        if inner.pending_detachments.get(&key)?.request != request {
            return None;
        }
        inner.pending_detachments.remove(&key);
        if let Some(failure) = failure {
            inner
                .detach_failures
                .entry(target.surface.clone())
                .or_default()
                .insert(target.name.clone(), failure);
        }
        if inner
            .pending_detachments
            .keys()
            .any(|(_, surface, _)| surface == &target.surface)
        {
            return None;
        }
        let failures = inner.detach_failures.remove(&target.surface);
        if session {
            return None;
        }
        // The page shows the failures through its error display, which writes the one record of each.
        let error = failures.map(|failures| failures.into_values().collect::<Vec<_>>().join("; "));
        let event = serde_json::json!({ "surface": target.surface, "error": error });
        if inner.detach_page_ready {
            return Some(event);
        }
        inner.ended_detachments.push(event);
        None
    }

    /// The surfaces that have a pending detach, in order, for the start document.
    pub(crate) fn pending_detach_surfaces(&self) -> Vec<String> {
        let mut surfaces: Vec<_> = self
            .lock()
            .pending_detachments
            .keys()
            .map(|(_, surface, _)| surface.clone())
            .collect();
        surfaces.sort();
        surfaces.dedup();
        surfaces
    }

    /// Refuses an image attach or a page send of a surface that has a pending detach.
    pub fn pending_detach_error(&self, surface: &str) -> Result<(), String> {
        let inner = self.lock();
        let pending = inner
            .pending_detachments
            .iter()
            .filter(|((_, target_surface, _), _)| target_surface == surface)
            .min_by(|left, right| left.0.cmp(right.0));
        match pending {
            Some(((sidecar, surface, name), detach)) => Err(format!(
                "image detach sidecar {sidecar} surface {surface} image {name} generation {} request {} is pending",
                detach.generation, detach.request
            )),
            None => Ok(()),
        }
    }

    /// Marks the page as not ready for image-detach-ended events, clears the events kept for the previous page, whose
    /// start document the new page does not read, and returns the failure texts of the cleared events, which no page
    /// shows.
    pub(crate) fn detach_page_starting(&self) -> Vec<String> {
        let mut inner = self.lock();
        inner.detach_page_ready = false;
        std::mem::take(&mut inner.ended_detachments)
            .into_iter()
            .filter_map(|event| event["error"].as_str().map(str::to_string))
            .collect()
    }

    /// Marks the page as ready and returns the image-detach-ended events that occurred while it was starting.
    pub(crate) fn detach_page_ready(&self) -> Vec<serde_json::Value> {
        let mut inner = self.lock();
        inner.detach_page_ready = true;
        std::mem::take(&mut inner.ended_detachments)
    }

    /// Ends the current generation of a removed surface. The number is not reused.
    pub fn end_generation(&self, surface: &str) {
        let mut inner = self.lock();
        inner.generations.remove(surface);
        inner.forget_detached_rasters(surface);
        if inner.states.keys().any(|key| key.0 == surface) {
            inner.surface_visibility.insert(surface.to_string(), false);
        } else {
            inner.surface_visibility.remove(surface);
        }
        self.changed();
    }

    /// Records the visibility state of the outer SurfaceHost. The drawing states that the visibility changes are sent by the
    /// layout that calls it (composition.rs refresh_image_rasters).
    pub fn set_surface_visible(&self, surface: &str, visible: bool) {
        let mut inner = self.lock();
        if inner.surface_visibility.get(surface).copied() == Some(visible) {
            return;
        }
        inner
            .surface_visibility
            .insert(surface.to_string(), visible);
        if visible {
            for (key, state) in inner.states.iter_mut() {
                if key.0 == surface {
                    // Hiding the surface releases the native pixels. When the surface returns, the same raster must be
                    // configured again. The revision is increased so that a frame of a hidden generation is not
                    // accepted after the surface is shown.
                    state.raster += 1;
                    state.configured = false;
                    state.last_sequence = 0;
                    state.presented_sequence = 0;
                    state.presentation_error = None;
                    state.end_screen();
                }
            }
        }
        self.changed();
    }

    /// Takes a name. It returns an error when there is no sidecar or it is an empty string.
    pub fn reserve(&self, key: &Key, owner: &str, sidecar: &str) -> Result<(), String> {
        if sidecar.is_empty() {
            return Err(format!("image {:?}: reserve requires a sidecar", key.1));
        }
        let mut inner = self.lock();
        if inner.handles.contains_key(key) {
            return Err(format!("image {:?} is already attached", key.1));
        }
        inner.handles.insert(key.clone(), 0);
        inner.owners.insert(key.clone(), owner.to_string());
        inner.sidecars.insert(key.clone(), sidecar.to_string());
        let generation = match inner.generations.get(&key.0).copied() {
            Some(generation) => generation,
            None => {
                let generation = next_image_generation();
                inner.generations.insert(key.0.clone(), generation);
                generation
            }
        };
        let raster = match inner.detached_rasters.remove(key) {
            Some((detached_generation, raster)) if detached_generation == generation => raster,
            _ => 0,
        };
        inner.states.insert(
            key.clone(),
            RasterState {
                generation,
                raster,
                ..RasterState::default()
            },
        );
        self.changed();
        Ok(())
    }

    /// Records that the region of the taken name presents in the lease mode.
    pub fn lease(&self, key: &Key) {
        self.lock().leases.insert(key.clone());
    }

    /// Whether the region of key presents in the lease mode.
    pub fn leased(&self, key: &Key) -> bool {
        self.lock().leases.contains(key)
    }

    /// Writes the address of the created image region to the taken name.
    pub fn set(&self, key: &Key, handle: Handle) -> bool {
        match self.lock().handles.get_mut(key) {
            Some(slot) => {
                *slot = handle;
                true
            }
            None => false,
        }
    }

    /// Returns the address of a created image region.
    pub fn get(&self, key: &Key) -> Result<Handle, String> {
        match self.lock().handles.get(key) {
            Some(&handle) if handle != 0 => Ok(handle),
            _ => Err(format!("image {:?} is not attached", key.1)),
        }
    }

    /// Returns the sidecar owner that registered the image region.
    pub fn get_owner(&self, key: &Key) -> Result<String, String> {
        let inner = self.lock();
        // default: a region that is not registered has no address, and address 0 is a region that is being created and
        // not attached.
        if inner.handles.get(key).map(|&h| h != 0).unwrap_or(false) {
            inner
                .owners
                .get(key)
                .cloned()
                .ok_or_else(|| format!("image {:?} has no recorded owner", key.1))
        } else {
            Err(format!("image {:?} is not attached", key.1))
        }
    }

    /// Returns the name of the sidecar that registered the image region.
    pub fn get_sidecar(&self, key: &Key) -> Result<String, String> {
        let inner = self.lock();
        // default: a region that is not registered has no address, and address 0 is a region that is being created and
        // not attached.
        if inner.handles.get(key).map(|&h| h != 0).unwrap_or(false) {
            inner
                .sidecars
                .get(key)
                .cloned()
                .ok_or_else(|| format!("image {:?} has no recorded sidecar", key.1))
        } else {
            Err(format!("image {:?} is not attached", key.1))
        }
    }

    /// Removes a name and returns the address of its image region.
    pub fn remove(&self, key: &Key) -> Result<Handle, String> {
        let mut inner = self.lock();
        match inner.detach(key) {
            Some(handle) => {
                self.changed();
                Ok(handle)
            }
            None => Err(format!("image {:?} is not attached", key.1)),
        }
    }

    /// Removes every name of a surface and returns the addresses of the created image regions.
    pub fn remove_surface(&self, surface: &str) -> Vec<Handle> {
        let mut removed = Vec::new();
        let mut inner = self.lock();
        let keys: Vec<_> = inner
            .handles
            .keys()
            .filter(|k| k.0 == surface)
            .cloned()
            .collect();
        for key in keys {
            if let Some(handle) = inner.detach(&key)
                && handle != 0
            {
                removed.push(handle);
            }
        }
        // The cleanup of document regions does not change the visibility state of the outer SurfaceHost. end_generation
        // removes that state when the surface itself closes.
        self.changed();
        removed
    }

    /// The key of each address of a created image region.
    pub fn names(&self) -> HashMap<Handle, Key> {
        let inner = self.lock();
        inner
            .handles
            .iter()
            .filter(|&(_, &handle)| handle != 0)
            .map(|(key, &handle)| (handle, key.clone()))
            .collect()
    }

    /// The addresses of created image regions.
    pub fn all(&self) -> Vec<Handle> {
        self.lock()
            .handles
            .values()
            .copied()
            .filter(|&handle| handle != 0)
            .collect()
    }

    /// Returns the handles of images whose region itself and outer surface are both shown.
    pub fn visible(&self) -> Vec<(Key, Handle)> {
        self.visible_where(|_, _| true)
    }

    /// The visible regions that the sidecar draws. They are used to send the configure of the sidecar again when the
    /// connection of a persistent sidecar is established again (V5-106).
    pub fn visible_for_sidecar(&self, sidecar: &str) -> Vec<(Key, Handle)> {
        self.visible_where(|inner, key| {
            inner.sidecars.get(key).map(String::as_str) == Some(sidecar)
        })
    }

    fn visible_where(&self, belongs: impl Fn(&Inner, &Key) -> bool) -> Vec<(Key, Handle)> {
        let inner = self.lock();
        inner
            .states
            .iter()
            .filter_map(|(key, state)| {
                if !belongs(&inner, key) || !inner.shown(key, state) {
                    return None;
                }
                Some((key.clone(), inner.handles[key]))
            })
            .collect()
    }

    /// Marks that the connection of the sidecar was lost (V5-106). The connection that received configure died, so the
    /// configure state dies with it: even for the same size, configure must be sent again so that the service of the
    /// new connection creates the image state. The record of the presentation order is also cleared, because the frames
    /// of the new connection count the sequence number from the start.
    pub fn invalidate_sidecar(&self, sidecar: &str) -> usize {
        let mut inner = self.lock();
        let mut invalidated = 0;
        let keys: Vec<Key> = inner
            .sidecars
            .iter()
            .filter(|(_, owner)| owner.as_str() == sidecar)
            .map(|(key, _)| key.clone())
            .collect();
        for key in keys {
            // default: a region without a state has nothing to invalidate.
            let waited = inner
                .states
                .get(&key)
                .is_some_and(|state| state.raster != 0 && inner.drawing(&key, state));
            let Some(state) = inner.states.get_mut(&key) else {
                continue;
            };
            state.configured = false;
            state.last_sequence = 0;
            state.presented_sequence = 0;
            // The raster of a lost connection that a wait waits for never presents, so that wait ends here with the
            // supplier that ended; the configure of the new connection clears it.
            state.presentation_error = waited.then(|| {
                format!(
                    "the supplier {sidecar} of the image region {}/{} ended",
                    key.0, key.1
                )
            });
            // The service of the new connection has no drawing state and no screen of the region either.
            state.drawing_sent = None;
            state.supplier_ended = true;
            state.end_screen();
            invalidated += 1;
        }
        if invalidated > 0 {
            // No raster of the ended connection comes, so the end ends the raster wait of its regions.
            inner.ended_sidecars += 1;
            inner.ended_sidecar = sidecar.to_string();
            self.changed();
        }
        invalidated
    }

    /// Ends each raster wait of the window, because the layout transaction that it belongs to ended.
    pub(crate) fn end_waits(&self) {
        self.lock().wait_ends += 1;
        self.changed();
    }

    /// Increases the revision when the applied native raster changed, and returns the configuration to send.
    pub fn configure_raster(
        &self,
        key: &Key,
        width: u32,
        height: u32,
        scale: f64,
        visible: bool,
    ) -> Result<Option<Configure>, String> {
        let mut guard = self.lock();
        let inner = &mut *guard;
        // default: the address of a region that is not registered is 0, the same as a region that is not attached.
        if inner.handles.get(key).copied().unwrap_or_default() == 0 {
            return Err(format!("image {:?} is not attached", key.1));
        }
        let sidecar = inner
            .sidecars
            .get(key)
            .cloned()
            .ok_or_else(|| format!("image {:?} is not attached", key.1))?;
        let state = inner
            .states
            .get_mut(key)
            .ok_or_else(|| format!("image {:?} is not attached", key.1))?;
        if state.visible != visible {
            state.visible = visible;
            self.changed();
        }
        if width == 0 || height == 0 || !scale.is_finite() || scale <= 0.0 {
            return Ok(None);
        }
        if state.width != width || state.height != height || (state.scale - scale).abs() > 0.000001
        {
            state.raster += 1;
            state.width = width;
            state.height = height;
            state.scale = scale;
            state.last_sequence = 0;
            state.configured = false;
            state.presented_sequence = 0;
            state.presentation_error = None;
            state.end_screen();
            self.changed();
        }
        // A supplier opens the session of a region at the size of its configuration, so a region of a window that is off
        // screen is configured as well; its drawing state keeps the supplier from drawing.
        if state.configured || !inner.shown(key, &inner.states[key]) {
            return Ok(None);
        }
        let state = inner.states.get_mut(key).expect("the state was read above");
        state.configured = true;
        state.presentation_error = None;
        Ok(Some(Configure {
            name: key.1.clone(),
            generation: state.generation,
            raster: state.raster,
            width,
            height,
            scale,
            sidecar,
        }))
    }

    /// Records the visibility state of a region even for a placement of size 0 that has no raster.
    pub fn set_visible(&self, key: &Key, visible: bool) -> Result<(), String> {
        let mut inner = self.lock();
        // default: the address of a region that is not registered is 0, the same as a region that is not attached.
        if inner.handles.get(key).copied().unwrap_or_default() == 0 {
            return Err(format!("image {:?} is not attached", key.1));
        }
        let state = inner
            .states
            .get_mut(key)
            .ok_or_else(|| format!("image {:?} is not attached", key.1))?;
        if state.visible != visible {
            state.visible = visible;
            self.changed();
        }
        Ok(())
    }

    pub fn retry_configure(&self, key: &Key, generation: u64, raster: u64) {
        let mut inner = self.lock();
        if let Some(state) = inner.states.get_mut(key)
            && state.generation == generation
            && state.raster == raster
        {
            state.configured = false;
            state.presentation_error = None;
        }
    }

    /// Checks that the frame belongs to the current supplier and the exact raster and is increasing.
    fn authorize_frame(
        &self,
        key: &Key,
        sender: &str,
        frame: FrameIdentity,
    ) -> Result<(), &'static str> {
        let FrameIdentity {
            generation,
            raster,
            width,
            height,
            scale,
            sequence,
        } = frame;
        let mut inner = self.lock();
        // default: the address of a region that is not registered is 0, the same as a region that is not attached.
        let attached = inner.handles.get(key).copied().unwrap_or_default() != 0;
        let sender_matches = inner
            .sidecars
            .get(key)
            .is_some_and(|sidecar| sidecar == sender);
        let Some(state) = inner.states.get_mut(key) else {
            return Err("notAttached");
        };
        if !attached || !sender_matches || state.generation != generation {
            return Err("notAttached");
        }
        if !state.configured
            || state.raster != raster
            || state.width != width
            || state.height != height
            || (state.scale - scale).abs() > 0.000001
            || sequence <= 0
            || sequence <= state.last_sequence
        {
            return Err("stale");
        }
        state.last_sequence = sequence;
        Ok(())
    }

    /// Checks that the frame is still the current raster just before it is presented on the main thread.
    pub fn frame_status(
        &self,
        key: &Key,
        generation: u64,
        raster: u64,
        sequence: i32,
    ) -> Result<(), &'static str> {
        let inner = self.lock();
        // default: the address of a region that is not registered is 0, the same as a region that is not attached.
        let attached = inner.handles.get(key).copied().unwrap_or_default() != 0;
        let Some(state) = inner.states.get(key) else {
            return Err("notAttached");
        };
        if !attached || state.generation != generation {
            return Err("notAttached");
        }
        if !state.configured || state.raster != raster || state.last_sequence != sequence {
            return Err("stale");
        }
        Ok(())
    }

    /// Returns the current frame state of a region as text so that it can be compared with a rejected frame.
    fn frame_state(&self, key: &Key) -> String {
        let inner = self.lock();
        match inner.states.get(key) {
            Some(state) => format!(
                "generation={} raster={} sequence={} configured={} size={}x{}@{} presented raster={} sequence={}",
                state.generation,
                state.raster,
                state.last_sequence,
                state.configured,
                state.width,
                state.height,
                state.scale,
                state.presented_raster,
                state.presented_sequence
            ),
            None => "none".into(),
        }
    }

    /// Records a successful native presentation that advances the current raster's presented sequence. A newer frame
    /// can be accepted after frame_status allows an earlier native presentation to start but before its acknowledgement arrives.
    fn mark_presented(&self, key: &Key, generation: u64, raster: u64, sequence: i32) -> bool {
        let mut inner = self.lock();
        let Some(state) = inner.states.get_mut(key) else {
            return false;
        };
        if state.generation != generation
            || state.raster != raster
            || sequence <= 0
            || sequence <= state.presented_sequence
            || sequence > state.last_sequence
        {
            return false;
        }
        state.presented_raster = raster;
        state.presented_sequence = sequence;
        state.presented_frames += 1;
        // A presented frame shows that the supplier draws the region, so the waits require its rasters again.
        state.supplier_ended = false;
        if sequence == state.last_sequence {
            state.presentation_error = None;
        }
        self.changed();
        true
    }

    fn mark_presentation_failed(
        &self,
        key: &Key,
        generation: u64,
        raster: u64,
        sequence: i32,
        reason: &str,
    ) {
        let mut inner = self.lock();
        let Some(state) = inner.states.get_mut(key) else {
            return;
        };
        if state.generation != generation
            || state.raster != raster
            || state.last_sequence != sequence
        {
            return;
        }
        state.configured = false;
        state.presentation_error = Some(reason.to_string());
        self.changed();
    }

    fn current_presented_locked(inner: &Inner) -> bool {
        inner.states.iter().all(|(key, state)| {
            !inner.awaited(key, state)
                || (state.last_sequence > 0
                    && state.presented_raster == state.raster
                    && state.presented_sequence == state.last_sequence)
        })
    }

    fn current_raster_snapshot_installed_locked(inner: &Inner) -> bool {
        inner.states.iter().all(|(key, state)| {
            !inner.awaited(key, state)
                || (state.presented_raster == state.raster && state.presented_sequence > 0)
        })
    }

    /// Lists the image regions that the presentation barrier still waits for, in the order of surface and name. When
    /// the barrier times out, the list is attached to the error to report which regions were not presented. It is
    /// "none" when no region is waited for.
    pub fn pending_rasters(&self) -> String {
        let inner = self.lock();
        let mut pending: Vec<String> = inner
            .states
            .iter()
            .filter_map(|(key, state)| {
                let known = inner.surface_visibility.get(&key.0).copied();
                let presented = state.last_sequence > 0
                    && state.presented_raster == state.raster
                    && state.presented_sequence == state.last_sequence;
                if !inner.awaited(key, state) || presented {
                    return None;
                }
                let surface = if known.is_some() {
                    "visible"
                } else {
                    "unknown"
                };
                Some(format!(
                    "{}/{} generation {} raster {} sequence {} presented {}/{} surface {surface}",
                    key.0,
                    key.1,
                    state.generation,
                    state.raster,
                    state.last_sequence,
                    state.presented_raster,
                    state.presented_sequence
                ))
            })
            .collect();
        if pending.is_empty() {
            return "none".into();
        }
        pending.sort();
        pending.join(", ")
    }

    /// Returns whether all visible image regions presented the current raster.
    pub fn current_presented(&self) -> bool {
        Self::current_presented_locked(&self.lock())
    }

    /// Returns the frame that the image region presents, or None while no frame of the current raster is presented. A newer frame
    /// that the host accepted and has not presented yet does not change it.
    pub fn presented_frame(&self, key: &Key) -> Option<PresentedFrame> {
        let inner = self.lock();
        let state = inner.states.get(key)?;
        (state.presented_sequence > 0 && state.presented_raster == state.raster).then_some(
            PresentedFrame {
                generation: state.generation,
                raster: state.presented_raster,
                sequence: state.presented_sequence,
            },
        )
    }

    /// Returns the number of frames of the image region that the host marked presented since the region was attached.
    pub fn presented_frames(&self, key: &Key) -> Result<u64, String> {
        self.lock()
            .states
            .get(key)
            .map(|state| state.presented_frames)
            .ok_or_else(|| format!("image {:?} is not attached", key.1))
    }

    /// Records the drawing state of change as sent to the supplier of its region. A change of an earlier generation
    /// records nothing, because the drawing state names the generation and the new generation is sent again.
    pub fn mark_drawing_sent(&self, change: &Drawing) {
        if let Some(state) = self.lock().states.get_mut(&change.key)
            && state.generation == change.generation
        {
            state.drawing_sent = Some((change.drawing, change.hidden));
        }
    }

    /// Returns the drawing state last sent to the supplier of a region; it is false before one was sent.
    pub fn sent_drawing(&self, key: &Key) -> bool {
        self.lock()
            .states
            .get(key)
            .is_some_and(|state| matches!(state.drawing_sent, Some((true, _))))
    }

    /// Waits until all visible image regions present the current raster. The wait has no time limit: the presentation, the
    /// removal of a region or surface, a presentation failure and the end of the supplier connection of a region end it, and
    /// so does the end of the request that waits, which `ended` names once it came and which wakes the wait with
    /// [`Images::wake_waits`]. The end of a layout transaction does not end it.
    pub fn wait_current(&self, ended: &dyn Fn() -> Option<String>) -> Result<(), String> {
        self.wait_current_observed(ended, || {})
    }

    /// Wakes each raster wait, so a wait reads the end of its request.
    pub(crate) fn wake_waits(&self) {
        let _held = self.lock();
        self.changed();
    }

    /// Waits for the image completion boundary selected by the layout request. It ends only by the presentation of each
    /// required raster, by the removal of its region or surface, by a presentation failure, by the end of the connection of a
    /// sidecar of the regions, or by the end of the layout transaction, which a cancel of its ticket or of its window ends
    /// ([`LAYOUT_WAIT_ENDED`]) (docs/spec/native-surfaces.md#layout-transaction).
    pub(crate) fn wait_layout_rasters(&self, settled: bool) -> Result<(), String> {
        self.wait_layout_rasters_observed(settled, || {})
    }

    fn wait_layout_rasters_observed(
        &self,
        settled: bool,
        waiting: impl FnMut(),
    ) -> Result<(), String> {
        let complete: fn(&Inner) -> bool = if settled {
            Self::current_presented_locked
        } else {
            Self::current_raster_snapshot_installed_locked
        };
        self.wait_until(WaitEnd::Layout, waiting, complete)
    }

    fn wait_current_observed(
        &self,
        ended: &dyn Fn() -> Option<String>,
        waiting: impl FnMut(),
    ) -> Result<(), String> {
        self.wait_until(
            WaitEnd::Request(ended),
            waiting,
            Self::current_presented_locked,
        )
    }

    /// The wait of the image regions: it ends at complete, at a presentation failure, at the end of the connection of a
    /// sidecar of the regions and at its own end. waiting runs at each pending check under the owner lock, so tests can
    /// order the next change before the wakeup.
    fn wait_until(
        &self,
        end: WaitEnd<'_>,
        mut waiting: impl FnMut(),
        complete: fn(&Inner) -> bool,
    ) -> Result<(), String> {
        let mut inner = self.lock();
        let (ends, sidecars) = (inner.wait_ends, inner.ended_sidecars);
        loop {
            if inner.ended_sidecars != sidecars {
                return Err(format!(
                    "the sidecar {} of an image region ended",
                    inner.ended_sidecar
                ));
            }
            match end {
                WaitEnd::Layout if inner.wait_ends != ends => {
                    return Err(LAYOUT_WAIT_ENDED.to_string());
                }
                WaitEnd::Request(ended) => {
                    if let Some(reason) = ended() {
                        return Err(reason);
                    }
                }
                WaitEnd::Layout => {}
            }
            if let Some(error) = inner
                .states
                .values()
                .find_map(|state| state.presentation_error.clone())
            {
                return Err(error);
            }
            if complete(&inner) {
                return Ok(());
            }
            waiting();
            inner = self
                .shared
                .changed
                .wait(inner)
                // default: a thread that stopped while holding the lock also changed the state only by one insert,
                // remove or read, so the state is consistent, and that stop was already reported as a panic report.
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }
}

/// What ends a raster wait besides its presentation, a presentation failure and the end of the connection of a sidecar
/// (docs/spec/host-contract.md, images.wait.ends-by-its-events).
#[derive(Clone, Copy)]
enum WaitEnd<'a> {
    /// The end of the layout transaction that the wait of a presentation request belongs to.
    Layout,
    /// The end of the request that waits, the close of its window, the end of its main page process or the end of its
    /// endpoint connection, with its text once it came.
    Request(&'a dyn Fn() -> Option<String>),
}

/// Checks the requested surface and region name of a request of the main caller of window, and returns the key and the window.
fn owner(
    window: &crate::framework::Window,
    request: &Request,
) -> Result<(Key, crate::framework::Window), String> {
    let key = check(Some(request.surface.as_str()), request)?;
    Ok((key, window.clone()))
}

/// Tells the supplier that the region name stops holding a surface, with the root of the project of the window. The close of
/// a window closes its surfaces at the supplier and removes its records before the main-thread step closes the regions, so a
/// region that closes with its window reports here after that. The supplier ended that surface and a message would open it
/// again, so nothing is sent and no failure is reported (docs/spec/native-surfaces.md#image-regions).
fn send_released(
    records: &Result<std::sync::Arc<crate::windows::WindowData>, String>,
    name: &str,
    (generation, raster, sequence): (u64, u64, i32),
    send: impl FnOnce(String, &serde_json::value::RawValue) -> Result<(), String>,
) -> Result<(), String> {
    crate::windows::with_open_window(records, |data| {
        let body =
            serde_json::value::to_raw_value(&released_reply(name, generation, raster, sequence))
                .map_err(|error| error.to_string())?;
        let root = data
            .root
            .lock()
            // default: a lock that a panicking thread poisoned still holds the root of the window, which is only read; the
            // panic hook records the panic.
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        send(root, &body)
    })
}

/// Ends the frame requests of a region at the display frame that the native region reported, and sends their answer to the supplier:
/// the tick, or the refusal noScreen of a read request of a window on no screen, which names the window
/// (docs/spec/native-surfaces.md#copy-path-frames). refresh_rate is the refresh rate of the report, null for a window
/// on no screen. The send does not wait for the sidecar connection, so the main thread that reports the frame sends it.
fn send_frame_tick(
    window: &crate::framework::Window,
    key: &Key,
    refresh_rate: Option<&serde_json::Value>,
) -> Result<(), String> {
    let refresh_rate = match refresh_rate {
        None | Some(serde_json::Value::Null) => None,
        Some(value) => {
            let invalid = || format!("the display frame has no valid refresh rate: {value}");
            let rate = value.as_u64().ok_or_else(invalid)?;
            Some(u32::try_from(rate).map_err(|_| invalid())?)
        }
    };
    let Some(data) = crate::windows::window_data_if_registered(window) else {
        // The window closed after the frame was requested; its supplier ended the surface, so no tick is sent.
        return Ok(());
    };
    let Some(frame) = data.images.frame_tick(key, refresh_rate) else {
        return Ok(());
    };
    let body = serde_json::value::to_raw_value(&frame.body(window.label()))
        .map_err(|error| error.to_string())?;
    window
        .state::<WindowSidecars>()
        .send(window, &frame.tick.sidecar, &key.0, &body)
        .map_err(|error| format!("image {:?} tick: {error}", frame.tick.name))
}

/// Creates the image region of key in its surface and returns the handle. Call it on the main thread.
fn create(
    window: &crate::framework::Window,
    key: &Key,
    sidecar: &str,
    lease: bool,
    platform: &'static dyn platform::Platform,
) -> Result<Handle, String> {
    let surface = surface_handle(window, &key.0)?;
    let (surface_id, name) = key.clone();
    let host = window.clone();
    let frame_window = window.clone();
    let event_name = name.clone();
    // A region in the lease mode tells its supplier each surface that it stops holding
    // (docs/spec/native-surfaces.md#image-regions). The native region reports it on the main thread, and the message is
    // sent from a blocking thread so the main thread does not wait for the sidecar connection.
    let (released_window, released_sidecar, (released_surface, released_name)) =
        (window.clone(), sidecar.to_string(), key.clone());

    let released: platform::ImageReleased = lease.then(|| {
        Box::new(move |generation: u64, raster: u64, sequence: i32| {
            let (window, sidecar, surface, name) = (
                released_window.clone(),
                released_sidecar.clone(),
                released_surface.clone(),
                released_name.clone(),
            );
            let app = window.app_handle().clone();
            app.spawn_detached(move || {
                let sent = send_released(
                    &crate::windows::window_data(&window),
                    &name,
                    (generation, raster, sequence),
                    |root, body| {
                        window.state::<WindowSidecars>().send_at_root(
                            &window,
                            &sidecar,
                            &surface,
                            &root,
                            body,
                            &[],
                        )
                    },
                );
                log_failure(&format!("image {name} released"), sent);
            });
        }) as Box<dyn Fn(u64, u64, i32)>
    });
    let event = Box::new(move |json: String| {
        // Native input is sent only to the owning surface. A parse or send failure is not hidden.
        let event_surface = surface_id.clone();
        let event_name = event_name.clone();
        let result = (|| {
            let event: serde_json::Value = serde_json::from_str(&json)
                .map_err(|error| format!("{event_surface}/{event_name}: {error}"))?;
            if event.get("type").and_then(serde_json::Value::as_str) == Some("frame") {
                let key = (event_surface.clone(), event_name.clone());
                return send_frame_tick(&frame_window, &key, event.get("refreshRate"))
                    .map_err(|error| format!("{event_surface}/{event_name}: {error}"));
            }
            crate::event_record::record_input_relay(&event_surface, &event_name, &json);
            // Every event of a native region is recorded with its whole body before it is relayed
            // (docs/spec/diagnostics.md). It writes nothing while the performance trace is off.
            crate::performance::observe("host", || {
                serde_json::json!({
                    "event": "region",
                    "surface": event_surface,
                    "name": event_name,
                    "body": event,
                })
            });
            // A focus transition is also left in the timeline of the performance trace (V5-114, the window event
            // line that the performance-trace specification promises). When the trace is off, line writes nothing.
            if event.get("type").and_then(|value| value.as_str()) == Some("focus") {
                crate::performance::observe("host", || {
                    serde_json::json!({
                        "event": "focus",
                        "surface": event_surface,
                        "name": event_name,
                        "focused": event.get("focused"),
                    })
                });
            }
            let report_surface = event_surface.clone();
            let report_name = event_name.clone();
            let payload = image_event_payload(&event_surface, &event_name, event);
            let deferred_surface = report_surface.clone();
            let deferred_name = report_name.clone();
            let deferred_host = host.clone();
            platform
                .enqueue_ui(Box::new(move || {
                    let sent = emit_window(&deferred_host, "image-event", payload)
                        .map_err(|error| error.to_string())
                        .map_err(|error| format!("{deferred_surface}/{deferred_name}: {error}"));
                    log_failure("image event", sent);
                    exposure::window_changed(&deferred_host);
                }))
                .map_err(|error| {
                    format!("{report_surface}/{report_name}: scheduling failed: {error}")
                })
        })();
        log_failure("image event", result);
    });
    platform.create_image(surface, &name, event, released)
}

#[cfg(feature = "diagnostics")]
#[path = "images_draw_covered.rs"]
mod draw_covered;

#[cfg(not(feature = "diagnostics"))]
#[path = "images_draw_covered_release.rs"]
mod draw_covered;

/// The last generation that this process issued to an image attachment.
static LAST_IMAGE_GENERATION: Mutex<u64> = Mutex::new(0);

/// Issues the next generation of an image attachment of the process. A persistent supplier outlives the application process
/// and keeps the generation of each surface, and a surface moves between windows, so every window of the process takes its
/// generations from this one counter, and each generation is the larger of the previous one plus 1 and the boot clock of the
/// platform in microseconds (docs/spec/surface-composition.md).
fn next_image_generation() -> u64 {
    // The platform of a running host implements the clock, because a host that misses an operation of its platform fails at
    // startup (docs/spec/hosts.md); a failure here is a defect of the platform, and the panic is stored as `host.panic`.
    let nanos = crate::platform::current()
        .and_then(|system| system.monotonic_ns())
        // default: a clock that cannot be read ends the process by a panic, which the panic hook records.
        .unwrap_or_else(|error| panic!("image generation: the boot clock cannot be read: {error}"));
    let mut last = LAST_IMAGE_GENERATION
        .lock()
        // default: no code panics while it holds the lock, which guards one assignment of a number.
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *last = (*last + 1).max(nanos / 1000);
    *last
}

#[cfg(test)]
#[path = "images_test.rs"]
pub(crate) mod images_test;

#[cfg(test)]
#[path = "images_relay_test.rs"]
mod images_relay_test;

/// Runs run on the main thread for a created image region.
fn with_image<T: Send + 'static>(
    window: &crate::framework::Window,
    request: &Request,
    run: impl Fn(Handle) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let (key, window) = owner(window, request)?;

    let Ok(data) = window_data(&window) else {
        return Err("cannot get window data".to_string());
    };
    require_region(&data.compositions, &key.0, &key.1, "image", None)?;

    on_main(&window, move || {
        let handle = data.images.get(&key)?;
        run(handle)
    })
}

/// Returns the failure of the image region call call (docs/spec/native-host.md#host-calls).
pub fn image_call_error(call: &str, error: String) -> String {
    format!("{call}: {error}")
}

pub fn attach(webview: &Webview, request: Request) -> Result<(), String> {
    workbench_attach(
        &crate::exposure::main_window(webview, "surface operations")?,
        request,
    )
}

/// The attach of [attach] for the main caller of window.
pub fn workbench_attach(window: &crate::framework::Window, request: Request) -> Result<(), String> {
    let sidecar = request
        .sidecar
        .as_deref()
        .ok_or_else(|| format!("image {:?}: attach requires a sidecar", request.name))?;
    if sidecar.is_empty() {
        return Err(format!(
            "image {:?}: attach requires a sidecar",
            request.name
        ));
    }

    let sidecar = sidecar.to_string();
    let (key, window) = owner(window, &request)?;
    let platform = platform::current()?;
    let Ok(data) = window_data(&window) else {
        return Err("cannot get window data".to_string());
    };
    let host = window.clone();
    on_main(&window, move || {
        attach_on_main(&host, &data, &key, &sidecar, platform)
    })?;
    exposure::window_changed(&window);
    crate::composition::send_image_drawing(&window)
}

/// Checks the request, takes the name and creates the region in one task of the main thread. A close of the surface, a
/// reload of its page and a detach run on the main thread too, so each of them runs before or after the whole attach and
/// finds no name without its region.
fn attach_on_main(
    window: &crate::framework::Window,
    data: &crate::windows::WindowData,
    key: &Key,
    sidecar: &str,
    platform: &'static dyn platform::Platform,
) -> Result<(), String> {
    data.images.pending_detach_error(&key.0)?;
    let present = require_region(&data.compositions, &key.0, &key.1, "image", Some(sidecar))?;
    data.images.reserve(key, "", sidecar)?;
    let lease = present == "lease";
    if lease {
        data.images.lease(key);
    }
    // The window state is read before the region counts as attached, so its first drawing state is exact
    // (docs/spec/native-surfaces.md#image-regions).
    let handle = match crate::composition::read_on_screen(window, &data.images)
        .and_then(|()| create(window, key, sidecar, lease, platform))
    {
        Ok(handle) => handle,
        Err(error) => {
            if let Err(e) = data.images.remove(key) {
                log_error(
                    &format!("image {}", key.1),
                    format!("remove the reserved image: {e}"),
                );
            }
            return Err(error);
        }
    };
    if !data.images.set(key, handle) {
        platform.close_image(handle)?;
        return Err(format!(
            "image {:?} lost its name while it was created",
            key.1
        ));
    }
    // The dialog is read in the task that registers the region, so a later change of the dialog, whose task runs on the
    // same thread, finds the region.
    seat_background(&data.overlay, &key.0, handle, |handle, enabled| {
        platform.set_image_background(handle, enabled)
    })
}

/// Blurs a registered image region when a dialog is open.
fn seat_background(
    overlay: &crate::modals::Overlay,
    surface: &str,
    handle: Handle,
    set: impl Fn(Handle, bool) -> Result<(), String>,
) -> Result<(), String> {
    set(handle, overlay.background_of(surface))
}

/// Makes the image region the first responder and sends the focus event.
pub fn focus(webview: &Webview, request: Request) -> Result<(), String> {
    workbench_focus(
        &crate::exposure::main_window(webview, "surface operations")?,
        request,
    )
}

/// The focus of [focus] for the main caller of window.
pub fn workbench_focus(window: &crate::framework::Window, request: Request) -> Result<(), String> {
    let platform = platform::current()?;
    with_image(window, &request, move |handle| platform.focus_image(handle))?;
    exposure::window_changed(window);
    Ok(())
}

/// Stores the caret (text cursor) position.
pub fn caret(
    webview: &Webview,
    request: Request,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
) -> Result<(), String> {
    workbench_caret(
        &crate::exposure::main_window(webview, "surface operations")?,
        request,
        x,
        y,
        w,
        h,
    )
}

/// The caret of [caret] for the main caller of window.
pub fn workbench_caret(
    window: &crate::framework::Window,
    request: Request,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
) -> Result<(), String> {
    let platform = platform::current()?;
    with_image(window, &request, move |handle| {
        platform.caret_image(handle, x, y, w, h)
    })?;
    Ok(())
}

/// Stores the string that is shown as the accessibility value.
pub fn text(webview: &Webview, request: Request, text: String) -> Result<(), String> {
    workbench_text(
        &crate::exposure::main_window(webview, "surface operations")?,
        request,
        text,
    )
}

/// The text of [text] for the main caller of window.
pub fn workbench_text(
    window: &crate::framework::Window,
    request: Request,
    text: String,
) -> Result<(), String> {
    let platform = platform::current()?;
    with_image(window, &request, move |handle| {
        platform.text_image(handle, &text)
    })?;
    Ok(())
}

/// Closes an image region.
pub fn detach(webview: &Webview, request: Request) -> Result<(), String> {
    workbench_detach(
        &crate::exposure::main_window(webview, "surface operations")?,
        request,
    )
}

/// The detach of [detach] for the main caller of window.
pub fn workbench_detach(window: &crate::framework::Window, request: Request) -> Result<(), String> {
    let (key, window) = owner(window, &request)?;
    let Ok(data) = window_data(&window) else {
        return Err("cannot get window data".to_string());
    };
    require_region(&data.compositions, &key.0, &key.1, "image", None)?;
    let platform = platform::current()?;

    // The unregistration and the close happen in one task of the main thread.
    on_main(&window, move || {
        let handle = data.images.remove(&key)?;
        if handle != 0 {
            platform.close_image(handle)?;
        }
        Ok(())
    })?;
    exposure::window_changed(&window);
    Ok(())
}

/// The result of the decision on an image envelope.
#[derive(Debug)]
pub enum Decision {
    /// The body has no image field. The caller must pass it to the page.
    NotImage,
    /// The error to send to the sidecar as the response.
    Reply {
        name: String,
        json: serde_json::Value,
        /// A rejected frame: the rejection reason and the generation, raster and sequence.
        reason: String,
        generation: u64,
        raster: u64,
        sequence: i32,
    },
    /// The screen message of a supplier that answers a screen request. Its rows are not interpreted.
    ScreenMessage {
        request: String,
        name: String,
        generation: u64,
        raster: u64,
    },
    /// A screen message with a missing or mistyped member. Member is the dotted path of the first such member, text names it, and
    /// echo holds each of request, name, generation and raster that the message holds with a valid type.
    Malformed {
        member: String,
        text: String,
        echo: serde_json::Map<String, serde_json::Value>,
    },
    /// The frame request of a supplier for a region.
    FrameRequest {
        name: String,
        generation: u64,
        purpose: FramePurpose,
    },
    /// A frame request with a missing or mistyped member. Member names it, text states it, and name is the name of the region, or None
    /// when the request has no valid name.
    MalformedFrameRequest {
        member: String,
        text: String,
        name: Option<String>,
    },
    /// The image to display.
    Present {
        /// The token identifier that the region presents: the global identifier of an IOSurface, the descriptor number of the
        /// transfer image of a memfd token, or the value of the duplicated handle of a section token.
        id: u32,
        /// The nonce of an IOSurface; a memfd token has none, so it is zero.
        nonce: [u8; 16],
        /// The transfer image of a memfd or a section token. It stays open until the presentation that holds it ran or was
        /// dropped, and closes then (docs/spec/native-surfaces.md#image-frames-on-linux,
        /// docs/spec/native-surfaces.md#image-frames-on-windows).
        image: Option<crate::platform::TransferImage>,
        width: u32,
        height: u32,
        scale: f64,
        name: String,
        generation: u64,
        raster: u64,
        sequence: i32,
    },
}

fn image_reply(reason: &str, name: &str, generation: u64, raster: u64, sequence: i32) -> Decision {
    Decision::Reply {
        name: name.to_string(),
        json: serde_json::json!({
            "image": {
                "error": reason, "name": name, "generation": generation,
                "raster": raster, "sequence": sequence
            }
        }),
        reason: reason.to_string(),
        generation,
        raster,
        sequence,
    }
}

/// Validates the members of a screen message in their order: request, name, generation, raster and rows. It returns the first
/// missing or mistyped member as Malformed, and otherwise the ScreenMessage.
fn decide_screen(screen: &serde_json::Value) -> Decision {
    let Some(members) = screen.as_object() else {
        return Decision::Malformed {
            member: "screen".to_string(),
            text: "image screen message has no screen object".to_string(),
            echo: serde_json::Map::new(),
        };
    };
    let request = members
        .get("request")
        .and_then(serde_json::Value::as_str)
        .filter(|request| !request.is_empty());
    let name = members
        .get("name")
        .and_then(serde_json::Value::as_str)
        .filter(|name| !name.is_empty());
    let generation = members
        .get("generation")
        .and_then(serde_json::Value::as_u64);
    let raster = members.get("raster").and_then(serde_json::Value::as_u64);

    let mut echo = serde_json::Map::new();
    let mut failures: Vec<(String, String)> = Vec::new();
    match request {
        Some(request) => {
            echo.insert("request".to_string(), request.into());
        }
        None => failures.push((
            "request".to_string(),
            "image screen message has no request".to_string(),
        )),
    }
    match name {
        Some(name) => {
            echo.insert("name".to_string(), name.into());
        }
        None => failures.push((
            "name".to_string(),
            "image screen message has no image name".to_string(),
        )),
    }
    match generation {
        Some(generation) => {
            echo.insert("generation".to_string(), generation.into());
        }
        None => failures.push((
            "generation".to_string(),
            "image screen message has no valid generation".to_string(),
        )),
    }
    match raster {
        Some(raster) => {
            echo.insert("raster".to_string(), raster.into());
        }
        None => failures.push((
            "raster".to_string(),
            "image screen message has no valid raster".to_string(),
        )),
    }
    match members.get("rows").and_then(serde_json::Value::as_array) {
        None => failures.push((
            "rows".to_string(),
            "image screen message has no rows array".to_string(),
        )),
        Some(rows) => {
            for (index, row) in rows.iter().enumerate() {
                let fields = row.as_object();
                let number = fields.and_then(|fields| fields.get("row"));
                if number.and_then(serde_json::Value::as_u64).is_none() {
                    failures.push((
                        format!("rows.{index}.row"),
                        format!("image screen message row {index} has no valid row number"),
                    ));
                }
                if !fields.is_some_and(|fields| fields.contains_key("cells")) {
                    failures.push((
                        format!("rows.{index}.cells"),
                        format!("image screen message row {index} has no cells"),
                    ));
                }
            }
        }
    }
    if let Some((member, text)) = failures.into_iter().next() {
        return Decision::Malformed { member, text, echo };
    }
    // Each of the four members without a failure is Some, so this pattern fails only when the validation above missed a member.
    let (Some(request), Some(name), Some(generation), Some(raster)) =
        (request, name, generation, raster)
    else {
        return Decision::Malformed {
            member: "screen".to_string(),
            text: "image screen message has a member that the validation did not report"
                .to_string(),
            echo,
        };
    };
    Decision::ScreenMessage {
        request: request.to_string(),
        name: name.to_string(),
        generation,
        raster,
    }
}

/// Validates the members of a frame request in their order: name, generation and purpose, which is draw when it is absent. A null
/// value is mistyped.
fn decide_want(want: &serde_json::Value) -> Decision {
    let malformed =
        |member: &str, text: &str, name: Option<&str>| Decision::MalformedFrameRequest {
            member: member.to_string(),
            text: text.to_string(),
            name: name.map(str::to_string),
        };
    let Some(members) = want.as_object() else {
        return malformed("want", "image frame request has no want object", None);
    };
    let Some(name) = members
        .get("name")
        .and_then(serde_json::Value::as_str)
        .filter(|name| !name.is_empty())
    else {
        return malformed("name", "image frame request has no image name", None);
    };
    let Some(generation) = members
        .get("generation")
        .and_then(serde_json::Value::as_u64)
    else {
        return malformed(
            "generation",
            "image frame request has no valid generation",
            Some(name),
        );
    };
    let purpose = match members.get("purpose") {
        None => FramePurpose::Draw,
        Some(value) => match value.as_str() {
            Some("draw") => FramePurpose::Draw,
            Some("read") => FramePurpose::Read,
            _ => {
                return malformed(
                    "purpose",
                    "image frame request has a purpose that is neither draw nor read",
                    Some(name),
                );
            }
        },
    };
    Decision::FrameRequest {
        name: name.to_string(),
        generation,
        purpose,
    }
}

/// Returns the members that identify a screen request, as the host answers them.
fn screen_echo(
    request: &str,
    name: &str,
    generation: u64,
    raster: u64,
) -> serde_json::Map<String, serde_json::Value> {
    let mut echo = serde_json::Map::new();
    echo.insert("request".to_string(), request.into());
    echo.insert("name".to_string(), name.into());
    echo.insert("generation".to_string(), generation.into());
    echo.insert("raster".to_string(), raster.into());
    echo
}

/// Validates the image message of a body and returns the decision. It reads the members of the member image that
/// `MessageBody::read` decoded and decodes no part of the body again.
/// It returns NotImage when it is not an image envelope.
/// It returns Reply when it is not valid.
/// It returns Present when it is valid and registered.
pub fn decide(body: &MessageBody<'_>, sender: &str, surface: &str, images: &Images) -> Decision {
    let Some((image_val, members)) = &body.image else {
        return Decision::NotImage;
    };
    let malformed = || {
        log_error(
            "image frame",
            format!("surface={surface} sender={sender} malformed image envelope: {image_val}"),
        );
        Decision::NotImage
    };
    let Some(members) = members else {
        return malformed();
    };
    // The member want or screen is a request of its own; its value is decoded as the request reads it.
    for (name, decide_request) in [
        ("want", decide_want as fn(&serde_json::Value) -> Decision),
        ("screen", decide_screen),
    ] {
        if let Some(request) = members.get(name) {
            return match serde_json::from_str(request.get()) {
                Ok(request) => decide_request(&request),
                Err(_) => malformed(),
            };
        }
    }

    // Defines the structure of the image envelope.
    struct ImageEnvelope {
        name: String,
        token: TokenInfo,
        width: u32,
        height: u32,
        scale: f64,
        format: String,
        generation: u64,
        raster: u64,
        sequence: i32,
    }

    // The token names its kind; an IOSurface token names its global identifier and nonce, a memfd token names neither, and a
    // section token names the handle of the section in the process of the supplier (docs/spec/sidecars.md#image-envelope).
    #[derive(Deserialize)]
    struct TokenInfo {
        kind: String,
        id: Option<u32>,
        nonce: Option<String>,
        handle: Option<u64>,
    }

    fn field<T: serde::de::DeserializeOwned>(members: &Members<'_>, name: &str) -> Option<T> {
        members
            .get(name)
            // default: a member that is missing or of another type makes the envelope malformed, which the caller records.
            .and_then(|raw| serde_json::from_str(raw.get()).ok())
    }
    let envelope = (|| {
        Some(ImageEnvelope {
            name: field(members, "name")?,
            token: field(members, "token")?,
            width: field(members, "width")?,
            height: field(members, "height")?,
            scale: field(members, "scale")?,
            format: field(members, "format")?,
            generation: field(members, "generation")?,
            raster: field(members, "raster")?,
            sequence: field(members, "sequence")?,
        })
    })();
    let Some(envelope) = envelope else {
        return malformed();
    };

    // The transfer image of the line belongs to this frame whatever the decision answers, so a refused frame closes it.
    let transfer_image = body.take_transfer_image();

    // Validates the format and the token kind. A platform with image regions accepts only its own kind; a platform without image
    // regions has no kind, and its frames name a region that does not exist, which the authorization answers `notAttached`
    // (docs/spec/sidecars.md#image-envelope).
    if envelope.format != "bgra8"
        || !matches!(
            envelope.token.kind.as_str(),
            "iosurface-global" | "memfd" | "section"
        )
        || platform::IMAGE_TOKEN_KIND.is_some_and(|kind| kind != envelope.token.kind)
    {
        return image_reply(
            "unsupported",
            &envelope.name,
            envelope.generation,
            envelope.raster,
            envelope.sequence,
        );
    }
    // A section token names its handle alone, and the section comes from the supplier, not with the line; no other token names
    // a handle.
    let section = match (envelope.token.kind.as_str(), envelope.token.handle) {
        ("section", Some(handle))
            if envelope.token.id.is_none()
                && envelope.token.nonce.is_none()
                && transfer_image.is_none() =>
        {
            Some(handle)
        }
        ("section", _) => return malformed(),
        (_, Some(_)) => return malformed(),
        _ => None,
    };
    let token = if envelope.token.kind == "memfd" || section.is_some() {
        if envelope.token.id.is_some() || envelope.token.nonce.is_some() {
            return malformed();
        }
        None
    } else {
        let (Some(id), Some(nonce)) = (envelope.token.id, envelope.token.nonce.as_deref()) else {
            return malformed();
        };
        if transfer_image.is_some() {
            log_error(
                "image frame",
                format!(
                    "surface={surface} name={} sender={sender} sequence={} a transfer image came with a token of the kind {}; it is closed",
                    envelope.name, envelope.sequence, envelope.token.kind
                ),
            );
        }
        Some((id, nonce))
    };
    // A memfd token names its image through the transfer image of its line.
    let memfd = token.is_none() && section.is_none();
    let (id, nonce) = match token {
        None => (0, [0; 16]),
        Some((id, nonce)) => match iosurface_nonce(nonce) {
            Ok(nonce) => (id, nonce),
            Err(cause) => {
                // The refusal record states only the reply, so the cause of the refusal is written here.
                crate::application_log::log_error(
                    "image frame",
                    format!(
                        "surface={surface} name={} sender={sender} generation={} raster={} sequence={} {cause}",
                        envelope.name, envelope.generation, envelope.raster, envelope.sequence
                    ),
                );
                return image_reply(
                    "unsupported",
                    &envelope.name,
                    envelope.generation,
                    envelope.raster,
                    envelope.sequence,
                );
            }
        },
    };

    let key = (surface.to_string(), envelope.name.clone());
    let frame = FrameIdentity {
        generation: envelope.generation,
        raster: envelope.raster,
        width: envelope.width,
        height: envelope.height,
        scale: envelope.scale,
        sequence: envelope.sequence,
    };
    if let Err(reason) = images.authorize_frame(&key, sender, frame) {
        return image_reply(
            reason,
            &envelope.name,
            envelope.generation,
            envelope.raster,
            envelope.sequence,
        );
    }
    // A memfd token without the descriptor of its image names no image (docs/spec/native-surfaces.md#image-frames-on-linux).
    let (id, transfer_image) = match (memfd, transfer_image) {
        (true, None) => {
            return image_reply(
                "notFound",
                &envelope.name,
                envelope.generation,
                envelope.raster,
                envelope.sequence,
            );
        }
        (true, Some(image)) => (image.token_id(), Some(image)),
        (false, image) => (id, image),
    };
    // The host takes the section of a section token from the process of the sidecar that sent the envelope
    // (docs/spec/native-surfaces.md#image-frames-on-windows).
    let (id, transfer_image) = match section {
        None => (id, transfer_image),
        Some(handle) => {
            match take_image_section(body, handle, envelope.width, envelope.height) {
                Ok(image) => (image.token_id(), Some(image)),
                Err(refusal) => {
                    // The refusal record states only the reply, so the cause of the refusal is written here.
                    log_error(
                        "image frame",
                        format!(
                            "surface={surface} name={} sender={sender} generation={} raster={} sequence={} {}",
                            envelope.name,
                            envelope.generation,
                            envelope.raster,
                            envelope.sequence,
                            refusal.text
                        ),
                    );
                    return image_reply(
                        refusal.reason,
                        &envelope.name,
                        envelope.generation,
                        envelope.raster,
                        envelope.sequence,
                    );
                }
            }
        }
    };
    Decision::Present {
        id,
        nonce,
        image: transfer_image,
        width: envelope.width,
        height: envelope.height,
        scale: envelope.scale,
        name: envelope.name,
        generation: envelope.generation,
        raster: envelope.raster,
        sequence: envelope.sequence,
    }
}

/// Takes the section handle of the supplier of a message through the platform. A message without a supplier, as on a platform
/// whose token names no handle of the supplier, names no image.
fn take_image_section(
    body: &MessageBody<'_>,
    handle: u64,
    width: u32,
    height: u32,
) -> Result<platform::TransferImage, platform::ImageRefusal> {
    let Some(supplier) = body.image_supplier() else {
        return Err(platform::ImageRefusal {
            reason: "notFound",
            text: "the message has no supplier process of a section".to_string(),
        });
    };
    let current = platform::current().map_err(|error| platform::ImageRefusal {
        reason: "unsupported",
        text: format!("the platform is unknown: {error}"),
    })?;
    current.take_image_section(&supplier, handle, width, height)
}

/// Decodes the nonce of an IOSurface token: base64 of exactly 16 bytes. The error states what the nonce holds.
fn iosurface_nonce(text: &str) -> Result<[u8; 16], String> {
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(text)
        .map_err(|error| format!("nonce is not base64: {error}"))?;
    <[u8; 16]>::try_from(decoded.as_slice())
        .map_err(|_| format!("nonce is {} bytes, want 16", decoded.len()))
}

/// The answer to a frame that a region in the lease mode presents: the host holds its IOSurface.
pub fn leased_reply(name: &str, generation: u64, raster: u64, sequence: i32) -> serde_json::Value {
    serde_json::json!({
        "image": {
            "leased": { "name": name, "generation": generation, "raster": raster, "sequence": sequence }
        }
    })
}

/// The message to the supplier of a region in the lease mode when the region stops holding the surface of the frame
/// (docs/spec/sidecars.md#image-envelope).
pub fn released_reply(
    name: &str,
    generation: u64,
    raster: u64,
    sequence: i32,
) -> serde_json::Value {
    serde_json::json!({
        "image": {
            "released": { "name": name, "generation": generation, "raster": raster, "sequence": sequence }
        }
    })
}

/// Creates the response after an image is presented.
/// It returns the consumed response when it was presented, and the reason as an error when it failed.
pub fn after_present(
    outcome: Result<(), &str>,
    name: &str,
    generation: u64,
    raster: u64,
    sequence: i32,
) -> serde_json::Value {
    match outcome {
        Ok(()) => serde_json::json!({
            "image": {
                "consumed": {
                    "name": name, "generation": generation, "raster": raster, "sequence": sequence
                }
            }
        }),
        Err(reason) => serde_json::json!({
            "image": {
                "error": reason, "name": name,
                "generation": generation, "raster": raster, "sequence": sequence
            }
        }),
    }
}

/// Handles an image envelope. It takes the work to run on the main thread and the way to send the response as
/// arguments. It returns true when the envelope was handled and false otherwise.
pub fn handle_envelope<OnMain, SendResponse>(
    body: &MessageBody<'_>,
    sender: &str,
    surface: &str,
    images: &Images,
    on_main: OnMain,
    send_response: SendResponse,
) -> bool
where
    OnMain: Fn(Box<dyn Fn() -> Result<(), String> + Send>) -> Result<(), String>,
    SendResponse: Fn(&str, serde_json::Value) -> Result<(), crate::sidecars::ResponseError>,
{
    handle_envelope_with_recovery(
        body,
        sender,
        surface,
        images,
        on_main,
        send_response,
        |_| Ok(()),
        || true,
        || {},
    )
}

/// Handles the image envelope and, after a temporary native presentation failure, requests a new raster when needed.
/// The recovery callback is deliberately separate from the response. The caller can therefore configure the sidecar
/// again over its own transport without hiding the original error. `declared` reports whether a plugin still declares
/// the sending sidecar: the failure of a frame of a sidecar that no plugin declares is the end of its process, so the
/// frame is invalidated without recovery (docs/spec/native-surfaces.md#image-regions). `recover` runs before the answer
/// with `notFound`, when the native region has no IOSurface to display, and with `staleRaster`, when the native raster
/// of the region differs from the frame, so the host state holds an earlier raster than the native region.
#[allow(clippy::too_many_arguments)]
pub fn handle_envelope_with_recovery<OnMain, SendResponse, Recover, Declared, Presented>(
    body: &MessageBody<'_>,
    sender: &str,
    surface: &str,
    images: &Images,
    on_main: OnMain,
    send_response: SendResponse,
    recover: Recover,
    declared: Declared,
    presented: Presented,
) -> bool
where
    OnMain: Fn(Box<dyn Fn() -> Result<(), String> + Send>) -> Result<(), String>,
    SendResponse: Fn(&str, serde_json::Value) -> Result<(), crate::sidecars::ResponseError>,
    Recover: Fn(&str) -> Result<(), String>,
    Declared: Fn() -> bool,
    Presented: Fn(),
{
    let decision = decide(body, sender, surface, images);

    match decision {
        Decision::NotImage => false,
        Decision::ScreenMessage {
            request,
            name,
            generation,
            raster,
        } => {
            let key = (surface.to_string(), name.clone());
            let answer = ScreenRequest {
                request: request.clone(),
                name: name.clone(),
                generation,
                raster,
                full: false,
                cids: Vec::new(),
                key: key.clone(),
                sidecar: sender.to_string(),
            };
            let screen = match images.receive_screen(&key, sender, &answer) {
                Ok(()) => serde_json::json!({
                    "accepted": screen_echo(&request, &name, generation, raster)
                }),
                Err(reason) => {
                    let mut screen = screen_echo(&request, &name, generation, raster);
                    screen.insert("error".to_string(), reason.into());
                    serde_json::Value::Object(screen)
                }
            };
            log_answer_error(
                &format!("image screen {name}"),
                send_response(&name, serde_json::json!({ "image": { "screen": screen } })),
            );
            true
        }
        Decision::FrameRequest {
            name,
            generation,
            purpose,
        } => {
            let key = (surface.to_string(), name.clone());
            let ask = match images.want_frame(&key, sender, generation, purpose) {
                Ok(ask) => ask,
                Err(reason) => {
                    log_answer_error(
                        &format!("image want {name}"),
                        send_response(
                            &name,
                            serde_json::json!({ "image": { "want": {
                                "error": reason, "name": name, "generation": generation,
                            } } }),
                        ),
                    );
                    return true;
                }
            };
            if !ask {
                return true;
            }
            let requested = images.get(&key).and_then(|handle| {
                on_main(Box::new(move || {
                    platform::current()?.want_image_frame(handle)
                }))
            });
            if let Err(error) = requested {
                // The native region asked for no display frame, so the request ends here and the next request asks again.
                images.frame_tick(&key, None);
                log_error(
                    &format!("image want {name}"),
                    format!(
                        "surface={surface} sender={sender} the display frame was not requested: {error}"
                    ),
                );
            }
            true
        }
        Decision::MalformedFrameRequest { member, text, name } => {
            let Some(name) = name else {
                log_error(
                    "image want",
                    format!(
                        "surface={surface} sender={sender} {text}; the message names no image, so no answer is sent"
                    ),
                );
                return true;
            };
            log_error(
                "image want",
                format!("surface={surface} sender={sender} {text}"),
            );
            log_answer_error(
                &format!("image want {name}"),
                send_response(
                    &name,
                    serde_json::json!({ "image": { "want": {
                        "error": "malformed", "member": member, "name": name,
                    } } }),
                ),
            );
            true
        }
        Decision::Malformed { member, text, echo } => {
            // The answer is routed by the image name. A message without a valid name names no image, so its one error record
            // says that no answer is sent.
            let Some(name) = echo
                .get("name")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
            else {
                log_error(
                    "image screen",
                    format!(
                        "surface={surface} sender={sender} {text}; the message names no image, so no answer is sent"
                    ),
                );
                return true;
            };
            log_error(
                "image screen",
                format!("surface={surface} sender={sender} {text}"),
            );
            let mut screen = echo;
            screen.insert("error".to_string(), "malformed".into());
            screen.insert("member".to_string(), member.into());
            log_answer_error(
                &format!("image screen {name}"),
                send_response(&name, serde_json::json!({ "image": { "screen": screen } })),
            );
            true
        }
        Decision::Reply {
            name,
            json,
            reason,
            generation,
            raster,
            sequence,
        } => {
            log_refused_frame(
                surface, sender, images, &name, generation, raster, sequence, &reason,
            );
            log_answer_error(&format!("image reply {name}"), send_response(&name, json));
            true
        }
        Decision::Present {
            id,
            nonce,
            image,
            width,
            height,
            scale,
            name,
            generation,
            raster,
            sequence,
        } => {
            if !declared() {
                // No plugin declares the sidecar any more: the buffer of the frame ended with its process, and a native
                // presentation would report the missing buffer to the page (docs/spec/native-surfaces.md#image-regions).
                crate::application_log::log_info(
                    "image present",
                    format!(
                        "frame of sidecar {sender}, which no plugin declares, invalidated: surface={surface} name={name} sequence={sequence}"
                    ),
                );
                log_answer_error(
                    &format!("image response {name}"),
                    send_response(
                        &name,
                        after_present(Err("stale"), &name, generation, raster, sequence),
                    ),
                );
                return true;
            }
            let key = (surface.to_string(), name.clone());
            match images.get(&key) {
                Ok(handle) => {
                    let current_images = images.clone();
                    let current_key = key.clone();
                    let presentation = on_main(Box::new(move || {
                        // The presentation holds the transfer image, so its descriptor stays open until the presentation
                        // ran or was dropped.
                        let _image = &image;
                        current_images
                            .frame_status(&current_key, generation, raster, sequence)
                            .map_err(str::to_string)?;
                        let platform = platform::current()?;
                        // When the native raster differs from the frame, that frame belongs to the previous raster. The
                        // record keeps the native raster and the sender is answered with stale.
                        let actual = platform
                            .image_raster(handle)?
                            .ok_or_else(|| "staleRaster native=none".to_string())?;
                        if actual.width != width
                            || actual.height != height
                            || (actual.scale - scale).abs() > 0.000001
                        {
                            return Err(format!(
                                "staleRaster native={}x{}@{} frame={}x{}@{}",
                                actual.width, actual.height, actual.scale, width, height, scale
                            ));
                        }
                        platform
                            .present_image(
                                handle,
                                platform::ImagePresentation {
                                    token_id: id,
                                    nonce,
                                    width: width as f64,
                                    height: height as f64,
                                    scale,
                                    generation,
                                    raster,
                                    sequence,
                                },
                            )
                            .and_then(|presented| {
                                presented
                                    .then_some(())
                                    .ok_or_else(|| "presentFailed".to_string())
                            })
                    }));
                    // A frame whose native raster differs from it shows that the host state holds an earlier raster than
                    // the native region, so it requests a configuration of the native raster as notFound does.
                    let stale_raster =
                        matches!(&presentation, Err(detail) if detail.starts_with("staleRaster"));
                    let reason = match presentation {
                        Ok(()) => None,
                        Err(detail) if !declared() => {
                            // No plugin declares the sidecar any more: its process ended with its buffers.
                            crate::application_log::log_info(
                                "image present",
                                format!(
                                    "frame of sidecar {sender}, which no plugin declares, invalidated: surface={} name={name} sequence={sequence} reason={detail}",
                                    key.0
                                ),
                            );
                            Some("stale")
                        }
                        Err(detail) => {
                            let (reason, _, entry) = presentation_outcome(
                                &key.0,
                                &name,
                                generation,
                                raster,
                                sequence,
                                id,
                                &detail,
                                &images.frame_state(&key),
                            );
                            entry.log();
                            Some(reason)
                        }
                    };

                    let mut recovery = None;
                    if let Some(reason) = reason.filter(|reason| *reason != "stale") {
                        images.mark_presentation_failed(&key, generation, raster, sequence, reason);
                        recovery = (reason == "notFound").then_some(reason);
                    } else if stale_raster && declared() {
                        recovery = Some("staleRaster");
                    }
                    if let Some(recovery) = recovery
                        && let Err(error) = recover(recovery)
                    {
                        log_error(
                            "image recovery",
                            format!(
                                "surface={} name={} reason={} error={}",
                                key.0, name, recovery, error
                            ),
                        );
                    }

                    let response = match reason {
                        None => {
                            if images.mark_presented(&key, generation, raster, sequence) {
                                presented();
                            } else {
                                crate::application_log::log_info(
                                    "image present",
                                    format!(
                                        "presented frame did not advance the region: surface={} name={name} generation={generation} raster={raster} sequence={sequence} current {}",
                                        key.0,
                                        images.frame_state(&key)
                                    ),
                                );
                            }
                            if images.leased(&key) {
                                leased_reply(&name, generation, raster, sequence)
                            } else {
                                after_present(Ok(()), &name, generation, raster, sequence)
                            }
                        }
                        Some(reason) => {
                            after_present(Err(reason), &name, generation, raster, sequence)
                        }
                    };
                    log_answer_error(
                        &format!("image response {name}"),
                        send_response(&name, response),
                    );
                }
                Err(_) => {
                    log_refused_frame(
                        surface,
                        sender,
                        images,
                        &name,
                        generation,
                        raster,
                        sequence,
                        "notAttached",
                    );
                    let response =
                        after_present(Err("notAttached"), &name, generation, raster, sequence);
                    log_answer_error(
                        &format!("image notAttached {name}"),
                        send_response(&name, response),
                    );
                }
            }
            true
        }
    }
}

/// Records the error of an answer to a frame: an answer that cannot reach a sidecar that ended needs no receiver,
/// because the frames of a sidecar end with its process, and any other failure is an error.
fn log_answer_error(place: &str, result: Result<(), crate::sidecars::ResponseError>) {
    match result {
        Ok(()) => {}
        Err(crate::sidecars::ResponseError::Ended(error)) => {
            crate::application_log::log_info(place, format!("not sent: {error}"))
        }
        Err(crate::sidecars::ResponseError::Failed(error)) => log_error(place, error),
    }
}

/// Records a frame that the host rejected together with the rejection reason and the current frame state of the region.
/// An unsupported frame is a defect of the sidecar, so it is an error, and a detached or replaced frame is a normal
/// race, so it is an observation.
#[allow(clippy::too_many_arguments)]
fn log_refused_frame(
    surface: &str,
    sender: &str,
    images: &Images,
    name: &str,
    generation: u64,
    raster: u64,
    sequence: i32,
    reason: &str,
) {
    let level = if reason == "unsupported" {
        "error"
    } else {
        "info"
    };
    crate::application_log::log_record(
        level,
        "host",
        "image frame",
        format!(
            "surface={surface} name={name} sender={sender} generation={generation} raster={raster} sequence={sequence} refused: {reason} current {}",
            images.frame_state(&(surface.to_string(), name.to_string()))
        ),
    );
}

/// Converts the detail of a frame that could not be presented into the response reason and the log line. A replaced
/// frame (stale, notAttached, staleRaster ...) is an invalidated frame and not a presentation failure, so the second
/// value is true. current is the current frame state of the failed region and is kept only in the line of a
/// presentation failure.
#[allow(clippy::too_many_arguments)]
pub fn presentation_outcome(
    surface: &str,
    name: &str,
    generation: u64,
    raster: u64,
    sequence: i32,
    token: u32,
    detail: &str,
    current: &str,
) -> (&'static str, bool, crate::application_log::Entry) {
    let frame = format!(
        "surface={surface} name={name} generation={generation} raster={raster} sequence={sequence} token={token} reason={detail}"
    );
    let reason = match detail {
        "stale" | "notAttached" => "stale",
        detail if detail.starts_with("staleRaster") => "stale",
        "notFound" => "notFound",
        "forbidden" => "forbidden",
        "size" => "size",
        "scale" => "scale",
        "unsupported" => "unsupported",
        _ => "presentFailed",
    };
    if reason == "stale" {
        return (
            reason,
            true,
            crate::application_log::Entry::new(
                "info",
                "host",
                "image present",
                format!("frame invalidated before native presentation: {frame}"),
            ),
        );
    }
    (
        reason,
        false,
        crate::application_log::Entry::new(
            "error",
            "host",
            "image present",
            format!("{frame} current {current}"),
        ),
    )
}

/// The refusal of an image present that the stop of the sidecars ended (docs/spec/sidecars.md#declaration-and-startup).
pub(crate) const PRESENTS_REFUSED: &str = "the host is stopping its sidecars";

/// The image presents of the sidecars that wait for the main thread. The stop of the sidecars refuses each of them and each
/// later one, so a read thread of a sidecar never waits for the main thread while the main thread runs the stop
/// (docs/spec/sidecars.md#declaration-and-startup).
#[derive(Default)]
pub(crate) struct Presents(Mutex<PresentsState>);

#[derive(Default)]
struct PresentsState {
    refused: bool,
    next: u64,
    waiting: HashMap<u64, Arc<PresentAnswer>>,
}

/// The one answer of a present: the result of the presentation on the main thread, the refusal of the stop, or the end of
/// a presentation that the main thread dropped without running it, whichever comes first.
#[derive(Default)]
struct PresentAnswer {
    answer: Mutex<Option<Result<(), String>>>,
    answered: Condvar,
}

impl PresentAnswer {
    /// Gives the answer, and returns false when the present had its answer already.
    fn give(&self, answer: Result<(), String>) -> bool {
        let mut slot = self
            .answer
            .lock()
            // default: a lock that a panicking thread poisoned still holds the answer, which is set once; the panic hook
            // records the panic.
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if slot.is_some() {
            return false;
        }
        *slot = Some(answer);
        self.answered.notify_all();
        true
    }

    /// Waits for the answer.
    fn take(&self) -> Result<(), String> {
        let mut slot = self
            .answer
            .lock()
            // default: a lock that a panicking thread poisoned still holds the answer, which is set once; the panic hook
            // records the panic.
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            if let Some(answer) = slot.take() {
                // The slot keeps an answer so that a later answer is a late one.
                *slot = Some(Ok(()));
                return answer;
            }
            slot = self
                .answered
                .wait(slot)
                // default: a lock that a panicking thread poisoned still holds the answer, which is set once; the panic
                // hook records the panic.
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }
}

/// The presentation that the main thread runs; one that is dropped without running ends its present.
struct PresentWork {
    work: Box<dyn Fn() -> Result<(), String> + Send>,
    answer: Arc<PresentAnswer>,
}

impl PresentWork {
    fn run(self) {
        let result = (self.work)();
        if !self.answer.give(result.clone()) {
            match result {
                Err(error) => log_error("image present", error),
                Ok(()) => crate::application_log::log_info(
                    "image present",
                    "native result arrived after its request ended",
                ),
            }
        }
    }
}

impl Drop for PresentWork {
    fn drop(&mut self) {
        // A presentation that ran gave its answer already, so this answer only ends one that did not run.
        self.answer.give(Err(
            "native image presentation result: the main thread dropped the presentation"
                .to_string(),
        ));
    }
}

impl Presents {
    fn lock(&self) -> std::sync::MutexGuard<'_, PresentsState> {
        self.0
            .lock()
            // default: a lock that a panicking thread poisoned still holds the waiting presents, which the call amends;
            // the panic hook records the panic.
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Registers the answer of a present, or refuses it when the presents are refused.
    fn begin(&self, answer: Arc<PresentAnswer>) -> Result<u64, String> {
        let mut state = self.lock();
        if state.refused {
            return Err(PRESENTS_REFUSED.to_string());
        }
        state.next += 1;
        let id = state.next;
        state.waiting.insert(id, answer);
        Ok(id)
    }

    fn end(&self, id: u64) {
        self.lock().waiting.remove(&id);
    }

    /// Refuses each waiting present and each later one. A present whose answer already arrived keeps that answer.
    pub(crate) fn refuse(&self) {
        let waiting = {
            let mut state = self.lock();
            state.refused = true;
            std::mem::take(&mut state.waiting)
        };
        for (_, answer) in waiting {
            answer.give(Err(PRESENTS_REFUSED.to_string()));
        }
    }
}

/// Runs an image presentation selected by the sidecar frame handler. The answer is the result of the presentation on the
/// main thread, or the refusal of presents when the stop of the sidecars comes first.
pub(crate) fn present_on_ui(
    work: Box<dyn Fn() -> Result<(), String> + Send>,
    enqueue: impl FnOnce(Box<dyn FnOnce() + Send>) -> Result<(), String>,
    presents: &Presents,
) -> Result<(), String> {
    let answer = Arc::new(PresentAnswer::default());
    let id = presents.begin(Arc::clone(&answer))?;
    let present = PresentWork {
        work,
        answer: Arc::clone(&answer),
    };
    let result = enqueue(Box::new(move || present.run())).and_then(|()| answer.take());
    presents.end(id);
    result
}
