//! The debug view components of the gpuikit workbench ([debug view](../../../docs/spec/debug.md)): each draws one object of the
//! view, and the page of the view composes them and draws no part by hand. A component takes its measures and colors from `DebugStyle`,
//! which reads them from the declaration of the workbench, `workbench.json`.

use std::{rc::Rc, sync::Arc};

use gpui_kit::{
    base::Dialog, div, img, prelude::FluentBuilder, px, relative, App, ElementId, Hsla, Image,
    ImageFormat, ImageSource, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window,
};

use crate::{
    binder::{Binder, Press, Text},
    components::{FontStack, FrameLook, Look, Palette, Tipped},
    components_binder::Bound,
    components_cards::CardButton,
    components_controls::{field_events, ControlsTextInput, FieldState},
    components_top::TopShape,
    declarations::declarations,
    surfaces::SurfaceSlots,
};

/// DebugStyle holds the measures, the text sizes and the colors of the debug view, each read from the declaration of the workbench by
/// its token: the chrome metrics, the colors of the theme in the color scheme, and the shape of the theme. A text size grows with the
/// size setting. The buttons of the view are workbench buttons, which draw with the look of the theme at the size setting.
#[derive(Clone, Debug, PartialEq)]
pub struct DebugStyle {
    /// The look of the theme in the color scheme at the size setting, which the buttons take.
    pub look: Look,
    /// The colors of the theme: the text and the muted text.
    pub fg: Hsla,
    pub muted: Hsla,
    /// The line width of the theme shape.
    pub border: Pixels,
    /// The corner of a button and an image, the radius step r-2 of the theme radius.
    pub button_radius: Pixels,
    /// The padding of the pane (dbg-pane-pad-x, dbg-pane-pad-top, dbg-pane-pad-bottom).
    pub pane_pad_x: Pixels,
    pub pane_top: Pixels,
    pub pane_bottom: Pixels,
    /// A file row: its gap and its least height, and the gap of a bar (dbg-row-gap, dbg-row-h, dbg-bar-gap).
    pub row_gap: Pixels,
    pub row_h: Pixels,
    pub bar_gap: Pixels,
    /// The space under the caption (set-caption-gap).
    pub caption_gap: Pixels,
    /// The spaces u-2, u-4 and u-6.
    pub space1: Pixels,
    pub space2: Pixels,
    pub space3: Pixels,
    /// The line height of the text (line-height).
    pub line_height: f32,
    /// The small text size at the size setting (text-small-at-base).
    pub text_small: Pixels,
}

impl DebugStyle {
    /// declared reads the style of the view from the declaration of the workbench for the theme named theme in the color scheme mode
    /// at the size setting size. A token that the declaration does not hold fails with its name.
    pub fn declared(theme: &str, mode: &str, size: f32) -> Result<Self, String> {
        let declared = declarations();
        let palette = Palette::declared(theme, mode)?;
        let base = declared.number("text-base");
        let text = |name: &str| px(size * declared.number(name) / base);
        Ok(Self {
            look: Look { palette, size },
            fg: palette.fg.into(),
            muted: palette.muted.into(),
            border: px(f32::from(palette.bw)),
            button_radius: Look { palette, size }.radius_small(),
            pane_pad_x: declared.length("dbg-pane-pad-x"),
            pane_top: declared.length("dbg-pane-pad-top"),
            pane_bottom: declared.length("dbg-pane-pad-bottom"),
            row_gap: declared.length("dbg-row-gap"),
            row_h: declared.length("dbg-row-h"),
            bar_gap: declared.length("dbg-bar-gap"),
            caption_gap: declared.length("set-caption-gap"),
            space1: declared.length("u-2"),
            space2: declared.length("u-4"),
            space3: declared.length("u-6"),
            line_height: declared.number("line-height"),
            text_small: text("text-small-at-base"),
        })
    }
}

/// debug_view draws the view over the window: the generated layer DebugScrim, core.debug.scrim with the role group, which a press does
/// not close, dimmed in black at scrim-alpha, that holds the generated card DebugCard, core.debug.card with the role dialog,
/// set-card-top below the top of the window in its middle, w-debug-card wide and at most set-card-max-h of the window high, on the card
/// color with the edge line, the corner of the card and its shadow. The card holds the head and the pane. gpui_base::Dialog holds the
/// layer as its backdrop over the window, keeps the focus inside the view, and Escape runs close as the close control does
/// ([debug view](../../../docs/spec/debug.md)). The view has no confirm action, so Enter, which the primitive binds to its confirm
/// and which closes it by default, closes nothing; the view keeps the key as the modal layer, so no row of the window under it runs.
/// The scrim, of no radius, and the card, of the corner of the card, are the objects `debug.scrim` and `debug.card` of the top layer
/// of the window of the slots layer ([top layer](crate::top_layer)).
#[allow(clippy::too_many_arguments)]
pub fn debug_view(
    window: &mut Window,
    cx: &mut App,
    binder: &Rc<Binder>,
    style: &DebugStyle,
    label: impl Into<SharedString>,
    close: Press,
    head: impl IntoElement,
    pane: impl IntoElement,
    layer: Option<&Rc<SurfaceSlots>>,
) -> impl IntoElement {
    let focus = window
        .use_keyed_state("debug-focus", cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone();
    if !focus.contains_focused(window, cx) {
        window.focus(&focus, cx);
    }
    let label: SharedString = label.into();
    let look = style.look.unframed();
    let card = DebugCard::new(binder, "core.debug.card", label.clone(), look)
        .part(head)
        .part(pane);
    let card = TopShape::new(layer, "debug.card", look.radius_ratio("r-sm-ratio"), card);
    let scrim = DebugScrim::new(binder, "core.debug.scrim", label.clone(), look).part(card);
    Dialog::new(cx)
        .focus_handle(focus)
        .accessibility_label(label)
        .close_on_backdrop_press(false)
        .on_ok(|_, _, _| false)
        .on_close(move |_, window, cx| close(window, cx))
        .backdrop(TopShape::new(layer, "debug.scrim", Pixels::ZERO, scrim))
}

/// debug_head draws the head of the card, the generated DebugHead: the title at the control text size in the text color, and the
/// close control at its end.
pub fn debug_head(
    style: &DebugStyle,
    title: impl Into<SharedString>,
    close: impl IntoElement,
) -> impl IntoElement {
    DebugHead::new(style.look.unframed())
        .child(DebugTitle::new(title, style.look.unframed()))
        .child(close)
}

/// debug_pane composes the pane of the debug card: the generated DebugPane of the scroll position, whose head is the bar of the shown
/// file or of the timeline, when there is one, above the body that scrolls; the text of a shown file scrolls the pane to its end
/// through the scroll handle it is given.
pub fn debug_pane(
    style: &DebugStyle,
    scroll: &ScrollHandle,
    bar: Option<impl IntoElement>,
    body: impl IntoElement,
) -> impl IntoElement {
    let pane = DebugPane::new(scroll, style.look.unframed()).child(body);
    match bar {
        Some(bar) => pane.head(bar),
        None => pane,
    }
}

// generated:begin debugCaption by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

use crate::components::StackFont as _;
/// DebugCaption is the caption that describes the list of the diagnostic files, showing text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct DebugCaption {
    text: SharedString,
    look: FrameLook,
}

impl DebugCaption {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl DebugCaption {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .text_size(self.look.step("size-small"))
            .letter_spacing(
                self.look.step("size-small") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.step("line-small"))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.muted)
            .pb(self.look.step("u-6"))
            .child(self.text)
    }
}

impl RenderOnce for DebugCaption {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end debugCaption

// generated:begin debugNote by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugNote is a short muted note of the view: the facts of a file, the cut mark, the omitted rows or the warning of a selection, showing
/// text in the color muted. A named item is the element of its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct DebugNote {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl DebugNote {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            named: None,
            text: text.into(),
            look: look.unframed(),
        }
    }

    /// named records the item as the element name name.
    pub fn named(mut self, binder: &Rc<Binder>, name: impl Into<SharedString>) -> Self {
        self.named = Some((binder.clone(), name.into()));
        self
    }

    /// controls returns the control that the part shows for the status walk of the settings tab.
    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let Some((_, name)) = &self.named else {
            return Vec::new();
        };
        let control = crate::settings_controls::Control::new(name.clone(), self.text.clone());
        vec![control]
    }
}

impl DebugNote {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(self.look.step("size-small"))
            .letter_spacing(
                self.look.step("size-small") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.step("line-small"))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.muted)
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for DebugNote {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end debugNote

// generated:begin debugPath by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugPath is the one-line name of a file in a file row or in the bar of a shown file or state file, cut with an ellipsis where its row
/// ends, showing text in the color fg. It is no element.
#[derive(IntoElement)]
pub struct DebugPath {
    text: SharedString,
    look: FrameLook,
}

impl DebugPath {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl DebugPath {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(self.look.text("text-control-at-base"))
            .letter_spacing(
                self.look.text("text-control-at-base")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-control-at-base")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg)
            .child(self.text)
    }
}

impl RenderOnce for DebugPath {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end debugPath

// generated:begin debugTitle by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugTitle is the title in the head of the debug card, cut with an ellipsis before the close button, showing text in the color fg. It is
/// no element.
#[derive(IntoElement)]
pub struct DebugTitle {
    text: SharedString,
    look: FrameLook,
}

impl DebugTitle {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl DebugTitle {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(self.look.text("text-control-at-base"))
            .letter_spacing(
                self.look.text("text-control-at-base")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-control-at-base")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg)
            .child(self.text)
    }
}

impl RenderOnce for DebugTitle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end debugTitle
// generated:begin debugActions by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugActions is the row of the actions of the list of the diagnostic files, which starts a new line when its buttons do not fit: a row
/// of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct DebugActions {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl DebugActions {
    /// new returns the row of the actions of the list of the diagnostic files, which starts a new line when its buttons do not fit.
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

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for DebugActions {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DebugActions {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .gap(self.look.length("set-actions-gap"))
            .mb(self.look.length("set-actions-margin"))
            .children(self.children)
    }
}

// generated:end debugActions
// generated:begin debugSaveRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugSaveRow is the row of the save button of the selected timeline rows and its warning: a row of no element name. Its children are its
/// items.
#[derive(IntoElement)]
pub struct DebugSaveRow {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl DebugSaveRow {
    /// new returns the row of the save button of the selected timeline rows and its warning.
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

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for DebugSaveRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DebugSaveRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.step("u-4"))
            .w_full()
            .children(self.children)
    }
}

// generated:end debugSaveRow
// generated:begin debugRows by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugRows is a group of lines of the view in the mono text: the differences of a state file, its tree or the rows of the timeline: a
/// row, recorded as the element of its name with the role group and the label label. Its children are its items.
#[derive(IntoElement)]
pub struct DebugRows {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    children: Vec<gpui_kit::AnyElement>,
}

impl DebugRows {
    /// new returns a group of lines of the view in the mono text: the differences of a state file, its tree or the rows of the timeline of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        _look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            children: Vec::new(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for DebugRows {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DebugRows {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id = ElementId::Name(self.name.clone());
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .flex_col()
            .w_full()
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .role("group")
            .text(self.label)
    }
}

// generated:end debugRows
// generated:begin debugFileActions by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugFileActions is the three action columns of a file row, each dbg-act-w wide, that stay in their place on a row without a state file:
/// a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct DebugFileActions {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl DebugFileActions {
    /// new returns the three action columns of a file row, each dbg-act-w wide, that stay in their place on a row without a state file.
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

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for DebugFileActions {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DebugFileActions {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let cols = [
            gpui_kit::GridTrack::length(self.look.length("dbg-act-w")),
            gpui_kit::GridTrack::length(self.look.length("dbg-act-w")),
            gpui_kit::GridTrack::length(self.look.length("dbg-act-w")),
        ];
        div()
            .grid()
            .flex_none()
            .gap(self.look.step("u-4"))
            .grid_template_cols(cols)
            .children(self.children)
    }
}

// generated:end debugFileActions
// generated:begin debugFileSpace by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugFileSpace is the empty column of the state action of a file row without a state file.
#[derive(IntoElement)]
pub struct DebugFileSpace;

impl RenderOnce for DebugFileSpace {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex_1()
    }
}

// generated:end debugFileSpace
// generated:begin debugFileRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugFileRow is a file of the list of the view: its name, its size and time and its three actions, one cell each: a row, recorded as the
/// element of its name keyed by its item with the role row and the label label. Its children are its items.
#[derive(IntoElement)]
pub struct DebugFileRow {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl DebugFileRow {
    /// new returns a file of the list of the view: its name, its size and time and its three actions, one cell each of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        label: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            label: label.into(),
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

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for DebugFileRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DebugFileRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let zero = gpui_kit::TrackSize::Length(gpui_kit::px(0.).into());
        let cols = [
            gpui_kit::GridTrack::minmax(zero, gpui_kit::TrackSize::Fr(1.)),
            gpui_kit::GridTrack::auto(),
            gpui_kit::GridTrack::auto(),
        ];
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let row = crate::components::accessible(div().id(id), "row", self.label.clone())
            .grid()
            .items_center()
            .min_h(self.look.length("dbg-row-h"))
            .gap(self.look.length("dbg-row-gap"))
            .w_full()
            .grid_template_cols(cols)
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("row")
            .text(self.label)
    }
}

// generated:end debugFileRow
// generated:begin debugScrim by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugScrim is the layer of the debug view over the window, which dims what lies under it, keeps the modal focus and holds the card
/// set-card-top below its top in its middle: a row, recorded as the element of its name with the role group and the label label. Its
/// children are its items.
#[derive(IntoElement)]
pub struct DebugScrim {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl DebugScrim {
    /// new returns the layer of the debug view over the window, which dims what lies under it, keeps the modal focus and holds the card set-card-top below its top in its middle of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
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

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for DebugScrim {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DebugScrim {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declarations();
        let id = ElementId::Name(self.name.clone());
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .size_full()
            .flex_col()
            .items_center()
            .pt(self.look.length("set-card-top"))
            .bg(gpui_kit::black().opacity(d.number("scrim-alpha")))
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .role("group")
            .text(self.label)
    }
}

// generated:end debugScrim

// generated:begin debugCard by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugCard is the dialog card of the debug view, its head over its scrolling pane, at most set-card-max-h of the window high: a row in
/// card, recorded as the element of its name with the role dialog and the label label. Its children are its items.
#[derive(IntoElement)]
pub struct DebugCard {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl DebugCard {
    /// new returns the dialog card of the debug view, its head over its scrolling pane, at most set-card-max-h of the window high of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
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

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for DebugCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DebugCard {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let id = ElementId::Name(self.name.clone());
        let row = crate::components::accessible(div().id(id), "dialog", self.label.clone())
            .flex()
            .flex_col()
            .relative()
            .overflow_hidden()
            .max_h(window.viewport_size().height * (d.unit("set-card-max-h", "vh") / 100.))
            .w(self.look.step("w-debug-card"))
            .bg(p.card)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.edge)
            .rounded(self.look.radius_ratio("r-sm-ratio"))
            .line_height(gpui_kit::relative(d.number("line-height")))
            .shadow(vec![gpui_kit::BoxShadow {
                color: gpui_kit::black().opacity(d.number("set-card-shadow-opacity")),
                offset: gpui_kit::point(gpui_kit::px(0.), self.look.length("set-card-shadow-y")),
                blur_radius: self.look.length("set-card-shadow-blur"),
                spread_radius: gpui_kit::px(0.),
                inset: false,
            }])
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .role("dialog")
            .text(self.label)
    }
}

// generated:end debugCard

// generated:begin debugHead by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugHead is the head row of the debug card: its title and its close control over the edge line: a row of no element name. Its children
/// are its items.
#[derive(IntoElement)]
pub struct DebugHead {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl DebugHead {
    /// new returns the head row of the debug card: its title and its close control over the edge line.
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

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for DebugHead {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DebugHead {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .flex_none()
            .h(self.look.length("set-card-head-h"))
            .gap(self.look.length("set-card-head-gap"))
            .pr(self.look.length("set-card-head-pad-end"))
            .pl(self.look.length("set-card-head-pad-start"))
            .w_full()
            .border_b(p.bw)
            .border_color(p.edge)
            .children(self.children)
    }
}

// generated:end debugHead

// generated:begin debugClose by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugClose is the close button of the debug card, the icon button of the head that closes the view: the declared icon icon at the named
/// stroke act in the color muted, which the hover draws in fg and the background in inset. It is the element of its name with the role
/// button, and label is its name and its tooltip.
#[derive(IntoElement)]
pub struct DebugClose {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    icon: SharedString,
    item: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl DebugClose {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        item: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            icon: icon.into(),
            item: item.into(),
            look,
            press: None,
            commands: crate::settings_controls::Gestures::default(),
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }

    /// command makes the part run command, whose press the part makes from the command when it draws.
    pub fn command(mut self, command: crate::settings_controls::Command) -> Self {
        self.commands = self
            .commands
            .on(crate::settings_controls::Gesture::Press, command);
        self
    }

    /// controls returns the control that the part shows for the status walk of the settings tab.
    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let mut control =
            crate::settings_controls::Control::new(self.name.clone(), self.label.clone());
        control.command = self.commands.press().cloned();
        control.disabled = self.press.is_none() && self.commands.press().is_none();
        vec![control]
    }
}

impl RenderOnce for DebugClose {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let focus = crate::components::part_focus_handle(id.clone(), true, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let (hover, on_hover) = crate::components::hovered(
            ElementId::Name(format!("{}/{}/hover", self.name, self.item).into()),
            window,
            cx,
        );
        let color = if hover {
            self.look.palette.fg
        } else {
            self.look.palette.muted
        };
        let background = crate::components::mix(
            self.look.palette.fg,
            declarations().share("inset-mix"),
            crate::components::transparent(),
        );
        let size = self.look.length("act-icon");
        let icon = crate::components::Icon::new(self.icon, size)
            .text_color(color)
            .drawn("act");
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(self.look.length("act-w"))
            .h(self.look.length("act-h"))
            .rounded(self.look.step("r-2"))
            .tipped(self.label.clone(), self.look.look())
            .when(hover, |button| button.bg(background))
            .on_hover(on_hover)
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(icon);
        let bound = Bound::new(self.binder, self.name, button)
            .item(self.item.clone())
            .focus(&focus)
            .role("button")
            .text(self.label)
            .held(self.commands.press())
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

// generated:end debugClose

// generated:begin debugBar by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugBar is the head of a shown file, a state file or the timeline, which stays at the top of the scrolling pane: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct DebugBar {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl DebugBar {
    /// new returns the head of a shown file, a state file or the timeline, which stays at the top of the scrolling pane.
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

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for DebugBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DebugBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .min_h(self.look.length("dbg-row-h"))
            .gap(self.look.length("dbg-bar-gap"))
            .pt(self.look.step("u-2"))
            .pb(self.look.step("u-8"))
            .w_full()
            .bg(p.card)
            .children(self.children)
    }
}

// generated:end debugBar

/// debug_file_row draws a file of the list, the generated DebugFileRow core.debug.file keyed and labelled by its path: its path, its
/// facts (size and modification time) at the small text size in the muted color, and its three actions, the workbench buttons
/// CardButton that fill the columns of DebugFileActions, each dbg-act-w wide and u-4 apart. The column of the state action keeps its place
/// on a file without a state.
pub fn debug_file_row(
    binder: &Rc<Binder>,
    style: &DebugStyle,
    file: impl Into<SharedString>,
    facts: impl Into<SharedString>,
    state: Option<CardButton>,
    view: CardButton,
    save: CardButton,
) -> impl IntoElement {
    let file: SharedString = file.into();
    DebugFileRow::new(
        binder,
        "core.debug.file",
        file.clone(),
        file.clone(),
        style.look.unframed(),
    )
    .child(DebugPath::new(file, style.look.unframed()))
    .child(DebugNote::new(facts, style.look.unframed()))
    .child(
        DebugFileActions::new(style.look.unframed())
            .child(match state {
                Some(state) => state.into_any_element(),
                None => DebugFileSpace.into_any_element(),
            })
            .child(view)
            .child(save),
    )
}

/// ShownImage is a PNG file that the view shows. It keeps the image that GPUI draws, whose identity is the hash of its bytes, so each
/// frame draws the decoded image of the first frame.
#[derive(Clone, Debug, PartialEq)]
pub struct ShownImage(Arc<Image>);

impl ShownImage {
    /// png returns the image of the bytes of a PNG file.
    pub fn png(bytes: Vec<u8>) -> Self {
        Self(Arc::new(Image::from_bytes(ImageFormat::Png, bytes)))
    }

    /// image returns the image that DebugImage draws.
    pub fn image(&self) -> Arc<Image> {
        self.0.clone()
    }
}

/// debug_rows draws the files of the list one below the other.
pub fn debug_rows(rows: impl IntoIterator<Item = impl IntoElement>) -> impl IntoElement {
    div().flex().flex_col().w_full().children(rows)
}

// generated:begin debugImage by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugImage is an image file that the view shows, at most as wide as the view, with the edge line and the corner r-2. It is the element
/// of its name with the role img, and label is its name.
#[derive(IntoElement)]
pub struct DebugImage {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    source: Arc<Image>,
    look: FrameLook,
}

impl DebugImage {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        source: Arc<Image>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            source,
            look: look.unframed(),
        }
    }
}

impl RenderOnce for DebugImage {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id = ElementId::Name(self.name.clone());
        let image = crate::components::accessible(div().id(id), "img", self.label.clone())
            .max_w_full()
            .child(
                img(ImageSource::Image(self.source))
                    .max_w_full()
                    .border(self.look.palette.bw)
                    .border_color(self.look.palette.edge)
                    .rounded(self.look.step("r-2")),
            );
        Bound::new(self.binder, self.name, image)
            .role("img")
            .text(self.label)
    }
}

// generated:end debugImage

// generated:begin debugFileText by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugFileText is the text of a shown file, its lines as the file holds them, each wrapped anywhere, selectable, showing its end while
/// tail is set, showing text in the color fg. It is the element of its name.
#[derive(IntoElement)]
pub struct DebugFileText {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    tail: bool,
    scroll: Option<gpui_kit::ScrollHandle>,
    look: FrameLook,
}

impl DebugFileText {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
        tail: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            text: text.into(),
            tail,
            scroll: None,
            look: look.unframed(),
        }
    }

    /// controls returns the control that the part shows for the status walk of the settings tab.
    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let control = crate::settings_controls::Control::new(self.name.clone(), self.text.clone());
        vec![control]
    }

    /// scrolled_by gives the text the scroll handle of the scroller that holds it, which it scrolls to its end while it follows.
    pub fn scrolled_by(mut self, scroll: &gpui_kit::ScrollHandle) -> Self {
        self.scroll = Some(scroll.clone());
        self
    }
}

impl DebugFileText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .min_w_0()
            .text_size(self.look.text("text-small-at-base"))
            .letter_spacing(
                self.look.text("text-small-at-base") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-small-at-base")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&FontStack::declared(
                declarations().font_stack("mono-system"),
            ))
            .text_color(self.look.palette.fg)
            .child(
                gpui_kit::base::SelectableText::new(
                    ElementId::Name(self.name.clone()),
                    self.text.clone(),
                )
                .selection_color(
                    crate::components::mix(
                        self.look.palette.focus,
                        declarations().share("rename-selection-mix"),
                        self.look.palette.bg,
                    )
                    .into(),
                ),
            );
        Bound::new(self.binder, self.name, text).text(self.text)
    }
}

impl RenderOnce for DebugFileText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.tail
            && let Some(scroll) = &self.scroll
        {
            scroll.scroll_to_bottom();
        }
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end debugFileText
// generated:begin debugLine by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugLine is one line of the timeline, of the tree of a state file or of a difference, wrapped anywhere and selectable: muted while it
/// is only context, bold while its row is selected, showing text in the color fg. It is the element of its name.
#[derive(IntoElement)]
pub struct DebugLine {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    text: SharedString,
    context: bool,
    selected: bool,
    look: FrameLook,
}

impl DebugLine {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        text: impl Into<SharedString>,
        context: bool,
        selected: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            text: text.into(),
            context,
            selected,
            look: look.unframed(),
        }
    }

    /// controls returns the control that the part shows for the status walk of the settings tab.
    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let control = crate::settings_controls::Control::new(self.name.clone(), self.text.clone());
        vec![control]
    }
}

impl DebugLine {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .flex_1()
            .min_w_0()
            .text_size(self.look.text("text-small-at-base"))
            .letter_spacing(
                self.look.text("text-small-at-base") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-small-at-base")))
            .stack_font(&FontStack::declared(
                declarations().font_stack("mono-system"),
            ))
            .text_color(self.look.palette.fg)
            .when(self.context, |text| {
                text.text_color(self.look.palette.muted)
            })
            .when(self.selected, |text| {
                text.font_weight(self.look.weight("weight-strong"))
            })
            .child(
                gpui_kit::base::SelectableText::new(
                    ElementId::Name(self.name.clone()),
                    self.text.clone(),
                )
                .selection_color(
                    crate::components::mix(
                        self.look.palette.focus,
                        declarations().share("rename-selection-mix"),
                        self.look.palette.bg,
                    )
                    .into(),
                ),
            );
        Bound::new(self.binder, self.name, text)
            .item(self.item.clone())
            .text(self.text)
    }
}

impl RenderOnce for DebugLine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end debugLine
// generated:begin debugProgressBar by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugProgressBar is the bar of the progress of a save of the logs folder: the written share filled in the rail color on the line2 track,
/// filled by the share fraction of 0 to 1, or empty while fraction is None.
#[derive(IntoElement)]
pub struct DebugProgressBar {
    fraction: Option<f32>,
    look: FrameLook,
}

impl DebugProgressBar {
    pub fn new(fraction: Option<f32>, look: FrameLook) -> Self {
        Self { fraction, look }
    }
}

impl RenderOnce for DebugProgressBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (height, radius) = (self.look.step("u-2"), self.look.step("u-1"));
        let share = self.fraction.map(|share| share.clamp(0., 1.));
        let id = ElementId::Name("debugProgressBar".into());
        crate::components::progressbar(div().id(id), share)
            .w_full()
            .flex_1()
            .min_w_0()
            .h(height)
            .flex()
            .flex_row()
            .rounded(radius)
            .bg(self.look.palette.line2)
            .child(
                div()
                    // default: a bar without a known share is empty, its fill at no width.
                    .w(relative(share.unwrap_or(0.)))
                    .h_full()
                    .rounded(radius)
                    .bg(self.look.palette.rail),
            )
    }
}

// generated:end debugProgressBar
// generated:begin debugProgress by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugProgress is the row of the progress of a save of the logs folder, its bar and its text, u-4 above the list: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct DebugProgress {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl DebugProgress {
    /// new returns the row of the progress of a save of the logs folder, its bar and its text, u-4 above the list.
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

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for DebugProgress {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DebugProgress {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.step("u-4"))
            .pb(self.look.step("u-4"))
            .w_full()
            .children(self.children)
    }
}

// generated:end debugProgress
// generated:begin debugProgressText by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugProgressText is the written and the total megabytes of a save of the logs folder, muted and small after its bar, showing text in
/// the color muted. It is no element.
#[derive(IntoElement)]
pub struct DebugProgressText {
    text: SharedString,
    look: FrameLook,
}

impl DebugProgressText {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl DebugProgressText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(self.look.step("size-small"))
            .letter_spacing(
                self.look.step("size-small") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.step("line-small"))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.muted)
            .child(self.text)
    }
}

impl RenderOnce for DebugProgressText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end debugProgressText
// generated:begin debugPane by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugPane is the pane of the debug card under its head: the parts of the shown view in one column that takes the room of the card and
/// scrolls them: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct DebugPane {
    position: gpui_kit::ScrollHandle,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    head: Vec<gpui_kit::AnyElement>,
}

impl DebugPane {
    /// new returns the pane of the debug card under its head: the parts of the shown view in one column that takes the room of the card and scrolls them.
    pub fn new(position: &gpui_kit::ScrollHandle, look: FrameLook) -> Self {
        Self {
            position: position.clone(),
            look: look.unframed(),
            children: Vec::new(),
            head: Vec::new(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// head adds part as the next part of the head of the row.
    pub fn head(mut self, part: impl IntoElement) -> Self {
        self.head.push(part.into_any_element());
        self
    }

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for DebugPane {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DebugPane {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let empty = self.head.is_empty();
        div()
            .flex()
            .flex_col()
            .flex_auto()
            .min_w_0()
            .min_h_0()
            .when(!empty, |pane| {
                pane.child(
                    div()
                        .flex()
                        .flex_col()
                        .pt(self.look.length("dbg-pane-pad-top"))
                        .pr(self.look.length("dbg-pane-pad-x"))
                        .pl(self.look.length("dbg-pane-pad-x"))
                        .children(self.head),
                )
            })
            .child(
                div()
                    .relative()
                    .flex_grow(1.)
                    .min_h_0()
                    .child(
                        div()
                            .id("debugPane")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.position)
                            .flex()
                            .flex_col()
                            .when(empty, |items| {
                                items.pt(self.look.length("dbg-pane-pad-top"))
                            })
                            .pr(self.look.length("dbg-pane-pad-x"))
                            .pb(self.look.length("dbg-pane-pad-bottom"))
                            .pl(self.look.length("dbg-pane-pad-x"))
                            .children(self.children),
                    )
                    .child(gpui_kit::base::Scrollbar::vertical(&self.position)),
            )
    }
}

// generated:end debugPane

// generated:begin debugTimelineRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugTimelineRow is a row of the timeline: the select mark button, the context button and the row text, aligned at their top so a long
/// row text wraps beside the buttons: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct DebugTimelineRow {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl DebugTimelineRow {
    /// new returns a row of the timeline: the select mark button, the context button and the row text, aligned at their top so a long row text wraps beside the buttons.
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

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for DebugTimelineRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DebugTimelineRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_start()
            .gap(self.look.step("u-4"))
            .w_full()
            .children(self.children)
    }
}

// generated:end debugTimelineRow

// generated:begin debugChoiceRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugChoiceRow is the row of the choice of the compared state file, as wide as the view, u-6 above the differences: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct DebugChoiceRow {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl DebugChoiceRow {
    /// new returns the row of the choice of the compared state file, as wide as the view, u-6 above the differences.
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

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for DebugChoiceRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DebugChoiceRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.step("u-4"))
            .pb(self.look.step("u-6"))
            .w_full()
            .children(self.children)
    }
}

// generated:end debugChoiceRow

/// debug_filter_field draws a text field of the filter of the timeline, ControlsTextInput of docs/spec/components/controls.json of the
/// element name over the state field, filling its line of the wrapping filter row; Enter and the loss of the focus run submit with its
/// text.
pub fn debug_filter_field(
    binder: &Rc<Binder>,
    style: &DebugStyle,
    name: &'static str,
    field: &FieldState,
    submit: Text,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let events = field_events(ElementId::Name(name.into()), field.state(), window, cx);
    *events.read(cx).submit.borrow_mut() = Some(submit);
    ControlsTextInput::new(
        binder,
        name,
        field.state(),
        false,
        false,
        false,
        false,
        style.look.unframed(),
    )
}

/// DebugRow is a row of the timeline: its item, the number of the row that the commands of the timeline name, its text, whether it is a context row around a chosen row, and whether it is selected.
pub struct DebugRow {
    pub item: SharedString,
    pub line: SharedString,
    pub context: bool,
    pub selected: bool,
}

/// debug_timeline_row draws a row of the timeline: its selection button, its context button and its text, the element
/// core.debug.timeline.row, u-4 apart. A context row is in the muted color and a selected row is bold.
pub fn debug_timeline_row(
    binder: &Rc<Binder>,
    style: &DebugStyle,
    select: CardButton,
    context: CardButton,
    row: DebugRow,
) -> impl IntoElement {
    DebugTimelineRow::new(style.look.unframed())
        .part(select)
        .part(context)
        .part(DebugLine::new(
            binder,
            "core.debug.timeline.row",
            row.item,
            row.line,
            row.context,
            row.selected,
            style.look.unframed(),
        ))
}

// generated:begin debugFilterRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugFilterRow is the wrapping row of the controls of the timeline filter, whose items share its lines: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct DebugFilterRow {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl DebugFilterRow {
    /// new returns the wrapping row of the controls of the timeline filter, whose items share its lines.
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

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for DebugFilterRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DebugFilterRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let basis = self.look.step("w-sort");
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(self.look.step("u-4"))
            .pb(self.look.step("u-6"))
            .w_full()
            .children(self.children.into_iter().map(|child| {
                div()
                    .flex_basis(basis)
                    .flex_grow(1.)
                    .flex_shrink(1.)
                    .min_w_0()
                    .child(child)
            }))
    }
}

// generated:end debugFilterRow

// generated:begin debugBody by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugBody is the content of the debug view under its bar, which scrolls while the bar stays: a row of no element name. Its children are
/// its items.
#[derive(IntoElement)]
pub struct DebugBody {
    children: Vec<gpui_kit::AnyElement>,
}

impl DebugBody {
    /// new returns the content of the debug view under its bar, which scrolls while the bar stays.
    pub fn new(_look: FrameLook) -> Self {
        Self {
            children: Vec::new(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for DebugBody {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DebugBody {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().children(self.children)
    }
}

// generated:end debugBody

// generated:begin debugView by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

/// DebugView is the column of the parts of one view of the debug card: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct DebugView {
    children: Vec<gpui_kit::AnyElement>,
}

impl DebugView {
    /// new returns the column of the parts of one view of the debug card.
    pub fn new(_look: FrameLook) -> Self {
        Self {
            children: Vec::new(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for DebugView {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DebugView {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().children(self.children)
    }
}

// generated:end debugView

/// debug_progress composes the progress of a save of the logs folder: the generated DebugProgress row of the generated bar, bound as
/// core.debug.progress in a holder that takes the free width of the row, and the generated text of the written and the total megabytes.
pub fn debug_progress(
    binder: &Rc<Binder>,
    style: &DebugStyle,
    done: f32,
    text: impl Into<SharedString>,
) -> impl IntoElement {
    let look = style.look.unframed();
    let bar = div()
        .flex()
        .flex_1()
        .min_w_0()
        .child(DebugProgressBar::new(Some(done), look));
    DebugProgress::new(look)
        .child(Bound::new(binder.clone(), "core.debug.progress", bar).role("progressbar"))
        .child(DebugProgressText::new(text, look))
}
