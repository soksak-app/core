//! The room components of the gpuikit workbench: the parts of the room of the clubhouse plugin, which is a bundled plugin, so the
//! workbench draws them from code that `scripts/generate-components.mjs` writes from `docs/spec/components/room.json`, as the page
//! does.

use std::rc::Rc;

use gpui_kit::{
    App, AppContext, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, base::ElementExt, div,
    prelude::FluentBuilder,
};

use crate::{binder::Binder, components::FrameLook, components_binder::Bound};

// generated:begin roomStateDot by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block

/// RoomStateDot is the state dot of a member row: work while the room waits for its answer, wait while its program asks, idle while its
/// session is open, none without an open session, in the tone of state.
#[derive(IntoElement)]
pub struct RoomStateDot {
    state: SharedString,
    look: FrameLook,
}

impl RoomStateDot {
    pub fn new(state: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            state: state.into(),
            look: look.unframed(),
        }
    }
}

impl RenderOnce for RoomStateDot {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (fill, ring) = match self.state.as_ref() {
            "work" => (self.look.palette.rail, crate::components::transparent()),
            "wait" => (self.look.palette.warn, crate::components::transparent()),
            "idle" => (self.look.palette.edge, crate::components::transparent()),
            "none" => (crate::components::transparent(), self.look.palette.muted),
            _ => (self.look.palette.edge, crate::components::transparent()),
        };
        let diameter = self.look.step("u-3");
        div()
            .flex_none()
            .size(diameter)
            .rounded_full()
            .bg(fill)
            .border(self.look.palette.bw)
            .border_color(ring)
    }
}

// generated:end roomStateDot
// generated:begin roomBubble by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block

/// RoomBubble is a line of a member in the conversation: the sender, the body and the meta line in a column at most the bubble ratio of the
/// lines wide, at the start: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct RoomBubble {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl RoomBubble {
    /// new returns a line of a member in the conversation: the sender, the body and the meta line in a column at most the bubble ratio of the lines wide, at the start.
    pub fn new(look: FrameLook) -> Self {
        Self {
            look: look.unframed(),
            children: Vec::new(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }
}

impl ParentElement for RoomBubble {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for RoomBubble {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .max_w(gpui_kit::relative(self.look.ratio("ratio-bubble")))
            .self_start()
            .children(self.children)
    }
}

// generated:end roomBubble

// generated:begin roomOwnerBubble by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block

/// RoomOwnerBubble is a line of the owner in the conversation: the sender, the body and the meta line in a column at most the bubble ratio
/// of the lines wide, at the end: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct RoomOwnerBubble {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl RoomOwnerBubble {
    /// new returns a line of the owner in the conversation: the sender, the body and the meta line in a column at most the bubble ratio of the lines wide, at the end.
    pub fn new(look: FrameLook) -> Self {
        Self {
            look: look.unframed(),
            children: Vec::new(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }
}

impl ParentElement for RoomOwnerBubble {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for RoomOwnerBubble {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .max_w(gpui_kit::relative(self.look.ratio("ratio-bubble")))
            .self_end()
            .children(self.children)
    }
}

// generated:end roomOwnerBubble

// generated:begin roomMention by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block

/// owner is the flag of its holder, which the caller passes; nothing is inherited.
/// RoomMention is an @name inside a bubble body, in the rail color, and in the text color of the owner bubble that holds it, showing text
/// in the color rail. It is no element.
#[derive(IntoElement)]
pub struct RoomMention {
    text: SharedString,
    owner: bool,
    look: FrameLook,
}

impl RoomMention {
    pub fn new(text: impl Into<SharedString>, owner: bool, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            owner,
            look: look.unframed(),
        }
    }
}

impl RenderOnce for RoomMention {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .font_weight(self.look.weight("weight-strong"))
            .text_color(self.look.palette.rail)
            .when(self.owner, |text| text.text_color(self.look.palette.acc_fg))
            .child(self.text)
    }
}

// generated:end roomMention

// generated:begin roomHead by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block

/// RoomHead is the head band of the room view: the group name, the summary Badges, then resume and stop at the end; below the room head
/// width it stacks them: a row of its size in undefined whose top line has the width , recorded as the element of its name with the role
/// group. Its children are its items.
#[derive(IntoElement)]
pub struct RoomHead {
    binder: Rc<Binder>,
    name: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl RoomHead {
    /// new returns the head band of the room view: the group name, the summary Badges, then resume and stop at the end; below the room head width it stacks them of the element name name.
    pub fn new(binder: &Rc<Binder>, name: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            look: look.unframed(),
            children: Vec::new(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }
}

impl ParentElement for RoomHead {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for RoomHead {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let steps = [self.look.step("bp-room-head")];
        let measured = window.use_keyed_state(
            ElementId::Name(format!("{}.below", self.name).into()),
            cx,
            |_, _| 0,
        );
        let below = *measured.read(cx);
        let id = ElementId::Name(self.name.clone());
        let row = crate::components::accessible(div().id(id), "group", self.name.clone())
            .flex()
            .items_center()
            .gap(self.look.step("u-4"))
            .pt(self.look.step("u-4"))
            .pr(self.look.step("u-6"))
            .pb(self.look.step("u-4"))
            .pl(self.look.step("u-6"))
            .when(below > 0, |row| row.flex_col().gap(self.look.step("u-3")))
            .relative()
            .child(
                gpui_kit::canvas(
                    move |bounds, _, cx| {
                        let width = bounds.size.width;
                        let next = steps
                            .iter()
                            .filter(|step| width > gpui_kit::px(0.) && width < **step)
                            .count();
                        measured.update(cx, |below, cx| {
                            if *below != next {
                                *below = next;
                                cx.notify();
                            }
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .children(self.children);
        Bound::new(self.binder, self.name, row).role("group")
    }
}

// generated:end roomHead

// generated:begin roomUnseenPill by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block

/// RoomUnseenPill is the row of the pill over the bottom of the lines that counts the lines unseen while the person reads above: a row of
/// no element name. Its children are its items.
#[derive(IntoElement)]
pub struct RoomUnseenPill {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl RoomUnseenPill {
    /// new returns the row of the pill over the bottom of the lines that counts the lines unseen while the person reads above.
    pub fn new(look: FrameLook) -> Self {
        Self {
            look: look.unframed(),
            children: Vec::new(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }
}

impl ParentElement for RoomUnseenPill {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for RoomUnseenPill {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .absolute()
            .left(self.look.step("u-4"))
            .right(self.look.step("u-4"))
            .bottom(self.look.step("u-4"))
            .justify_center()
            .children(self.children)
    }
}

// generated:end roomUnseenPill

// generated:begin roomComposer by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block

/// RoomComposer is the multi-line input of the room composer, which lists the names to mention above itself while the person types @, a
/// text input of the state that the caller keeps, which holds the typed text and the placeholder, in the color fg. It is the element of its
/// name with the role textbox.
#[derive(IntoElement)]
pub struct RoomComposer {
    binder: Rc<Binder>,
    name: SharedString,
    state: gpui_kit::Entity<gpui_kit::base::input::TextareaState>,
    people: Vec<crate::components_controls::SelectOption>,
    person: SharedString,
    choose: Option<Rc<dyn Fn(SharedString, &mut Window, &mut App)>>,
    look: FrameLook,
}

impl RoomComposer {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        state: &gpui_kit::Entity<gpui_kit::base::input::TextareaState>,
        people: Vec<crate::components_controls::SelectOption>,
        person: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            state: state.clone(),
            people,
            person: person.into(),
            choose: None,
            look,
        }
    }

    /// state returns the state of an empty text area of window, one line high, which grows with its text up to 6 lines and scrolls past
    /// them.
    pub fn state(
        window: &mut Window,
        cx: &mut App,
    ) -> gpui_kit::Entity<gpui_kit::base::input::TextareaState> {
        cx.new(|cx| gpui_kit::base::input::TextareaState::new(window, cx).auto_grow(1, 6))
    }

    /// on_choose runs choose with the value of a choice of the suggestion list.
    pub fn on_choose(
        mut self,
        choose: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.choose = Some(Rc::new(choose));
        self
    }
}

impl RenderOnce for RoomComposer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = gpui_kit::Focusable::focus_handle(&self.state, cx);
        let focused = focus.is_focused(window);
        let ring = crate::components::part_focus(&self.look);
        let color = self.look.palette.fg;
        let editor = gpui_kit::base::input::InputEditorStyle {
            foreground: color.into(),
            muted_foreground: self.look.palette.muted.into(),
            caret: color.into(),
            ..Default::default()
        };
        self.state.update(cx, |state, _| {
            state.set_editor_style(editor);
        });
        let field = div()
            .flex()
            .items_center()
            .text_size(self.look.step("size-base"))
            .rounded(self.look.step("r-2"))
            .bg(self.look.palette.bg)
            .border(self.look.palette.bw)
            .border_color(self.look.palette.edge)
            .rounded(self.look.step("r-2"))
            .when(focused, |field| field.shadow(ring))
            .child(gpui_kit::base::input::Textarea::new(&self.state));
        let field = Bound::new(self.binder.clone(), self.name.clone(), field)
            .role("textbox")
            .focus(&focus);
        // The choices of people show over the top of the field while it holds the focus; Escape hides them until they change.
        let key: Vec<SharedString> = self
            .people
            .iter()
            .map(|option| option.value.clone())
            .collect();
        let id = self.name.clone();
        let suggest = window.use_keyed_state(
            gpui_kit::ElementId::Name(format!("{id}/suggest").into()),
            cx,
            |_, _| {
                (
                    0usize,
                    None::<Vec<SharedString>>,
                    None::<gpui_kit::Bounds<gpui_kit::Pixels>>,
                )
            },
        );
        let (at, hidden, bounds) = suggest.read(cx).clone();
        let count = key.len();
        let at = if at < count { at } else { 0 };
        let shown = focus.is_focused(window) && count > 0 && hidden.as_ref() != Some(&key);
        let hide: Rc<dyn Fn(&mut App)> = Rc::new({
            let (suggest, key) = (suggest.clone(), key.clone());
            move |cx| {
                suggest.update(cx, |state, cx| {
                    state.1 = Some(key.clone());
                    cx.notify();
                })
            }
        });
        let highlight: Rc<dyn Fn(usize, &mut App)> = Rc::new({
            let suggest = suggest.clone();
            move |index, cx| {
                suggest.update(cx, |state, cx| {
                    if state.0 != index {
                        state.0 = index;
                        cx.notify();
                    }
                })
            }
        });
        let pick: Rc<dyn Fn(usize, &mut Window, &mut App)> = Rc::new({
            let (hide, choose, key) = (hide.clone(), self.choose.clone(), key.clone());
            move |index, window, cx| {
                hide(cx);
                if let Some(choose) = &choose {
                    choose(key[index].clone(), window, cx);
                }
            }
        });
        // The list shows from the frame that has the bounds of the field.
        let list = bounds.filter(|_| shown).map(|bounds| {
            let rows = self.people.iter().enumerate().map(|(index, option)| {
                let row = div()
                    .id(gpui_kit::ElementId::Name(
                        format!("{id}/suggest/{index}").into(),
                    ))
                    .flex()
                    .items_center()
                    .h(self.look.step("u-12"))
                    .pr(self.look.step("u-4"))
                    .pl(self.look.step("u-4"))
                    .rounded(self.look.step("r-1"))
                    .text_color(self.look.palette.fg)
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .when(index == at, |row| row.bg(self.look.palette.bg4))
                    .on_mouse_move({
                        let highlight = highlight.clone();
                        move |_, _, cx| highlight(index, cx)
                    })
                    .on_click({
                        let pick = pick.clone();
                        move |_, window, cx| pick(index, window, cx)
                    })
                    .child(option.text.clone());
                let pick = pick.clone();
                Bound::new(self.binder.clone(), self.person.clone(), row)
                    .role("option")
                    .text(option.text.clone())
                    .on_press(Rc::new(move |window, cx| pick(index, window, cx)))
            });
            let pop = div()
                .id(gpui_kit::ElementId::Name(format!("{id}/list").into()))
                .max_h(self.look.step("u-32"))
                .overflow_y_scroll()
                .pt(self.look.step("u-2"))
                .pr(self.look.step("u-2"))
                .pb(self.look.step("u-2"))
                .pl(self.look.step("u-2"))
                .border(self.look.palette.bw)
                .border_color(self.look.palette.edge)
                .rounded(self.look.step("r-2"))
                .bg(self.look.palette.card)
                .children(rows);
            // Above the field at its start edge, and below it where the window has no room above and more below.
            gpui_kit::deferred(
                gpui_kit::base::Positioner::side(bounds)
                    .placement(gpui_kit::base::Placement::Top)
                    .align(gpui_kit::base::Align::Start)
                    .offset(self.look.step("u-2"))
                    .margin(gpui_kit::px(0.))
                    .occlude()
                    .child(pop),
            )
        });
        div()
            .relative()
            .capture_key_down(move |event: &gpui_kit::KeyDownEvent, window, cx| {
                if !shown {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "down" => highlight((at + 1) % count, cx),
                    "up" => highlight((at + count - 1) % count, cx),
                    "enter" => pick(at, window, cx),
                    "escape" => hide(cx),
                    _ => return,
                }
                cx.stop_propagation();
            })
            .child(field)
            .children(list)
            .on_prepaint(move |next, _, cx| {
                if suggest.read(cx).2 != Some(next) {
                    suggest.update(cx, |state, cx| {
                        state.2 = Some(next);
                        cx.notify();
                    });
                }
            })
    }
}

// generated:end roomComposer
