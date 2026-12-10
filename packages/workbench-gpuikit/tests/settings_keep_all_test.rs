//! The generated settings surface keeps Hangul syllables together in laid-out text.

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{Context, IntoElement, ParentElement, Render, Styled, TestAppContext, div, px, size};
use soksak_workbench_gpuikit::{
    components::{FrameLook, Palette},
    components_settings::SettingsSurface,
    declarations::declarations,
};

const TEXT: &str = "가나다라마 바사아자차 카타파하가 나다라마바사";
type Draw = Box<dyn FnMut() -> gpui_kit::AnyElement>;

struct TextRoot {
    draw: Draw,
}

impl Render for TextRoot {
    fn render(&mut self, _: &mut gpui_kit::Window, _: &mut Context<Self>) -> impl IntoElement {
        (self.draw)()
    }
}

fn wrap_lines(width: f32, keep_all: bool) -> String {
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let layout = Rc::new(RefCell::new(None));
    let saved_layout = layout.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        let text = gpui_kit::StyledText::new(TEXT);
        *saved_layout.borrow_mut() = Some(text.layout().clone());
        let text_element = div().w(px(width)).child(text);
        let root = if keep_all {
            SettingsSurface::new(FrameLook {
                palette: Palette::declared("midnight", "dark").expect("the theme is declared"),
                size: declarations().number("text-base"),
                frame: 1.,
            })
            .part(text_element)
            .into_any_element()
        } else {
            text_element.into_any_element()
        };
        TextRoot {
            draw: Box::new(move || root.clone()),
        }
    });
    cx.simulate_resize(size(px(width), px(300.)));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
    layout
        .borrow()
        .as_ref()
        .expect("the text layout is measured in the window")
        .wrapped_text()
}

fn is_hangul(character: char) -> bool {
    ('\u{AC00}'..='\u{D7A3}').contains(&character)
}

fn splits_hangul(text: &str) -> bool {
    text.split('\n').collect::<Vec<_>>().windows(2).any(|lines| {
        matches!((lines[0].chars().last(), lines[1].chars().next()),
            (Some(left), Some(right)) if is_hangul(left) && is_hangul(right))
    })
}

#[test]
fn settings_surface_keeps_hangul_together_at_a_narrow_width() {
    let width = (40..=180)
        .rev()
        .find(|&width| splits_hangul(&wrap_lines(width as f32, false)))
        .expect("Normal text breaks between Hangul syllables at a narrow width");
    let normal = wrap_lines(width as f32, false);
    assert!(splits_hangul(&normal), "Normal did not split Hangul at {width}px: {normal:?}");

    let settings = wrap_lines(width as f32, true);
    assert!(settings.contains('\n'), "the settings text did not wrap at {width}px: {settings:?}");
    assert!(
        !splits_hangul(&settings),
        "the generated settings surface split Hangul at {width}px: {settings:?}"
    );
}
