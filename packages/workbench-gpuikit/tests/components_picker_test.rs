//! The picker components in a window of the GPUI test platform: the layer stands below its anchor at the declared gap, its items record
//! their element names with the role button and run their press, and a press outside the layer runs its close
//! ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    Bounds, Context, IntoElement, Modifiers, MouseButton, ParentElement, Render, TestAppContext,
    Window, div, point, px, size,
};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    components::{Look, Palette},
    components_binder::Root,
    components_picker::{
        PickerItem, PickerPlace, picker_group, picker_head, picker_item, picker_layer, picker_list,
        picker_size,
    },
    declarations::declarations,
};

fn look() -> Look {
    Look {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
    }
}

fn anchor() -> Bounds<gpui_kit::Pixels> {
    Bounds::new(point(px(40.), px(30.)), size(px(80.), px(20.)))
}

struct Picker {
    binder: Rc<Binder>,
    log: Rc<RefCell<Vec<String>>>,
}

impl Render for Picker {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let binder = &self.binder;
        let item = |key: &str, depth| PickerItem {
            expose: "core.picker.item".into(),
            key: key.to_string().into(),
            name: format!("Item {key}").into(),
            icon: None,
            mark: "".into(),
            depth,
            grouped: false,
            active: key == "b",
            focused: false,
            keyboard: false,
        };
        let pick = |key: &'static str| {
            let log = self.log.clone();
            Rc::new(move |_: &mut Window, _: &mut gpui_kit::App| {
                log.borrow_mut().push(format!("pick {key}"))
            })
        };
        let log = self.log.clone();
        let look = look();
        let radius = px(10.);
        Root::new(binder.clone()).child(picker_layer(
            &look,
            radius,
            PickerPlace::Below {
                anchor: anchor(),
                start: true,
            },
            picker_size(false, px(600.)),
            Rc::new(move |_, _| log.borrow_mut().push("close".to_string())),
            Vec::new(),
            div()
                .child(picker_head(&look, "Move the tab to"))
                .child(picker_list(
                    div()
                        .child(picker_group(binder, &look, 0, "map", "Group"))
                        .child(picker_item(binder, &look, radius, item("a", 1), pick("a")))
                        .child(picker_item(binder, &look, radius, item("b", 1), pick("b"))),
                )),
        ))
    }
}

fn named<'a>(tree: &'a [Element], name: &str) -> Vec<&'a Element> {
    tree.iter().filter(|element| element.name == name).collect()
}

#[test]
fn the_layer_stands_below_its_anchor_and_its_items_record_and_run_their_press() {
    let binder = Rc::new(Binder::default());
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Picker {
        binder: binder.clone(),
        log: log.clone(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let tree = binder.tree();
    assert_eq!(named(&tree, "core.picker.group-icon").len(), 1);
    assert_eq!(named(&tree, "core.picker.group-name").len(), 1);
    assert_eq!(named(&tree, "core.picker.item-icon").len(), 2);
    assert_eq!(named(&tree, "core.picker.item-name").len(), 2);
    let items = named(&tree, "core.picker.item");
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|item| item.role == Some("button")));
    assert_eq!(
        (items[0].facts.text.as_deref(), items[0].facts.disabled),
        (Some("Item a"), Some(false))
    );
    assert_eq!(
        named(&tree, "core.picker.item-name")[0]
            .facts
            .text
            .as_deref(),
        Some("Item a")
    );
    assert_eq!(
        named(&tree, "core.picker.group-name")[0]
            .facts
            .text
            .as_deref(),
        Some("Group")
    );

    // The panel starts at the start edge of the anchor, one anchor gap below it, and its first item stands inside the panel.
    let group = named(&tree, "core.picker.group-icon")[0]
        .bounds
        .expect("the group icon has no bounds");
    let border: f32 = look().palette.bw.into();
    let (outer, pad): (f32, f32) = (
        declarations().length("picker-outer-pad").into(),
        declarations().length("picker-pad").into(),
    );
    let gap: f32 = declarations().length("picker-anchor-gap").into();
    assert_eq!(group.origin.x, px(40. + border + outer + pad));
    assert!(
        group.origin.y > px(50. + gap + border + outer),
        "the group stands at {:?}, above the panel",
        group.origin.y
    );

    let press = items[1].press.clone().expect("the item has no press");
    cx.update(|window, cx| press(window, cx));
    assert_eq!(*log.borrow(), ["pick b"]);

    // A press outside the panel runs the close of the layer.
    cx.simulate_mouse_down(
        point(px(600.), px(500.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert_eq!(*log.borrow(), ["pick b", "close"]);
}
