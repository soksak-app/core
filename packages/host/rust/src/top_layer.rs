//! The top layer of a window above its surface hosts ([top layer](../../../../docs/spec/native-surfaces.md#top-layer)).
//!
//! The check of the items of a layout request, the hit test of a point against them and the state of the top layer of a
//! window are one implementation here and one in the Go language host library, which `docs/spec/cases/top-layer.json` holds
//! equal.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock, PoisonError};

use serde::{Deserialize, Serialize};

use crate::application_log::log_failure;
use crate::platform::{Handle, TopLayerPlatform};
use crate::surfaces::Rect;

/// An item of the member `topLayer` of a layout request: the bounds of one drawn object of the top layer, in the coordinates
/// of the surface rectangles, with the corner radius of the object in points. Its draw area is that shape; its input area is the
/// same shape unless `input` is false, so an item of no input is drawn and takes no point.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TopLayerItem {
    pub id: String,
    pub rect: Rect,
    pub radius: f64,
    /// `Some(false)` for an item of no input, and `None` or `Some(true)` for an item that takes input; the status writes it only
    /// when false.
    #[serde(default, skip_serializing_if = "takes_input_field")]
    pub input: Option<bool>,
}

impl TopLayerItem {
    /// takes_input tells whether the input area of the item is its shape.
    pub fn takes_input(&self) -> bool {
        // default: an item without input takes input, as every item did before items of no input.
        // default: old layout statuses omit input and their items remain interactive.
        self.input.unwrap_or(true)
    }
}

/// takes_input_field tells whether the field input of an item leaves the item taking input, which the status does not write.
fn takes_input_field(input: &Option<bool>) -> bool {
    // default: an omitted status field preserves the historical interactive behavior.
    input.unwrap_or(true)
}

/// check refuses the items of a layout request before its transaction begins: an id that is empty or repeated, a rectangle
/// that is not finite or is empty, and a radius that is negative or not finite, with the texts of the Go host.
pub fn check(items: &[TopLayerItem]) -> Result<(), String> {
    let mut seen = HashSet::new();
    for item in items {
        let id = &item.id;
        if id.is_empty() || !seen.insert(id.as_str()) {
            return Err(format!("top layer item \"{id}\" is empty or repeated"));
        }
        let r = item.rect;
        if [r.x, r.y, r.w, r.h].iter().any(|value| !value.is_finite()) {
            return Err(format!(
                "top layer item \"{id}\" geometry must contain finite numbers"
            ));
        }
        if r.w <= 0.0 || r.h <= 0.0 {
            return Err(format!("top layer item \"{id}\" rectangle is empty"));
        }
        if !item.radius.is_finite() || item.radius < 0.0 {
            return Err(format!(
                "top layer item \"{id}\" radius {} is not a finite number from 0",
                go_number(item.radius)
            ));
        }
    }
    Ok(())
}

/// go_number writes a number as the verb `%v` of Go writes a float64, so a refusal reads the same in both hosts: `+Inf`,
/// `-Inf` and `NaN`, the shortest digits without an exponent from 1e-4 up to below 1e6, and an exponent with a sign and at least
/// two digits outside that range.
fn go_number(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "+Inf" } else { "-Inf" }.into();
    }
    let scientific = format!("{value:e}");
    let (mantissa, exponent) = scientific
        .split_once('e')
        .expect("an exponent form holds an e");
    let exponent: i32 = exponent.parse().expect("the exponent is a number");
    if value == 0.0 || (-4..6).contains(&exponent) {
        return format!("{value}");
    }
    let sign = if exponent < 0 { '-' } else { '+' };
    format!("{mantissa}e{sign}{:02}", exponent.abs())
}

/// hit tells whether the point (x, y) of the window goes to the top layer: whether it lies inside the input area of one of the
/// items.
pub fn hit(items: &[TopLayerItem], x: f64, y: f64) -> bool {
    items
        .iter()
        .any(|item| item.takes_input() && holds(item, x, y))
}

/// input_area returns the items that take input, the input area of the layer that the hit test or the input region of a
/// platform takes; the layer draws every item.
pub fn input_area(items: &[TopLayerItem]) -> Vec<TopLayerItem> {
    items
        .iter()
        .filter(|item| item.takes_input())
        .cloned()
        .collect()
}

/// holds tells whether the point lies inside the shape of the item, its draw area: in its rectangle, with the left and top edges inside and the right
/// and bottom edges outside, and, in a corner square whose side is the radius limited to half the shorter side, within the
/// radius of the centre of that corner.
pub fn holds(item: &TopLayerItem, x: f64, y: f64) -> bool {
    let r = item.rect;
    if x < r.x || y < r.y || x >= r.x + r.w || y >= r.y + r.h {
        return false;
    }
    let radius = item.radius.min(r.w.min(r.h) / 2.0);
    let cx = if x < r.x + radius {
        r.x + radius
    } else if x >= r.x + r.w - radius {
        r.x + r.w - radius
    } else {
        return true;
    };
    let cy = if y < r.y + radius {
        r.y + radius
    } else if y >= r.y + r.h - radius {
        r.y + r.h - radius
    } else {
        return true;
    };
    let (dx, dy) = (x - cx, y - cy);
    dx * dx + dy * dy <= radius * radius
}

/// The top layer of a framework that draws it itself, which takes the place of the platform for the top layer of every window.
pub type Provider = &'static (dyn TopLayerPlatform + Send + Sync);

/// The provider of the framework, given once at the start of the application.
static PROVIDER: OnceLock<Provider> = OnceLock::new();

/// provide gives the host library the top layer of a framework that draws it itself, such as the second GPUI window of the
/// gpuikit adapter on Linux; it is given once, before the first window opens.
pub fn provide(provider: Provider) -> Result<(), String> {
    PROVIDER
        .set(provider)
        .map_err(|_| "the top layer has a provider already".to_string())
}

/// provided is the provider of the framework, when one was given.
pub(crate) fn provided() -> Option<&'static dyn TopLayerPlatform> {
    PROVIDER
        .get()
        .map(|provider| *provider as &dyn TopLayerPlatform)
}

/// platform_of is what makes the top layer of a window: the provider of the framework when one was given, else the platform.
pub(crate) fn platform_of<'a>(
    provider: Option<&'a dyn TopLayerPlatform>,
    platform: &'a dyn TopLayerPlatform,
) -> &'a dyn TopLayerPlatform {
    // default: a framework without its own provider makes the top layer with the platform of the host.
    provider.unwrap_or(platform)
}

/// The top layer of a window: whether it exists and the items of the last applied request, which the facts of the window
/// and the hit test read.
#[derive(Debug, Default)]
pub struct State {
    pub exists: bool,
    pub items: Vec<TopLayerItem>,
}

impl State {
    /// apply takes the items of a checked request and tells whether the request creates the top layer: the first request
    /// that holds an item creates it, and the window keeps it, empty when a request holds none, until it closes.
    pub fn apply(&mut self, items: Vec<TopLayerItem>) -> bool {
        let creates = !self.exists && !items.is_empty();
        self.exists |= creates;
        self.items = items;
        creates
    }
}

/// The top layer of one window and its native layer once it exists. The main thread uses it inside the layout transaction and
/// at the close of the window, and the status reads it.
#[derive(Debug, Default)]
pub(crate) struct Layer(Mutex<Held>);

#[derive(Debug, Default)]
struct Held {
    state: State,
    native: Option<Handle>,
    /// The layer web view of a page host that the platform adopted, which is the native layer from the first item on.
    page: Option<Handle>,
}

impl Layer {
    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        // default: a lock that a panicking thread poisoned still holds the top layer of the window, which the next request
        // amends; the panic hook records the panic.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// set_page gives the layer the adopted layer web view of a page host (top_layer_page.rs); the request that creates the top
    /// layer takes it in place of a creation of the platform.
    pub(crate) fn set_page(&self, layer: Handle) {
        self.held().page = Some(layer);
    }
}

/// The member `topLayer` of the status of a window: the items of the last applied request and whether the system shows the
/// alpha of the layer ([methods](../../../../docs/spec/exposure.md#methods)).
#[derive(Debug, Serialize)]
pub struct Status {
    pub items: Vec<TopLayerItem>,
    pub blended: bool,
}

/// apply applies the checked items of a request to the top layer of window on the main thread, inside the layout
/// transaction: the request that creates the top layer creates the native layer, and once the layer exists every request
/// gives it its items, an empty list included. A refused creation is the error of the transaction and leaves no top layer.
pub(crate) fn apply<P: TopLayerPlatform + ?Sized>(
    layer: &Layer,
    platform: &P,
    window: Handle,
    items: &[TopLayerItem],
) -> Result<(), String> {
    let mut held = layer.held();
    if !held.state.exists && !items.is_empty() {
        let native = match held.page {
            Some(page) => page,
            None if platform.draws_page_top_layer() => {
                return Err("top layer: the top layer document is not drawn".to_string());
            }
            None => platform
                .create_top_layer(window)
                .map_err(|error| format!("top layer: {error}"))?,
        };
        held.native = Some(native);
    }
    held.state.apply(items.to_vec());
    match held.native {
        Some(native) => platform.set_top_layer_items(native, items),
        None => Ok(()),
    }
}

/// close removes the native layer of a closed window once; a window without a top layer has nothing to remove.
pub(crate) fn close<P: TopLayerPlatform + ?Sized>(layer: &Layer, platform: &P) {
    let mut held = layer.held();
    if let Some(native) = held.native.take().or(held.page) {
        log_failure("top layer", platform.destroy_top_layer(native));
    }
    held.page = None;
    held.state = State::default();
}

/// status is the member `topLayer` of the status of the window: `None` before the top layer exists.
pub(crate) fn status<P: TopLayerPlatform + ?Sized>(layer: &Layer, platform: &P) -> Option<Status> {
    let held = layer.held();
    let native = held.native?;
    Some(Status {
        items: held.state.items.clone(),
        blended: platform.top_layer_blended(native),
    })
}

/// window_status is the member `topLayer` of the status of a window whose frontend states own through
/// [`crate::framework::Frontend::top_layer`]: the top layer of the frontend when it states its own, as the mygo workbench does,
/// and otherwise that of the host ([top layer](../../../../docs/spec/native-surfaces.md#top-layer)).
pub(crate) fn window_status<P: TopLayerPlatform + ?Sized>(
    own: Option<Option<Status>>,
    layer: &Layer,
    platform: &P,
) -> Option<Status> {
    match own {
        Some(own) => own,
        None => status(layer, platform),
    }
}

/// owner is the answer of `host.hit` for the point (x, y) of the window of layer: the workbench of the top layer for a point that
/// goes to it, and `None` for every other point, which answers as without the top layer.
/// The point is in window coordinates, and the platform names the origin of the items in them.
pub(crate) fn owner<P: TopLayerPlatform + ?Sized>(
    layer: &Layer,
    platform: &P,
    x: f64,
    y: f64,
) -> Option<serde_json::Value> {
    let held = layer.held();
    let (left, top) = held
        .native
        .map_or((0.0, 0.0), |native| platform.top_layer_origin(native));
    hit(&held.state.items, x - left, y - top)
        .then(|| serde_json::json!({"kind": "workbench", "topLayer": true}))
}

#[cfg(test)]
#[path = "top_layer_test.rs"]
mod top_layer_test;
