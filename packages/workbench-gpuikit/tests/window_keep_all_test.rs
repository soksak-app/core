//! The workbench window keeps Hangul words whole throughout its text.

#[path = "support/fonts.rs"]
mod fonts;

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{Context, IntoElement, ParentElement, Render, Styled, div, px, size};
use soksak_workbench_gpuikit::{
    components::{FontStack, FrameLook, StackFont},
    components_chrome::document_root,
    components_sidebar::SidebarNoSet,
    declarations::declarations,
    shell::{Applied, default_look},
};

const SIDEBAR_TEXT: &str = "세트 없음 — 설정 › 작업 공간에서 고른다";
const LONG_WORD: &str = "a-very-long-unbroken-word-that-needs-wrapping";

struct TextRoot {
    width: f32,
    applied: Applied,
    sidebar_layout: Rc<RefCell<Option<gpui_kit::TextLayout>>>,
    long_word_layout: Rc<RefCell<Option<gpui_kit::TextLayout>>>,
}

impl Render for TextRoot {
    fn render(&mut self, _: &mut gpui_kit::Window, _: &mut Context<Self>) -> impl IntoElement {
        let frame: FrameLook = self.applied.frame().expect("the frame look");
        let sidebar_text = gpui_kit::StyledText::new(SIDEBAR_TEXT);
        *self.sidebar_layout.borrow_mut() = Some(sidebar_text.layout().clone());
        let long_word = gpui_kit::StyledText::new(LONG_WORD);
        *self.long_word_layout.borrow_mut() = Some(long_word.layout().clone());

        let font = FontStack::declared(declarations().font_stack(&self.applied.font));
        let text = document_root(&frame, &self.applied.font_stack())
            .w(px(self.width))
            .h(px(300.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w(px(self.width))
                    .stack_font(&font)
                    .child(SidebarNoSet::new(SIDEBAR_TEXT, frame.clone()))
                    .child(div().min_w_0().child(long_word))
                    .child(div().min_w_0().child(sidebar_text)),
            );
        text
    }
}

fn layouts(width: f32) -> (String, String) {
    let (mut app, fonts) = fonts::app(&[]);
    let sidebar_layout = Rc::new(RefCell::new(None));
    let long_word_layout = Rc::new(RefCell::new(None));
    let root_sidebar_layout = sidebar_layout.clone();
    let root_long_word_layout = long_word_layout.clone();
    let (_, cx) = app.add_window_view(move |_, _| TextRoot {
        width,
        applied: default_look(),
        sidebar_layout: root_sidebar_layout,
        long_word_layout: root_long_word_layout,
    });
    cx.simulate_resize(size(px(width), px(300.)));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
    let sidebar = sidebar_layout
        .borrow()
        .as_ref()
        .expect("the sidebar text is laid out in the window")
        .wrapped_text();
    let long_word = long_word_layout
        .borrow()
        .as_ref()
        .expect("the long word is laid out in the window")
        .wrapped_text();
    (sidebar, long_word)
}

fn is_hangul(character: char) -> bool {
    ('\u{AC00}'..='\u{D7A3}').contains(&character)
}

fn splits_hangul_word(text: &str) -> bool {
    text.split('\n').collect::<Vec<_>>().windows(2).any(|lines| {
        matches!((lines[0].chars().last(), lines[1].chars().next()),
            (Some(left), Some(right)) if is_hangul(left) && is_hangul(right))
    })
}

#[test]
fn window_root_keeps_sidebar_no_set_words_whole_when_wrapping() {
    let width = 120.;
    let (sidebar, long_word) = layouts(width);
    assert!(
        sidebar.contains('\n'),
        "the sidebar no-set text did not wrap at {width}px: {sidebar:?}"
    );
    assert!(
        !splits_hangul_word(&sidebar),
        "the sidebar no-set text split a Hangul word at {width}px: {sidebar:?}"
    );
    assert!(
        long_word.contains('\n'),
        "the window's keep-all style stopped a long word from wrapping at {width}px: {long_word:?}"
    );
}
