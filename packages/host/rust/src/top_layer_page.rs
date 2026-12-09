//! The layer document of the top layer of a page host ([top layer](../../../../docs/spec/native-surfaces.md#top-layer)).

use serde::{Deserialize, Serialize};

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
    /// Stub.
    pub fn take(&mut self, request: DrawRequest) -> Content {
        Content { revision: request.revision, ..Content::default() }
    }
}

#[cfg(test)]
#[path = "top_layer_page_test.rs"]
mod top_layer_page_test;
