//! The layer document of the top layer of a page host ([top layer](../../../../docs/spec/native-surfaces.md#top-layer)).

use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::application_log::log_failure;
use crate::exposure;
use crate::framework::Color;
use crate::framework::Manager;
use crate::framework::{LogicalPosition, LogicalSize, Webview, WebviewBuilder, WebviewUrl, Window};
use crate::platform;
use crate::surfaces::{PageFocus, isolate_webview};
use crate::windows::{emit_window, root_view, window_data};

/// The size of the main page, which the layer web view takes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Viewport {
    pub w: f64,
    pub h: f64,
}

/// The argument of `topLayerDraw`: the drawings of the parts, the viewport, and the style sheets text when it changed.
#[derive(Debug, Clone, Deserialize)]
pub struct DrawRequest {
    pub revision: u64,
    #[serde(default)]
    pub css: Option<String>,
    #[serde(default)]
    pub viewport: Viewport,
    #[serde(default)]
    pub parts: Option<serde_json::Value>,
}

/// The whole content of the layer document.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Content {
    pub revision: u64,
    pub css: String,
    pub viewport: Viewport,
    pub parts: serde_json::Value,
}

/// The last content of the layer document of a window.
#[derive(Debug, Default)]
pub struct PageLayer {
    content: Content,
}

impl PageLayer {
    /// take keeps the drawing of request as the content of the document: the style sheets text stays the last one sent when
    /// request carries none, and the parts are a list.
    pub fn take(&mut self, request: DrawRequest) -> Content {
        if let Some(css) = request.css {
            self.content.css = css;
        }
        self.content.revision = request.revision;
        self.content.viewport = request.viewport;
        self.content.parts = match request.parts {
            Some(parts) if !parts.is_null() => parts,
            // default: a drawing without parts is the empty list, which the layer document draws as no copy.
            _ => serde_json::Value::Array(Vec::new()),
        };
        self.content.clone()
    }

    /// The whole content, which the layer document asks for when it loads.
    pub fn content(&self) -> Content {
        self.content.clone()
    }

    /// clear empties the content when the main page ends: the next page draws from revision 1.
    pub fn clear(&mut self) {
        self.content = Content {
            parts: serde_json::Value::Array(Vec::new()),
            ..Content::default()
        };
    }
}

/// The layer document of a window: its content and its web view once created.
#[derive(Default)]
pub(crate) struct Held {
    layer: PageLayer,
    view: Option<Webview>,
}

/// The record of the layer document of a window, which the window data holds.
#[derive(Default)]
pub(crate) struct Page(Mutex<Held>);

impl Page {
    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        // default: a lock that a panicking thread poisoned still holds the layer document, which the next drawing amends; the
        // panic hook records the panic.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The label of the layer web view of window.
fn label_of(window: &Window) -> String {
    format!("top-layer-{}", window.label())
}

/// draw gives the layer document of window the drawing of the page (`topLayerDraw`). The first drawing creates the layer web
/// view, a transparent child web view that the platform adopts as the top layer at once, so it takes no point before its items
/// come; the document asks for the content when it loads. Later drawings reach it as the event `top-layer-content`.
pub fn draw(window: &Window, request: DrawRequest) -> Result<(), String> {
    let platform = platform::current()?;
    if !platform.draws_page_top_layer() {
        return Err("the platform draws no top layer of a page".into());
    }
    let context = window_data(window)?;
    let css_sent = request.css.is_some();
    let (content, previous, view) = {
        let mut held = context.page_layer.held();
        let previous = held.layer.content.viewport;
        let content = held.layer.take(request);
        (content, previous, held.view.clone())
    };
    let Some(view) = view else {
        let view = create(window, content.viewport)?;
        context.page_layer.held().view = Some(view);
        return Ok(());
    };
    if content.viewport != previous {
        place(&view, content.viewport)?;
    }
    let mut event = serde_json::json!({
        "revision": content.revision,
        "viewport": content.viewport,
        "parts": content.parts,
    });
    if css_sent {
        event["css"] = serde_json::Value::String(content.css);
    }
    emit_window(window, "top-layer-content", event).map_err(|e| e.to_string())
}

/// Sizes the layer web view to the viewport of the page.
fn place(view: &Webview, viewport: Viewport) -> Result<(), String> {
    let platform = platform::current()?;
    view.with_webview(move |webview| {
        log_failure(
            "top layer place",
            platform.place_webview(&webview, 0.0, 0.0, viewport.w, viewport.h),
        )
    })
    .map_err(|e| e.to_string())
}

/// Creates the layer web view of window at the size of viewport and adopts it as the top layer of the window.
fn create(window: &Window, viewport: Viewport) -> Result<Webview, String> {
    let platform = platform::current()?;
    let mut target = root_view(window)
        .ok_or("the main webview is gone")?
        .url()
        .map_err(|e| e.to_string())?;
    target.set_path("/top-layer.html");
    target.set_query(None);
    let view = window
        .add_child(
            WebviewBuilder::new(
                label_of(window),
                WebviewUrl::External("about:blank".parse().unwrap()),
            )
            .background_color(Color(0, 0, 0, 0))
            .focused(false),
            LogicalPosition::new(0.0, 0.0),
            LogicalSize::new(viewport.w.max(1.0), viewport.h.max(1.0)),
        )
        .map_err(|e| e.to_string())?;
    let adopted = isolate_webview(&view, PageFocus::Ignored).and_then(|()| {
        let owner = platform.window_handle(window)?;
        exposure::with_view(&view, move |native| {
            let handle = platform.view_id(native)?;
            platform.adopt_top_layer(owner, handle)
        })
    });
    // The document loads after the view is isolated and adopted, as a modal document does (modals.rs show_modal).
    let adopted = adopted.and_then(|layer| {
        view.navigate(target)
            .map(|()| layer)
            .map_err(|e| e.to_string())
    });
    match adopted {
        Ok(layer) => {
            window_data(window)?.top_layer.set_page(layer);
            Ok(view)
        }
        Err(error) => {
            log_failure("top layer close", view.close().map_err(|e| e.to_string()));
            Err(format!("top layer: {error}"))
        }
    }
}

/// Refuses a call of a document that is not the layer document of its window.
fn of_layer(webview: &Webview, call: &str) -> Result<Window, String> {
    let window = webview.window();
    if webview.label() != label_of(&window) {
        return Err(format!(
            "{call}: the calling document is not the layer document of the window"
        ));
    }
    Ok(window)
}

/// content answers the layer document its whole content when it loads (`topLayerContent`).
pub fn content(webview: &Webview) -> Result<Content, String> {
    let window = of_layer(webview, "topLayerContent")?;
    Ok(window_data(&window)?.page_layer.held().layer.content())
}

/// drawn relays to the main page that the layer document drew revision (`topLayerDrawn`).
pub fn drawn(webview: &Webview, revision: u64) -> Result<(), String> {
    let window = of_layer(webview, "topLayerDrawn")?;
    emit_window(
        &window,
        "top-layer-drawn",
        serde_json::json!({ "revision": revision }),
    )
    .map_err(|e| e.to_string())
}

/// pick relays a click in a copy to the main page, which clicks the same element of the real part (`topLayerPick`).
pub fn pick(webview: &Webview, revision: u64, part: String, path: Vec<u64>) -> Result<(), String> {
    let window = of_layer(webview, "topLayerPick")?;
    emit_window(
        &window,
        "top-layer-pick",
        serde_json::json!({ "revision": revision, "part": part, "path": path }),
    )
    .map_err(|e| e.to_string())
}

/// ready tells the main page of window that the host draws its top layer, at the ready of the page. A window without a main page
/// draws its own top layer and has no page that reads the event (F2155).
pub(crate) fn ready(window: &Window) -> Result<(), String> {
    if !window.app_handle().framework().main_page() {
        return Ok(());
    }
    if !platform::current()?.draws_page_top_layer() {
        return Ok(());
    }
    emit_window(window, "top-layer-ready", ()).map_err(|e| e.to_string())
}

/// clear empties the layer document of window when its main page ends: the next page draws from revision 1.
pub(crate) fn clear(window: &Window) -> Result<(), String> {
    let context = window_data(window)?;
    let shown = {
        let mut held = context.page_layer.held();
        held.layer.clear();
        held.view.is_some()
    };
    if !shown {
        return Ok(());
    }
    emit_window(
        window,
        "top-layer-content",
        serde_json::json!({ "revision": 0, "css": "", "parts": [] }),
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "top_layer_page_test.rs"]
mod top_layer_page_test;
