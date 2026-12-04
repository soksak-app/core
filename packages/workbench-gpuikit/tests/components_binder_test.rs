//! The elements of the binder in a window of the GPUI test platform: the root element commits the element tree of a frame when
//! its paint begins ([gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions)).

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    AnyElement, App, Bounds, Context, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, ParentElement, Pixels, Render, Style, Styled, TestAppContext, Window,
    div, point, px, size,
};
use soksak_workbench_gpuikit::{binder::Binder, components_binder::Root};

/// Probe records an element of the name probe in its prepaint and keeps the names of the tree that the binder holds when its own
/// paint runs, after the root began its paint.
struct Probe {
    binder: Rc<Binder>,
    seen: Rc<RefCell<Vec<String>>>,
}

impl Element for Probe {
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
        let mut style = Style::default();
        style.size = size(px(30.).into(), px(40.).into());
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
        self.binder
            .record("probe".into(), Some(bounds), None, None, None);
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
        *self.seen.borrow_mut() = self
            .binder
            .tree()
            .iter()
            .map(|element| format!("{}#{}", element.name, element.index))
            .collect();
    }
}

/// Page draws a root whose content holds as many probes as probes, at the offset 10, 20 of the window.
struct Page {
    binder: Rc<Binder>,
    seen: Rc<RefCell<Vec<String>>>,
    probes: usize,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let probes: Vec<AnyElement> = (0..self.probes)
            .map(|_| {
                Probe {
                    binder: self.binder.clone(),
                    seen: self.seen.clone(),
                }
                .into_any_element()
            })
            .collect();
        Root::new(self.binder.clone()).child(
            div()
                .absolute()
                .left(px(10.))
                .top(px(20.))
                .flex_col()
                .children(probes),
        )
    }
}

#[test]
fn the_root_commits_the_tree_of_the_frame_when_its_paint_begins() {
    let binder = Rc::new(Binder::default());
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut app = TestAppContext::single();
    let (page, cx) = app.add_window_view(|_, _| Page {
        binder: binder.clone(),
        seen: seen.clone(),
        probes: 2,
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        *seen.borrow(),
        ["probe#0", "probe#1"],
        "the paint of a probe saw another tree"
    );
    let tree = binder.tree();
    assert_eq!(tree.len(), 2);
    assert_eq!(
        tree[0].bounds,
        Some(Bounds::new(point(px(10.), px(20.)), size(px(30.), px(40.))))
    );
    assert_eq!(
        tree[1].bounds,
        Some(Bounds::new(point(px(10.), px(60.)), size(px(30.), px(40.))))
    );

    // The next frame that GPUI draws replaces the tree of the last frame.
    cx.update(|window, cx| {
        page.update(cx, |page, _| page.probes = 1);
        window.draw(cx).clear(cx);
    });
    assert_eq!(
        binder
            .tree()
            .iter()
            .map(|element| element.index)
            .collect::<Vec<_>>(),
        [0]
    );
}

#[test]
fn a_frame_that_was_prepainted_and_not_painted_leaves_no_element_in_the_next_tree() {
    let binder = Rc::new(Binder::default());
    let seen = Rc::new(RefCell::new(Vec::new()));
    binder.record("probe".into(), None, None, None, None);
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Page {
        binder: binder.clone(),
        seen: seen.clone(),
        probes: 1,
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(*seen.borrow(), ["probe#0"]);
}
