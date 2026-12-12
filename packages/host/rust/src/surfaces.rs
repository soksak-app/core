//! Surface synchronization, presentation check, placement and surface input delivery.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::framework::{Manager, Webview, Window};
use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use crate::application_log::{log_error, log_failure};
use crate::documents;
use crate::exposure;
use crate::images;
use crate::platform::{self, Handle};
use crate::presentation_wait::ViewPlacement;
use crate::sidecars::WindowSidecars;
use crate::view_lifecycle::ViewLifecycle;
use crate::windows::{
    Chrome, NativeFailure, TitlebarChange, cancel_window_layout_ticket, emit_window, native_owner,
    restore_titlebar, titlebar_chrome, validate_titlebar_height, window_data, with_native_owner,
};

/// The script that the surface webviews run before the document.
pub(crate) struct Background;

/// One surface that the page declared. The coordinates are CSS pixels relative to the page viewport.
#[derive(Clone, Debug, Deserialize)]
struct SurfaceRequest {
    id: String,
    /// The layer of the seat of the surface, which the check requires to be 10, 20 or 30
    /// (docs/spec/native-surfaces.md#surface-host-container).
    #[serde(default)]
    layer: Option<i64>,
    /// The number that the workbench gave a layer at its last raise, 0 for a surface that was never raised; a change of it puts the
    /// surface host at the top of its layer (docs/spec/native-surfaces.md#surface-host-container). It is read as a number, so a raise
    /// that is no whole number is refused by the check and not by the decoding.
    #[serde(default)]
    raise: f64,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    visible: bool,
    /// Shows whether the page requested to dim this surface.
    dim: bool,
    /// The id of the plugin that owns the surface. A document region opens the plugin document of that plugin.
    plugin: String,
    composition: SurfaceComposition,
    /// The start values of the view of a view surface, which the host injects as window.sokSurface before the page runs
    /// (docs/spec/native-surfaces.md#view-surfaces). A surface of another composition carries none.
    #[serde(default)]
    start: Option<ViewStartRequest>,
    /// The programs that the plugin declares, by name (docs/spec/plugins.md#pluginjson). The member is absent for a plugin that
    /// declares none, which is the empty object.
    #[serde(default = "no_programs")]
    programs: serde_json::Value,
}

/// The programs of a surface request that carries no `programs` member.
fn no_programs() -> serde_json::Value {
    serde_json::json!({})
}

#[derive(Clone, Debug)]
pub(crate) struct Surface {
    id: String,
    layer: Option<i64>,
    raise: f64,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    visible: bool,
    dim: bool,
    plugin: String,
    composition: SurfaceComposition,
    start: Option<ViewStart>,
    programs: crate::program_run::Declarations,
}

impl Surface {
    /// The layer of the seat of the surface, 10, 20 or 30, or the refusal of a surface without it
    /// (docs/spec/native-surfaces.md#surface-host-container).
    fn seat_layer(&self) -> Result<u8, String> {
        match self.layer {
            Some(10) => Ok(10),
            Some(20) => Ok(20),
            Some(30) => Ok(30),
            _ => Err(format!("surface {} needs the layer 10, 20 or 30", self.id)),
        }
    }

    /// The raise of the surface, a whole number of 0 or more, or the refusal of another number
    /// (docs/spec/native-surfaces.md#surface-host-container).
    fn seat_raise(&self) -> Result<u64, String> {
        if self.raise >= 0.0 && self.raise.fract() == 0.0 && self.raise <= u64::MAX as f64 {
            Ok(self.raise as u64)
        } else {
            Err(format!("surface {} needs a raise of 0 or more", self.id))
        }
    }
}

/// Gives the surface host of the surface `id` its `layer` and its `raise`: a new layer puts the host at the top of that layer through
/// `set` and takes the raise with it, and a raise that changed in the same layer puts the host there through `lift`. `taken` keeps only
/// what the platform took, so a refused layer or raise is given again by the next request
/// (docs/spec/native-surfaces.md#surface-host-container).
pub(crate) fn take_seat(
    taken: &mut HashMap<String, (u8, u64)>,
    id: &str,
    layer: u8,
    raise: u64,
    set: impl FnOnce(u8) -> Result<(), String>,
    lift: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    match taken.get(id) {
        Some(&(held, lifted)) if held == layer => {
            if lifted == raise {
                return Ok(());
            }
            lift()?;
        }
        _ => set(layer)?,
    }
    taken.insert(id.to_string(), (layer, raise));
    Ok(())
}

/// Returns the start values that the view of surface uses: those of the request or, when the request
/// carries none, those that the host holds (docs/spec/native-surfaces.md#view-surfaces).
pub(crate) fn view_start_of(
    lifecycle: &ViewLifecycle,
    surface: &Surface,
) -> Result<Arc<ViewStart>, String> {
    if surface.composition.kind != "view" {
        return Ok(Arc::new(ViewStart::default()));
    }
    match &surface.start {
        Some(start) => Ok(Arc::new(start.clone())),
        None => lifecycle
            .spec(&surface.id)
            .map(|spec| spec.start)
            .ok_or_else(|| format!("surface {:?}: view start is missing", surface.id)),
    }
}

/// The project that the window shows, as the id and the canonical root of the project (docs/spec/plugins.md#tab-reports).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SurfaceProject {
    pub(crate) id: String,
    pub(crate) root: String,
}

/// The start values of a view (docs/spec/native-surfaces.md#view-surfaces): the members of the surface context that the page
/// receives at start, which the host injects as window.sokSurface before the page of the view runs.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct ViewStart {
    #[serde(default)]
    pub(crate) params: Option<Value>,
    /// The origin as the page sent it, kept raw so that a missing origin and a null origin are refused alike
    /// (view_origin_directory); the Go host runs the same check.
    #[serde(default, deserialize_with = "present_value")]
    pub(crate) origin: Option<Value>,
    #[serde(default)]
    pub(crate) project: Option<SurfaceProject>,
    #[serde(default)]
    pub(crate) declarations: Option<Value>,
    /// The diagnostic declaration of the plugin or null, kept raw so that a missing value is refused (check_view_diagnostics);
    /// the Go host runs the same check.
    #[serde(default, deserialize_with = "present_value")]
    pub(crate) diagnostics: Option<Value>,
    /// The section of the view or null, kept raw so that a missing section is refused (check_view_section); the Go host runs the
    /// same check.
    #[serde(default, deserialize_with = "present_value")]
    pub(crate) section: Option<Value>,
    /// The dialog {name, opener} of the view or null, kept raw so that a missing dialog is refused (check_view_dialog,
    /// docs/spec/plugins.md#dialogs); the Go host runs the same check.
    #[serde(default, deserialize_with = "present_value")]
    pub(crate) dialog: Option<Value>,
    /// "plugin" when the view shares the WebContent process of the other views of its plugin and "view" when it starts its own
    /// (docs/spec/plugin-processes.md#view-processes); the Go host runs the same check (checkViewProcess).
    #[serde(default)]
    pub(crate) process: Option<String>,
    /// The icon of the plugin of a tab view, a text, or null or absent for every other view, kept raw so that a value of another
    /// type is refused (check_view_icon); the Go host runs the same check.
    #[serde(default)]
    pub(crate) icon: Option<Value>,
}

impl ViewStart {
    /// Whether the start values are those of a dialog surface: a dialog other than null, which a dialog and a modal carry as
    /// `{name, opener}` (docs/spec/plugins.md#dialogs).
    pub fn is_dialog(&self) -> bool {
        self.dialog.as_ref().is_some_and(|dialog| !dialog.is_null())
    }
}

/// The wire start values of a view. `declarations` is an index into the request-local table and has no default, so a
/// missing, null, non-integer, negative or nested legacy value is refused before sync can mutate surfaces.
#[derive(Clone, Debug)]
struct ViewStartRequest {
    params: Option<Value>,
    origin: Option<Value>,
    project: Option<SurfaceProject>,
    declarations: u64,
    diagnostics: Option<Value>,
    section: Option<Value>,
    dialog: Option<Value>,
    process: Option<String>,
    icon: Option<Value>,
}

impl<'de> Deserialize<'de> for ViewStartRequest {
    /// Reads the start values as a map, so that the host call decoder, which skips a null member of a struct, keeps a null
    /// origin, diagnostics, section and dialog as present values; the Wails host keeps them raw (ViewStart).
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Fields;
        impl<'de> Visitor<'de> for Fields {
            type Value = ViewStartRequest;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("the start values of a view")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut params = None;
                let mut origin = None;
                let mut project = None;
                let mut declarations = None;
                let mut diagnostics = None;
                let mut section = None;
                let mut dialog = None;
                let mut process = None;
                let mut icon = None;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "params" => params = map.next_value::<Option<Value>>()?,
                        "origin" => origin = Some(map.next_value::<Value>()?),
                        "project" => project = map.next_value::<Option<SurfaceProject>>()?,
                        "declarations" => declarations = Some(map.next_value::<u64>()?),
                        "diagnostics" => diagnostics = Some(map.next_value::<Value>()?),
                        "section" => section = Some(map.next_value::<Value>()?),
                        "dialog" => dialog = Some(map.next_value::<Value>()?),
                        "process" => process = map.next_value::<Option<String>>()?,
                        "icon" => icon = map.next_value::<Option<Value>>()?,
                        _ => {
                            map.next_value::<de::IgnoredAny>()?;
                        }
                    }
                }
                Ok(ViewStartRequest {
                    params,
                    origin,
                    project,
                    declarations: declarations
                        .ok_or_else(|| de::Error::missing_field("declarations"))?,
                    diagnostics,
                    section,
                    dialog,
                    process,
                    icon,
                })
            }
        }
        deserializer.deserialize_map(Fields)
    }
}

/// Keeps a present value, null included, so that an absent field and a null field are told apart.
fn present_value<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

/// The directory that the origin of the view of surface records, or None when it records none. The origin is required and has
/// the one form {"directory": path} or {"directory": null}; any other value is refused with its reason
/// (docs/spec/native-surfaces.md#view-surfaces).
pub(crate) fn view_origin_directory(
    surface: &str,
    origin: Option<&Value>,
) -> Result<Option<String>, String> {
    let Some(origin) = origin else {
        return Err(format!("surface {surface:?}: view start origin is missing"));
    };
    let malformed = || {
        format!("surface {surface:?}: view start origin is not {{directory}} with a path or null")
    };
    // default: a value that is not an object of one member, or whose directory is not a string or null, has the form error.
    let fields = origin
        .as_object()
        .filter(|fields| fields.len() == 1)
        .ok_or_else(malformed)?;
    match fields.get("directory") {
        Some(Value::Null) => Ok(None),
        Some(Value::String(path)) if path.is_empty() => Err(format!(
            "surface {surface:?}: view start origin directory is empty"
        )),
        Some(Value::String(path)) if !is_absolute_path(path) => Err(format!(
            "surface {surface:?}: view start origin directory is not an absolute path"
        )),
        Some(Value::String(path)) => Ok(Some(path.clone())),
        _ => Err(malformed()),
    }
}

/// Whether a view origin directory is an absolute path of a POSIX system or of Windows (docs/spec/hosts.md#absolute-paths): it
/// starts with `/` but not with `//` or `/<letter>:`, or with a drive letter, `:` and a separator, or with `\\` and a name, and it
/// holds no NUL byte. The rule is a text rule, so every host and the page apply the same test on every system; the page cannot
/// name the system of the host. The Go host runs the same test (absolutePath), and the page runs `isAbsolutePath` of plugin-api.
fn is_absolute_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    if path.contains('\0') {
        return false;
    }
    if bytes.first() == Some(&b'/') {
        let drive_url = bytes.len() >= 3 && bytes[1].is_ascii_alphabetic() && bytes[2] == b':';
        return !path.starts_with("//") && !drive_url;
    }
    let drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    let share = bytes.len() >= 3
        && bytes[0] == b'\\'
        && bytes[1] == b'\\'
        && !matches!(bytes[2], b'\\' | b'/');
    drive || share
}

/// Checks the start values of the view of the surface (docs/spec/native-surfaces.md#view-surfaces).
fn validate_view_start(surface: &str, start: &ViewStart) -> Result<(), String> {
    if let Some(project) = &start.project {
        if project.id.is_empty() {
            return Err(format!(
                "surface {surface:?}: view start project id is empty"
            ));
        }
        if project.root.is_empty() {
            return Err(format!(
                "surface {surface:?}: view start project root is empty"
            ));
        }
    }
    if start
        .declarations
        .as_ref()
        .is_some_and(|declarations| !declarations.is_object())
    {
        return Err(format!(
            "surface {surface:?}: view start declarations are not an object"
        ));
    }
    view_origin_directory(surface, start.origin.as_ref())?;
    check_view_diagnostics(surface, start.diagnostics.as_ref())?;
    check_view_section(surface, start.section.as_ref())?;
    check_view_dialog(surface, start.section.as_ref(), start.dialog.as_ref())?;
    check_view_icon(surface, start.icon.as_ref())?;
    check_view_process(surface, start.process.as_deref())
}

/// Checks the icon of the start values of the view of surface: it is optional, and it is a text or null
/// (docs/spec/native-surfaces.md#view-surfaces).
pub(crate) fn check_view_icon(surface: &str, icon: Option<&Value>) -> Result<(), String> {
    match icon {
        // default: the icon is an optional start value; a view without it starts with the icon null.
        None | Some(Value::Null | Value::String(_)) => Ok(()),
        Some(_) => Err(format!(
            "surface {surface:?}: view start icon is not a text"
        )),
    }
}

/// Checks the process of the start values of the view of surface: it is required and is "plugin" or "view"
/// (docs/spec/plugin-processes.md#view-processes).
pub(crate) fn check_view_process(surface: &str, process: Option<&str>) -> Result<(), String> {
    match process {
        Some("plugin" | "view") => Ok(()),
        Some(other) => Err(format!(
            "surface {surface:?}: view start process {other:?} is not plugin or view"
        )),
        None => Err(format!(
            "surface {surface:?}: view start process \"\" is not plugin or view"
        )),
    }
}

/// Checks the diagnostic declaration of the start values of the view of surface: it is required, and it is an object or null
/// (docs/spec/native-surfaces.md#view-surfaces).
pub(crate) fn check_view_diagnostics(
    surface: &str,
    diagnostics: Option<&Value>,
) -> Result<(), String> {
    match diagnostics {
        None => Err(format!(
            "surface {surface:?}: view start diagnostics is missing"
        )),
        Some(Value::Null | Value::Object(_)) => Ok(()),
        Some(_) => Err(format!(
            "surface {surface:?}: view start diagnostics is not an object or null"
        )),
    }
}

/// Checks the section of the start values of the view of surface: it is required, and it is null or an object with exactly a
/// non-empty id, a non-empty sidebar and a card that is a non-empty text or null (docs/spec/native-surfaces.md#view-surfaces).
pub(crate) fn check_view_section(surface: &str, section: Option<&Value>) -> Result<(), String> {
    let Some(section) = section else {
        return Err(format!(
            "surface {surface:?}: view start section is missing"
        ));
    };
    if section.is_null() {
        return Ok(());
    }
    let malformed =
        || format!("surface {surface:?}: view start section is not {{id, sidebar, card}}");
    let fields = section
        .as_object()
        .filter(|fields| fields.len() == 3)
        .ok_or_else(malformed)?;
    let non_empty_text = |key: &str| {
        fields
            .get(key)
            .and_then(Value::as_str)
            .is_some_and(|text| !text.is_empty())
    };
    let card_ok = match fields.get("card") {
        Some(Value::Null) => true,
        Some(Value::String(card)) => !card.is_empty(),
        _ => false,
    };
    if non_empty_text("id") && non_empty_text("sidebar") && card_ok {
        Ok(())
    } else {
        Err(malformed())
    }
}

/// Checks the dialog of the start values of the view of surface: it is required, it is null or an object with exactly a non-empty
/// name and a non-empty opener, and a view with a section has no dialog (docs/spec/plugins.md#dialogs). The section has been checked.
pub(crate) fn check_view_dialog(
    surface: &str,
    section: Option<&Value>,
    dialog: Option<&Value>,
) -> Result<(), String> {
    let Some(dialog) = dialog else {
        return Err(format!("surface {surface:?}: view start dialog is missing"));
    };
    if dialog.is_null() {
        return Ok(());
    }
    let non_empty_text = |fields: &serde_json::Map<String, Value>, key: &str| {
        fields
            .get(key)
            .and_then(Value::as_str)
            .is_some_and(|text| !text.is_empty())
    };
    if !dialog.as_object().is_some_and(|fields| {
        fields.len() == 2 && non_empty_text(fields, "name") && non_empty_text(fields, "opener")
    }) {
        return Err(format!(
            "surface {surface:?}: view start dialog is not {{name, opener}}"
        ));
    }
    if section.is_some_and(|section| !section.is_null()) {
        return Err(format!(
            "surface {surface:?}: view start is a section and a dialog"
        ));
    }
    Ok(())
}

pub fn validate_rect(name: &str, x: f64, y: f64, w: f64, h: f64) -> Result<(), String> {
    if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() {
        return Err(format!("{name} geometry must contain finite numbers"));
    }
    if w < 0.0 || h < 0.0 {
        return Err(format!("{name} geometry must not have a negative size"));
    }
    Ok(())
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(crate) struct SurfaceRegion {
    pub(crate) name: String,
    pub(crate) kind: String,
    #[serde(default)]
    pub(crate) sidecar: String,
    /// The presentation mode of an image region, copy or lease (docs/spec/native-surfaces.md#image-regions).
    #[serde(default)]
    pub(crate) present: String,
    pub(crate) input: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct SurfaceComposition {
    pub(crate) kind: String,
    /// The surface of the ui of the plugin that a spec composition draws (docs/spec/plugin-ui.md#declaration).
    #[serde(default)]
    pub(crate) ui: String,
    /// The page of a view composition: a path inside the plugin release (docs/spec/plugins.md#view-surfaces).
    #[serde(default)]
    pub(crate) page: String,
    #[serde(default)]
    pub(crate) regions: Vec<SurfaceRegion>,
    pub(crate) overlays: Option<Vec<String>>,
}

impl SurfaceComposition {
    /// Reports whether the composition declares an image region, which takes the keys of its surface.
    pub(crate) fn declares_image_region(&self) -> bool {
        self.regions.iter().any(|region| region.kind == "image")
    }
}

#[derive(Debug, Deserialize)]
pub struct CompositionDeclareRequest {
    pub(crate) surface: String,
    /// The id of the plugin whose page the surface shows.
    pub(crate) plugin: String,
    pub(crate) composition: SurfaceComposition,
}

fn valid_composition_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .enumerate()
            .all(|(i, ch)| ch.is_ascii_lowercase() || ch.is_ascii_digit() || (i > 0 && ch == '-'))
}

/// Reports whether page is a path inside the plugin release: relative, with no empty, `.` or `..` segment, no `.binary` segment,
/// and the `.html` extension (docs/spec/plugins.md#view-surfaces).
fn valid_view_page(page: &str) -> bool {
    page.ends_with(".html")
        && page
            .split('/')
            .all(|segment| !matches!(segment, "" | "." | ".." | ".binary"))
}

/// Reports whether name is a name of ui.surfaces: ^[a-z][a-z0-9-]{0,63}$ (docs/spec/plugin-ui.md#declaration).
fn valid_spec_ui_name(name: &str) -> bool {
    name.len() <= 64
        && name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && name
            .bytes()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == b'-')
}

fn validate_composition(plugin: &str, composition: &SurfaceComposition) -> Result<(), String> {
    if composition.kind == "dom" || composition.kind == "hybrid" {
        return Err(format!(
            "plugin {plugin} surface composition: kind {} is removed; the composition takes kind view",
            composition.kind
        ));
    }
    if composition.kind == "spec" {
        // A spec surface is drawn by the renderer of the host and has no page (docs/spec/native-surfaces.md#view-surfaces).
        if !composition.page.is_empty()
            || !composition.regions.is_empty()
            || composition.overlays.is_some()
        {
            return Err("spec composition must be {kind, ui}".into());
        }
        if !valid_spec_ui_name(&composition.ui) {
            return Err(format!(
                "spec composition ui {:?} must match ^[a-z][a-z0-9-]{{0,63}}$",
                composition.ui
            ));
        }
        return Ok(());
    }
    if composition.kind != "view" {
        return Err("surface composition must be view or spec".into());
    }
    if !valid_view_page(&composition.page) {
        return Err(format!(
            "view composition page {:?} must be a path inside the plugin release that ends in .html",
            composition.page
        ));
    }
    validate_regions(composition)
}

/// Checks the names and kinds of the regions and overlays of a view composition.
fn validate_regions(composition: &SurfaceComposition) -> Result<(), String> {
    let mut seen = HashSet::new();
    for region in &composition.regions {
        if !valid_composition_name(&region.name) || !seen.insert(region.name.clone()) {
            return Err(format!(
                "invalid or duplicate composition name {:?}",
                region.name
            ));
        }
        match region.kind.as_str() {
            "document"
                if region.input == "native"
                    && region.sidecar.is_empty()
                    && region.present.is_empty() => {}
            "document" => {
                return Err(format!(
                    "document region {:?} must own native input",
                    region.name
                ));
            }
            "image" if region.input != "dom" || region.sidecar.is_empty() => {
                return Err(format!(
                    "image region {:?} requires DOM input and a sidecar",
                    region.name
                ));
            }
            "image" if !matches!(region.present.as_str(), "copy" | "lease") => {
                return Err(format!(
                    "image region {:?} declares present copy or lease",
                    region.name
                ));
            }
            "image" => {}
            _ => return Err(format!("unknown region kind {:?}", region.kind)),
        }
    }
    for overlay in composition.overlays.iter().flatten() {
        if !valid_composition_name(overlay) || !seen.insert(overlay.clone()) {
            return Err(format!("invalid or duplicate composition name {overlay:?}"));
        }
    }
    Ok(())
}

/// Checks that surface declares the region name of kind, and for an image region the sidecar, and returns the declared
/// presentation mode of the region, which is empty for a document region.
pub(crate) fn require_region(
    compositions: &Mutex<HashMap<String, SurfaceComposition>>,
    surface: &str,
    name: &str,
    kind: &str,
    sidecar: Option<&str>,
) -> Result<String, String> {
    // default: a lock that a panicking thread poisoned still holds the composition declarations, which are only read;
    // the panic hook records the panic.
    let all = compositions.lock().unwrap_or_else(PoisonError::into_inner);
    let composition = all
        .get(surface)
        .ok_or_else(|| format!("surface {surface:?} has no composition declaration"))?;
    let region = composition
        .regions
        .iter()
        .find(|region| region.name == name)
        .ok_or_else(|| format!("region {name:?} is not declared by surface {surface:?}"))?;
    if region.kind != kind {
        return Err(format!(
            "region {name:?} is declared as {}, not {kind}",
            region.kind
        ));
    }
    if let Some(sidecar) = sidecar
        && region.sidecar != sidecar
    {
        return Err(format!(
            "image {name:?} is not declared for sidecar {sidecar:?}"
        ));
    }
    Ok(region.present.clone())
}

/// Removes declarations owned by the page that is being replaced.
pub(crate) fn clear_page_compositions(
    compositions: &Mutex<HashMap<String, SurfaceComposition>>,
    plugins: &Mutex<HashMap<String, String>>,
) {
    // default: clearing both declaration maps is idempotent and restores the empty page state after a prior panic.
    let mut current_compositions = compositions.lock().unwrap_or_else(PoisonError::into_inner);
    // default: clearing both declaration maps is idempotent and restores the empty page state after a prior panic.
    let mut current_plugins = plugins.lock().unwrap_or_else(PoisonError::into_inner);
    current_compositions.clear();
    current_plugins.clear();
}

/// Registers the immutable composition contract before the surface places its first frame.
pub fn declare(webview: &Webview, request: CompositionDeclareRequest) -> Result<(), String> {
    workbench_declare(&webview.window(), request)
}

/// The declaration of [declare] for the workbench of window.
pub fn workbench_declare(
    window: &Window,
    request: CompositionDeclareRequest,
) -> Result<(), String> {
    if request.surface.is_empty() {
        return Err("composition declaration requires a surface".into());
    }
    if request.plugin.is_empty() {
        return Err(format!(
            "composition declaration of surface {:?} requires its plugin",
            request.surface
        ));
    }
    validate_composition(&request.plugin, &request.composition)?;
    let data = window_data(window)?;
    let mut all = data
        .compositions
        .lock()
        // default: a lock that a panicking thread poisoned still holds the composition declarations, which the declaration
        // replaces in one step; the panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner);
    let mut plugins = data
        .surface_plugins
        .lock()
        // default: a lock that a panicking thread poisoned still holds the surface plugins, which the declaration replaces in
        // one step; the panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(previous) = all.get(&request.surface) {
        if previous != &request.composition
            || plugins.get(&request.surface) != Some(&request.plugin)
        {
            return Err(format!(
                "surface {:?} changed its composition declaration",
                request.surface
            ));
        }
        return Ok(());
    }
    plugins.insert(request.surface.clone(), request.plugin);
    all.insert(request.surface, request.composition);
    Ok(())
}

/// Whether the surface is attached to this window. It is an error when the state of the window cannot be read.
pub(crate) fn surface_attached(window: &Window, surface: &str) -> Result<bool, String> {
    Ok(window_data(window)?
        .surface_hosts
        .lock()
        // default: a lock that a panicking thread poisoned still holds the surface registrations, which are only read; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .contains_key(surface))
}

pub(crate) fn surface_handle(window: &Window, surface: &str) -> Result<Handle, String> {
    held_surface(&window_data(window)?.surface_hosts, surface)
}

/// The handle of a surface that `hosts` holds. A surface that it does not hold is refused.
fn held_surface(hosts: &Mutex<HashMap<String, Handle>>, surface: &str) -> Result<Handle, String> {
    hosts
        .lock()
        // default: a lock that a panicking thread poisoned still holds the surface registrations, which are only read; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .get(surface)
        .copied()
        .ok_or_else(|| format!("surface {surface:?} is not attached"))
}

/// Finds the logical surface that corresponds to the native view that received the press. An unknown view does not
/// activate a workbench card.
pub fn surface_owner_id(named: &HashMap<Handle, String>, view: Handle) -> Option<&str> {
    named
        .get(&view)
        .filter(|id| !id.is_empty())
        .map(String::as_str)
}

/// Returns the surface that owns the web view `view`, which a directly injected press reached: a surface web view or a document
/// web view of a surface. A direct injection does not pass through the AppKit local event monitor, so the host publishes its
/// surface press separately from the monitor. It runs on the main thread, while the window is open.
pub(crate) fn surface_of_view(window: &Window, view: Handle) -> Result<Option<String>, String> {
    // Destroyed deletes the registration, so it is read in this step, while the window is open.
    let data = window_data(window)?;
    let documents = data.documents.names();
    Ok(pressed_surface(&data.views.0, &[view], |view| {
        documents.get(view).map(|(surface, _)| surface.clone())
    }))
}

#[derive(Clone, Debug, Deserialize)]
pub struct SyncRequest {
    /// Shows whether a continuous placement update ended.
    settled: bool,
    /// Complete view declarations referenced by this request's start values.
    declarations: Vec<Value>,
    #[serde(default)]
    overlays: Vec<WindowOverlayRequest>,
    /// Every shape of the window, which the preparation applies with the placements
    /// ([shapes](../../../../docs/spec/hosts.md#platform-interface)).
    #[serde(default)]
    shapes: Vec<crate::shapes::ShapeRequest>,
    /// The drawn items of the top layer of the window, back to front
    /// ([top layer](../../../../docs/spec/native-surfaces.md#top-layer)).
    #[serde(default, rename = "topLayer")]
    top_layer: Vec<crate::top_layer::TopLayerItem>,
    surfaces: Vec<SurfaceRequest>,
    /// The height (pt) of the first row that the next draw will show. The window title bar is set to this height inside
    /// the placement transaction.
    /// (docs/spec/native-surfaces.md#title-bar-height).
    titlebar: f64,
    /// The size of the window that the page made the layout at. The layout trace of a diagnostic build keeps it with the
    /// placement transaction of the preparation (docs/spec/native-surfaces.md#layout-transaction).
    viewport: LayoutViewport,
}

/// The size (pt) of the window that the page made a layout at.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[cfg_attr(not(feature = "diagnostics"), allow(dead_code))]
pub struct LayoutViewport {
    pub width: f64,
    pub height: f64,
}

/// The viewport of each preparation that began its placement transaction since the start of the layout trace of a
/// diagnostic build that runs, by its ticket, and none while no trace runs. A preparation notes its viewport in the
/// main-thread turn that begins its transaction, and the trace starts and stops in main-thread turns of its own
/// (start_traced_layouts and stop_traced_layouts of diagnostics.rs), so a stop finds the viewport of every transaction
/// that it reports.
static LAYOUT_VIEWPORTS: Mutex<Option<HashMap<u64, LayoutViewport>>> = Mutex::new(None);

/// The viewports that the layout trace keeps (LAYOUT_VIEWPORTS).
pub(crate) fn held_layout_viewports() -> MutexGuard<'static, Option<HashMap<u64, LayoutViewport>>> {
    LAYOUT_VIEWPORTS
        .lock()
        // default: a lock that a panicking thread poisoned still holds the viewports, which are only inserted and taken
        // here; the panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
}

/// Keeps viewport, the size of the window that the page made the layout of the preparation ticket at, for the layout trace
/// that runs; without a trace it keeps nothing.
pub(crate) fn note_layout_viewport(ticket: u64, viewport: LayoutViewport) {
    if let Some(viewports) = held_layout_viewports().as_mut() {
        viewports.insert(ticket, viewport);
    }
}

#[derive(Clone, Debug)]
struct ResolvedSyncRequest {
    settled: bool,
    overlays: Vec<WindowOverlayRequest>,
    shapes: Vec<crate::shapes::ShapeRequest>,
    top_layer: Vec<crate::top_layer::TopLayerItem>,
    surfaces: Vec<Surface>,
    titlebar: f64,
    viewport: LayoutViewport,
}

impl SyncRequest {
    /// Resolves each view's request-local declaration index into its complete start object. No resolution state survives
    /// this request, and all table checks finish before sync reads or changes window state.
    fn resolve(self) -> Result<ResolvedSyncRequest, String> {
        for (index, declarations) in self.declarations.iter().enumerate() {
            if !declarations.is_object() {
                return Err(format!(
                    "surface declaration table entry {index} is not an object"
                ));
            }
        }

        let mut referenced = vec![false; self.declarations.len()];
        let mut surfaces = Vec::with_capacity(self.surfaces.len());
        for surface in self.surfaces {
            let start = match surface.start {
                Some(start) => {
                    let index = usize::try_from(start.declarations).map_err(|_| {
                        format!(
                            "surface {:?}: view start declarations index {} is outside the request table of {} entries",
                            surface.id,
                            start.declarations,
                            self.declarations.len()
                        )
                    })?;
                    let Some(declarations) = self.declarations.get(index) else {
                        return Err(format!(
                            "surface {:?}: view start declarations index {} is outside the request table of {} entries",
                            surface.id,
                            start.declarations,
                            self.declarations.len()
                        ));
                    };
                    referenced[index] = true;
                    Some(ViewStart {
                        params: start.params,
                        origin: start.origin,
                        project: start.project,
                        declarations: Some(declarations.clone()),
                        diagnostics: start.diagnostics,
                        section: start.section,
                        dialog: start.dialog,
                        process: start.process,
                        icon: start.icon,
                    })
                }
                None => None,
            };
            let programs = crate::program_run::parse_declarations(&surface.programs)
                .map_err(|error| format!("surface {:?}: {error}", surface.id))?;
            surfaces.push(Surface {
                id: surface.id,
                layer: surface.layer,
                raise: surface.raise,
                x: surface.x,
                y: surface.y,
                w: surface.w,
                h: surface.h,
                visible: surface.visible,
                dim: surface.dim,
                plugin: surface.plugin,
                composition: surface.composition,
                start,
                programs,
            });
        }
        if let Some(index) = referenced.iter().position(|used| !used) {
            return Err(format!(
                "surface declaration table entry {index} is not referenced"
            ));
        }
        Ok(ResolvedSyncRequest {
            settled: self.settled,
            overlays: self.overlays,
            shapes: self.shapes,
            top_layer: self.top_layer,
            surfaces,
            titlebar: self.titlebar,
            viewport: self.viewport,
        })
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WindowOverlayRequest {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    #[serde(default = "visible_overlay")]
    visible: bool,
    /// Required: the page states for each overlay whether the container of the surface hosts leaves it out. It is read as an option
    /// so the check refuses its absence with the text of the Go host.
    cut: Option<bool>,
}

fn visible_overlay() -> bool {
    true
}

/// A rectangle in page coordinates.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// The position where a surface was actually placed. It is in page coordinates. scale is the backing scale whose device
/// pixels the host fitted a visible surface to: the window can change display before the page reads the placement, so the
/// page judges the rectangle on that grid. A hidden surface has no scale.
#[derive(Clone, Serialize, Deserialize)]
pub struct Placement {
    pub(crate) id: String,
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) w: f64,
    pub(crate) h: f64,
    pub(crate) visible: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) scale: Option<f64>,
}

/// The placement of the surface id at frame. A visible surface names the backing scale whose device pixels the host fitted it
/// to; a hidden one is fitted to no grid and names none.
pub(crate) fn seated_placement(
    id: &str,
    [x, y, w, h]: [f64; 4],
    visible: bool,
    scale: Option<f64>,
) -> Placement {
    Placement {
        id: id.into(),
        x,
        y,
        w,
        h,
        visible,
        scale: if visible { scale } else { None },
    }
}

/// The backing scale of a window whose device pixels a layout fits its surfaces to. A window without a backing scale has no
/// device pixels, so the layout fails.
pub(crate) fn backing_scale(scale: f64) -> Result<f64, String> {
    if scale > 0.0 && scale.is_finite() {
        Ok(scale)
    } else {
        Err(format!(
            "surface alignment: the window has backing scale {scale}"
        ))
    }
}

/// The answer of a preparation. chrome is the window button area and the title bar height after the host set the title
/// bar in this transaction, and the page reads it as committed state after it checks the presentation of this
/// preparation.
#[derive(Serialize)]
pub struct PreparedSurfaces {
    ticket: u64,
    placements: Vec<Placement>,
    chrome: Chrome,
}

#[derive(Deserialize)]
pub struct PresentRequest {
    ticket: u64,
    placements: Vec<Placement>,
    settled: bool,
}

fn complete_layout_presentation<T>(
    register_dom: impl FnOnce() -> Result<(), String>,
    await_dom: impl FnOnce() -> Result<(), String>,
    await_raster: impl FnOnce() -> Result<(), String>,
    prepare_roots: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let prepared = prepare_roots()?;
    register_dom()?;
    await_dom()?;
    await_raster()?;
    Ok(prepared)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SurfaceDispatchMode {
    Performance,
    Frame,
}

fn surface_dispatch_clock() -> Option<(u64, SurfaceDispatchMode)> {
    surface_dispatch_clock_from(
        crate::performance::enabled(),
        || {
            crate::log_policy::gate_event(
                crate::log_policy::Class::Call,
                crate::event_log::Level::Debug,
            )
        },
        || {
            crate::log_policy::gate_event(
                crate::log_policy::Class::Frame,
                crate::event_log::Level::Trace,
            )
        },
        crate::event_log::monotonic_ns,
    )
}

fn surface_dispatch_clock_from(
    performance: bool,
    call_trace: impl FnOnce() -> bool,
    frame_trace: impl FnOnce() -> bool,
    read: impl FnOnce() -> u64,
) -> Option<(u64, SurfaceDispatchMode)> {
    let mode = if performance && call_trace() {
        SurfaceDispatchMode::Performance
    } else if frame_trace() {
        SurfaceDispatchMode::Frame
    } else {
        return None;
    };
    let value = read();
    (value != 0).then_some((value, mode))
}

fn surface_dispatch_timestamp() -> Option<u64> {
    let value = crate::event_log::monotonic_ns();
    (value != 0).then_some(value)
}

#[derive(Clone)]
pub(crate) struct SurfaceDispatch {
    window: String,
    // The surface of a dispatch that belongs to one surface, such as the placement of its composition; None for the window
    // layout.
    surface: Option<String>,
    ticket: Option<u64>,
    operation: &'static str,
    stage: &'static str,
    queued: u64,
    mode: SurfaceDispatchMode,
}

fn surface_dispatch(
    window: &Window,
    ticket: Option<u64>,
    operation: &'static str,
    stage: &'static str,
) -> Option<SurfaceDispatch> {
    surface_dispatch_context_with(
        surface_dispatch_clock,
        || window.label().to_string(),
        ticket,
        None,
        operation,
        stage,
    )
}

/// The dispatch context of the placement of the composition of surface (docs/spec/events.json).
pub(crate) fn composition_dispatch(window: &Window, surface: &str) -> Option<SurfaceDispatch> {
    surface_dispatch_context_with(
        surface_dispatch_clock,
        || window.label().to_string(),
        None,
        Some(surface.to_owned()),
        "composition",
        "composition-place-ui",
    )
}

fn surface_dispatch_context_with(
    clock: impl FnOnce() -> Option<(u64, SurfaceDispatchMode)>,
    window: impl FnOnce() -> String,
    ticket: Option<u64>,
    surface: Option<String>,
    operation: &'static str,
    stage: &'static str,
) -> Option<SurfaceDispatch> {
    clock().map(|(queued, mode)| SurfaceDispatch {
        window: window(),
        surface,
        ticket,
        operation,
        stage,
        queued,
        mode,
    })
}

fn record_surface_dispatch(dispatch: &SurfaceDispatch, entered: u64, returned: u64) {
    match dispatch.mode {
        SurfaceDispatchMode::Performance => crate::performance::observe("host", || {
            surface_dispatch_fields(dispatch, entered, returned)
        }),
        SurfaceDispatchMode::Frame => {
            let mut fields = surface_dispatch_fields(dispatch, entered, returned);
            if let Value::Object(fields) = &mut fields {
                fields.remove("event");
            }
            crate::event_record::emit_host(
                crate::event_log::Level::Trace,
                "host.frame.surface.dispatch",
                fields,
            );
        }
    }
}

fn surface_dispatch_fields(dispatch: &SurfaceDispatch, entered: u64, returned: u64) -> Value {
    let mut fields = serde_json::Map::from_iter([
        ("event".into(), json!("surface.dispatch")),
        ("window".into(), json!(dispatch.window)),
        ("operation".into(), json!(dispatch.operation)),
        ("stage".into(), json!(dispatch.stage)),
        ("queued_ns".into(), json!(dispatch.queued.to_string())),
        ("entered_ns".into(), json!(entered.to_string())),
        ("returned_ns".into(), json!(returned.to_string())),
    ]);
    if let Some(surface) = &dispatch.surface {
        fields.insert("surface".into(), json!(surface));
    }
    if let Some(ticket) = dispatch.ticket {
        fields.insert("ticket".into(), json!(ticket));
    }
    Value::Object(fields)
}

pub(crate) fn surface_dispatch_result<T>(
    dispatch: Option<SurfaceDispatch>,
    work: impl FnOnce() -> T,
) -> T {
    surface_dispatch_result_with(
        dispatch,
        surface_dispatch_timestamp,
        record_surface_dispatch,
        work,
    )
}

fn surface_dispatch_result_with<T>(
    dispatch: Option<SurfaceDispatch>,
    mut clock: impl FnMut() -> Option<u64>,
    mut observe: impl FnMut(&SurfaceDispatch, u64, u64),
    work: impl FnOnce() -> T,
) -> T {
    let Some(dispatch) = dispatch else {
        return work();
    };
    let entered = clock();
    let result = work();
    let returned = clock();
    if let (Some(entered), Some(returned)) = (entered, returned) {
        observe(&dispatch, entered, returned);
    }
    result
}

/// The answer of a presentation whose layout the native commit refused, because a page start, the close of the window or
/// `cancelSurfaces` cancelled its ticket while it waited: abandon ends the presentation waits of the ticket, and the presentation
/// fails with `surface preparation <ticket> is no longer current`, followed by the failure of abandon when it fails.
fn uncommitted_presentation(ticket: u64, abandon: impl FnOnce() -> Result<(), String>) -> String {
    let error = format!("surface preparation {ticket} is no longer current");
    match abandon() {
        Ok(()) => error,
        Err(abandon) => format!("{error}; {abandon}"),
    }
}

/// The raster stage of a presentation: the refresh of the rasters of its image regions and the wait until they present, recorded
/// as the stage `present-raster-wait` with `queued_ns` before the refresh (the dispatch context), `entered_ns` when the wait starts
/// and `returned_ns` when it ends, also when the wait fails. A refresh that fails starts no wait and records nothing.
fn surface_raster_wait_with(
    dispatch: Option<SurfaceDispatch>,
    mut clock: impl FnMut() -> Option<u64>,
    mut observe: impl FnMut(&SurfaceDispatch, u64, u64),
    refresh: impl FnOnce() -> Result<(), String>,
    wait: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    refresh()?;
    let Some(dispatch) = dispatch else {
        return wait();
    };
    let entered = clock();
    let result = wait();
    let returned = clock();
    if let (Some(entered), Some(returned)) = (entered, returned) {
        observe(&dispatch, entered, returned);
    }
    result
}

fn root_placements_without_join(
    placed: &[Placement],
    joined: &[(String, u64)],
    mut generation: impl FnMut(&str) -> Option<u64>,
    mut needs_join: impl FnMut(&str, u64, ViewPlacement) -> bool,
) -> Vec<Placement> {
    placed
        .iter()
        .filter(|placement| {
            placement.visible
                && generation(&placement.id).is_some_and(|generation| {
                    let already_joined = joined.iter().any(|(surface, joined_generation)| {
                        surface == &placement.id && *joined_generation == generation
                    });
                    !already_joined
                        && needs_join(
                            &placement.id,
                            generation,
                            ViewPlacement {
                                frame: [placement.x, placement.y, placement.w, placement.h],
                                visible: placement.visible,
                            },
                        )
                })
        })
        .cloned()
        .collect()
}

fn committed_view_updates(
    placed: &[Placement],
    joined: &[(String, u64)],
    mut generation: impl FnMut(&str) -> Option<u64>,
) -> Vec<(String, u64, ViewPlacement)> {
    placed
        .iter()
        .filter_map(|placement| {
            generation(&placement.id).and_then(|generation| {
                (!placement.visible
                    || joined.iter().any(|(surface, joined_generation)| {
                        surface == &placement.id && *joined_generation == generation
                    }))
                .then(|| {
                    (
                        placement.id.clone(),
                        generation,
                        ViewPlacement {
                            frame: [placement.x, placement.y, placement.w, placement.h],
                            visible: placement.visible,
                        },
                    )
                })
            })
        })
        .collect()
}

fn commit_layout_after_root_joins(
    placed: &[Placement],
    mut joined: Vec<(String, u64)>,
    mut generation: impl FnMut(&str) -> Option<u64>,
    mut needs_join: impl FnMut(&str, u64, ViewPlacement) -> bool,
    mut join_missing: impl FnMut(&[Placement]) -> Result<documents::ViewJoinOutcome, String>,
    commit: impl FnOnce() -> Result<bool, String>,
) -> Result<(bool, Vec<(String, u64)>), String> {
    loop {
        let missing = root_placements_without_join(
            placed,
            &joined,
            |surface| generation(surface),
            |surface, generation, placement| needs_join(surface, generation, placement),
        );
        if missing.is_empty() {
            break;
        }
        let outcome = join_missing(&missing)?;
        // A view that joins nothing found no open transaction of the ticket: a press or key event that ended the transaction
        // while the presentation waited committed what its joined views had presented, and the commit of the ticket answers
        // that state; a ticket that a cancel ended fails its commit (docs/spec/native-surfaces.md#layout-transaction).
        if outcome.joined.is_empty() {
            break;
        }
        joined.extend(outcome.joined);
    }
    let committed = commit()?;
    Ok((committed, joined))
}

/// The commit step of a presentation: reads the frame of each placement that the preparation of ticket set, and then commits the
/// layout of ticket with the frames that it read. A read or a commit that fails cancels the layout and ends with its error.
fn commit_presentation<T>(
    ticket: u64,
    placements: &[Placement],
    read: impl FnMut(&Placement) -> Result<Placement, String>,
    commit: impl FnOnce(u64, &[Placement]) -> Result<T, String>,
    cancel: impl FnOnce() -> Result<(), String>,
) -> Result<(Vec<Placement>, T), String> {
    let outcome = placements
        .iter()
        .map(read)
        .collect::<Result<Vec<_>, String>>()
        .and_then(|placed| commit(ticket, &placed).map(|value| (placed, value)));
    outcome.or_else(|error| {
        cancel().map_err(|cancel| format!("{error}; cancelling layout: {cancel}"))?;
        Err(error)
    })
}

fn cancel_layout_after_setup_error(
    error: String,
    cancel: impl FnOnce() -> Result<(), String>,
) -> String {
    match cancel() {
        Ok(()) => error,
        Err(cancel) => format!("{error}; cancelling layout: {cancel}"),
    }
}

/// Names the surface that takes the keyboard of the window, and null names the workbench. `decided` gives the keys that wait
/// for the decision of the workbench after the keyboard moved (docs/spec/native-surfaces.md#keyboard-of-a-surface).
#[derive(Deserialize)]
pub struct FocusRequest {
    surface: Option<String>,
    #[serde(default)]
    decided: bool,
}

/// Gives the keyboard of the window to the surface of the request or to the workbench on the main thread
/// (docs/spec/native-surfaces.md#keyboard-of-a-surface). A surface that the window does not hold is refused. A window that
/// closed takes no keyboard, and its close dropped the keys that waited, so a call that arrives after the close does nothing.
pub fn focus(window: &Window, request: FocusRequest) -> Result<(), String> {
    let platform = platform::current()?;
    let focus_window = window.clone();
    let decided = request.decided;
    match with_native_owner(window, move |owner| {
        let focused = focus_on_main(platform, &focus_window, owner, request.surface.clone());
        // The keyboard of the dialog surface ends its key wait after the move, so the keys that waited go to the dialog.
        if let Some(surface) = &request.surface
            && window_data(&focus_window)?
                .overlay
                .dialog_keys_focused(surface)
        {
            platform.modal_hold_end(owner)?;
        }
        // A refused surface still gives the keys: they wait for no later decision of this call.
        if decided {
            platform.keys_decided(owner)?;
        }
        focused
    }) {
        Ok(()) | Err(NativeFailure::Closed) => Ok(()),
        Err(NativeFailure::Failed(error)) => Err(error),
    }
}

/// Gives the keys of the window that waited for the decision of its workbench, which ended with the process of its page
/// (docs/spec/native-surfaces.md#keyboard-of-a-surface). The close of a window dropped its keys, so a window that closed has
/// none to give.
pub(crate) fn keys_page_ended(window: &Window) -> Result<(), String> {
    let platform = platform::current()?;
    match with_native_owner(window, move |owner| platform.keys_page_ended(owner)) {
        Ok(()) | Err(NativeFailure::Closed) => Ok(()),
        Err(NativeFailure::Failed(error)) => Err(error),
    }
}

/// Gives the keyboard of focus_window, whose native window is owner, to surface, or to the workbench for none. Runs on the
/// main thread.
fn focus_on_main(
    platform: &'static dyn platform::Platform,
    focus_window: &Window,
    owner: Handle,
    surface: Option<String>,
) -> Result<(), String> {
    match surface {
        Some(surface) => {
            let handle = surface_handle(focus_window, &surface)?;
            let declared = window_data(focus_window)?
                .compositions
                .lock()
                // default: a lock that a panicking thread poisoned still holds the composition declarations, which are only
                // read; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner)
                .get(&surface)
                .is_some_and(SurfaceComposition::declares_image_region);
            if declared {
                platform.focus_surface_for_region(handle)
            } else {
                platform.focus_surface(handle)
            }
        }
        None => platform.focus_workbench(owner),
    }
}

/// Names the preparation that the page does not present.
#[derive(Deserialize)]
pub struct CancelRequest {
    ticket: u64,
}

/// Abandons the waits of the ticket and cancels its layout on the main thread.
pub fn cancel(window: &Window, request: CancelRequest) -> Result<(), String> {
    let cancel_window = window.clone();
    exposure::on_main(window, move || {
        cancel_layout_with_waits(&cancel_window, request.ticket)
    })
}

fn cancel_layout_with_waits(window: &Window, ticket: u64) -> Result<(), String> {
    // The cancel of the ticket, a failed presentation among them, ends the run with its transaction
    // (docs/spec/native-surfaces.md#layout-transaction).
    if let Ok(data) = window_data(window) {
        end_run(&data.running);
    }
    abandon_waits_then_cancel_layout(
        || documents::abandon_layout_presentation_waits(window, ticket),
        || cancel_window_layout_ticket(window, ticket),
    )
}

/// Runs both steps also when the first fails, because a failed abandon leaves the layout open.
fn abandon_waits_then_cancel_layout(
    abandon: impl FnOnce() -> Result<(), String>,
    cancel: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    match (abandon(), cancel()) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(abandon), Ok(())) => Err(abandon),
        (Ok(()), Err(cancel)) => Err(cancel),
        (Err(abandon), Err(cancel)) => Err(format!("{abandon}; cancelling layout: {cancel}")),
    }
}

/// One step of a drag. phase is 0 for press, 1 for move and 2 for release.
#[derive(Clone, Serialize)]
struct InputStep {
    phase: u8,
    x: f64,
    y: f64,
}

/// The view that each surface draws. It maps the view that received a press to a surface.
#[derive(Default)]
pub(crate) struct Views(pub Arc<Mutex<HashMap<Handle, String>>>);

/// The input monitor of a window. It is None when the watch was not started.
#[derive(Default)]
pub(crate) struct Watching(pub Arc<Mutex<Option<Handle>>>);

/// The surface in a continuous resize. A surface receives the start and the end of a continuous resize and not every
/// frame. It shows whether a continuous update is in progress and whether the page committed.
///
/// The page reports two values at every commit. run-began, run-ended and page-ready occur only when this state changes
/// and not at every frame.
#[derive(Default)]
pub(crate) struct Running {
    pub prepared: AtomicU64,
    /// The layout transaction that a frame of a window without a main page opened (`surface_elements::open_layout`) and that no
    /// preparation has taken over yet, 0 for none.
    pub opened: AtomicU64,
    going: Mutex<bool>,
    first: Mutex<bool>,
    settled: Mutex<Vec<std::sync::mpsc::Sender<()>>>,
}

/// Returns the receiver that gets a value when the continuous update ends. When no update is in progress, it already
/// has a value. The wait for the presentation of the window uses it (window_presented of exposure.rs).
pub(crate) fn when_settled(running: &Running) -> Result<std::sync::mpsc::Receiver<()>, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    // default: a lock that a panicking thread poisoned still holds the run flag, which is only read; the panic hook
    // records the panic.
    let going = running.going.lock().unwrap_or_else(PoisonError::into_inner);
    if *going {
        running
            .settled
            .lock()
            // default: a lock that a panicking thread poisoned still holds the settled senders, which the end of the run
            // drains; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .push(tx);
    } else {
        tx.send(())
            .map_err(|error| format!("settled notification had no receiver: {error}"))?;
    }
    Ok(rx)
}

/// Ends the waits for the end of the continuous update: their receivers see the senders go, which the presented wait
/// answers with 1003 (WindowData::end_waits).
pub(crate) fn end_settled_waits(running: &Running) {
    running
        .settled
        .lock()
        // default: a lock that a panicking thread poisoned still holds the settled senders, which this end drains; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
}

pub(crate) fn label_for(window: &Window, id: &str) -> String {
    format!("surface-{}-{id}", window.label())
}

/// Fits a logical coordinate rectangle inward to the display pixel grid.
///
/// A view placed at fractional logical coordinates is rounded when it is drawn. Rounding outward covers more than the
/// area that the page declared, and the card border is one line inside that area, so the view would hide the border.
/// Fitting inward leaves at most 1 device pixel of the card background at each edge, and the card background was at
/// that position originally. The Wails host also fits in the same direction with backingAlignedRect.
pub(crate) fn aligned(x: f64, y: f64, w: f64, h: f64, scale: f64) -> (f64, f64, f64, f64) {
    let step = 1.0 / scale;
    let left = (x * scale).ceil() / scale;
    let top = (y * scale).ceil() / scale;
    let right = ((x + w) * scale).floor() / scale;
    let bottom = ((y + h) * scale).floor() / scale;
    (
        left,
        top,
        (right - left).max(step),
        (bottom - top).max(step),
    )
}

/// Returns the surface of the first view of chain that has one: a surface view by its registration in named, or a document
/// view by the name that `documents` gives it. It returns None when no view of chain has a surface.
fn pressed_surface(
    named: &Mutex<HashMap<Handle, String>>,
    chain: &[Handle],
    documents: impl Fn(&Handle) -> Option<String>,
) -> Option<String> {
    // default: a lock that a panicking thread poisoned still holds the surface registrations, which are only read; the panic
    // hook records the panic.
    let map = named.lock().unwrap_or_else(PoisonError::into_inner);
    let found = chain.iter().find_map(|view| {
        surface_owner_id(&map, *view)
            .map(|id| (*view, id.to_owned()))
            .or_else(|| documents(view).map(|id| (*view, id)))
    });
    // The record names the view that the host read: the one of the surface, or the view under the press when no surface owns one.
    let (view, surface) = match found {
        Some((view, id)) => (view, Some(id)),
        // default: a press that reached no view names the view 0, as host.surface.press declares in docs/spec/events.json.
        None => (chain.first().copied().unwrap_or(0), None),
    };
    crate::event_record::emit_host(
        crate::event_log::Level::Debug,
        "host.surface.press",
        json!({ "view": view, "surface": surface }),
    );
    surface
}

/// Marks the first commit of the page of the window, and returns whether this call is that commit.
fn mark_first_commit(running: &Running) -> bool {
    // default: a lock that a panicking thread poisoned still holds the flag of the first commit, which is read and set; the
    // panic hook records the panic.
    let mut first = running.first.lock().unwrap_or_else(PoisonError::into_inner);
    if *first {
        return false;
    }
    *first = true;
    true
}

/// Starts the press watch of the window once.
///
/// A press on a surface is received by the surface view and not by the page, so the window is watched and the surface
/// id is passed to the page.
fn watch_presses(window: &Window, views: &Views, watching: &Watching) -> Result<(), String> {
    if watching
        .0
        .lock()
        // default: a lock that a panicking thread poisoned still holds the press watch handle, which is only read; the panic
        // hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .is_some()
    {
        return Ok(());
    }
    // A window without a main page has no main web view to register in the pointer routing: its workbench draws in native UI
    // (docs/spec/native-surfaces.md#surface-host-container).
    if window.app_handle().framework().main_page() {
        let main = exposure::root_view_on_main(window)?;
        isolate_webview(&main, PageFocus::Allowed)?;
    }
    let platform = platform::current()?;
    let named = views.0.clone();
    let data = window_data(window)?;
    let watched = watching.0.clone();
    let host = window.clone();
    let pointing = window.clone();
    with_native_owner(window, move |handle| {
        // default: a lock that a panicking thread poisoned still holds the press watch handle, which is set once; the
        // panic hook records the panic.
        let mut started = watched.lock().unwrap_or_else(PoisonError::into_inner);
        if started.is_some() {
            return Ok(());
        }
        let pressed = Box::new(move |chain: Vec<Handle>| {
            let Some(id) = pressed_surface(&named, &chain, |view| {
                data.documents
                    .names()
                    .get(view)
                    .map(|(surface, _)| surface.clone())
            }) else {
                return false;
            };
            if let Err(error) = emit_window(&host, "surface-pressed", id.clone()) {
                log_error("surface-pressed", error);
            }
            true
        });
        let pointed = Box::new(move |phase, x, y| {
            if let Err(error) = emit_window(&pointing, "surface-input", InputStep { phase, x, y }) {
                log_error("surface-input", error);
            }
        });
        *started = Some(platform.watch_input(handle, pressed, pointed)?);
        Ok(())
    })
    .map_err(|e| e.to_string())
}

/// Registers a webview in the native pointer routing.
///
/// Commands run outside the AppKit thread. Before it announces that an overlapping webview is usable, it returns a
/// registration failure to the caller.
pub(crate) fn isolate_webview(view: &Webview, page_focus: PageFocus) -> Result<(), String> {
    let platform = platform::current()?;
    let (tx, rx) = mpsc::channel();
    view.with_webview(move |webview| {
        let isolated = platform
            .register_input(&webview)
            .and_then(|registered| match page_focus {
                PageFocus::Allowed => Ok(registered),
                PageFocus::Ignored => Ok(registered && platform.ignore_page_focus(&webview)?),
            });
        match tx.send(isolated) {
            Ok(()) => {}
            // A failure after the request ended was not reported by that request, so it is left as an error line.
            Err(mpsc::SendError(Err(error))) => log_error("surface focus", error),
            Err(mpsc::SendError(Ok(_))) => crate::application_log::log_info(
                "surface",
                "surface focus result arrived after its request ended",
            ),
        }
    })
    .map_err(|e| e.to_string())?;
    if rx.recv().map_err(|e| e.to_string())?? {
        Ok(())
    } else {
        Err("this WebKit cannot install native webview input isolation".into())
    }
}

/// Shows whether the window keyboard focus also moves when the page of a webview focuses an element. Only the main page
/// moves it. Surfaces and modals receive the focus only through a click of the user or through the host.
#[derive(Clone, Copy)]
pub(crate) enum PageFocus {
    Allowed,
    Ignored,
}

/// Checks the whole synchronization request before the placement starts and returns the window overlays. `held` and
/// `plugins` are the composition declarations and the plugins of the surfaces that the window has already received.
pub fn check_sync_request(
    request: &SyncRequest,
    held: &HashMap<String, SurfaceComposition>,
    plugins: &HashMap<String, String>,
) -> Result<Vec<platform::WindowOverlay>, String> {
    let request = request.clone().resolve()?;
    check_resolved_sync_request(&request, held, plugins)
}

fn check_resolved_sync_request(
    request: &ResolvedSyncRequest,
    held: &HashMap<String, SurfaceComposition>,
    plugins: &HashMap<String, String>,
) -> Result<Vec<platform::WindowOverlay>, String> {
    validate_titlebar_height(request.titlebar)?;
    let mut ids = HashSet::new();
    for surface in &request.surfaces {
        if surface.id.is_empty() || !ids.insert(surface.id.clone()) {
            return Err(format!("invalid or duplicate surface {:?}", surface.id));
        }
        surface.seat_layer()?;
        surface.seat_raise()?;
        validate_rect(
            &format!("surface {:?}", surface.id),
            surface.x,
            surface.y,
            surface.w,
            surface.h,
        )?;
        validate_composition(&surface.plugin, &surface.composition)
            .map_err(|e| format!("surface {:?}: {e}", surface.id))?;
        if surface.plugin.is_empty() {
            return Err(format!("surface {:?} requires its plugin", surface.id));
        }
        if let Some(start) = &surface.start {
            validate_view_start(&surface.id, start)?;
        }
        if surface.composition.kind == "view" {
            let declared = held.get(&surface.id).ok_or_else(|| {
                format!(
                    "surface {:?} has no composition declaration in the current page",
                    surface.id
                )
            })?;
            if declared != &surface.composition || plugins.get(&surface.id) != Some(&surface.plugin)
            {
                return Err(format!(
                    "surface {:?} changed its composition declaration",
                    surface.id
                ));
            }
        }
    }
    request
        .overlays
        .iter()
        .map(|overlay| {
            validate_rect("window overlay", overlay.x, overlay.y, overlay.w, overlay.h)?;
            let cut = overlay.cut.ok_or("window overlay needs cut")?;
            Ok(platform::WindowOverlay {
                x: overlay.x,
                y: overlay.y,
                w: overlay.w,
                h: overlay.h,
                visible: overlay.visible,
                cut,
            })
        })
        .collect()
}

/// Places the window overlays and then sets the title bar, as the first step of the ready callback of a begun layout: a
/// preparation that waits for the commit of an earlier one places its overlays when its own transaction begins, not over the
/// layout that the screen still shows, and a refused overlay cancels the transaction like a refused title bar.
pub fn overlays_then_titlebar<C>(
    overlays: impl FnOnce() -> Result<(), String>,
    titlebar: impl FnOnce() -> Result<C, String>,
) -> impl FnOnce() -> Result<C, String> {
    move || {
        overlays()?;
        titlebar()
    }
}

/// Sets the title bar in the started layout and then fits the surfaces. A title bar that cannot be set does not fit the
/// surfaces. When the surfaces cannot be fitted, it restores the title bar and cancels: a cancel commits the transaction,
/// so without the restore the new title bar would appear.
pub fn apply_or_cancel<C, T>(
    titlebar: impl FnOnce() -> Result<C, String>,
    steps: impl FnOnce(&C) -> Result<T, String>,
    restore: impl FnOnce(C) -> Result<(), String>,
    cancel: impl FnOnce(),
) -> Result<(T, C), String> {
    let change = match titlebar() {
        Ok(change) => change,
        Err(error) => {
            cancel();
            return Err(error);
        }
    };
    match steps(&change) {
        Ok(value) => Ok((value, change)),
        Err(error) => {
            let error = match restore(change) {
                Ok(()) => error,
                Err(restoring) => format!("{error}; restoring the title bar: {restoring}"),
            };
            cancel();
            Err(error)
        }
    }
}

/// What a layout turn leaves for the work that runs outside the main thread.
struct AppliedLayout {
    prepared: Result<(PreparedSurfaces, TitlebarChange), String>,
    /// The surfaces that this layout created, as (plugin, surface).
    opened: Vec<(String, String)>,
    /// The surfaces that this layout removed.
    removed: HashSet<String>,
}

/// The values of one layout that its main-thread steps read.
struct LayoutTurn {
    window: Window,
    context: Arc<crate::windows::WindowData>,
    platform: &'static dyn platform::Platform,
    scale: f64,
    ticket: u64,
}

/// Creates, fits and removes the surface views. It runs on the main thread inside the layout transaction, so no other
/// main-thread work runs among its steps. A surface removed before a failure stays in `removed`.
fn apply_surfaces(
    turn: &LayoutTurn,
    request: &ResolvedSyncRequest,
    opened: &mut Vec<(String, String)>,
    removed_ids: &mut HashSet<String>,
) -> Result<Vec<Placement>, String> {
    let LayoutTurn {
        window,
        context,
        platform,
        scale,
        ..
    } = turn;
    let (platform, scale) = (*platform, *scale);
    let main_page = window.app_handle().framework().main_page();
    let surface_hosts = &context.surface_hosts;
    let mut targets = Vec::with_capacity(request.surfaces.len());
    for s in &request.surfaces {
        context
            .compositions
            .lock()
            // default: a lock that a panicking thread poisoned still holds the composition declarations, which the layout
            // step replaces; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .insert(s.id.clone(), s.composition.clone());
        context
            .surface_plugins
            .lock()
            // default: a lock that a panicking thread poisoned still holds the surface plugins, which the layout step
            // replaces; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .insert(s.id.clone(), s.plugin.clone());
        // A webview of size 0 is not visible and some platforms reject it, so it is handled as a hidden surface.
        let visible = s.visible && s.w >= 1.0 && s.h >= 1.0;
        context.images.set_surface_visible(&s.id, visible);
        let (ax, ay, aw, ah) = aligned(s.x, s.y, s.w.max(1.0), s.h.max(1.0), scale);
        let solid = if s.dim { 0.45 } else { 1.0 };
        let existing = surface_hosts
            .lock()
            // default: a lock that a panicking thread poisoned still holds the surface registrations, which are only
            // read; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .get(&s.id)
            .copied();
        let created = existing.is_none();
        let handle = if let Some(handle) = existing {
            handle
        } else {
            opened.push((s.plugin.clone(), s.id.clone()));
            let handle = create_in_open_window(&window_data(window), || {
                create_registered_surface(&context.views.0, surface_hosts, &s.id, || {
                    platform.create_surface(native_owner(window)?)
                })
            })?;
            crate::performance::surface("created", &s.id, None);
            handle
        };
        // A new host takes the layer of its seat, a host whose seat changed its layer takes the new one, and a host whose layer was
        // raised stands at the top of its layer (docs/spec/native-surfaces.md#surface-host-container).
        let layer = s.seat_layer()?;
        let raise = s.seat_raise()?;
        with_registered_surface(surface_hosts, &s.id, handle, |handle| {
            let mut layers = context
                .surface_layers
                .lock()
                // default: a lock that a panicking thread poisoned still holds the layers, which only this step reads and
                // writes; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            if created {
                layers.remove(&s.id);
            }
            take_seat(
                &mut layers,
                &s.id,
                layer,
                raise,
                |layer| platform.set_surface_layer(handle, layer),
                || platform.raise_surface(handle),
            )
        })?;
        with_registered_surface(surface_hosts, &s.id, handle, |handle| {
            // Visible surfaces keep their current visibility until present applies the transaction; invisible surfaces hide now.
            prepare_surface_visibility(visible, |hidden| {
                platform.set_surface_hidden_handle(handle, hidden)
            })?;
            platform.set_surface_alpha_handle(handle, solid)?;
            // A window without a main page sets the frame of a surface in the frame that draws its card, when its native view
            // element gives its placement (docs/spec/hosts.md#operation-groups). A surface that the preparation creates has no
            // element in the frame of the transaction, which was built before the surface existed, so the preparation places it in
            // its box here, and the element of the next frame keeps that place.
            if visible && (main_page || created) {
                platform.place_surface(handle, ax, ay, aw, ah)?;
            }
            Ok(())
        })?;
        let start = view_start_of(context.documents.lifecycle(), s)?;
        if s.composition.kind == "view" {
            with_registered_surface(surface_hosts, &s.id, handle, |handle| {
                documents::sync_view(
                    window,
                    platform,
                    handle,
                    &s.id,
                    &s.plugin,
                    &s.composition.page,
                    visible,
                    start,
                )
            })?;
        }
        targets.push((handle, s.id.clone(), visible, [ax, ay, aw, ah]));
    }

    // Only the page writes the surface list, so a surface that is not in the list is a removed surface.
    let alive: HashSet<String> = request.surfaces.iter().map(|s| s.id.clone()).collect();
    context
        .surface_layers
        .lock()
        // default: a lock that a panicking thread poisoned still holds the layers, which only this step reads and writes; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .retain(|id, _| alive.contains(id));
    close_removed_surfaces(
        window,
        context,
        &alive,
        removed_ids,
        &mut |native| match native {
            WindowNative::Document(handle) => platform.close_document(handle),
            WindowNative::Image(handle) => platform.close_image(handle),
            WindowNative::Surface(handle) => platform.close_surface(handle),
        },
    )?;

    // Returns the actual position of each surface. The host fits the rectangles that the page declared to display
    // pixels, so the difference between the two values is reported to the page.
    targets
        .into_iter()
        .filter_map(|(handle, id, visible, aligned)| {
            with_registered_surface(surface_hosts, &id, handle, |handle| {
                surface_handle_placement(platform, handle, &id, visible, scale, main_page, aligned)
            })
            .transpose()
        })
        .collect()
}

/// Closes each surface of the window records `context` that the list `alive` of the page no longer holds, in the main-thread step
/// of the sync: it ends the records of the surface, closes its document regions and image regions and then the surface through
/// close_surface_natives, and forgets the composition of the surface. Each removed id is added to `removed_ids`, also before a
/// failure. A failed close does not stop the closes of the others, and the failures are returned together. close closes one native
/// object, as the close of a window passes it to close_window_surfaces.
pub fn close_removed_surfaces(
    window: &Window,
    context: &crate::windows::WindowData,
    alive: &HashSet<String>,
    removed_ids: &mut HashSet<String>,
    close: &mut dyn FnMut(WindowNative) -> Result<(), String>,
) -> Result<(), String> {
    let surface_hosts = &context.surface_hosts;
    let removed = removed_surfaces(surface_hosts, alive)?;
    // A failed close does not stop the closes of the others.
    let mut close_failures = Vec::new();
    for (id, handle) in removed {
        // The trigger of the surface lifecycle (V5-104): a surface that disappeared from the list is destroyed at
        // this point.
        crate::performance::surface("destroyed", &id, None);
        removed_ids.insert(id.clone());
        crate::surface_elements::set_element(
            window,
            &id,
            crate::surface_elements::SurfaceElement::NONE,
        );
        documents::end_removed_surface(window, context, &id);
        context.images.begin_generation(&id);
        // The regions close in this main-thread step before their surface, as at the close of the window: the platform refuses
        // the close of a document region whose surface closed.
        let mut regions = false;
        close_failures.extend(close_surface_natives(
            &id,
            handle,
            &context.documents,
            &context.images,
            &mut |native| match native {
                WindowNative::Document(_) | WindowNative::Image(_) => {
                    regions = true;
                    close(native)
                }
                WindowNative::Surface(handle) => close_registered_surface(
                    &context.views.0,
                    surface_hosts,
                    &id,
                    handle,
                    |handle| close(WindowNative::Surface(handle)),
                )
                .map(|_| ()),
            },
        ));
        context.images.end_generation(&id);
        if regions {
            exposure::window_changed(window);
        }
        context
            .compositions
            .lock()
            // default: a lock that a panicking thread poisoned still holds the composition declarations, which the close
            // of a removed surface amends; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&id);
        context
            .surface_plugins
            .lock()
            // default: a lock that a panicking thread poisoned still holds the surface plugins, which the close of a
            // removed surface amends; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&id);
        context
            .composition_revisions
            .lock()
            // default: a lock that a panicking thread poisoned still holds the composition revisions, which the close of
            // a removed surface amends; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&id);
    }
    if close_failures.is_empty() {
        Ok(())
    } else {
        Err(format!("surface close: {}", close_failures.join("; ")))
    }
}

/// Restores the title bar of a layout that ended without its presentation. A window that closed has no title bar to
/// restore (#F161.35).
fn restore_layout_titlebar(
    window: &Window,
    ticket: u64,
    change: TitlebarChange,
) -> Result<(), String> {
    let dispatch = surface_dispatch(window, Some(ticket), "sync", "sync-titlebar-restore-ui");
    with_native_owner(window, move |owner| {
        surface_dispatch_result(dispatch, || restore_titlebar(owner, change.previous))
    })
    .or_else(|failure| match failure {
        NativeFailure::Closed => Ok(()),
        NativeFailure::Failed(error) => Err(error),
    })
}

/// Queues the cancel of a layout on the main thread.
fn enqueue_layout_cancel(window: &Window, platform: &'static dyn platform::Platform, ticket: u64) {
    let target = window.clone();
    let dispatch = surface_dispatch(window, Some(ticket), "sync", "sync-cancel-ui");
    if let Err(error) = platform.enqueue_ui(Box::new(move || {
        surface_dispatch_result(dispatch, || {
            log_failure(
                "surface layout cancel",
                cancel_layout_with_waits(&target, ticket),
            );
        });
    })) {
        log_error("surface layout cancel", error);
    }
}

/// Fits the child webviews of the window to the surfaces that the page declared, and prepares the surface placement
/// transaction. The preparation takes over the layout that a frame of a window without a main page opened for it
/// (`surface_elements::open_layout`): a preparation that begins its layout joins the open transaction, and one that fails cancels
/// it, so the transaction does not hold the window after the preparation ends (docs/spec/hosts.md#native-views). A cancel of a
/// layout that a begun preparation joined changes nothing.
pub fn sync(window: &Window, request: SyncRequest) -> Result<PreparedSurfaces, String> {
    let opened = window_data(window)?
        .running
        .opened
        .swap(0, Ordering::Relaxed);
    let prepared = sync_surfaces(window, request);
    match prepared {
        Err(failure) if opened != 0 => Err(cancel_opened_layout(window, opened, failure)),
        prepared => prepared,
    }
}

/// Cancels the layout ticket that a frame opened for a preparation that failed with failure, and returns failure with the failure
/// of the cancel.
fn cancel_opened_layout(window: &Window, ticket: u64, failure: String) -> String {
    match crate::windows::cancel_window_layout_ticket(window, ticket) {
        Ok(()) => failure,
        Err(error) => format!("{failure}; cancelling the opened layout: {error}"),
    }
}

fn sync_surfaces(window: &Window, request: SyncRequest) -> Result<PreparedSurfaces, String> {
    let request = request.resolve()?;
    let context = window_data(window)?;
    let views = &context.views;
    let watching = &context.watching;
    let running = &context.running;

    let overlays = check_resolved_sync_request(
        &request,
        &context
            .compositions
            .lock()
            // default: a lock that a panicking thread poisoned still holds the composition declarations and the surface plugins,
            // which the check reads; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner),
        &context
            .surface_plugins
            .lock()
            // default: a lock that a panicking thread poisoned still holds the surface plugins, which the check reads;
            // the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner),
    )?;
    crate::shapes::check(&request.shapes)?;
    crate::top_layer::check(&request.top_layer)?;
    for surface in &request.surfaces {
        view_start_of(context.documents.lifecycle(), surface)?;
    }
    // The placement declares the programs of its surfaces, and it ends the runs of the surfaces that it leaves out
    // (docs/spec/native-surfaces.md#program-runs).
    let listed: Vec<&str> = request
        .surfaces
        .iter()
        .map(|surface| surface.id.as_str())
        .collect();
    context.program_runs.retain(&listed);
    // The file watches of the surfaces that the placement leaves out end with them (docs/spec/native-surfaces.md#file-watches).
    context.file_watches.retain(&listed);
    for surface in &request.surfaces {
        context
            .program_runs
            .declare(&surface.id, &surface.plugin, surface.programs.clone());
    }

    if !request.settled {
        announce_run(window, running, true)?;
    }
    // The page committed, so the window is on the screen and the surfaces exist. The work to run after the app is drawn
    // starts here.
    if mark_first_commit(running) {
        emit_window(window, "page-ready", ()).map_err(|e| e.to_string())?;
    }
    watch_presses(window, views, watching)?;
    let platform = platform::current()?;
    let ticket = running.prepared.fetch_add(1, Ordering::Relaxed) + 1;
    let (applied_tx, applied) = mpsc::channel::<AppliedLayout>();
    // The whole layout runs in one turn of the main thread and in the ready callback of its transaction, so other
    // main-thread work does not run among its steps.
    let dispatch = surface_dispatch(window, Some(ticket), "sync", "sync-layout-ui");
    let turn_window = window.clone();
    let turn_context = Arc::clone(&context);
    exposure::on_main(window, move || {
        // The layout trace keeps the viewport of the preparation with its transaction. It is noted in the turn that begins the
        // transaction, before the begin, and the trace starts and stops in turns of its own, so a stop finds the viewport of
        // every transaction that it reports.
        note_layout_viewport(ticket, request.viewport);
        surface_dispatch_result(dispatch, || {
            let begin_window = turn_window.clone();
            with_native_owner(&begin_window.clone(), move |owner| {
                let callback_dispatch = surface_dispatch(
                    &begin_window,
                    Some(ticket),
                    "sync",
                    "sync-layout-ready-callback",
                );
                begin_and_apply_layout(
                    ticket,
                    |ticket, ready| platform.begin_layout(owner, ticket, ready),
                    move |allowed| {
                        let outcome = surface_dispatch_result(callback_dispatch, || {
                            // The scale is read when the transaction begins, which can be later than the request
                            // when the preparation waited for the commit of an earlier one.
                            let scale = match begin_window
                                .scale_factor()
                                .map_err(|e| e.to_string())
                                .and_then(backing_scale)
                            {
                                Ok(scale) => scale,
                                Err(error) => {
                                    if allowed {
                                        enqueue_layout_cancel(&begin_window, platform, ticket);
                                    }
                                    return AppliedLayout {
                                        prepared: Err(error),
                                        opened: Vec::new(),
                                        removed: HashSet::new(),
                                    };
                                }
                            };
                            let turn = LayoutTurn {
                                window: begin_window,
                                context: turn_context,
                                platform,
                                scale,
                                ticket,
                            };
                            // The overlays and the shapes go to the window composition, also in a window without a main
                            // page, whose workbench draws below the composition
                            // (docs/spec/native-surfaces.md#surface-host-container).
                            let held = Arc::clone(&turn.context);
                            apply_layout(&turn, &request, allowed, || {
                                platform.set_window_overlays(owner, &overlays)?;
                                crate::shapes::apply(
                                    &held.shapes,
                                    platform,
                                    owner,
                                    &request.shapes,
                                )?;
                                crate::top_layer::apply(
                                    &held.top_layer,
                                    crate::top_layer::platform_of(
                                        crate::top_layer::provided(),
                                        platform,
                                    ),
                                    owner,
                                    &request.top_layer,
                                )
                            })
                        });
                        if applied_tx.send(outcome).is_err() {
                            crate::application_log::log_info(
                                "surface",
                                "surface preparation result arrived after its request ended",
                            );
                        }
                    },
                )
            })
            .map_err(|e| e.to_string())
        })
    })?;
    let AppliedLayout {
        prepared,
        opened,
        removed,
    } = applied.recv().map_err(|e| e.to_string())?;
    // Tells the sidecars and the exposure registration about the removed surfaces, outside the main thread.
    for id in &removed {
        exposure::surface_closed(window, id);
    }
    // Only removed surfaces are announced to the sidecars. A sidecar session that is not a surface (the session of
    // a plugin state module) is not in the surface list, so closing it because it is not in the list would lose the
    // root and the watch of that session.
    let announced = window
        .state::<WindowSidecars>()
        .native_views_removed(window, &removed);
    let (prepared, change) = prepared?;
    // Even if the announcement or the image raster update fails after the placement was fitted, no started placement
    // remains. A cancel commits the transaction, so the title bar is restored first.
    if let Err(error) = announced.and_then(|_| crate::composition::refresh_image_rasters(window)) {
        log_failure(
            "surface layout title bar restore",
            restore_layout_titlebar(window, ticket, change),
        );
        enqueue_layout_cancel(window, platform, ticket);
        return Err(error);
    }
    // The layout is applied, so the surfaces it created are opened: their plugins may clear a restart limit.
    for (plugin, surface) in opened {
        window
            .state::<WindowSidecars>()
            .surface_opened(&plugin, &surface);
    }
    Ok(prepared)
}

/// The apply step of a preparation: begins the layout transaction of ticket and applies the layout in its ready callback, so the
/// frames that the layout sets belong to the transaction of the ticket. A ready callback that runs again applies nothing.
fn begin_and_apply_layout(
    ticket: u64,
    begin: impl FnOnce(u64, Box<dyn Fn(bool)>) -> Result<(), String>,
    apply: impl FnOnce(bool) + 'static,
) -> Result<(), String> {
    let pending = std::cell::Cell::new(Some(apply));
    begin(
        ticket,
        Box::new(move |allowed| {
            if let Some(apply) = pending.take() {
                apply(allowed);
            }
        }),
    )
}

/// The ready callback of a layout transaction: sets the title bar and fits the surfaces on the main thread.
fn apply_layout(
    turn: &LayoutTurn,
    request: &ResolvedSyncRequest,
    allowed: bool,
    overlays: impl FnOnce() -> Result<(), String>,
) -> AppliedLayout {
    let LayoutTurn {
        window,
        platform,
        ticket,
        ..
    } = turn;
    let (platform, ticket) = (*platform, *ticket);
    let mut opened = Vec::new();
    let mut removed = HashSet::new();
    let prepared = if allowed {
        let titlebar = request.titlebar;
        apply_or_cancel(
            overlays_then_titlebar(overlays, || {
                with_native_owner(window, move |owner| titlebar_chrome(owner, titlebar))
                    .map_err(|e| e.to_string())
            }),
            |change: &TitlebarChange| {
                let placements = apply_surfaces(turn, request, &mut opened, &mut removed)?;
                // A dialog surface that the placement shows or hides changes the blur of the window.
                let lifecycle = turn.context.documents.lifecycle();
                let dialog = turn
                    .context
                    .overlay
                    .placed_dialog(&placements, |surface| lifecycle.is_dialog(surface));
                if dialog.changed {
                    log_failure(
                        "dialog background",
                        crate::modals::set_background(window, turn.context.overlay.dialog()),
                    );
                }
                if let Some(hold) = dialog.keys {
                    let owner = native_owner(window)?;
                    let held = if hold {
                        platform.modal_hold(owner)
                    } else {
                        platform.modal_hold_end(owner)
                    };
                    log_failure("dialog keys", held);
                }
                Ok(PreparedSurfaces {
                    ticket,
                    placements,
                    chrome: change.chrome.clone(),
                })
            },
            |change| restore_layout_titlebar(window, ticket, change),
            || enqueue_layout_cancel(window, platform, ticket),
        )
    } else {
        Err("window closed before layout".into())
    };
    AppliedLayout {
        prepared,
        opened,
        removed,
    }
}

fn prepare_surface_visibility(
    requested_visible: bool,
    set_hidden: impl FnOnce(bool) -> Result<(), String>,
) -> Result<(), String> {
    if requested_visible {
        Ok(())
    } else {
        set_hidden(true)
    }
}

/// Returns the position of the surface webview in page coordinates in the frame that shows the layout: the frame of the surface, or
/// for a visible surface of a window without a main page, whose element places it in that frame, its aligned box.
fn surface_handle_placement(
    platform: &dyn platform::Platform,
    handle: Handle,
    id: &str,
    visible: bool,
    scale: f64,
    main_page: bool,
    aligned: [f64; 4],
) -> Result<Placement, String> {
    let frame = if visible && !main_page {
        aligned
    } else {
        platform.surface_frame(handle)?
    };
    let placement = seated_placement(id, frame, visible, Some(scale));
    crate::performance::surface("placed", id, Some((frame, visible, placement.scale)));
    Ok(placement)
}

/// A presentation request whose waits the end of the layout transaction of its window ends: its app DOM wait, by a value on
/// its sender, and its raster wait, by the images of the window (docs/spec/native-surfaces.md#layout-transaction).
struct LayoutWaits {
    owner: Handle,
    ticket: u64,
    dom: mpsc::Sender<Result<(), String>>,
    images: images::Images,
}

/// The presentation requests whose waits are open.
static LAYOUT_WAITS: Mutex<Vec<LayoutWaits>> = Mutex::new(Vec::new());

fn layout_waits() -> std::sync::MutexGuard<'static, Vec<LayoutWaits>> {
    // default: a lock that a panicking thread poisoned still holds the open waits, which each change keeps whole; the panic
    // hook records the panic.
    LAYOUT_WAITS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ends the waits of every presentation request of the window owner, because its layout transaction ended: by a press or key
/// event, by a cancel or by the end of its page. The native observer calls it on the main thread.
pub(crate) fn layout_ended(owner: Handle) {
    let ended: Vec<LayoutWaits> = {
        let mut waits = layout_waits();
        let (ended, open) = std::mem::take(&mut *waits)
            .into_iter()
            .partition(|wait| wait.owner == owner);
        *waits = open;
        ended
    };
    for wait in ended {
        if wait.dom.send(Ok(())).is_err() {
            crate::application_log::log_info(
                "surface layout",
                "the layout ended after its request had ended its app DOM wait",
            );
        }
        wait.images.end_waits();
    }
}

/// Cancels every layout transaction of window and ends its run, because the page that holds their tickets ended: its web
/// content process ended (docs/spec/native-surfaces.md#layout-transaction). It does not wait for the UI thread.
pub(crate) fn page_layout_ended(window: &Window) -> Result<(), String> {
    let data = window_data(window)?;
    let target = window.clone();
    end_page_layout(
        &data.running,
        |work| platform::current()?.enqueue_ui(work),
        move || {
            if let Ok(data) = window_data(&target) {
                log_failure(
                    "surface layout cancel",
                    data.documents.presentation().abandon_all(),
                );
            }
            match crate::windows::native_owner(&target) {
                Ok(owner) => log_failure(
                    "surface layout cancel",
                    platform::current().and_then(|platform| platform.cancel_layout(owner)),
                ),
                Err(error) => log_error("surface layout cancel", error),
            }
        },
    )
}

/// Ends the run of the page that ended and queues the cancel of every layout transaction of its window in the turn in which the
/// host learns of that end (docs/spec/native-surfaces.md#layout-transaction).
fn end_page_layout(
    running: &Running,
    enqueue: impl FnOnce(Box<dyn FnOnce() + Send>) -> Result<(), String>,
    cancel: impl FnOnce() + Send + 'static,
) -> Result<(), String> {
    end_run(running);
    enqueue(Box::new(cancel))
}

/// Forgets the waits of the request of ticket, which ended.
fn forget_layout_waits(ticket: u64) {
    layout_waits().retain(|wait| wait.ticket != ticket);
}

/// Asks the presentation notice of window in a step of the main thread. ready receives the end of the notice, or the end of
/// the layout transaction of the window.
fn ask_presentation_notice(
    window: &Window,
    ticket: u64,
    ready: mpsc::Sender<Result<(), String>>,
    images: images::Images,
) -> Result<(), String> {
    let dispatch = surface_dispatch(window, Some(ticket), "present", "present-dom-register-ui");
    let target = window.clone();
    window
        .post(move || {
            surface_dispatch_result(dispatch, || {
                match crate::windows::native_owner(&target) {
                    Ok(owner) => layout_waits().push(LayoutWaits {
                        owner,
                        ticket,
                        dom: ready.clone(),
                        images,
                    }),
                    Err(error) => log_error("DOM presentation", error),
                }
                let failed = ready.clone();
                let callback_dispatch =
                    surface_dispatch(&target, Some(ticket), "present", "present-dom-callback");
                let outcome = target.after_drawn(ticket, move |presented| {
                    let sent = surface_dispatch_result(callback_dispatch.clone(), || {
                        ready.send(presented)
                    });
                    match sent {
                        Ok(()) => {}
                        // A failure after the request ended was not reported by that request, so it is left as an
                        // error line.
                        Err(mpsc::SendError(Err(error))) => log_error("DOM presentation", error),
                        Err(mpsc::SendError(Ok(()))) => crate::application_log::log_info(
                            "surface",
                            "surface readiness arrived after its request ended",
                        ),
                    }
                });
                if let Err(error) = outcome {
                    // A failure after the request ended was not reported by that request, so it is left as an error line.
                    if let Err(mpsc::SendError(Err(error))) = failed.send(Err(error.to_string())) {
                        log_error("DOM presentation", error);
                    }
                }
            })
        })
        .map_err(|error| error.to_string())
}

/// Waits for the end of the presentation notice that [`ask_presentation_notice`] asked for, or for the end of the layout
/// transaction of the window. No wait ends by time (docs/spec/native-surfaces.md#layout-transaction).
fn await_presentation_notice(ready: &mpsc::Receiver<Result<(), String>>) -> Result<(), String> {
    ready
        .recv()
        .map_err(|error| format!("application documents did not present: {error}"))?
}

/// Checks the presentation mark of the preparation that the DOM drew. It does not block later preparations or the
/// AppKit event loop.
pub async fn present(window: Window, request: PresentRequest) -> Result<Vec<Placement>, String> {
    let ticket = request.ticket;
    let finished = window.clone();
    let context = window_data(&window)?;
    let images = context.images.clone();
    let notice_images = context.images.clone();
    let presentation_window = finished.clone();
    let commit_window = presentation_window.clone();
    let presentation_work_window = presentation_window.clone();
    let placements = request.placements;
    let presentation_settled = request.settled;
    let (dom_tx, dom_rx) = mpsc::channel();
    let preparation_window = presentation_window.clone();
    let preparation_context = context.clone();
    let preparation_placements = placements.clone();
    let raster_window = window.clone();
    let blocking = window.app_handle().clone();
    let ready = blocking
        .spawn_blocking(move || -> Result<Vec<(String, u64)>, String> {
            complete_layout_presentation(
                || {
                    ask_presentation_notice(
                        &presentation_work_window,
                        ticket,
                        dom_tx,
                        notice_images,
                    )
                },
                || await_presentation_notice(&dom_rx),
                || {
                    surface_raster_wait_with(
                        surface_dispatch(
                            &raster_window,
                            Some(ticket),
                            "present",
                            "present-raster-wait",
                        ),
                        surface_dispatch_timestamp,
                        record_surface_dispatch,
                        || crate::composition::refresh_image_rasters(&raster_window),
                        || match images.wait_layout_rasters(presentation_settled) {
                            Err(reason) if reason == images::LAYOUT_WAIT_ENDED => Ok(()),
                            Err(reason) => Err(format!(
                                "the current image raster failed to present: {reason}"
                            )),
                            Ok(()) => Ok(()),
                        },
                    )
                },
                || {
                    let (prepared_tx, prepared_rx) = mpsc::channel();
                    let target = preparation_window.clone();
                    let context = preparation_context.clone();
                    let placements = preparation_placements.clone();
                    let dispatch = surface_dispatch(
                        &preparation_window,
                        Some(ticket),
                        "present",
                        "present-prepare-ui",
                    );
                    platform::current()?.enqueue_ui(Box::new(move || {
                        surface_dispatch_result(dispatch, || {
                            let prepared = (|| -> Result<Vec<(String, u64)>, String> {
                                let platform = platform::current()?;
                                let placed = placements
                                    .iter()
                                    .map(|placement| {
                                        let handle = context
                                            .surface_hosts
                                            .lock()
                                            // default: a lock that a panicking thread poisoned still holds the surface registrations,
                                            // which are only read; the panic hook records the panic.
                                            .unwrap_or_else(PoisonError::into_inner)
                                            .get(&placement.id)
                                            .copied()
                                            .ok_or_else(|| {
                                                format!(
                                                    "surface {:?} closed before presentation",
                                                    placement.id
                                                )
                                            })?;
                                        platform.set_surface_hidden_handle(
                                            handle,
                                            !placement.visible,
                                        )?;
                                        // The frame was fitted by the preparation of this ticket, so it keeps the scale that the preparation answered.
                                        let frame = platform.surface_frame(handle)?;
                                        Ok(seated_placement(
                                            &placement.id,
                                            frame,
                                            placement.visible,
                                            placement.scale,
                                        ))
                                    })
                                    .collect::<Result<Vec<_>, String>>()?;
                                documents::join_shown_views(&target, platform, ticket, &placed)
                                    .map(|outcome| outcome.joined)
                            })();
                            match prepared_tx.send(prepared) {
                                Ok(()) => {}
                                Err(mpsc::SendError(Err(error))) => {
                                    log_error("surface placement", error);
                                }
                                Err(mpsc::SendError(Ok(_))) => crate::application_log::log_info(
                                    "surface",
                                    "root-view presentation setup arrived after its request ended",
                                ),
                            }
                        });
                    }))?;
                    // The step ends when the UI queue runs it; a queue that drops it drops its sender.
                    prepared_rx.recv().map_err(|error| {
                        format!("root-view presentation setup did not complete: {error}")
                    })?
                },
            )
        })
        .await
        .map_err(|error| error.to_string());
    forget_layout_waits(ticket);
    let ready = ready?;
    let mut joined_generations = match ready {
        Ok(joined) => joined,
        Err(error) => {
            // A presentation failure occurs after sync opened the native transaction. The transaction is released before
            // returning so that the next split does not wait forever behind the failed owner.
            return Err(cancel_layout_after_setup_error(error, || {
                let target = window.clone();
                let dispatch =
                    surface_dispatch(&target, Some(ticket), "present", "present-cancel-setup-ui");
                platform::current()?.enqueue_ui(Box::new(move || {
                    surface_dispatch_result(dispatch, || {
                        log_failure(
                            "surface layout cancel",
                            cancel_layout_with_waits(&target, ticket),
                        );
                    });
                }))
            }));
        }
    };
    let (ui_tx, mut ui_rx) = tokio::sync::mpsc::channel(1);
    // A commit can call an AppKit redraw, so it runs outside the Tao event lock.
    let commit_dispatch =
        surface_dispatch(&commit_window, Some(ticket), "present", "present-commit-ui");
    platform::current()?.enqueue_ui(Box::new(move || {
        surface_dispatch_result(commit_dispatch, || {
            let result = (|| -> Result<Vec<Placement>, String> {
                let platform = platform::current()?;
                let (placed, (committed, joined_generations)) = commit_presentation(
                    ticket,
                    &placements,
                    |p| {
                        let handle = context
                            .surface_hosts
                            .lock()
                            // default: a lock that a panicking thread poisoned still holds the surface registrations,
                            // which are only read; the panic hook records the panic.
                            .unwrap_or_else(PoisonError::into_inner)
                            .get(&p.id)
                            .copied()
                            .ok_or_else(|| {
                                format!("surface {:?} closed before presentation", p.id)
                            })?;
                        // The frame was fitted by the preparation of this ticket, so it keeps the scale that the preparation answered.
                        let frame = platform.surface_frame(handle)?;
                        Ok(seated_placement(&p.id, frame, p.visible, p.scale))
                    },
                    |ticket, placed| {
                        commit_layout_after_root_joins(
                            placed,
                            std::mem::take(&mut joined_generations),
                            |surface| context.documents.views().generation(surface),
                            |surface, generation, placement| {
                                context
                                    .documents
                                    .presentation()
                                    .needs_join(surface, generation, placement)
                            },
                            |missing| {
                                documents::join_shown_views(
                                    &presentation_window,
                                    platform,
                                    ticket,
                                    missing,
                                )
                            },
                            || {
                                let dispatch = surface_dispatch(
                                    &presentation_window,
                                    Some(ticket),
                                    "present",
                                    "present-native-commit-ui",
                                );
                                with_native_owner(&presentation_window, move |owner| {
                                    surface_dispatch_result(dispatch, || {
                                        platform.commit_layout(owner, ticket)
                                    })
                                })
                                .map_err(|error| error.to_string())
                            },
                        )
                    },
                    || cancel_layout_with_waits(&presentation_window, ticket),
                )?;
                if !committed {
                    return Err(uncommitted_presentation(ticket, || {
                        documents::abandon_layout_presentation_waits(&presentation_window, ticket)
                    }));
                }
                let committed_views =
                    committed_view_updates(&placed, &joined_generations, |surface| {
                        context.documents.views().generation(surface)
                    });
                context.documents.presentation().commit(committed_views);
                // The preparation update and the end decision run in order on the same UI thread.
                if committed
                    && presentation_settled
                    && context.running.prepared.load(Ordering::Relaxed) == ticket
                {
                    announce_run(&presentation_window, &context.running, false)?;
                }
                exposure::window_changed(&presentation_window);
                Ok(placed)
            })();
            if let Err(failure) = ui_tx.try_send(result) {
                // Only the receiving side can close the channel, so if it is not closed now, the channel was full when the
                // result was sent. The channel receives only this one result, so a full channel is a failure that discarded
                // the result.
                let closed = ui_tx.is_closed();
                match (closed, failure.into_inner()) {
                    (false, _) => log_error(
                        "surface placement",
                        "the result channel is full and the result was dropped",
                    ),
                    // A failure after the request ended was not reported by that request, so it is left as an error line.
                    (true, Err(error)) => log_error("surface placement", error),
                    (true, Ok(_)) => crate::application_log::log_info(
                        "surface",
                        "surface placement result arrived after its request ended",
                    ),
                }
            }
        });
    }))?;
    ui_rx
        .recv()
        .await
        .ok_or("the main webview closed before presenting")?
}

/// Sets whether a run goes and returns whether that changed it. The end of a run ends each wait for the presented state that
/// waited for it.
pub(crate) fn set_run(running: &Running, going: bool) -> bool {
    // default: a lock that a panicking thread poisoned still holds the run flag, which this call sets; the panic hook records
    // the panic.
    let mut held = running.going.lock().unwrap_or_else(PoisonError::into_inner);
    if *held == going {
        return false;
    }
    *held = going;
    if !going {
        for done in running
            .settled
            .lock()
            // default: a lock that a panicking thread poisoned still holds the settled senders, which the end of the run
            // drains; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .drain(..)
        {
            if done.send(()).is_err() {
                crate::application_log::log_info(
                    "surface",
                    "surface settled notification arrived after its request ended",
                );
            }
        }
    }
    true
}

/// Ends the run of a window with the transaction of its ticket: a cancel, the start of a new page and the close of the window end
/// it in their turn, so no wait for the presented state waits for a run that nothing ends
/// (docs/spec/native-surfaces.md#layout-transaction). Returns whether a run went.
pub(crate) fn end_run(running: &Running) -> bool {
    set_run(running, false)
}

/// Raises run-began and run-ended. The page reports whether a later update follows, and this function raises an event
/// only when that value changes.
fn announce_run(window: &Window, running: &Running, going: bool) -> Result<(), String> {
    if !set_run(running, going) {
        return Ok(());
    }
    let name = if going { "run-began" } else { "run-ended" };
    emit_window(window, name, ()).map_err(|e| e.to_string())
}

/// Creates the native handle of a logical surface. A failure and a 0 handle are an error that holds the surface id.
pub fn create_logical_surface_handle(
    create: impl FnOnce() -> Result<crate::platform::Handle, String>,
    id: &str,
) -> Result<crate::platform::Handle, String> {
    let handle = create().map_err(|error| format!("surface {id}: create: {error}"))?;
    if handle == 0 {
        return Err(format!("surface {id}: create returned a nil handle"));
    }
    Ok(handle)
}

/// The native objects that are closed when the window closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowNative {
    Document(Handle),
    Image(Handle),
    Surface(Handle),
}

/// Creates the native surface of `id` and names it in `named` in one step of the main thread, so a reading of the native
/// surfaces of the window in another step never finds the surface without its name. A failed creation names nothing.
pub fn create_named_surface(
    named: &Mutex<HashMap<Handle, String>>,
    id: &str,
    create: impl FnOnce() -> Result<Handle, String>,
) -> Result<Handle, String> {
    let handle = create_logical_surface_handle(create, id)?;
    named
        .lock()
        // default: a lock that a panicking thread poisoned still holds the surface names, which the creation fills; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .insert(handle, id.to_string());
    Ok(handle)
}

/// Runs the creation of a native surface of an open window. A layout request of the page can still be in flight when
/// the window closes, and a surface created after that close has nothing that closes it, so a closed window fails with
/// the error of its records.
pub(crate) fn create_in_open_window(
    records: &Result<Arc<crate::windows::WindowData>, String>,
    create: impl FnOnce() -> Result<Handle, String>,
) -> Result<Handle, String> {
    records.as_ref().map_err(Clone::clone)?;
    create()
}

/// Creates the native surface of `id` and registers it in `named` and `hosts` in one step of the main thread. The window
/// status reads the native views with `hosts`, so a view that exists is always registered in `hosts` too.
pub fn create_registered_surface(
    named: &Mutex<HashMap<Handle, String>>,
    hosts: &Mutex<HashMap<String, Handle>>,
    id: &str,
    create: impl FnOnce() -> Result<Handle, String>,
) -> Result<Handle, String> {
    let handle = create_named_surface(named, id, create)?;
    hosts
        .lock()
        // default: a lock that a panicking thread poisoned still holds the surface registrations, which the creation fills;
        // the panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .insert(id.to_string(), handle);
    Ok(handle)
}

/// Closes the native surface `handle` of `id` and forgets its registration in `hosts` and its name in `named`, in one
/// step of the main thread. A reading of the window state in another step finds either the surface with its
/// registration and name or neither. The registration is forgotten only when it still holds `handle`; otherwise the
/// surface was closed by another step (a window close) and nothing is closed here, which returns Ok(false). The
/// registration and the name are forgotten also when the close fails, and the failure is returned.
pub fn close_registered_surface(
    named: &Mutex<HashMap<Handle, String>>,
    hosts: &Mutex<HashMap<String, Handle>>,
    id: &str,
    handle: Handle,
    close: impl FnOnce(Handle) -> Result<(), String>,
) -> Result<bool, String> {
    let registered = {
        // default: a lock that a panicking thread poisoned still holds the surface registrations, which the close
        // amends; the panic hook records the panic.
        let mut hosts = hosts.lock().unwrap_or_else(PoisonError::into_inner);
        if hosts.get(id) == Some(&handle) {
            hosts.remove(id);
            true
        } else {
            false
        }
    };
    if !registered {
        return Ok(false);
    }
    let closed = close(handle);
    named
        .lock()
        // default: a lock that a panicking thread poisoned still holds the surface names, which the close amends; the panic
        // hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&handle);
    closed.map(|()| true)
}

/// Runs `apply` with the native surface `handle` of `id` in a step of the main thread while `hosts` still registers `handle` for
/// `id`, and returns its result. The sync reads `handle` from `hosts` before it queues the step, and a window close queued before the
/// step closes the native surface and forgets its registration (close_registered_surface, close_window_surfaces), so a handle that
/// is no longer registered names no view: the step applies nothing and returns Ok(None). Every close runs on the main thread, as this
/// step does, so no close runs between the check and `apply`.
pub fn with_registered_surface<T>(
    hosts: &Mutex<HashMap<String, Handle>>,
    id: &str,
    handle: Handle,
    apply: impl FnOnce(Handle) -> Result<T, String>,
) -> Result<Option<T>, String> {
    let registered = hosts
        .lock()
        // default: a lock that a panicking thread poisoned still holds the surface registrations, which are only read; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .get(id)
        == Some(&handle);
    if !registered {
        return Ok(None);
    }
    apply(handle).map(Some)
}

/// Returns the surfaces of `hosts` that the list `alive` of the page no longer holds, with their handles. It does not
/// change `hosts`: the surface stays registered until its close step runs, so a window status reading before that step
/// still finds the native view of the surface. The caller closes each returned surface with close_registered_surface.
pub fn removed_surfaces(
    hosts: &Mutex<HashMap<String, Handle>>,
    alive: &HashSet<String>,
) -> Result<Vec<(String, Handle)>, String> {
    // default: a lock that a panicking thread poisoned still holds the surface registrations, which are only read; the
    // panic hook records the panic.
    let hosts = hosts.lock().unwrap_or_else(PoisonError::into_inner);
    let mut removed: Vec<(String, Handle)> = hosts
        .iter()
        .filter(|(id, _)| !alive.contains(*id))
        .map(|(id, handle)| (id.clone(), *handle))
        .collect();
    removed.sort();
    Ok(removed)
}

/// Closes the document regions and the image regions of surface and then surface, whose handle is handle, and returns each
/// failure with its object kind. The registries give up the regions of the surface before their natives close. The close of
/// a window and the removal of a surface by a sync both close a surface through this sequence, because the platform refuses
/// the close of a document region whose surface closed. A failed close does not stop the others. close closes one native
/// object and is called on the main thread.
pub fn close_surface_natives(
    surface: &str,
    handle: Handle,
    documents: &documents::Documents,
    images: &images::Images,
    close: &mut dyn FnMut(WindowNative) -> Result<(), String>,
) -> Vec<String> {
    let natives = documents
        .remove_surface(surface)
        .into_iter()
        .map(WindowNative::Document)
        .chain(
            images
                .remove_surface(surface)
                .into_iter()
                .map(WindowNative::Image),
        )
        .chain(std::iter::once(WindowNative::Surface(handle)));
    let mut failures = Vec::new();
    for native in natives {
        if let Err(error) = close(native) {
            let kind = match native {
                WindowNative::Document(_) => "document region",
                WindowNative::Image(_) => "image region",
                WindowNative::Surface(_) => "surface",
            };
            failures.push(format!("surface {surface:?}: closing the {kind}: {error}"));
        }
    }
    failures
}

/// For each logical surface of a closing window, closes the document regions and the image regions and then closes the
/// surface (close_surface_natives). Surfaces are closed in id order.
///
/// A logical surface holds a main webview and a document region has its own web content process, so a surface and a
/// region that are not closed leave the webview and its web content process behind even after the window closed. If one
/// object cannot be closed, the others are still closed and all failures are returned. close closes one native object
/// and is called on the main thread.
pub fn close_window_surfaces(
    surfaces: HashMap<String, Handle>,
    documents: &documents::Documents,
    streams: &documents::Streams,
    images: &images::Images,
    close: &mut dyn FnMut(WindowNative) -> Result<(), String>,
) -> Result<(), String> {
    let mut surfaces: Vec<_> = surfaces.into_iter().collect();
    surfaces.sort();
    let mut failures = Vec::new();
    for (surface, handle) in surfaces {
        // The streams and the request logs end with the regions of the surface. A view of the surface ends with its window.
        documents.lifecycle().record_end(&surface, "window-closed");
        streams.remove_surface(&surface);
        failures.extend(close_surface_natives(
            &surface, handle, documents, images, close,
        ));
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("; "))
    }
}

#[cfg(test)]
#[path = "surfaces_test.rs"]
mod tests;
