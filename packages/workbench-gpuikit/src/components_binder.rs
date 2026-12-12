//! The elements of the binder ([gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions)): the root element of a window, which
//! starts the element tree and the surface slots of a frame and commits them, and the binder element, which records an element of a declared element name
//! in that tree. Each element of this file draws its children.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, Display, Element, ElementId, FocusHandle, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, ParentElement, Pixels, Refineable, SharedString,
    Style, StyleRefinement, Styled, Visibility, Window, div,
};

use crate::{
    binder::{Binder, Facts, Press, Value},
    declarations::declarations,
    surfaces::SurfaceSlots,
};

/// Prepainting is the proof that a report comes from the prepaint of an element of this module, which alone can make it: the frame
/// starts its reports when the root prepaints, so no render reports ([Binder::report]).
pub struct Prepainting(());

/// Root is the root element of a window: it fills the window with its children, starts the element tree and the surface slots of
/// the frame when its prepaint begins and commits them when its paint begins, where the frame decides its surface lines before GPUI
/// presents it (K3). GPUI prepaints the root, the deferred draws, the prompt and the tooltip before it paints the root
/// (`Window::draw_roots`), so every element of the frame has recorded itself by then.
pub struct Root {
    binder: Rc<Binder>,
    surfaces: Option<Rc<SurfaceSlots>>,
    /// layer is, for the root of the window of a top layer, the slots of the window whose top layer items the frame records and the
    /// call that draws the window again when they changed.
    layer: Option<(Rc<SurfaceSlots>, Rc<dyn Fn(&mut App)>)>,
    children: Vec<AnyElement>,
}

impl Root {
    /// new returns the root element of the window of binder.
    pub fn new(binder: Rc<Binder>) -> Self {
        Self {
            binder,
            surfaces: None,
            layer: None,
            children: Vec::new(),
        }
    }

    /// layer makes the root that of the window of the top layer of a window whose slots are surfaces: the frame begins the items of
    /// the top layer when its prepaint begins, and calls changed when its paint begins with other items than the last placement.
    pub fn layer(mut self, surfaces: Rc<SurfaceSlots>, changed: Rc<dyn Fn(&mut App)>) -> Self {
        self.layer = Some((surfaces, changed));
        self
    }

    /// surfaces makes surfaces the slots that the native view elements of the window record into, which the root begins and
    /// commits with the element tree.
    pub fn surfaces(mut self, surfaces: Rc<SurfaceSlots>) -> Self {
        self.surfaces = Some(surfaces);
        self
    }

    /// part adds part as the next child of the root: a page composes the root through it, because a page names no trait that adds
    /// a child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }
}

impl ParentElement for Root {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Element for Root {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        let mut content = div()
            .size_full()
            .children(std::mem::take(&mut self.children))
            .into_any_element();
        (content.request_layout(window, cx), content)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        content: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.binder.begin();
        if let Some(surfaces) = &self.surfaces {
            surfaces.begin();
        }
        if let Some((surfaces, _)) = &self.layer {
            surfaces.begin_top();
        }
        content.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        content: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.binder.commit();
        if let Some(surfaces) = &self.surfaces {
            surfaces.commit();
        }
        if let Some((surfaces, changed)) = &self.layer
            && surfaces.top_changed()
        {
            changed(cx);
        }
        content.paint(window, cx);
    }
}

/// Bound is the binder element: it wraps the element of a declared element name and, in the prepaint of each frame, records in the
/// tree of the frame the name, the bounds that GPUI gave the element in window points, the role that the component reports and the
/// press and value handlers that the component gave the element. It takes the layout of the element that it wraps. An element
/// that its component keeps out of the layout, such as a tab that its head hides, is recorded without bounds and draws nothing, so
/// neither the pointer nor the keyboard stops at it, and it records its parts out of the layout after itself, such as the close
/// control of a hidden tab. A component can report a value for the object that the element shows, which the binder keeps with the
/// tree of the frame. It records the facts of the element ([Facts]): the text, whether it is disabled and the params that the component
/// states, and the font and the corner radii that GPUI draws the element with, which it reads from the style of the element. A
/// component gives the focus handle of an element that takes the keyboard focus, whose focus the binder records ([keyboard
/// focus](../../../docs/spec/exposure.md#keyboard-focus)).
pub struct Bound {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    role: Option<&'static str>,
    command: Option<SharedString>,
    press: Option<Press>,
    value: Option<Value>,
    focus: Option<FocusHandle>,
    child: Option<AnyElement>,
    parts: Vec<Bound>,
    report: Option<(SharedString, serde_json::Value)>,
    measure: Option<SharedString>,
    facts: Facts,
    style: StyleRefinement,
}

impl Bound {
    /// new returns the binder element of child, whose element name is name. A name that the declaration does not hold stops the
    /// build with the name, as the binder of the mygo workbench refuses it.
    pub fn new(
        binder: Rc<Binder>,
        name: impl Into<SharedString>,
        mut child: impl IntoElement + Styled,
    ) -> Self {
        let style = child.style().clone();
        let name = declared(&binder, name.into());
        Self {
            binder,
            name,
            item: SharedString::default(),
            role: None,
            command: None,
            press: None,
            value: None,
            focus: None,
            child: Some(child.into_any_element()),
            parts: Vec::new(),
            report: None,
            measure: None,
            facts: Facts::default(),
            style,
        }
    }

    /// absent returns the binder element of an element of the name name that its component keeps out of the layout.
    pub fn absent(binder: Rc<Binder>, name: impl Into<SharedString>) -> Self {
        let name = declared(&binder, name.into());
        Self {
            binder,
            name,
            item: SharedString::default(),
            role: None,
            command: None,
            press: None,
            value: None,
            focus: None,
            child: None,
            parts: Vec::new(),
            report: None,
            measure: None,
            facts: Facts::default(),
            style: StyleRefinement::default(),
        }
    }

    /// item sets the item of the element, the key of the row of a keyed list that it draws, which the element records: the same row has
    /// the same item on every host whatever its index, as mygo keys the element Exposed{Name, Item} and the page sets data-key (F2117).
    pub fn item(mut self, item: impl Into<SharedString>) -> Self {
        self.item = item.into();
        self
    }

    /// role sets the ARIA role that the component of the element reports.
    pub fn role(mut self, role: &'static str) -> Self {
        self.role = Some(role);
        self
    }

    /// level sets the rank of a heading, one to six, which the element records with its role heading ([Facts]).
    pub fn level(mut self, level: u8) -> Self {
        self.facts.level = Some(level);
        self
    }

    /// checked sets the checked state of a radio, which the element records ([Facts]).
    pub fn checked(mut self, checked: bool) -> Self {
        self.facts.checked = Some(checked);
        self
    }

    /// expanded sets whether a button that opens a list holds it open, which the element records ([Facts]).
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.facts.expanded = Some(expanded);
        self
    }

    /// command sets the declared command that the element runs, which the element tree holds. A command that the declaration does
    /// not hold stops the build with the command.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        let command = command.into();
        if !declarations().is_command(&command) {
            // An undeclared command, as a spec of a plugin may name, leaves the element without a command.
            return crate::components::fell_back(
                format!("command {command} is not declared"),
                self,
            );
        }
        self.command = Some(command);
        self
    }

    /// held states the command that a part holds for its press ([Gestures::press](crate::settings_controls::Gestures::press)) and its
    /// params as the command and the params of the element, pressed or disabled, as the page writes data-command on the button; a press
    /// that runs a command that the binder keeps states its own in [Bound::on_press].
    pub fn held(self, command: Option<&crate::settings_controls::Command>) -> Self {
        match command {
            // A command of no params states no params, as a button without data-params.
            Some(command) if command.params.is_null() => self.command(command.name.clone()),
            Some(command) => self.command(command.name.clone()).params(command.params.clone()),
            None => self,
        }
    }

    /// on_press sets the handler that the component runs on a press of the element. A press that runs a command that the binder
    /// keeps ([Binder::command_press]) makes that command and its params the command and the params of the element.
    pub fn on_press(mut self, press: Press) -> Self {
        if let Some((command, params)) = self.binder.pressed_command(&press) {
            self.command = Some(command);
            self.facts.params = Some(params);
        }
        self.press = Some(press);
        self
    }

    /// on_value sets the handler that the component runs on an input of a value into the element.
    pub fn on_value(mut self, value: Value) -> Self {
        self.value = Some(value);
        self
    }

    /// focus sets the focus handle of the element: the element holds the keyboard focus of the window while the handle is focused.
    pub fn focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    /// part adds part, an element out of the layout, to this element out of the layout, which records it after itself. An element
    /// in the layout holds its parts as children, so a part of an element in the layout, or a part in the layout, stops the build.
    pub fn part(mut self, part: Bound) -> Self {
        if self.child.is_some() || part.child.is_some() {
            let text = format!(
                "{}: the part {} is recorded only out of the layout",
                self.name, part.name
            );
            return crate::components::fell_back(text, self);
        }
        self.parts.push(part);
        self
    }

    /// text states the text that the element shows ([Facts]).
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.facts.text = Some(text.into());
        self
    }

    /// disabled states whether the element is disabled and takes no action ([Facts]).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.facts.disabled = Some(disabled);
        self
    }

    /// params states the params with which the element runs its command ([Facts]).
    pub fn params(mut self, params: serde_json::Value) -> Self {
        self.facts.params = Some(params);
        self
    }

    /// report gives the value that the component reports for the object key that the element shows, which the binder keeps with
    /// the tree of the frame ([Binder::reported]).
    pub fn report(mut self, key: impl Into<SharedString>, value: serde_json::Value) -> Self {
        self.report = Some((key.into(), value));
        self
    }

    /// measure reports for the object key the rectangle that the element draws in, `{x, y, w, h}` in points of the window, which the
    /// binder keeps with the tree of the frame ([Binder::reported]); an element out of the layout reports none.
    pub fn measure(mut self, key: impl Into<SharedString>) -> Self {
        self.measure = Some(key.into());
        self
    }

    /// drawn sets the font and the corner radii of the facts to those that GPUI draws the element with in window: the font of its
    /// style over the font that it inherits, as the element itself computes it, and the corner radii of its style in points.
    fn drawn(&mut self, window: &Window) {
        let mut style = Style::default();
        style.refine(&self.style);
        let mut text = window.text_style();
        text.refine(&style.text);
        let rem = window.rem_size();
        let corners = style.corner_radii.to_pixels(rem);
        self.facts.font = Some((
            f32::from(text.font_size.to_pixels(rem)),
            text.font_weight.0.round() as u16,
        ));
        self.facts.radius = Some(
            [
                corners.top_left,
                corners.top_right,
                corners.bottom_right,
                corners.bottom_left,
            ]
            .map(f32::from),
        );
    }

    /// record adds the element with bounds and whether its focus handle is focused in window, and then its parts out of the layout,
    /// to the tree of the frame, and its report to the reports of the frame.
    fn record(&mut self, bounds: Option<Bounds<Pixels>>, window: &Window) {
        self.binder.record(
            self.name.clone(),
            self.item.clone(),
            bounds,
            self.role,
            self.command.clone(),
            self.press.clone(),
            self.value.clone(),
            self.focus
                .as_ref()
                .is_some_and(|focus| focus.is_focused(window)),
            self.facts.clone(),
        );
        if let Some(focus) = &self.focus {
            self.binder.record_focus(focus);
        }
        if let Some((key, value)) = self.report.take() {
            self.binder
                .report_at(&Prepainting(()), self.name.clone(), key, value, bounds);
        }
        if let (Some(key), Some(bounds)) = (self.measure.take(), bounds) {
            let value = serde_json::json!({
                "x": f32::from(bounds.origin.x),
                "y": f32::from(bounds.origin.y),
                "w": f32::from(bounds.size.width),
                "h": f32::from(bounds.size.height),
            });
            self.binder
                .report(&Prepainting(()), self.name.clone(), key, value);
        }
        for part in &mut self.parts {
            part.record(None, window);
        }
    }
}

impl Element for Bound {
    type RequestLayoutState = Option<AnyElement>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Option<AnyElement>) {
        match self.child.take() {
            Some(mut child) => (child.request_layout(window, cx), Some(child)),
            None => {
                let style = Style {
                    display: Display::None,
                    ..Style::default()
                };
                (window.request_layout(style, [], cx), None)
            }
        }
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if child.is_some() {
            self.drawn(window);
        }
        let bounds = child.as_ref().and_then(|_| {
            let mut style = Style::default();
            style.refine(&self.style);
            (style.visibility != Visibility::Hidden
                && bounds.size.width > Pixels::ZERO
                && bounds.size.height > Pixels::ZERO
                // An ancestor that clips to no area, such as a hidden reveal row, draws nothing of the element; an element only
                // scrolled out of a clip that has an area keeps its box, as the page lists it
                // ([window snapshot](../../../docs/spec/exposure.md#window-snapshot)).
                && !window.content_mask().bounds.is_empty())
                .then_some(bounds)
        });
        self.record(bounds, window);
        if let Some(child) = child {
            let dialog = self.role == Some("dialog");
            if dialog {
                self.binder.open_dialog();
            }
            child.prepaint(window, cx);
            if dialog {
                self.binder.close_dialog();
            }
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut Option<AnyElement>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(child) = child {
            child.paint(window, cx);
        }
    }
}

/// declared returns name when the declaration holds it as an element name, or a mounted spec surface of the window that binder records
/// declares it and it is no core name, as the binder of the mygo workbench takes it (Binder.Name), and queues its error otherwise.
fn declared(binder: &Binder, name: SharedString) -> SharedString {
    let spec = !name.starts_with("core.") && binder.spec_element(&name);
    if !spec && !declarations().is_element(&name) {
        // An undeclared name, as a spec of a plugin may give, keeps its name and queues its error.
        return crate::components::fell_back(format!("element name {name} is not declared"), name);
    }
    name
}

/// Measured is an element without an element name that reports the rectangle that its child draws in, `{x, y, w, h}` in points of
/// the window, under the report name name for the object key, which the binder keeps with the tree of the frame
/// ([Binder::reported]). It measures a place that the workbench reports and that no declared element draws, such as the set area of a
/// sidebar that shows no set.
pub struct Measured {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    child: Option<AnyElement>,
}

impl Measured {
    /// new returns the element that reports the rectangle of child under name for key.
    pub fn new(
        binder: Rc<Binder>,
        name: impl Into<SharedString>,
        key: impl Into<SharedString>,
        child: impl IntoElement,
    ) -> Self {
        Self {
            binder,
            name: name.into(),
            key: key.into(),
            child: Some(child.into_any_element()),
        }
    }
}

impl Element for Measured {
    type RequestLayoutState = Option<AnyElement>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Option<AnyElement>) {
        let mut child = self
            .child
            .take()
            // default: new always holds a child until the layout takes it, so an empty box stands only for a second layout.
            .unwrap_or_else(|| div().into_any_element());
        (child.request_layout(window, cx), Some(child))
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.binder.report(
            &Prepainting(()),
            self.name.clone(),
            self.key.clone(),
            serde_json::json!({
                "x": f32::from(bounds.origin.x),
                "y": f32::from(bounds.origin.y),
                "w": f32::from(bounds.size.width),
                "h": f32::from(bounds.size.height),
            }),
        );
        if let Some(child) = child {
            child.prepaint(window, cx);
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut Option<AnyElement>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(child) = child {
            child.paint(window, cx);
        }
    }
}

/// Reported is an element of no size that reports value under name for key in the frame that draws it. The binder starts the reports
/// of a frame when its root prepaints, after the render of the views, so a component reports in prepaint, as [Measured] does, and a
/// value that the render computes reaches the frame through this element.
pub struct Reported {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    value: Option<serde_json::Value>,
}

impl Reported {
    /// new returns the element that reports value under name for key.
    pub fn new(
        binder: Rc<Binder>,
        name: impl Into<SharedString>,
        key: impl Into<SharedString>,
        value: serde_json::Value,
    ) -> Self {
        Self {
            binder,
            name: name.into(),
            key: key.into(),
            value: Some(value),
        }
    }
}

impl Element for Reported {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (window.request_layout(Style::default(), [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
        // default: a second prepaint of the same element reports the value it reported first.
        let value = self.value.clone().unwrap_or(serde_json::Value::Null);
        self.binder
            .report(&Prepainting(()), self.name.clone(), self.key.clone(), value);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}

/// Above is the element of a layer that lies above a dialog surface, as the error toasts do, because the toast is the topmost layer
/// of the window ([toast overlay](../../../docs/spec/native-modals.md#toast-overlay)): each element that its child records is not
/// inert while a dialog surface covers the workbench. It takes the layout of its child.
pub struct Above {
    binder: Rc<Binder>,
    child: Option<AnyElement>,
}

impl Above {
    /// new returns the element that records the elements of child above a dialog surface.
    pub fn new(binder: Rc<Binder>, child: impl IntoElement) -> Self {
        Self {
            binder,
            child: Some(child.into_any_element()),
        }
    }
}

impl Element for Above {
    type RequestLayoutState = Option<AnyElement>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Option<AnyElement>) {
        let mut child = self
            .child
            .take()
            // default: new always holds a child until the layout takes it, so an empty box stands only for a second layout.
            .unwrap_or_else(|| div().into_any_element());
        (child.request_layout(window, cx), Some(child))
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(child) = child {
            self.binder.open_above();
            child.prepaint(window, cx);
            self.binder.close_above();
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut Option<AnyElement>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(child) = child {
            child.paint(window, cx);
        }
    }
}

/// Behind is the element of the page of a tab behind the shown screen, the settings tab behind the work screen or the project home:
/// it lays out the page at origin in the size size apart from the layout of the window, records its elements as the elements of that
/// tab, which the status of the tab lists as the page shows them in front, and draws nothing. It takes no room of its parent, and the
/// empty clip of its page gives its elements no box and no point of the window ([status](../../../docs/spec/settings.md#status)).
pub struct Behind {
    binder: Rc<Binder>,
    origin: gpui_kit::Point<Pixels>,
    size: gpui_kit::Size<Pixels>,
    child: Option<AnyElement>,
}

impl Behind {
    /// new returns the element that lays out child at origin in size as the page of a tab behind.
    pub fn new(
        binder: Rc<Binder>,
        origin: gpui_kit::Point<Pixels>,
        size: gpui_kit::Size<Pixels>,
        child: impl IntoElement,
    ) -> Self {
        Self {
            binder,
            origin,
            size,
            child: Some(child.into_any_element()),
        }
    }
}

impl Element for Behind {
    type RequestLayoutState = Option<AnyElement>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    // The element stands out of the flow of its parent at no size, so the screen in front keeps its layout.
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Option<AnyElement>) {
        let style = Style {
            position: gpui_kit::Position::Absolute,
            ..Style::default()
        };
        (window.request_layout(style, [], cx), self.child.take())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(child) = child else {
            return;
        };
        let space = gpui_kit::size(
            gpui_kit::AvailableSpace::Definite(self.size.width),
            gpui_kit::AvailableSpace::Definite(self.size.height),
        );
        let hidden = gpui_kit::ContentMask {
            bounds: Bounds::default(),
        };
        self.binder.open_behind();
        window.with_content_mask(Some(hidden), |window| {
            child.prepaint_as_root(self.origin, space, window, cx);
        });
        self.binder.close_behind();
    }

    // The page of a tab behind is laid out and recorded, never drawn: it shows nothing and registers no key stop.
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Option<AnyElement>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}
