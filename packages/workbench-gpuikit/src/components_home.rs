//! The components of the project home of the gpuikit workbench: the launcher column, its start line, its search field,
//! its action row, the project list with its group titles, rows and confirm rows, the lines that stand in for rows and the key hint
//! line ([project home](../../../docs/spec/projects.md#project-home), the design `.ln` of
//! `docs/design/settings-projects-plugins.html`). Each component takes its measures and colors from a [`HomeLook`], which reads the
//! chrome metrics of the declarations and the theme of the window, and records each element of a declared element name through
//! [`Bound`].

use std::rc::Rc;

use gpui_kit::{
    Action, App, ElementId, Entity, FontWeight, Hsla, InteractiveElement, IntoElement, KeyBinding,
    KeyBindingContextPredicate, ParentElement, Pixels, RenderOnce, Rgba, SharedString,
    StatefulInteractiveElement, Styled, Window, base::input::InputState, div,
    prelude::FluentBuilder, px,
};

use crate::{
    binder::{Binder, Press, Text},
    components::{FontStack, FrameLook, Look, StackFont, Tipped},
    components_binder::Bound,
    components_controls::{ControlsSearchKey, ControlsSearchKeyText, field_events, set_text},
    declarations::declarations,
};

/// HomeLook holds the chrome metrics of the declarations that the components of the project home read (`home-*`, `mark*`, `space-*`,
/// `act-*`), in points at the text size of the window, and the colors of the theme that they draw with.
#[derive(Clone)]
pub struct HomeLook {
    /// The launcher column: its width, its padding and the gap of its children.
    pub width: f32,
    pub pad_top: f32,
    pub pad_x: f32,
    pub pad_bottom: f32,
    pub gap: f32,
    /// The start line: the gap of the logo and the text, the margin below it and its text size.
    pub brand_gap: f32,
    pub brand_below: f32,
    pub text: f32,
    pub line_height: f32,
    /// The search field: its height, radius, text size and icon size (`home-search-*`), which the generated parts of the search
    /// draw, and the key text size of the hint line.
    pub search_h: f32,
    pub search_r: f32,
    pub search_text: f32,
    pub search_icon: f32,
    pub kbd_text: f32,
    /// acts_h is the height of the action buttons.
    pub acts_h: f32,
    /// The small text sizes of the rows and of the key hints.
    pub text_xs: f32,
    pub text_help: f32,
    /// frame is the look of the generated components of the home (HomeRowMissing): the palette and the text size of look at the
    /// frame factor 1, so their text sizes are the sizes of this look.
    pub frame: FrameLook,
    /// A row: its minimum height, its padding (`home-row-pad-y`, `u-4` at the end, `u-6` at the start), its gap, the size and
    /// gap of its name, the gap of its buttons, the size of a button and of its icon, the share of the error color of a confirm row
    /// and the text size of a control.
    pub row_min_h: f32,
    pub row_pad_y: f32,
    pub row_pad_end: f32,
    pub row_pad_start: f32,
    pub row_gap: f32,
    pub name_text: f32,
    pub act_w: f32,
    pub act_h: f32,
    pub confirm_mix: f32,
    pub control_text: f32,
    pub border_width: f32,
    /// The mark of a project (`mark`, `mark-r`, `mark-saturation`, `mark-lightness`, `mark-fg`) and its text size.
    pub mark: f32,
    pub mark_r: f32,
    pub mark_saturation: f32,
    pub mark_lightness: f32,
    pub mark_fg: Hsla,
    pub mark_text: f32,
    /// The font of a path and of a key.
    pub mono: FontStack,
    /// The colors of the theme: the background of the home, the card, the rule, the edge, the text, the second and third text, the
    /// muted text, the soft accent, the fourth background and the error color.
    pub bg1: Hsla,
    pub card: Hsla,
    pub rule: Hsla,
    pub edge: Hsla,
    pub fg: Hsla,
    pub fg2: Hsla,
    pub fg3: Hsla,
    pub muted: Hsla,
    pub acc_soft: Hsla,
    pub bg4: Hsla,
    pub no: Hsla,
}

impl HomeLook {
    /// declared reads the look from the declarations at the text size of look, with the colors of its theme: a text at the base size
    /// grows with the size setting, and a chrome metric is the same length at every size
    /// ([rendering](../../../docs/spec/text-size.md#rendering)).
    pub fn declared(look: &Look) -> Self {
        let declared = declarations();
        let length = |name: &str| f32::from(declared.length(name));
        let palette = &look.palette;
        Self {
            width: length("home-w"),
            pad_top: length("home-pad-top"),
            pad_x: length("home-pad-x"),
            pad_bottom: length("home-pad-bottom"),
            gap: length("u-6"),
            brand_gap: length("home-brand-gap"),
            brand_below: length("home-brand-below"),
            text: length("set-text"),
            line_height: declared.number("line-height"),
            search_h: length("home-search-h"),
            search_r: length("home-search-r"),
            search_text: length("home-search-text"),
            search_icon: length("home-search-icon"),
            kbd_text: length("set-text-kbd"),
            acts_h: length("home-acts-h"),
            text_xs: length("set-text-xs"),
            text_help: length("set-text-help"),
            frame: FrameLook {
                palette: look.palette,
                size: look.size,
                frame: 1.0,
            },
            row_min_h: length("home-row-min-h"),
            row_pad_y: length("home-row-pad-y"),
            row_pad_end: length("u-4"),
            row_pad_start: length("u-6"),
            row_gap: length("u-6"),
            name_text: length("home-name-text"),
            act_w: length("act-w"),
            act_h: length("button-sm-h"),
            confirm_mix: declared.share("home-confirm-mix"),
            control_text: f32::from(look.text("text-control-at-base")),
            border_width: f32::from(palette.bw),
            mark: length("mark"),
            mark_r: length("mark-r"),
            mark_saturation: declared.share("mark-saturation"),
            mark_lightness: declared.share("mark-lightness"),
            mark_fg: gpui_kit::rgba(declared.rgba("mark-fg")).into(),
            mark_text: length("set-text-sm"),
            mono: FontStack::declared(declared.font_stack("mono-system")),
            bg1: palette.bg1.into(),
            card: palette.card.into(),
            rule: palette.rule.into(),
            edge: palette.edge.into(),
            fg: palette.fg.into(),
            fg2: palette.fg2.into(),
            fg3: palette.fg3.into(),
            muted: palette.muted.into(),
            acc_soft: palette.acc_soft.into(),
            bg4: palette.bg4.into(),
            no: palette.no.into(),
        }
    }
}

/// HOME_KEY_CONTEXT is the key context of the launcher of the project home, in which the keys of the home are bound.
pub const HOME_KEY_CONTEXT: &str = "Home";

gpui_kit::actions!(
    home,
    [
        /// SelectPrevious is the action of the key that selects the row above.
        SelectPrevious,
        /// SelectNext is the action of the key that selects the row below.
        SelectNext,
        /// OpenSelected is the action of the key that opens the selected row.
        OpenSelected,
        /// ConfirmSelected is the action of the key that asks to remove the selected row.
        ConfirmSelected
    ]
);

/// home_key_bindings returns the key bindings of the keys of the project home: keys holds the keystrokes of GPUI of the selection
/// of the row above, of the row below, of the open of the selected row and of the question of its removal. Each key is bound in the
/// key context of the launcher, and again in the input of its search field, the key context `Input` of gpui-base, which binds ↑, ↓,
/// Enter and the key of the removal, a deletion to the start of the line or of the word, to actions of its own:
/// GPUI takes the binding of the deepest context first and, of two bindings at one depth, the one added later, so the binding of the
/// home in the field comes before the binding of the input, which the application added at its start. A keystroke that GPUI cannot
/// read is an error that names it.
pub fn home_key_bindings(keys: [&str; 4], cx: &App) -> Result<Vec<KeyBinding>, String> {
    let [previous, next, open, confirm] = keys;
    let mut bindings = Vec::new();
    for context in [HOME_KEY_CONTEXT, "Home > Input"] {
        let predicate = KeyBindingContextPredicate::parse(context)
            .map_err(|error| format!("the key context {context}: {error}"))?;
        let predicate: Rc<KeyBindingContextPredicate> = Rc::new(predicate);
        let actions: [(&str, Box<dyn Action>); 4] = [
            (previous, Box::new(SelectPrevious)),
            (next, Box::new(SelectNext)),
            (open, Box::new(OpenSelected)),
            (confirm, Box::new(ConfirmSelected)),
        ];
        for (key, action) in actions {
            let binding = KeyBinding::load(key, action, Some(predicate.clone()), false, None, cx)
                .map_err(|error| format!("the keystroke {key}: {error}"))?;
            bindings.push(binding);
        }
    }
    Ok(bindings)
}

/// HomeKeys holds the presses that the keys of the project home run: the selection of the row above and of the row below, the
/// open of the selected row and the question of its removal, None while the key of the removal does not hold, which leaves the key
/// to the search field.
pub struct HomeKeys {
    pub previous: Press,
    pub next: Press,
    pub open: Press,
    pub confirm: Option<Press>,
}

/// home_frame draws the launcher of the project home at width by height: the scroll area on the home background, and in it the
/// column of the home width, centred inside its padding, whose children stand the gap apart. The launcher is the key context
/// [`HOME_KEY_CONTEXT`], whose actions run the presses of keys while the keyboard is inside the launcher. workspace hides the
/// launcher while the work screen is in front, as the page hides it under body[data-screen=workspace].
pub fn home_frame(
    width: f32,
    height: f32,
    workspace: bool,
    look: &HomeLook,
    keys: HomeKeys,
    body: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    let HomeKeys {
        previous,
        next,
        open,
        confirm,
    } = keys;
    div()
        .key_context(HOME_KEY_CONTEXT)
        .on_action(move |_: &SelectPrevious, window, cx| previous(window, cx))
        .on_action(move |_: &SelectNext, window, cx| next(window, cx))
        .on_action(move |_: &OpenSelected, window, cx| open(window, cx))
        .on_action(move |_: &ConfirmSelected, window, cx| match &confirm {
            Some(confirm) => confirm(window, cx),
            None => cx.propagate(),
        })
        .flex()
        .flex_col()
        .w(px(width))
        .h(px(height))
        .child(
            HomeScreen::new(workspace, look.frame)
                .child(HomePad::new(look.frame).child(HomePanel::new(look.frame).children(body))),
        )
}

// generated:begin homeScreen by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeScreen is the screen of the project home on bg1, which scrolls the launcher: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct HomeScreen {
    inbodyscreenworkspace: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    scroll: Option<gpui_kit::ScrollHandle>,
}

impl HomeScreen {
    /// new returns the screen of the project home on bg1, which scrolls the launcher.
    pub fn new(inbodyscreenworkspace: bool, look: FrameLook) -> Self {
        Self {
            inbodyscreenworkspace,
            look: look.unframed(),
            children: Vec::new(),
            scroll: None,
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// scrolled_by makes the row scroll by the scroll handle scroll of its caller, which the rows inside it scroll into view.
    pub fn scrolled_by(mut self, scroll: &gpui_kit::ScrollHandle) -> Self {
        self.scroll = Some(scroll.clone());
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

impl ParentElement for HomeScreen {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for HomeScreen {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .id("homeScreen")
            .flex()
            .flex_col()
            .flex_auto()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .when_some(self.scroll.clone(), |row, scroll| row.track_scroll(&scroll))
            .bg(p.bg1)
            .when(self.inbodyscreenworkspace, |row| row.hidden())
            .children(self.children)
    }
}

// generated:end homeScreen
// generated:begin homePad by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomePad is the column that centres the launcher inside the home padding: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct HomePad {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl HomePad {
    /// new returns the column that centres the launcher inside the home padding.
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

impl ParentElement for HomePad {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for HomePad {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .pt(self.look.length("home-pad-top"))
            .pr(self.look.length("home-pad-x"))
            .pb(self.look.length("home-pad-bottom"))
            .pl(self.look.length("home-pad-x"))
            .w_full()
            .children(self.children)
    }
}

// generated:end homePad
// generated:begin homePanel by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomePanel is the launcher column of the home width, whose parts stand u-6 apart: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct HomePanel {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl HomePanel {
    /// new returns the launcher column of the home width, whose parts stand u-6 apart.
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

impl ParentElement for HomePanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for HomePanel {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(self.look.step("u-6"))
            .w_full()
            .max_w(self.look.length("home-w"))
            .children(self.children)
    }
}

// generated:end homePanel

// generated:begin homeBrand by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeBrand is the brand line of the launcher: the soksak logo and the question where to start: a row of no element name. Its children are
/// its items.
#[derive(IntoElement)]
pub struct HomeBrand {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl HomeBrand {
    /// new returns the brand line of the launcher: the soksak logo and the question where to start.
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

impl ParentElement for HomeBrand {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for HomeBrand {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.length("home-brand-gap"))
            .mb(self.look.length("home-brand-below"))
            .children(self.children)
    }
}

// generated:end homeBrand
// generated:begin homeLogo by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeLogo is the soksak logo of the title bar, an image named by its label in the brand text color of the mode, home-brand-mark high,
/// drawing the declared image icon icon in the chrome color brand-text of the mode.
#[derive(IntoElement)]
pub struct HomeLogo {
    icon: SharedString,
    label: SharedString,
    look: FrameLook,
}

impl HomeLogo {
    pub fn new(
        icon: impl Into<SharedString>,
        label: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            icon: icon.into(),
            label: label.into(),
            look: look.unframed(),
        }
    }
}

impl RenderOnce for HomeLogo {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let size = declarations().length("home-brand-mark");
        let icon = crate::components::ImageIcon::new(
            self.icon.clone(),
            format!("brand-text-{}", self.look.palette.mode),
            size,
        )
        .ok(); // silent: a declaration that cannot draw the icon draws none
        crate::components::accessible(
            div().id(gpui_kit::ElementId::Name(self.label.clone())),
            "img",
            self.label.clone(),
        )
        .flex_none()
        .children(icon)
    }
}

// generated:end homeLogo
// generated:begin homeQuestion by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeQuestion is the question of the launcher, where to start, muted at set-text, showing text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct HomeQuestion {
    text: SharedString,
    look: FrameLook,
}

impl HomeQuestion {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl HomeQuestion {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .text_size(declarations().length("set-text"))
            .letter_spacing(
                declarations().length("set-text") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.muted)
            .child(self.text)
    }
}

impl RenderOnce for HomeQuestion {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end homeQuestion

/// HomeSearch is the search field of the project home, the design `.ln-search`: the box homeSearchBox, the element
/// `core.home.search-box`, holds the search icon homeSearchIcon, the bare field homeSearchField and the key hint of
/// `core.home.search.focus` (controlsSearchKey with its text), with no hint while that key is empty. Its behavior is the input of
/// `gpui_base`, and the field records the element `core.home.search` with the role textbox, whose value sets its text. Each change of
/// its text runs its query handler with the text, and Escape empties a field with a text, which runs the handler with the empty text.
#[derive(IntoElement)]
pub struct HomeSearch {
    binder: Rc<Binder>,
    state: Entity<InputState>,
    look: Look,
    key: SharedString,
    query: Option<Text>,
}

impl HomeSearch {
    /// new returns the search field over the input state state.
    pub fn new(binder: &Rc<Binder>, state: &Entity<InputState>, look: Look) -> Self {
        Self {
            binder: binder.clone(),
            state: state.clone(),
            look,
            key: SharedString::default(),
            query: None,
        }
    }

    /// key sets the key text of the shortcut that focuses the field; an empty text shows no caption.
    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = key.into();
        self
    }

    /// on_query sets the handler that each change of the text runs with the text.
    pub fn on_query(mut self, query: Text) -> Self {
        self.query = Some(query);
        self
    }
}

impl RenderOnce for HomeSearch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let events = field_events(
            ElementId::Name("core.home.search".into()),
            &self.state,
            window,
            cx,
        );
        *events.read(cx).change.borrow_mut() = self.query.clone();
        self.state
            .update(cx, |state, _| state.set_clean_on_escape(true));
        // The parts are the components homeSearchBox, homeSearchIcon and homeSearchField of docs/spec/components/home.json and the key
        // hint controlsSearchKey with its text of docs/spec/components/controls.json; HomeSearch only composes them and runs the query
        // (F1987-7.88).
        let look = self.look.unframed();
        let field =
            HomeSearchField::new(&self.binder, "core.home.search", &self.state, look).on_value(
                set_text(&self.state, &events.read(cx).sent.clone(), self.query),
            );
        HomeSearchBox::new(&self.binder, "core.home.search-box", "프로젝트 찾기", look)
            .part(HomeSearchIcon::new(look))
            .part(div().flex_1().min_w_0().child(field))
            .children((!self.key.is_empty()).then(|| {
                ControlsSearchKey::new(look)
                    .part(ControlsSearchKeyText::new(self.key.clone(), look))
            }))
    }
}

// generated:begin homeActions by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeActions is the row of the launcher buttons, which starts a new line when they do not fit: a row of no element name. Its children are
/// its items.
#[derive(IntoElement)]
pub struct HomeActions {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl HomeActions {
    /// new returns the row of the launcher buttons, which starts a new line when they do not fit.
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

impl ParentElement for HomeActions {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for HomeActions {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .gap(self.look.length("home-acts-gap"))
            .children(self.children)
    }
}

// generated:end homeActions
// generated:begin homeActionButton by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

use gpui_kit::base::TestTextExt as _;
/// HomeActionButton is a button of the launcher actions: the button of the component set, home-acts-h high, with its icon before its label,
/// primary when it is the first action, showing label in the color fg, which the hover draws the background in bg4. It is the element of
/// its name with the role button.
#[derive(IntoElement)]
pub struct HomeActionButton {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    icon: SharedString,
    primary: bool,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl HomeActionButton {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        primary: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            icon: icon.into(),
            primary,
            look: look.unframed(),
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

impl HomeActionButton {
    fn drawn(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let id = ElementId::Name(format!("{}/{}", self.name, self.label).into());
        let focus = crate::components::part_focus_handle(id.clone(), true, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let hover_background = self.look.palette.bg4;
        let primary_hover_background = self.look.palette.rail;
        let primary_over = self.primary;
        let mut color = self.look.palette.fg;
        if self.primary {
            color = self.look.palette.acc_fg;
        }
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .items_center()
            .flex_none()
            .gap(self.look.step("u-3"))
            .text_size(gpui_kit::px(self.look.size))
            .letter_spacing(
                gpui_kit::px(self.look.size) * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(gpui_kit::px(self.look.size)))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg)
            .pr(declarations().length("set-btn-pad"))
            .pl(declarations().length("set-btn-pad"))
            .rounded(declarations().length("set-r"))
            .h(declarations().length("home-acts-h"))
            .border(self.look.palette.bw)
            .border_color(self.look.palette.edge)
            .bg(self.look.palette.card)
            .hover(move |mut style| {
                style = style.bg(hover_background);
                if primary_over {
                    style = style.bg(primary_hover_background);
                }
                style
            })
            .when(self.primary, |button| {
                button
                    .text_color(self.look.palette.acc_fg)
                    .bg(self.look.palette.rail)
                    .border_color(self.look.palette.rail)
            })
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(
                crate::components::Icon::new(self.icon.clone(), declarations().length("act-icon"))
                    .text_color(color)
                    .drawn("home"),
            )
            .child(
                div()
                    .stack_font(&FontStack::declared(declarations().token("ui-font")))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(declarations().length("set-text"))
                    .letter_spacing(
                        declarations().length("set-text")
                            * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(self.look.line(declarations().length("set-text")))
                    .font_weight(FontWeight(declarations().number("set-btn-weight")))
                    .child(self.label.clone())
                    .test_text(self.label.clone()),
            );
        let bound = Bound::new(self.binder, self.name, button)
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

impl RenderOnce for HomeActionButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.drawn(window, cx)
    }
}

// generated:end homeActionButton

// generated:begin homeList by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeList is the project list of the home, a list box whose options are the project rows, with the group titles and the lines that stand
/// in for the rows: a row in card, recorded as the element of its name with the role listbox and the label label. Its children are its
/// items.
#[derive(IntoElement)]
pub struct HomeList {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl HomeList {
    /// new returns the project list of the home, a list box whose options are the project rows, with the group titles and the lines that stand in for the rows of the element name name.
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

impl ParentElement for HomeList {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for HomeList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let id = ElementId::Name(self.name.clone());
        let row = crate::components::accessible(div().id(id), "listbox", self.label.clone())
            .flex()
            .flex_col()
            .relative()
            .overflow_hidden()
            .bg(p.card)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.rule)
            .rounded(self.look.length("home-list-r"))
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .role("listbox")
            .text(self.label)
    }
}

// generated:end homeList

// generated:begin homeGroupTitle by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeGroupTitle is the title of a group of rows in the project list, Pinned or Recent, showing text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct HomeGroupTitle {
    text: SharedString,
    look: FrameLook,
}

impl HomeGroupTitle {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl HomeGroupTitle {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .text_size(declarations().length("set-text-xs"))
            .letter_spacing(
                declarations().length("set-text-xs") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-xs")))
            .font_weight(FontWeight(declarations().number("home-group-weight")))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.muted)
            .pt(declarations().length("home-group-pad-top"))
            .pr(declarations().length("home-group-pad-x"))
            .pb(declarations().length("home-group-pad-bottom"))
            .pl(declarations().length("home-group-pad-x"))
            .child(self.text)
    }
}

impl RenderOnce for HomeGroupTitle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end homeGroupTitle

// generated:begin homeNoResults by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeNoResults is the line that stands in for the rows of a query that matches no project, which wraps, showing text in the color fg2. A
/// named item is the element of its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct HomeNoResults {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl HomeNoResults {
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

impl HomeNoResults {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .text_size(declarations().length("set-text"))
            .letter_spacing(
                declarations().length("set-text") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg2)
            .pt(declarations().length("home-empty-pad-y"))
            .pr(declarations().length("home-empty-pad-x"))
            .pb(declarations().length("home-empty-pad-y"))
            .pl(declarations().length("home-empty-pad-x"))
            .w_full()
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for HomeNoResults {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end homeNoResults

// generated:begin homeEntry by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeEntry is the row that stands in for the rows of a typed path or git address that matches no project: a hint, the path or the address
/// and the button that opens or clones it: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct HomeEntry {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl HomeEntry {
    /// new returns the row that stands in for the rows of a typed path or git address that matches no project: a hint, the path or the address and the button that opens or clones it.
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

impl ParentElement for HomeEntry {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for HomeEntry {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.length("home-empty-gap"))
            .pt(self.look.length("home-empty-pad-y"))
            .pr(self.look.length("home-empty-pad-x"))
            .pb(self.look.length("home-empty-pad-y"))
            .pl(self.look.length("home-empty-pad-x"))
            .w_full()
            .children(self.children)
    }
}

// generated:end homeEntry

// generated:begin homeEntryHint by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeEntryHint is the hint of the row of a typed path, on one line, showing text in the color fg2. It is no element.
#[derive(IntoElement)]
pub struct HomeEntryHint {
    text: SharedString,
    look: FrameLook,
}

impl HomeEntryHint {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl HomeEntryHint {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("set-text"))
            .letter_spacing(
                declarations().length("set-text") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg2)
            .child(self.text)
    }
}

impl RenderOnce for HomeEntryHint {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end homeEntryHint

// generated:begin homeEntryValue by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeEntryValue is the typed path or git address of the row that stands in for the rows, in the mono font, which wraps anywhere so the
/// whole value stays readable, showing text in the color fg2. It is no element.
#[derive(IntoElement)]
pub struct HomeEntryValue {
    text: SharedString,
    look: FrameLook,
}

impl HomeEntryValue {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl HomeEntryValue {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .min_w_0()
            .text_size(declarations().length("set-text"))
            .letter_spacing(
                declarations().length("set-text") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg2)
            .child(self.text)
    }
}

impl RenderOnce for HomeEntryValue {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end homeEntryValue

// generated:begin homeCloneProgress by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeCloneProgress is the last output line of git while a clone of the home runs, in the mono font on one line that its row cuts with an
/// ellipsis, showing text in the color fg2. A named item is the element of its name, whose text the commands read; an item without a name
/// is no element.
#[derive(IntoElement)]
pub struct HomeCloneProgress {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl HomeCloneProgress {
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

impl HomeCloneProgress {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(declarations().length("set-text"))
            .letter_spacing(
                declarations().length("set-text") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg2)
            .pt(declarations().length("home-empty-pad-y"))
            .pr(declarations().length("home-empty-pad-x"))
            .pb(declarations().length("home-empty-pad-y"))
            .pl(declarations().length("home-empty-pad-x"))
            .w_full()
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for HomeCloneProgress {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end homeCloneProgress

/// is_git_address tells whether a query is a git address: it starts with `https://`, `http://`, `ssh://` or `git@`, or it ends with
/// `.git` ([project folder](../../../docs/spec/projects.md#project-folder)).
pub fn is_git_address(query: &str) -> bool {
    ["https://", "http://", "ssh://", "git@"]
        .iter()
        .any(|prefix| query.starts_with(prefix))
        || query.ends_with(".git")
}

/// HomeProject is a project as a row of the home shows it.
pub struct HomeProject {
    pub id: SharedString,
    pub title: SharedString,
    pub root: SharedString,
    pub pinned: bool,
    /// spaces is the count of its spaces and day the text of the day it was last opened, empty when it was never opened.
    pub spaces: usize,
    pub day: SharedString,
    /// missing tells whether the host cannot read its folder, which the row marks under the path.
    pub missing: bool,
    /// broken tells whether its stored layout fails the check of the home, which the row marks under the path.
    pub broken: bool,
}

/// HomeRowState tells whether a row is the selected row and whether it follows another row, which draws the rule on its top edge.
#[derive(Clone, Copy)]
pub struct HomeRowState {
    pub selected: bool,
    pub separated: bool,
}

/// HomeRowPress holds the presses of the buttons of a row: its name, its pin and its remove buttons.
pub struct HomeRowPress {
    pub open: Press,
    pub pin: Press,
    pub remove: Press,
}

/// project_line draws a row of the list, homeRow of the spec (the design `.ln-row`): the mark, the name button homeRowName (element
/// `core.home.open`) with the badge of an open project, the path, the space count and the day, and the pin (element `core.home.pin`)
/// and remove (element `core.home.remove-ask`) buttons. The row is the group home-row, whose hover shows its buttons (homeRowActions).
pub fn project_line(
    binder: &Rc<Binder>,
    project: &HomeProject,
    state: HomeRowState,
    look: &HomeLook,
    press: &HomeRowPress,
    badge: Option<impl IntoElement>,
) -> impl IntoElement {
    let HomeRowState {
        selected,
        separated,
    } = state;
    let name = HomeRowName::new(
        binder,
        "core.home.open",
        project.title.clone(),
        project.id.clone(),
        look.frame,
    )
    .on_press(press.open.clone());
    let name = match badge {
        Some(badge) => name.badge(badge),
        None => name,
    };
    let meta = HomeRowMeta::new(look.frame)
        .child(HomeRowMetaLine::new(
            format!("스페이스 {}", project.spaces),
            look.frame,
        ))
        .children(
            (!project.day.is_empty())
                .then(|| HomeRowMetaLine::new(project.day.to_string(), look.frame)),
        );
    // The name and the tooltip of a row button are the project and the action (homeRowPin, homeRowRemove).
    let (pin_action, pin_icon) = if project.pinned {
        ("고정 풀기", "pinOn")
    } else {
        ("위에 고정", "pin")
    };
    let pin = HomeRowPin::new(
        binder,
        "core.home.pin",
        format!("{} {pin_action}", project.title),
        pin_icon,
        project.id.clone(),
        project.pinned,
        look.frame,
    )
    .on_press(press.pin.clone());
    let remove = HomeRowRemove::new(
        binder,
        "core.home.remove-ask",
        format!("{} 목록에서 빼기", project.title),
        "row-close",
        project.id.clone(),
        look.frame,
    )
    .on_press(press.remove.clone());
    HomeRow::new(project.title.clone(), selected, separated, look.frame)
        .child(mark(&project.id, &project.title, look))
        .child(
            HomeRowMain::new(look.frame)
                .child(name)
                .child(HomeRowPath::new(
                    binder,
                    "core.home.row-path",
                    project.root.clone(),
                    look.frame,
                ))
                .children(
                    project
                        .missing
                        .then(|| HomeRowMissing::new("폴더를 열 수 없음", look.frame)),
                )
                .children(
                    project
                        .broken
                        .then(|| HomeRowMissing::new("레이아웃을 열 수 없음", look.frame)),
                ),
        )
        .child(meta)
        .child(
            HomeRowActions::new(selected, project.pinned, look.frame)
                .child(pin)
                .child(remove),
        )
}

// generated:begin homeRowMissing by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeRowMissing is the note under the path of a project row whose folder cannot be read or whose stored layout fails, which wraps,
/// showing text in the color muted. A named item is the element of its name, whose text the commands read; an item without a name is no
/// element.
#[derive(IntoElement)]
pub struct HomeRowMissing {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl HomeRowMissing {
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

impl HomeRowMissing {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .text_size(self.look.step("size-caption"))
            .letter_spacing(
                self.look.step("size-caption") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.step("line-caption"))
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

impl RenderOnce for HomeRowMissing {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end homeRowMissing

// generated:begin homeRow by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeRow is one project row of the launcher: the mark, the name and path column, the meta and the row buttons, on bg4 under the pointer,
/// on acc-soft while selected, with the rule line on its top edge while it follows another row: a row of no element name. Its children are
/// its items.
#[derive(IntoElement)]
pub struct HomeRow {
    label: SharedString,
    selected: bool,
    separated: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    key: Option<SharedString>,
}

impl HomeRow {
    /// new returns one project row of the launcher: the mark, the name and path column, the meta and the row buttons, on bg4 under the pointer, on acc-soft while selected, with the rule line on its top edge while it follows another row.
    pub fn new(
        label: impl Into<SharedString>,
        selected: bool,
        separated: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            label: label.into(),
            selected,
            separated,
            look: look.unframed(),
            children: Vec::new(),
            key: None,
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// keyed keys the row by key in place of its label, so two rows of one label are two elements.
    pub fn keyed(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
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

impl ParentElement for HomeRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for HomeRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let zero = gpui_kit::TrackSize::Length(gpui_kit::px(0.).into());
        let cols = [
            gpui_kit::GridTrack::length(self.look.length("mark")),
            gpui_kit::GridTrack::minmax(zero, gpui_kit::TrackSize::Fr(1.)),
            gpui_kit::GridTrack::auto(),
            gpui_kit::GridTrack::auto(),
        ];
        // default: a row without its own key is keyed by its label, unique in its group.
        let id = ElementId::Name(self.key.unwrap_or_else(|| self.label.clone()));
        crate::components::accessible(div().id(id), "group", self.label.clone())
            .grid()
            .items_center()
            .cursor_pointer()
            .group("home-row")
            .min_h(self.look.length("home-row-min-h"))
            .gap(self.look.step("u-6"))
            .pt(self.look.length("home-row-pad-y"))
            .pr(self.look.step("u-4"))
            .pb(self.look.length("home-row-pad-y"))
            .pl(self.look.step("u-6"))
            .grid_template_cols(cols)
            .when(self.selected, |row| row.bg(p.acc_soft))
            .when(self.separated, |row| {
                row.border_color(p.rule)
                    .border_t(p.bw)
                    .border_r(gpui_kit::px(0.))
                    .border_b(gpui_kit::px(0.))
                    .border_l(gpui_kit::px(0.))
            })
            .when(!(self.selected), |row| {
                row.hover(move |style| style.bg(p.bg4))
            })
            .children(self.children)
    }
}

// generated:end homeRow

// generated:begin homeRowMain by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeRowMain is the column of a project row that holds its name, its path and the notes of a folder or a layout that fails: a row of no
/// element name. Its children are its items.
#[derive(IntoElement)]
pub struct HomeRowMain {
    children: Vec<gpui_kit::AnyElement>,
}

impl HomeRowMain {
    /// new returns the column of a project row that holds its name, its path and the notes of a folder or a layout that fails.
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

impl ParentElement for HomeRowMain {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for HomeRowMain {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().flex_col().min_w_0().children(self.children)
    }
}

// generated:end homeRowMain

// generated:begin homeRowName by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeRowName is the name button of a project row, which opens the project, in the home name text, bold, with the Open badge of an open
/// project after it, showing label in the color fg. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct HomeRowName {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
    badge: Vec<gpui_kit::AnyElement>,
}

impl HomeRowName {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        item: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            item: item.into(),
            look: look.unframed(),
            press: None,
            commands: crate::settings_controls::Gestures::default(),
            badge: Vec::new(),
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

    /// badge adds part as the next part of the badge of the item, after its text.
    pub fn badge(mut self, part: impl IntoElement) -> Self {
        self.badge.push(part.into_any_element());
        self
    }
}

impl HomeRowName {
    fn drawn(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let focus = crate::components::part_focus_handle(id.clone(), true, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(self.look.length("home-name-gap"))
            .text_size(gpui_kit::px(self.look.size))
            .letter_spacing(
                gpui_kit::px(self.look.size) * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(gpui_kit::px(self.look.size)))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg)
            .self_start()
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(declarations().length("home-name-text"))
                    .letter_spacing(
                        declarations().length("home-name-text")
                            * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(self.look.line(declarations().length("home-name-text")))
                    .font_weight(self.look.weight("weight-strong"))
                    .stack_font(&self.look.palette.font_token("font"))
                    .child(self.label.clone())
                    .test_text(self.label.clone()),
            )
            .child(div().ml_auto().flex().items_center().children(self.badge));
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

impl RenderOnce for HomeRowName {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.drawn(window, cx)
    }
}

// generated:end homeRowName

// generated:begin homeRowConfirm by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeRowConfirm is a project row in its removal question: the question and the answer buttons on the faded error fill, with the rule line
/// on its top edge while it follows another row: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct HomeRowConfirm {
    separated: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl HomeRowConfirm {
    /// new returns a project row in its removal question: the question and the answer buttons on the faded error fill, with the rule line on its top edge while it follows another row.
    pub fn new(separated: bool, look: FrameLook) -> Self {
        Self {
            separated,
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

impl ParentElement for HomeRowConfirm {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for HomeRowConfirm {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .min_h(self.look.length("home-row-min-h"))
            .gap(self.look.step("u-6"))
            .pt(self.look.length("home-row-pad-y"))
            .pr(self.look.step("u-4"))
            .pb(self.look.length("home-row-pad-y"))
            .pl(self.look.step("u-6"))
            .bg(crate::components::mix(
                p.no,
                declarations().share("home-confirm-mix"),
                crate::components::transparent(),
            ))
            .when(self.separated, |row| {
                row.border_color(p.rule)
                    .border_t(p.bw)
                    .border_r(gpui_kit::px(0.))
                    .border_b(gpui_kit::px(0.))
                    .border_l(gpui_kit::px(0.))
            })
            .children(self.children)
    }
}

// generated:end homeRowConfirm

// generated:begin homeRowQuestion by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeRowQuestion is the removal question of a project row: its name and that the folder stays, in fg on one line cut with an ellipsis,
/// showing text in the color fg. It is no element.
#[derive(IntoElement)]
pub struct HomeRowQuestion {
    text: SharedString,
    look: FrameLook,
}

impl HomeRowQuestion {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl HomeRowQuestion {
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

impl RenderOnce for HomeRowQuestion {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end homeRowQuestion

// generated:begin homeRowConfirmButtons by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeRowConfirmButtons is the answer buttons of the removal question of a project row, Cancel and Remove: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct HomeRowConfirmButtons {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl HomeRowConfirmButtons {
    /// new returns the answer buttons of the removal question of a project row, Cancel and Remove.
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

impl ParentElement for HomeRowConfirmButtons {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for HomeRowConfirmButtons {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .gap(self.look.step("u-3"))
            .children(self.children)
    }
}

// generated:end homeRowConfirmButtons

// generated:begin homeRowPath by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeRowPath is the path of a project row in the mono font on one line that its row cuts with an ellipsis, whose whole text is its
/// tooltip, showing text in the color fg3. It is the element of its name.
#[derive(IntoElement)]
pub struct HomeRowPath {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    look: FrameLook,
}

impl HomeRowPath {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            text: text.into(),
            look: look.unframed(),
        }
    }

    /// controls returns the control that the part shows for the status walk of the settings tab.
    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let control = crate::settings_controls::Control::new(self.name.clone(), self.text.clone());
        vec![control]
    }
}

impl HomeRowPath {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .id(ElementId::Name(self.name.clone()))
            .tipped(self.text.clone(), self.look.look())
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(declarations().length("set-text-xs"))
            .letter_spacing(
                declarations().length("set-text-xs") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-xs")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg3)
            .child(self.text.clone());
        Bound::new(self.binder, self.name, text).text(self.text)
    }
}

impl RenderOnce for HomeRowPath {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end homeRowPath

// generated:begin homeRowMeta by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeRowMeta is the meta of a project row, a column of its lines that stand at its end and neither grow nor shrink: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct HomeRowMeta {
    children: Vec<gpui_kit::AnyElement>,
}

impl HomeRowMeta {
    /// new returns the meta of a project row, a column of its lines that stand at its end and neither grow nor shrink.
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

impl ParentElement for HomeRowMeta {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for HomeRowMeta {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_end()
            .flex_none()
            .children(self.children)
    }
}

// generated:end homeRowMeta

// generated:begin homeRowMetaLine by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeRowMetaLine is a line of the meta of a project row, the space count or the day of the last opening, on one line, showing text in the
/// color fg3. It is no element.
#[derive(IntoElement)]
pub struct HomeRowMetaLine {
    text: SharedString,
    look: FrameLook,
}

impl HomeRowMetaLine {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl HomeRowMetaLine {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("set-text-help"))
            .letter_spacing(
                declarations().length("set-text-help")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-help")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg3)
            .child(self.text)
    }
}

impl RenderOnce for HomeRowMetaLine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end homeRowMetaLine

// generated:begin homeRowActions by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeRowActions is the pin and remove buttons of a project row, kept in their place and shown while the row is selected, pinned or under
/// the pointer: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct HomeRowActions {
    selected: bool,
    pinned: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl HomeRowActions {
    /// new returns the pin and remove buttons of a project row, kept in their place and shown while the row is selected, pinned or under the pointer.
    pub fn new(selected: bool, pinned: bool, look: FrameLook) -> Self {
        Self {
            selected,
            pinned,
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

impl ParentElement for HomeRowActions {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for HomeRowActions {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .gap(self.look.length("home-ra-gap"))
            .when(!(self.selected || self.pinned), |row| {
                row.opacity(0.)
                    .group_hover("home-row", |style| style.opacity(1.))
            })
            .children(self.children)
    }
}

// generated:end homeRowActions

// generated:begin homeRowPin by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeRowPin is the pin button of a project row, pressed while the project is pinned: the declared icon icon at the named stroke home in
/// the color fg2, which the hover draws in fg and the background in inset. It is the element of its name with the role button, and label is
/// its name and its tooltip.
#[derive(IntoElement)]
pub struct HomeRowPin {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    icon: SharedString,
    item: SharedString,
    pressed: bool,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl HomeRowPin {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        item: impl Into<SharedString>,
        pressed: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            icon: icon.into(),
            item: item.into(),
            pressed,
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

impl RenderOnce for HomeRowPin {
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
        } else if self.pressed {
            self.look.palette.warn
        } else {
            self.look.palette.fg2
        };
        let background = crate::components::mix(
            self.look.palette.fg,
            declarations().share("inset-mix"),
            crate::components::transparent(),
        );
        let size = self.look.length("act-icon");
        let icon = crate::components::Icon::new(self.icon, size)
            .text_color(color)
            .drawn("home");
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .aria_toggled(crate::components::toggled(self.pressed))
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(self.look.length("act-w"))
            .h(self.look.length("button-sm-h"))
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
            .checked(self.pressed)
            .text(self.label)
            .held(self.commands.press())
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

// generated:end homeRowPin

// generated:begin homeRowRemove by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeRowRemove is the remove button of a project row, which asks before the project leaves the list: the declared icon icon at the named
/// stroke home in the color fg2, which the hover draws in fg and the background in inset. It is the element of its name with the role
/// button, and label is its name and its tooltip.
#[derive(IntoElement)]
pub struct HomeRowRemove {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    icon: SharedString,
    item: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl HomeRowRemove {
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

impl RenderOnce for HomeRowRemove {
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
            self.look.palette.fg2
        };
        let background = crate::components::mix(
            self.look.palette.fg,
            declarations().share("inset-mix"),
            crate::components::transparent(),
        );
        let size = self.look.length("act-icon");
        let icon = crate::components::Icon::new(self.icon, size)
            .text_color(color)
            .drawn("home");
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(self.look.length("act-w"))
            .h(self.look.length("button-sm-h"))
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

// generated:end homeRowRemove

/// confirm_line draws the confirm state of the removal of a row, homeRowConfirm of the spec: the question homeRowQuestion and the
/// cancel and remove buttons, the Button controls that record the elements `core.home.confirm`.
pub fn confirm_line(
    title: &str,
    separated: bool,
    look: &HomeLook,
    buttons: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    HomeRowConfirm::new(separated, look.frame)
        .child(HomeRowQuestion::new(
            format!("{title} — 목록에서 뺄까? 폴더는 그대로 둔다."),
            look.frame,
        ))
        .child(HomeRowConfirmButtons::new(look.frame).children(buttons))
}

/// mark draws the mark of a project or a plugin, the design `.p-ic`: the component ProjectMark of the capital first letter of the name
/// on the hue of the id ([mark](../../../docs/spec/projects.md#mark)).
pub fn mark(id: &str, name: &str, look: &HomeLook) -> impl IntoElement {
    ProjectMark::new(mark_initial(name), id.to_string(), look.frame)
}

/// mark_initial is the capital first letter of a name, the text of its mark; an empty name has none.
pub fn mark_initial(name: &str) -> String {
    name.chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        // default: an empty name has no initial.
        .unwrap_or_default()
}

// generated:begin homeFoot by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeFoot is the key hints of the home footer, each a key cap and its label, which start a new line when they do not fit: a row of no
/// element name. Its children are its items.
#[derive(IntoElement)]
pub struct HomeFoot {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl HomeFoot {
    /// new returns the key hints of the home footer, each a key cap and its label, which start a new line when they do not fit.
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

impl ParentElement for HomeFoot {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for HomeFoot {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(self.look.length("home-foot-gap"))
            .pt(self.look.length("home-foot-pad-y"))
            .pr(self.look.length("home-foot-pad-x"))
            .pb(self.look.length("home-foot-pad-y"))
            .pl(self.look.length("home-foot-pad-x"))
            .children(self.children)
    }
}

// generated:end homeFoot

// generated:begin homeFootKey by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeFootKey is a key hint of the home footer, its key cap and then its label: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct HomeFootKey {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl HomeFootKey {
    /// new returns a key hint of the home footer, its key cap and then its label.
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

impl ParentElement for HomeFootKey {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for HomeFootKey {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.length("home-kbd-gap"))
            .children(self.children)
    }
}

// generated:end homeFootKey

// generated:begin homeFootCap by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeFootCap is the key cap of a key hint of the home footer, in the mono font in a box of the edge line, showing text in the color fg2.
/// It is no element.
#[derive(IntoElement)]
pub struct HomeFootCap {
    text: SharedString,
    look: FrameLook,
}

impl HomeFootCap {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl HomeFootCap {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("set-text-kbd"))
            .letter_spacing(
                declarations().length("set-text-kbd") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-kbd")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg2)
            .pr(declarations().length("home-kbd-pad-x"))
            .pl(declarations().length("home-kbd-pad-x"))
            .rounded(declarations().length("home-kbd-r"))
            .border(self.look.palette.bw)
            .border_color(self.look.palette.edge)
            .child(self.text)
    }
}

impl RenderOnce for HomeFootCap {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end homeFootCap

// generated:begin homeFootLabel by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeFootLabel is the label of a key hint of the home footer, on one line, showing text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct HomeFootLabel {
    text: SharedString,
    look: FrameLook,
}

impl HomeFootLabel {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl HomeFootLabel {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("set-text-xs"))
            .letter_spacing(
                declarations().length("set-text-xs") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-xs")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.muted)
            .child(self.text)
    }
}

impl RenderOnce for HomeFootLabel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end homeFootLabel

// generated:begin homeSearchBox by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeSearchBox is the box of the project home search: the search icon, the field and the key hint in one frame of the launcher: a row in
/// bg, recorded as the element of its name with the role group and the label label. Its children are its items.
#[derive(IntoElement)]
pub struct HomeSearchBox {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl HomeSearchBox {
    /// new returns the box of the project home search: the search icon, the field and the key hint in one frame of the launcher of the element name name.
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

impl ParentElement for HomeSearchBox {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for HomeSearchBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::Name(self.name.clone());
        let focus = crate::components::part_focus_handle(id.clone(), false, window, cx);
        let within = focus.contains_focused(window, cx) && !focus.is_focused(window);
        let p = self.look.palette;
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .track_focus(&focus)
            .flex()
            .items_center()
            .h(self.look.length("home-search-h"))
            .gap(self.look.length("home-search-gap"))
            .pr(self.look.length("home-search-pad-end"))
            .pl(self.look.length("home-search-pad-start"))
            .w_full()
            .bg(p.bg)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.edge)
            .rounded(self.look.length("home-search-r"))
            .when(within, |row| {
                row.border_color(p.rail)
                    .shadow(crate::components::edge_ring(
                        p.acc_soft,
                        self.look.length("set-focus-ring"),
                    ))
            })
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .role("group")
            .text(self.label)
    }
}

// generated:end homeSearchBox

// generated:begin homeSearchIcon by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeSearchIcon is the search icon at the start of the project home search.
#[derive(IntoElement)]
pub struct HomeSearchIcon {
    look: FrameLook,
}

impl HomeSearchIcon {
    pub fn new(look: FrameLook) -> Self {
        Self { look }
    }
}

impl RenderOnce for HomeSearchIcon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let size = declarations().length("home-search-icon");
        let color = self.look.palette.muted;
        let icon = crate::components::Icon::new("search", size).text_color(color);
        div().flex_none().size(size).child(icon.drawn("home"))
    }
}

// generated:end homeSearchIcon

// generated:begin homeSearchField by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// HomeSearchField is the text of the project home search, bare in its box between the icon and the key hint, a text input of the state
/// that the caller keeps, which holds the typed text and the placeholder, in the color fg. It is the element of its name with the role
/// textbox.
#[derive(IntoElement)]
pub struct HomeSearchField {
    binder: Rc<Binder>,
    name: SharedString,
    state: gpui_kit::Entity<gpui_kit::base::input::InputState>,
    look: FrameLook,
    key: SharedString,
    value: Option<crate::binder::Value>,
    label: Option<SharedString>,
}

impl HomeSearchField {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        state: &gpui_kit::Entity<gpui_kit::base::input::InputState>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            state: state.clone(),
            look,
            key: SharedString::default(),
            value: None,
            label: None,
        }
    }

    /// key sets the key of the item, which names the field among the fields of its element name.
    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = key.into();
        self
    }

    /// on_value sets the hook that the binder runs when a command sets the value of the element, while the field is not disabled.
    pub fn on_value(mut self, value: crate::binder::Value) -> Self {
        self.value = Some(value);
        self
    }

    /// label sets the accessible name of the input, which the field of a text takes from its label (controlsTextBox).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl RenderOnce for HomeSearchField {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = gpui_kit::Focusable::focus_handle(&self.state, cx);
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
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .text_size(declarations().length("home-search-text"))
            .w_full()
            .min_w_0()
            .child(
                gpui_kit::base::input::Input::new(&self.state)
                    .when_some(self.label.clone(), |input, label| {
                        input.accessibility_label(label)
                    }),
            );
        let bound = Bound::new(self.binder, self.name, field)
            .role("textbox")
            .focus(&focus)
            .disabled(false);
        match self.value {
            Some(value) => bound.on_value(value),
            _ => bound,
        }
    }
}

// generated:end homeSearchField
// generated:begin setupStatus by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// SetupStatus is the agent setup group (Integration status): the list of setup part rows and its summary/actions line: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct SetupStatus {
    children: Vec<gpui_kit::AnyElement>,
}

impl SetupStatus {
    /// new returns the agent setup group (Integration status): the list of setup part rows and its summary/actions line.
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

impl ParentElement for SetupStatus {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SetupStatus {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().flex_col().children(self.children)
    }
}

// generated:end setupStatus
// generated:begin setupSummary by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// SetupSummary is the summary line of the agent setup: count badge (All installed / n of m differ), Check again, Install all: a row of no
/// element name. Its children are its items.
#[derive(IntoElement)]
pub struct SetupSummary {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SetupSummary {
    /// new returns the summary line of the agent setup: count badge (All installed / n of m differ), Check again, Install all.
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

impl ParentElement for SetupSummary {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SetupSummary {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(self.look.step("u-2"))
            .mb(self.look.length("set-actions-margin"))
            .children(self.children)
    }
}

// generated:end setupSummary

// generated:begin projectMark by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// ProjectMark is the mark of a project or a plugin: the first letter of its name in mark-fg on the hue of its id, showing text in the
/// color the chrome color mark-fg. It is no element.
#[derive(IntoElement)]
pub struct ProjectMark {
    text: SharedString,
    id: SharedString,
    look: FrameLook,
}

impl ProjectMark {
    pub fn new(
        text: impl Into<SharedString>,
        id: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            text: text.into(),
            id: id.into(),
            look: look.unframed(),
        }
    }
}

impl ProjectMark {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .text_size(declarations().length("set-text-sm"))
            .letter_spacing(
                declarations().length("set-text-sm") * declarations().unit("letter-spacing", "em"),
            )
            .font_weight(FontWeight(declarations().number("mark-weight")))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(crate::components::chrome_color("mark-fg"))
            .w(declarations().length("mark"))
            .h(declarations().length("mark"))
            .line_height(declarations().length("mark"))
            .flex()
            .justify_center()
            .rounded(declarations().length("mark-r"))
            .bg(crate::components::hue_color(
                &self.id,
                declarations().share("mark-saturation"),
                declarations().share("mark-lightness"),
            ))
            .child(self.text)
    }
}

impl RenderOnce for ProjectMark {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end projectMark

// generated:begin projectColumn by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// ProjectColumn is the column of the project tabs at the left or the right side of the work area, with its line on the inner edge: a row
/// in card, recorded as the element of its name with the role group and the label label. Its children are its items.
#[derive(IntoElement)]
pub struct ProjectColumn {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    place: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ProjectColumn {
    /// new returns the column of the project tabs at the left or the right side of the work area, with its line on the inner edge of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        place: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            place: crate::components::choice_or(
                "projectColumn",
                "place",
                place.into(),
                "left",
                &["left", "right"],
            ),
            look,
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

impl ParentElement for ProjectColumn {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ProjectColumn {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let id = ElementId::Name(self.name.clone());
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .flex_col()
            .flex_none()
            .relative()
            .overflow_hidden()
            .gap(self.look.length("project-column-gap"))
            .pt(self.look.length("project-column-pad"))
            .pr(self.look.length("project-column-pad"))
            .pb(self.look.length("project-column-pad"))
            .pl(self.look.length("project-column-pad"))
            .w(self.look.length("project-column-w"))
            .bg(p.card)
            .border_r(p.bw)
            .border_color(p.edge)
            .when(&*self.place == "right", |row| {
                row.border_t(gpui_kit::px(0.))
                    .border_r(gpui_kit::px(0.))
                    .border_b(gpui_kit::px(0.))
                    .border_l(p.bw)
            })
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .role("group")
            .text(self.label)
    }
}

// generated:end projectColumn

// generated:begin projectRow by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// ProjectRow is the row of the project tabs under the work area, with its line on the top edge, as high as its padding, a tab and the
/// line: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct ProjectRow {
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    key: Option<SharedString>,
}

impl ProjectRow {
    /// new returns the row of the project tabs under the work area, with its line on the top edge, as high as its padding, a tab and the line.
    pub fn new(label: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            label: label.into(),
            look,
            children: Vec::new(),
            key: None,
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// keyed keys the row by key in place of its label, so two rows of one label are two elements.
    pub fn keyed(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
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

impl ParentElement for ProjectRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ProjectRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        // default: a row without its own key is keyed by its label, unique in its group.
        let id = ElementId::Name(self.key.unwrap_or_else(|| self.label.clone()));
        crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .items_center()
            .flex_none()
            .relative()
            .overflow_hidden()
            .gap(self.look.length("tabs-gap"))
            .pt(self.look.length("project-column-pad"))
            .pr(self.look.length("project-column-pad"))
            .pb(self.look.length("project-column-pad"))
            .pl(self.look.length("project-column-pad"))
            .bg(p.card)
            .border_t(p.bw)
            .border_color(p.edge)
            .children(self.children)
    }
}

// generated:end projectRow

// generated:begin projectTab by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// ProjectTab is a project tab chip of the title bar or of the row under the work area: its activity icon, its title and its close control,
/// in front on the color of its project: the whole chip is the element of its name with the role button, whose press picks it and whose
/// double press runs its rename. The icon of its activity stands before its title, and its close control, a button of its own
/// (ProjectTabClose), after it.
#[derive(IntoElement)]
pub struct ProjectTab {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    title: SharedString,
    on: bool,
    tint: Option<Rgba>,
    activity: Option<(SharedString, SharedString)>,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
    rename: Option<Press>,
    close: Option<ProjectTabClose>,
}

impl ProjectTab {
    /// new returns the chip key of the element name name with the title title.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            key: key.into(),
            title: title.into(),
            on: false,
            tint: None,
            activity: None,
            look,
            press: None,
            commands: crate::settings_controls::Gestures::default(),
            rename: None,
            close: None,
        }
    }

    /// on marks the chip in front.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// tint sets the color tint of the chip, and its default for None.
    pub fn tint(mut self, tint: Option<Rgba>) -> Self {
        self.tint = tint;
        self
    }

    /// activity shows the icon of the activity activity as the element name, and none for None.
    pub fn activity(
        mut self,
        name: impl Into<SharedString>,
        activity: Option<impl Into<SharedString>>,
    ) -> Self {
        let name = name.into();
        self.activity = activity.map(|activity| (name, activity.into()));
        self
    }

    /// on_press sets the handler that a press runs.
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
            crate::settings_controls::Control::new(self.name.clone(), self.title.clone());
        control.command = self.commands.press().cloned();
        control.disabled = self.press.is_none() && self.commands.press().is_none();
        vec![control]
    }

    /// on_rename sets the handler that a double press runs.
    pub fn on_rename(mut self, rename: Press) -> Self {
        self.rename = Some(rename);
        self
    }

    /// close sets the close control of the chip.
    pub fn close(mut self, close: ProjectTabClose) -> Self {
        self.close = Some(close);
        self
    }
}

impl RenderOnce for ProjectTab {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let look = self.look;
        let p = look.palette;
        let d = declarations();
        let id = ElementId::Name(format!("{}/{}", self.name, self.key).into());
        let (hover, on_hover) = crate::components::hovered(
            ElementId::Name(format!("{}/{}/hover", self.name, self.key).into()),
            window,
            cx,
        );
        let (color, fill) = match (self.on, hover) {
            (true, _) => (
                self.look.palette.fg,
                self.tint
                    .map_or(self.look.alpha(self.look.palette.rail, "alpha-3"), |tint| {
                        crate::components::mix(
                            tint,
                            declarations().share("project-tab-mix"),
                            crate::components::transparent(),
                        )
                    }),
            ),
            (false, true) => (
                self.look.palette.fg3,
                crate::components::mix(p.fg, d.number("alpha-2"), crate::components::transparent()),
            ),
            (false, false) => (self.look.palette.fg3, crate::components::transparent()),
        };
        let (high, pad) = (
            look.length("project-chip-h"),
            look.length("project-chip-pad"),
        );
        let size = look.text("text-control-at-base");
        let (icon, gap) = crate::components_activity::activity_mark(size);
        let key = self.key.clone();
        let close = self
            .close
            .map(|close| close.drawn(key, color, size, window, cx));
        let press = self.press.clone();
        let rename = self.rename.clone();
        let chip = crate::components::accessible(div().id(id), "button", self.title.clone())
            .flex()
            .items_center()
            .flex_none()
            .h(high)
            .pl(pad)
            .pr(pad)
            .rounded(d.length("bar-tab-radius") * look.frame)
            .bg(fill)
            .on_hover(on_hover)
            .on_click(move |event, window, cx| {
                if event.click_count() == 2 {
                    if let Some(rename) = rename.as_ref() {
                        rename(window, cx);
                    }
                } else if let Some(press) = press.as_ref() {
                    press(window, cx);
                }
            })
            .when_some(self.activity, |chip, (name, activity)| {
                chip.child(div().flex_none().mr(gap).child(
                    crate::components_activity::ActivityIcon::new(
                        &self.binder,
                        (name, self.key.clone()),
                        activity.clone(),
                        declarations().activity_name(&activity).to_string(),
                        size,
                        crate::components::Look {
                            palette: look.palette,
                            size: look.size,
                        },
                    ),
                ))
            })
            .child(
                div()
                    .min_w_0()
                    .max_w(look.length("bar-tab-max-w"))
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .text_size(look.text("bar-tab-at-base"))
                    .text_color(color)
                    .child(self.title.clone()),
            )
            .children(close);
        let bound = crate::components_binder::Bound::new(self.binder, self.name, chip)
            .role("button")
            .text(self.title)
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

// generated:end projectTab

// generated:begin projectTabClose by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// ProjectTabClose is the close control of a project tab: the element of its name with the role button and the text ✕, whose press runs its
/// handler and does not reach its chip, with the padding bar-tab-x-pad on each side and the opacity bar-tab-x-opacity until the pointer
/// stands on it.
pub struct ProjectTabClose {
    binder: Rc<Binder>,
    name: SharedString,
    press: Press,
    look: FrameLook,
}

impl ProjectTabClose {
    /// new returns the close control of the element name name whose press runs press.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        press: Press,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            press,
            look,
        }
    }

    /// drawn returns the control of the chip key, its mark in color at the text size size.
    pub fn drawn(
        self,
        key: SharedString,
        color: Rgba,
        size: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let look = self.look;
        let (hover, on_hover) = crate::components::hovered(
            ElementId::Name(format!("{}/{}/hover", self.name, key).into()),
            window,
            cx,
        );
        let press = self.press.clone();
        let mark = crate::components::accessible(
            div().id(ElementId::Name(format!("{}/{}", self.name, key).into())),
            "button",
            "✕",
        )
        .flex()
        .items_center()
        .flex_none()
        .h(look.line(size))
        .ml(look.length("bar-tab-gap"))
        .px(look.length("bar-tab-x-pad"))
        .text_size(size)
        .text_color(color)
        .when(!hover, |mark| {
            mark.opacity(declarations().number("bar-tab-x-opacity"))
        })
        .on_hover(on_hover)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            press(window, cx)
        })
        .child("✕");
        crate::components_binder::Bound::new(self.binder, self.name, mark)
            .role("button")
            .text("✕")
            .disabled(false)
            .on_press(self.press)
    }
}

// generated:end projectTabClose

// generated:begin projectColumnTab by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// ProjectColumnTab is a project tab of the column of the project tabs, as wide as the column with its title in the middle and its close
/// control over its top right corner, in front on the color of its project: the whole chip is the element of its name with the role button,
/// whose press picks it and whose double press runs its rename. The icon of its activity stands before its title, and its close control, a
/// button of its own (ProjectColumnTabClose), after it.
#[derive(IntoElement)]
pub struct ProjectColumnTab {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    title: SharedString,
    on: bool,
    tint: Option<Rgba>,
    activity: Option<(SharedString, SharedString)>,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
    rename: Option<Press>,
    close: Option<ProjectColumnTabClose>,
}

impl ProjectColumnTab {
    /// new returns the chip key of the element name name with the title title.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            key: key.into(),
            title: title.into(),
            on: false,
            tint: None,
            activity: None,
            look,
            press: None,
            commands: crate::settings_controls::Gestures::default(),
            rename: None,
            close: None,
        }
    }

    /// on marks the chip in front.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// tint sets the color tint of the chip, and its default for None.
    pub fn tint(mut self, tint: Option<Rgba>) -> Self {
        self.tint = tint;
        self
    }

    /// activity shows the icon of the activity activity as the element name, and none for None.
    pub fn activity(
        mut self,
        name: impl Into<SharedString>,
        activity: Option<impl Into<SharedString>>,
    ) -> Self {
        let name = name.into();
        self.activity = activity.map(|activity| (name, activity.into()));
        self
    }

    /// on_press sets the handler that a press runs.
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
            crate::settings_controls::Control::new(self.name.clone(), self.title.clone());
        control.command = self.commands.press().cloned();
        control.disabled = self.press.is_none() && self.commands.press().is_none();
        vec![control]
    }

    /// on_rename sets the handler that a double press runs.
    pub fn on_rename(mut self, rename: Press) -> Self {
        self.rename = Some(rename);
        self
    }

    /// close sets the close control of the chip.
    pub fn close(mut self, close: ProjectColumnTabClose) -> Self {
        self.close = Some(close);
        self
    }
}

impl RenderOnce for ProjectColumnTab {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let look = self.look;
        let p = look.palette;
        let d = declarations();
        let id = ElementId::Name(format!("{}/{}", self.name, self.key).into());
        let (hover, on_hover) = crate::components::hovered(
            ElementId::Name(format!("{}/{}/hover", self.name, self.key).into()),
            window,
            cx,
        );
        let (color, fill) = match (self.on, hover) {
            (true, _) => (
                self.look.palette.fg,
                self.tint
                    .map_or(self.look.alpha(self.look.palette.rail, "alpha-3"), |tint| {
                        crate::components::mix(
                            tint,
                            declarations().share("project-tab-mix"),
                            crate::components::transparent(),
                        )
                    }),
            ),
            (false, true) => (
                self.look.palette.fg3,
                crate::components::mix(p.fg, d.number("alpha-2"), crate::components::transparent()),
            ),
            (false, false) => (self.look.palette.fg3, crate::components::transparent()),
        };
        let (high, pad) = (look.length("project-tab-h"), look.length("project-tab-pad"));
        let size = look.text("text-control-at-base");
        let (icon, gap) = crate::components_activity::activity_mark(size);
        let key = self.key.clone();
        let group = SharedString::from(format!("{}/{}", self.name, self.key));
        let close = self.close.map(|close| {
            close.placed(
                key,
                color,
                size,
                look.length("project-tab-x-inset"),
                group.clone(),
                window,
                cx,
            )
        });
        let press = self.press.clone();
        let rename = self.rename.clone();
        let chip = crate::components::accessible(div().id(id), "button", self.title.clone())
            .group(group)
            .relative()
            .w_full()
            .justify_center()
            .flex()
            .items_center()
            .flex_none()
            .h(high)
            .pl(pad)
            .pr(pad)
            .rounded(d.length("bar-tab-radius") * look.frame)
            .bg(fill)
            .on_hover(on_hover)
            .on_click(move |event, window, cx| {
                if event.click_count() == 2 {
                    if let Some(rename) = rename.as_ref() {
                        rename(window, cx);
                    }
                } else if let Some(press) = press.as_ref() {
                    press(window, cx);
                }
            })
            .when_some(self.activity, |chip, (name, activity)| {
                chip.child(div().flex_none().mr(gap).child(
                    crate::components_activity::ActivityIcon::new(
                        &self.binder,
                        (name, self.key.clone()),
                        activity.clone(),
                        declarations().activity_name(&activity).to_string(),
                        size,
                        crate::components::Look {
                            palette: look.palette,
                            size: look.size,
                        },
                    ),
                ))
            })
            .child(
                div()
                    .min_w_0()
                    .max_w(look.length("bar-tab-max-w"))
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .text_size(look.text("bar-tab-at-base"))
                    .text_color(color)
                    .child(self.title.clone()),
            )
            .children(close);
        let bound = crate::components_binder::Bound::new(self.binder, self.name, chip)
            .role("button")
            .text(self.title)
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

// generated:end projectColumnTab

// generated:begin projectColumnTabClose by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// ProjectColumnTabClose is the close control of a project tab of the column, shown while the pointer or the keyboard focus is on its tab:
/// the element of its name with the role button and the text ✕, whose press runs its handler and does not reach its chip, with the padding
/// bar-tab-x-pad on each side and the opacity bar-tab-x-opacity until the pointer stands on it.
pub struct ProjectColumnTabClose {
    binder: Rc<Binder>,
    name: SharedString,
    press: Press,
    look: FrameLook,
}

impl ProjectColumnTabClose {
    /// new returns the close control of the element name name whose press runs press.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        press: Press,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            press,
            look,
        }
    }

    /// placed returns the control of the chip key over the top right corner of its chip at the inset inset, its mark in color at the
    /// text size size, at no opacity until the pointer is on the group group of the chip or the keyboard focus is on the control.
    #[allow(clippy::too_many_arguments)]
    pub fn placed(
        self,
        key: SharedString,
        color: Rgba,
        size: Pixels,
        inset: Pixels,
        group: SharedString,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let look = self.look;
        let id = ElementId::Name(format!("{}/{}", self.name, key).into());
        let focus = crate::components::part_focus_handle(id.clone(), true, window, cx);
        let press = self.press.clone();
        let mark = crate::components::accessible(div().id(id), "button", "✕")
            .track_focus(&focus)
            .absolute()
            .top(inset)
            .right(inset)
            .flex()
            .items_center()
            .px(look.length("bar-tab-x-pad"))
            .text_size(size)
            .text_color(color)
            .opacity(0.)
            .group_hover(group, |style| style.opacity(1.))
            .focus_visible(|style| style.opacity(1.))
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                press(window, cx)
            })
            .child("✕");
        crate::components_binder::Bound::new(self.binder, self.name, mark)
            .role("button")
            .text("✕")
            .disabled(false)
            .on_press(self.press)
    }

    /// drawn returns the control of the chip key, its mark in color at the text size size.
    pub fn drawn(
        self,
        key: SharedString,
        color: Rgba,
        size: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let look = self.look;
        let (hover, on_hover) = crate::components::hovered(
            ElementId::Name(format!("{}/{}/hover", self.name, key).into()),
            window,
            cx,
        );
        let press = self.press.clone();
        let mark = crate::components::accessible(
            div().id(ElementId::Name(format!("{}/{}", self.name, key).into())),
            "button",
            "✕",
        )
        .flex()
        .items_center()
        .flex_none()
        .h(look.line(size))
        .ml(look.length("bar-tab-gap"))
        .px(look.length("bar-tab-x-pad"))
        .text_size(size)
        .text_color(color)
        .when(!hover, |mark| {
            mark.opacity(declarations().number("bar-tab-x-opacity"))
        })
        .on_hover(on_hover)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            press(window, cx)
        })
        .child("✕");
        crate::components_binder::Bound::new(self.binder, self.name, mark)
            .role("button")
            .text("✕")
            .disabled(false)
            .on_press(self.press)
    }
}

// generated:end projectColumnTabClose

// generated:begin setupControl by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// SetupControl is the control of a setup row: the state badge of the part over its file, set-caption-gap apart: a row of no element name.
/// Its children are its items.
#[derive(IntoElement)]
pub struct SetupControl {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SetupControl {
    /// new returns the control of a setup row: the state badge of the part over its file, set-caption-gap apart.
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

impl ParentElement for SetupControl {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SetupControl {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .flex_grow(1.)
            .flex_basis(gpui_kit::px(0.))
            .min_w_0()
            .min_h_0()
            .gap(self.look.length("set-caption-gap"))
            .pt(self.look.step("u-4"))
            .pb(self.look.step("u-4"))
            .children(self.children)
    }
}

// generated:end setupControl

// generated:begin setupFile by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

/// SetupFile is the file of a setup part under its state, muted at the small text, which wraps anywhere, showing text in the color muted.
/// It is no element.
#[derive(IntoElement)]
pub struct SetupFile {
    text: SharedString,
    look: FrameLook,
}

impl SetupFile {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SetupFile {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .min_w_0()
            .text_size(self.look.text("text-small-at-base"))
            .letter_spacing(
                self.look.text("text-small-at-base") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-small-at-base")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.muted)
            .child(self.text)
    }
}

impl RenderOnce for SetupFile {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end setupFile
