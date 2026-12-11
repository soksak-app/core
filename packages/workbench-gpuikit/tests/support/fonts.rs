//! A text system for the font tests of the component set. The text system of the GPUI test platform holds no family and lays out
//! every font alike, so a font test gives its application this text system, which holds the families that the test names, records
//! the family and the fallbacks of the first run of each laid out line, and lays it out as the test platform does.

// Each test binary that includes the fonts uses a part of them.
#![allow(dead_code)]

use std::{
    borrow::Cow,
    collections::HashMap,
    sync::{Arc, Mutex},
};

use gpui_kit::{
    Bounds, DevicePixels, Font, FontId, FontMetrics, FontRun, GlyphId, LineLayout, NoopTextSystem,
    Pixels, PlatformTextSystem, RenderGlyphParams, Size, TestAppContext, TestDispatcher,
    TextRenderingMode,
};
use soksak_workbench_gpuikit::components::{FontStack, read_font_families};

/// Fonts is the text system: held is the families that it holds, the id of each requested font is its index in fonts, and lines
/// holds each laid out line with the family and the fallbacks of its first run.
pub struct Fonts {
    held: Vec<String>,
    fonts: Mutex<Vec<(String, Vec<String>)>>,
    lines: Mutex<HashMap<String, (String, Vec<String>)>>,
    noop: NoopTextSystem,
}

impl Fonts {
    /// line returns the family and the fallbacks of the laid out line text.
    pub fn line(&self, text: &str) -> (String, Vec<String>) {
        let lines = self.lines.lock().unwrap();
        lines
            .get(text)
            .cloned()
            .unwrap_or_else(|| panic!("no line {text:?} among {lines:?}"))
    }

    /// laid returns whether the text system laid out the line text.
    pub fn laid(&self, text: &str) -> bool {
        self.lines.lock().unwrap().contains_key(text)
    }

    /// laid_lines returns the line texts that the text system shaped.
    pub fn laid_lines(&self) -> Vec<String> {
        self.lines.lock().unwrap().keys().cloned().collect()
    }

    /// chosen returns the family and the fallbacks that stack takes over the families of the text system.
    pub fn chosen(&self, stack: &FontStack) -> (String, Vec<String>) {
        let (family, fallbacks) = stack.choose(&self.held.iter().cloned().collect());
        (family.to_string(), fallbacks.fallback_list().to_vec())
    }
}

/// app returns an application whose text system holds the families held and the text system, with the families read on this thread.
pub fn app(held: &[&str]) -> (TestAppContext, Arc<Fonts>) {
    let fonts = Arc::new(Fonts {
        held: held.iter().map(|family| family.to_string()).collect(),
        fonts: Mutex::default(),
        lines: Mutex::default(),
        noop: NoopTextSystem::new(),
    });
    let app = TestAppContext::build_with_text_system(TestDispatcher::new(0), None, fonts.clone());
    app.update(|cx| read_font_families(cx));
    (app, fonts)
}

impl PlatformTextSystem for Fonts {
    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> gpui_kit::Result<()> {
        self.noop.add_fonts(fonts)
    }

    fn all_font_names(&self) -> Vec<String> {
        self.held.clone()
    }

    fn font_id(&self, descriptor: &Font) -> gpui_kit::Result<FontId> {
        let mut fonts = self.fonts.lock().unwrap();
        let font = (
            descriptor.family.to_string(),
            descriptor
                .fallbacks
                .as_ref()
                .map(|fallbacks| fallbacks.fallback_list().to_vec())
                .unwrap_or_default(),
        );
        let index = match fonts.iter().position(|each| *each == font) {
            Some(index) => index,
            None => {
                fonts.push(font);
                fonts.len() - 1
            }
        };
        Ok(FontId(index))
    }

    fn font_metrics(&self, font_id: FontId) -> FontMetrics {
        self.noop.font_metrics(font_id)
    }

    fn typographic_bounds(
        &self,
        font_id: FontId,
        glyph_id: GlyphId,
    ) -> gpui_kit::Result<Bounds<f32>> {
        self.noop.typographic_bounds(font_id, glyph_id)
    }

    fn advance(&self, font_id: FontId, glyph_id: GlyphId) -> gpui_kit::Result<Size<f32>> {
        self.noop.advance(font_id, glyph_id)
    }

    fn glyph_for_char(&self, font_id: FontId, ch: char) -> Option<GlyphId> {
        self.noop.glyph_for_char(font_id, ch)
    }

    fn glyph_raster_bounds(
        &self,
        params: &RenderGlyphParams,
    ) -> gpui_kit::Result<Bounds<DevicePixels>> {
        self.noop.glyph_raster_bounds(params)
    }

    fn rasterize_glyph(
        &self,
        params: &RenderGlyphParams,
        raster_bounds: Bounds<DevicePixels>,
    ) -> gpui_kit::Result<(Size<DevicePixels>, Vec<u8>)> {
        self.noop.rasterize_glyph(params, raster_bounds)
    }

    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        if let Some(run) = runs.first() {
            let font = self.fonts.lock().unwrap()[run.font_id.0].clone();
            self.lines.lock().unwrap().insert(text.to_string(), font);
        }
        self.noop.layout_line(text, font_size, runs)
    }

    fn recommended_rendering_mode(&self, font_id: FontId, font_size: Pixels) -> TextRenderingMode {
        self.noop.recommended_rendering_mode(font_id, font_size)
    }
}
