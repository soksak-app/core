//! The rename component of the gpuikit workbench: the text field of a tab being renamed ([headers](../../../docs/spec/groups.md#headers)).
//! It takes the focus with its whole text selected when it appears, runs its change handler with each typed text, commits on Enter and
//! on the loss of the focus, and cancels on Escape.

use std::rc::Rc;

use gpui_kit::{
    App, ElementId, Entity, Focusable, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Pixels, RenderOnce, SharedString, Styled, Subscription, Window,
    base::input::{Input, InputEditorStyle, InputEvent, InputState},
    div,
    prelude::FluentBuilder,
    px,
};

use crate::{
    binder::{Binder, Press, Text},
    components::{FrameLook, mix},
    components_binder::Bound,
    declarations::declarations,
};

/// RenameEvents is the subscription of a rename field to its input, with the handlers of the last frame that drew it.
struct RenameEvents {
    handlers: Rc<std::cell::RefCell<(Option<Text>, Option<Press>)>>,
    _subscription: Subscription,
}

/// RenameField is the field of a tab being renamed: the name in the size of the tab, the focus border, and the selection in the focus
/// color mixed into bg at the chrome share rename-selection-mix. It is the element of its name with the role textbox, whose value
/// handler sets the text and runs the change handler.
#[derive(IntoElement)]
pub struct RenameField {
    binder: Rc<Binder>,
    name: SharedString,
    state: Entity<InputState>,
    width: Pixels,
    /// grow is the start margin of a field that takes the room of the name it replaces instead of its width, or None.
    grow: Option<Pixels>,
    text: Pixels,
    look: FrameLook,
    change: Option<Text>,
    commit: Option<Press>,
    cancel: Option<Press>,
}

impl RenameField {
    /// new returns the field of the element name name over the input state state, width wide with the text size text.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        state: &Entity<InputState>,
        (width, text): (Pixels, Pixels),
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            state: state.clone(),
            width,
            grow: None,
            text,
            look,
            change: None,
            commit: None,
            cancel: None,
        }
    }

    /// text sets the text size of the field, the size of the name that it replaces.
    pub fn text(mut self, text: Pixels) -> Self {
        self.text = text;
        self
    }

    /// grow makes the field take the room of the name that it replaces, with its text where the text of the name started: the field
    /// starts start before the name, the margin that the page gives it.
    pub fn grow(mut self, start: Pixels) -> Self {
        self.grow = Some(start);
        self
    }

    /// on_change sets the handler that each typed text runs.
    pub fn on_change(mut self, change: Text) -> Self {
        self.change = Some(change);
        self
    }

    /// on_commit sets the handler that Enter and the loss of the focus run.
    pub fn on_commit(mut self, commit: Press) -> Self {
        self.commit = Some(commit);
        self
    }

    /// on_cancel sets the handler that Escape runs.
    pub fn on_cancel(mut self, cancel: Press) -> Self {
        self.cancel = Some(cancel);
        self
    }
}

impl RenderOnce for RenameField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let id = ElementId::Name(format!("{}/rename", self.name).into());
        let state = self.state.clone();
        let fresh = window.use_keyed_state(id.clone(), cx, |_, _| true);
        let events = window.use_keyed_state(
            ElementId::Name(format!("{}/rename/events", self.name).into()),
            cx,
            move |window, cx| {
                let handlers: Rc<std::cell::RefCell<(Option<Text>, Option<Press>)>> = Rc::default();
                // The input also reports a change for a key that leaves the text as it was, such as Enter, so the field runs the
                // change handler only for a text that differs from the last one.
                let last = std::cell::RefCell::new(state.read(cx).value());
                let subscription = cx.subscribe_in(&state, window, {
                    let handlers = handlers.clone();
                    move |_, state, event: &InputEvent, window, cx| {
                        let (change, commit) = handlers.borrow().clone();
                        match event {
                            InputEvent::Change => {
                                let text = state.read(cx).value();
                                if *last.borrow() != text {
                                    last.replace(text.clone());
                                    if let Some(change) = change {
                                        change(text, window, cx);
                                    }
                                }
                            }
                            InputEvent::PressEnter { .. } | InputEvent::Blur => {
                                if let Some(commit) = commit {
                                    commit(window, cx);
                                }
                            }
                            InputEvent::Focus => {}
                        }
                    }
                });
                RenameEvents {
                    handlers,
                    _subscription: subscription,
                }
            },
        );
        *events.read(cx).handlers.borrow_mut() = (self.change.clone(), self.commit.clone());
        let look = self.look;
        self.state.update(cx, |state, _| {
            state.set_editor_style(InputEditorStyle {
                foreground: p.fg.into(),
                muted_foreground: p.muted.into(),
                caret: p.fg.into(),
                selection: mix(p.focus, d.share("rename-selection-mix"), p.bg).into(),
                ..InputEditorStyle::default()
            })
        });
        // The field takes the focus with its whole text selected when it appears.
        if *fresh.read(cx) {
            fresh.update(cx, |fresh, _| *fresh = false);
            self.state.update(cx, |state, cx| {
                state.focus(window, cx);
                state.select_all(window, cx);
            });
        }
        let cancel = self.cancel.clone();
        let field = div()
            .flex()
            .items_center()
            .when_some(self.grow, |field, start| {
                field.flex_grow(1.).flex_shrink(1.).min_w(px(0.)).ml(start)
            })
            .when(self.grow.is_none(), |field| field.flex_none().w(self.width))
            .h(look.length("bar-tab-root-h"))
            .px(look.length("bar-tab-root-pad"))
            .border(p.bw)
            .border_color(p.focus)
            .rounded(look.radius_small())
            .bg(p.bg)
            .text_color(p.fg)
            .text_size(self.text)
            .line_height(look.line(self.text))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape"
                    && let Some(cancel) = cancel.as_ref()
                {
                    cx.stop_propagation();
                    cancel(window, cx);
                }
            })
            .child(Input::new(&self.state));
        let focus = self.state.focus_handle(cx);
        let (state, change) = (self.state.clone(), self.change.clone());
        Bound::new(self.binder, self.name, field)
            .role("textbox")
            .focus(&focus)
            .disabled(false)
            .on_value(Rc::new(
                move |value: &str, window: &mut Window, cx: &mut App| {
                    state.update(cx, |state, cx| {
                        state.set_value(value.to_string(), window, cx)
                    });
                    focus.focus(window, cx);
                    if let Some(change) = change.as_ref() {
                        change(value.to_string().into(), window, cx);
                    }
                },
            ))
    }
}
