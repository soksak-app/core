//! The settings components in a window of the GPUI test platform: each draws its part with the measures of the declaration of the
//! workbench ([controls](../../../docs/spec/settings.md#controls)).

use std::{cell::RefCell, path::PathBuf, rc::Rc};

use gpui_kit::{
    AnyElement, App, Bounds, Context, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, ParentElement, Pixels, Point, Render, Style, Styled, TestAppContext,
    Window, base::test_support, div, px, size,
};
use serde_json::Value;
use soksak_workbench_gpuikit::{
    binder::{Binder, Element as Recorded, Facts},
    components::{Palette, read_font_families},
    components_binder::Root,
    components_settings::{
        BackLink, KeyPair, Line, MenuGroup, MenuItem, PageHead, PaneScroll, PreviewCard,
        PreviewLook, PreviewTone, SettingsPane, SettingsPluginNeed, SettingsPluginNeedName,
        SettingsPluginNeeds, foot, key_line, look_preview, main_column, menu, page_head,
        pane as settings_pane, section, settings_row, settings_tab, toast, wide_row,
    },
    declarations::declarations,
    settings_controls::Command,
};

/// The width and the height of the window of the sheet condition (docs/spec/cases/form-components-sheet.json).
const SHEET_WINDOW: (f32, f32) = (1200., 800.);

/// read is the JSON of the repository file path.
fn read(path: &str) -> Value {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    let text = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{path}: {error}"));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// pane is the settings pane of the theme midnight in the dark scheme at the base text size.
fn pane() -> SettingsPane {
    SettingsPane::declared("midnight", "dark", declarations().number("text-base"))
        .expect("the declaration holds the pane")
}

/// metric is the chrome metric name of the declaration in points.
fn metric(name: &str) -> f32 {
    declarations().length(name).into()
}

/// Control is the fixture of a control: an element of the name name and of the size of a control, which records its bounds in the
/// tree of the frame. It stands for a control of `components_controls`, whose look this test does not read.
struct Control {
    binder: Rc<Binder>,
    name: String,
    width: f32,
    height: f32,
}

impl Element for Control {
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
        let style = Style {
            size: size(px(self.width).into(), px(self.height).into()),
            flex_shrink: 0.,
            ..Style::default()
        };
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
        self.binder.record(
            self.name.clone().into(),
            "".into(),
            Some(bounds),
            None,
            None,
            None,
            None,
            false,
            Facts::default(),
        );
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

/// Draw is what a page draws into the root of its window.
type Draw = Box<dyn Fn(&Rc<Binder>) -> AnyElement>;

/// Page draws the root of the window and in it what draw returns.
struct Page {
    binder: Rc<Binder>,
    draw: Draw,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Root::new(self.binder.clone()).child((self.draw)(&self.binder))
    }
}

/// drawn draws draw in a window of width by height and returns the window, the element tree and the texts of the frame.
fn drawn(
    width: f32,
    height: f32,
    draw: impl Fn(&Rc<Binder>) -> AnyElement + 'static,
) -> (Vec<Recorded>, Vec<test_support::TextSnapshot>) {
    drawn_and_pressed(width, height, draw, &[])
}

/// drawn_and_pressed draws as drawn does, then runs the press handler of the first element of each name of presses in a step of the
/// window, as an element action runs it.
fn drawn_and_pressed(
    width: f32,
    height: f32,
    draw: impl Fn(&Rc<Binder>) -> AnyElement + 'static,
    presses: &[&str],
) -> (Vec<Recorded>, Vec<test_support::TextSnapshot>) {
    let binder = Rc::new(Binder::default());
    let mut app = TestAppContext::single();
    app.update(|cx| read_font_families(cx));
    let (_, cx) = app.add_window_view(|_, _| Page {
        binder: binder.clone(),
        draw: Box::new(draw),
    });
    cx.simulate_resize(size(px(width), px(height)));
    let texts = cx.update(|window, cx| {
        test_support::begin_frame(window);
        window.draw(cx).clear(cx);
        test_support::texts(window)
    });
    let tree = binder.tree();
    for name in presses {
        let press = element(&tree, name)
            .press
            .clone()
            .unwrap_or_else(|| panic!("the element {name} has no press"));
        cx.update(|window, cx| press(window, cx));
    }
    (tree, texts)
}

/// element is the element of the name name in the tree.
fn element<'a>(tree: &'a [Recorded], name: &str) -> &'a Recorded {
    tree.iter()
        .find(|element| element.name == name)
        .unwrap_or_else(|| panic!("no element {name}"))
}

/// bounds is the bounds of the element of the name name in the tree.
fn bounds(tree: &[Recorded], name: &str) -> Bounds<Pixels> {
    element(tree, name)
        .bounds
        .unwrap_or_else(|| panic!("the element {name} has no bounds"))
}

/// text is the snapshot of the text text.
fn text<'a>(texts: &'a [test_support::TextSnapshot], text: &str) -> &'a test_support::TextSnapshot {
    texts
        .iter()
        .find(|snapshot| snapshot.text() == text)
        .unwrap_or_else(|| panic!("no text {text:?}"))
}

/// The page of the component sheet fixture draws each item of its section as a row of the declared order, which is the order of the
/// design sheet: the label of each row stands below the label of the row before it, and the control of a wide component (Theme, Order,
/// Status, Chip) stands under its label while every other control stands beside it, in the control column at the end of the row
/// (docs/spec/settings.md#rows).
#[test]
// contract: form-components-sheet.every-case
fn the_rows_of_the_component_sheet_stand_in_the_order_of_the_sheet_with_a_wide_control_under_its_label()
 {
    let manifest = read("docs/spec/cases/component-sheet/plugin.json");
    let sheet = read("docs/spec/cases/form-components-sheet.json");
    let declared = &manifest["settings"][0]["sections"][0];
    let items: Vec<(String, String)> = declared["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|item| {
            (
                item["component"].as_str().expect("component").into(),
                item["label"].as_str().expect("label").into(),
            )
        })
        .collect();
    let components: Vec<&str> = sheet["components"]
        .as_array()
        .expect("components")
        .iter()
        .map(|c| c["name"].as_str().expect("name"))
        .collect();
    assert_eq!(
        items
            .iter()
            .map(|(component, _)| component.as_str())
            .collect::<Vec<_>>(),
        components
    );
    let wide = ["Theme", "Order", "Status", "Chip"];
    let pane = pane();
    let title = declared["label"].as_str().expect("label").to_string();
    let description = declared["description"]
        .as_str()
        .expect("description")
        .to_string();
    let rows = items.clone();
    let (tree, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let rows = rows.iter().map(|(component, label)| {
            let control = Control {
                binder: binder.clone(),
                name: component.clone(),
                width: 40.,
                height: 20.,
            };
            let row = if wide.contains(&component.as_str()) {
                wide_row(&pane, label, "", control, None::<AnyElement>).into_any_element()
            } else {
                settings_row(&pane, label, "", control, None::<AnyElement>).into_any_element()
            };
            (false, Line::row(row))
        });
        div()
            .w_full()
            .child(section(
                binder,
                &pane,
                "probe",
                &title,
                &description,
                rows,
                Vec::<AnyElement>::new(),
            ))
            .into_any_element()
    });
    let mut previous = f32::MIN;
    for (component, label) in &items {
        let label = text(&texts, label).bounds();
        assert!(
            f32::from(label.origin.y) > previous,
            "the label of the {component} row stands at {label:?}, not below the row before it"
        );
        previous = f32::from(label.origin.y);
        let control = bounds(&tree, component);
        let under = control.origin.y >= label.origin.y + label.size.height;
        assert_eq!(
            under,
            wide.contains(&component.as_str()),
            "the {component} control at {control:?} and its label at {label:?}"
        );
        if !under {
            let window = px(SHEET_WINDOW.0);
            assert!(
                control.origin.x + control.size.width <= window,
                "the {component} control ends outside the window"
            );
            assert!(
                control.origin.x > label.origin.x,
                "the {component} control stands before its label"
            );
        }
    }
}

/// A row of a section is at least set-row-h high with its padding, and the rows stand one edge line apart, so the small controls of two
/// rows without a label stand set-row-h and the line width apart; the control ends at the end of the control column, inside the padding
/// of the row (docs/spec/settings.md#rows).
#[test]
fn a_row_is_the_row_height_high_and_its_control_ends_the_control_column() {
    let pane = pane();
    let (tree, _) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let rows = ["first", "second"].map(|name| {
            settings_row(
                &pane,
                "",
                "",
                Control {
                    binder: binder.clone(),
                    name: name.into(),
                    width: 40.,
                    height: 10.,
                },
                None::<AnyElement>,
            )
        });
        div()
            .w(px(600.))
            .child(section(
                binder,
                &pane,
                "plain",
                "",
                "",
                rows.map(|row| (false, Line::row(row))),
                Vec::<AnyElement>::new(),
            ))
            .into_any_element()
    });
    let (first, second) = (bounds(&tree, "first"), bounds(&tree, "second"));
    let border: f32 = Palette::declared("midnight", "dark")
        .expect("the theme midnight")
        .bw
        .into();
    assert_eq!(
        second.origin.y - first.origin.y,
        px(metric("set-row-h") + border)
    );
    // The section box has the line width at each side and the row its padding, so the control ends there.
    assert_eq!(
        first.origin.x + first.size.width,
        px(600. - border - metric("set-row-pad-x"))
    );
    // The control stands in the middle of the row.
    assert_eq!(
        first.origin.y,
        px(border + (metric("set-row-h") - 10.) / 2.)
    );
}

/// The row of an item that depends on a switch is the sub row of the design (.c-row.sub): it starts set-row-sub-pad inside the box,
/// where another row starts set-row-pad-x inside it (docs/spec/settings.md#dependency-and-validation-rules).
#[test]
fn a_sub_row_starts_at_the_sub_row_padding() {
    let pane = pane();
    let (tree, _) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let rows = [("parent", false), ("child", true)].map(|(name, sub)| {
            let control = Control {
                binder: binder.clone(),
                name: name.into(),
                width: 40.,
                height: 10.,
            };
            (sub, Line::own(control))
        });
        div()
            .w(px(600.))
            .child(section(
                binder,
                &pane,
                "untitled",
                "",
                "",
                rows,
                Vec::<AnyElement>::new(),
            ))
            .into_any_element()
    });
    let border: f32 = Palette::declared("midnight", "dark")
        .expect("the theme midnight")
        .bw
        .into();
    assert_eq!(
        bounds(&tree, "parent").origin.x,
        px(border + metric("set-row-pad-x"))
    );
    assert_eq!(
        bounds(&tree, "child").origin.x,
        px(border + metric("set-row-sub-pad"))
    );
}

/// A color scheme that is neither dark nor light fails the pane with its name.
#[test]
fn a_color_scheme_that_is_not_declared_fails_the_pane_with_its_name() {
    assert_eq!(
        SettingsPane::declared("midnight", "dusk", 13.),
        Err("the color scheme \"dusk\" is neither dark nor light".to_string())
    );
}

#[test]
fn the_menu_draws_its_groups_and_items_and_an_item_press_runs_its_handler() {
    let pane = pane();
    let drawn_pane = pane.clone();
    let pressed = Rc::new(RefCell::new(Vec::new()));
    let log = pressed.clone();
    let (tree, texts) = drawn_and_pressed(
        SHEET_WINDOW.0,
        SHEET_WINDOW.1,
        move |binder| {
            let item = |name: &str, id: &str, label: &str| {
                MenuItem::new(
                    name.to_string(),
                    id.to_string(),
                    label.to_string(),
                    "settings-look",
                    Command::new(name.to_string(), serde_json::json!({"id": id})),
                )
            };
            let press = |command: &Command| -> Press {
                let log = log.clone();
                let id = command.params["id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                Rc::new(move |_, _| log.borrow_mut().push(id.clone()))
            };
            let groups = vec![
                MenuGroup {
                    label: "설정".into(),
                    items: vec![
                        item("core.settings-tab.nav", "look", "모양").selected(true),
                        item("core.settings-tab.nav", "installed", "설치됨").count("3"),
                    ],
                },
                MenuGroup {
                    label: "플러그인".into(),
                    items: vec![item("core.settings-tab.plugin-item", "probe", "프로브").dot()],
                },
            ];
            let search = Control {
                binder: binder.clone(),
                name: "search".into(),
                width: 120.,
                height: 28.,
            };
            div()
                .size_full()
                .flex()
                .child(menu(binder, &drawn_pane, look(), &press, search, groups))
                .into_any_element()
        },
        &["core.settings-tab.plugin-item", "core.settings-tab.nav"],
    );
    assert_eq!(*pressed.borrow(), ["probe", "look"]);
    let items: Vec<&Recorded> = tree
        .iter()
        .filter(|element| {
            element.name == "core.settings-tab.nav"
                || element.name == "core.settings-tab.plugin-item"
        })
        .collect();
    assert_eq!(items.len(), 3);
    assert_eq!(
        items
            .iter()
            .map(|item| (item.facts.text.as_deref(), item.facts.disabled))
            .collect::<Vec<_>>(),
        [
            (Some("모양"), Some(false)),
            (Some("설치됨"), Some(false)),
            (Some("프로브"), Some(false))
        ]
    );
    let search = bounds(&tree, "search");
    assert_eq!(
        (search.origin.x, search.origin.y),
        (px(metric("set-menu-pad-x")), px(metric("set-menu-pad-y")))
    );
    for item in &items {
        let place = item.bounds.expect("an item in the layout");
        assert_eq!(item.role, Some("button"));
        assert_eq!(place.size.height, px(metric("set-menu-item-h")));
        assert_eq!(place.origin.x, px(metric("set-menu-pad-x")));
        // The rule line at the end of the menu takes the line width inside its width, so an item spans the rest without the padding.
        assert_eq!(
            place.size.width,
            pane.menu_w - pane.border - px(2. * metric("set-menu-pad-x"))
        );
    }
    let dot = element(&tree, "core.settings-tab.dot");
    let place = dot.bounds.expect("the dot in the layout");
    assert_eq!(
        (dot.role, place.size.width, place.size.height),
        (Some("img"), px(metric("u-3")), px(metric("u-3")))
    );
    let plugin = items[2].bounds.expect("an item in the layout");
    assert_eq!(
        place.origin.x + place.size.width,
        plugin.origin.x + plugin.size.width - px(metric("u-4"))
    );
    let order: Vec<f32> = ["설정", "모양", "설치됨", "플러그인", "프로브"]
        .iter()
        .map(|label| f32::from(text(&texts, label).bounds().origin.y))
        .collect();
    assert!(
        order.windows(2).all(|pair| pair[0] < pair[1]),
        "the menu texts stand at {order:?}"
    );
    assert!(text(&texts, "3").bounds().origin.x > text(&texts, "설치됨").bounds().origin.x);
}

/// The head of a plugin page draws its back link, the button core.settings-tab.back whose press runs its handler, the name of the
/// plugin under it and each description line as the element core.settings-tab.plugins.about; its side holds the scope control and the
/// folder caption core.settings-tab.folder, beside the title block with its top at the top of the head content. The head is padded by
/// u-8 above and set-pad-x at its start (docs/spec/settings.md#page-head).
#[test]
fn the_head_of_a_plugin_page_draws_its_back_link_name_lines_and_side() {
    let pane = pane();
    let drawn_pane = pane.clone();
    let pressed = Rc::new(RefCell::new(0));
    let log = pressed.clone();
    let (tree, _) = drawn_and_pressed(
        SHEET_WINDOW.0,
        SHEET_WINDOW.1,
        move |binder| {
            let log = log.clone();
            let back = BackLink {
                label: "목록".into(),
                press: Rc::new(move |_, _| *log.borrow_mut() += 1),
            };
            let scope = Control {
                binder: binder.clone(),
                name: "scope".into(),
                width: 160.,
                height: 28.,
            };
            let head = PageHead::plugin(back, "프로브", "첫 줄\n\n  둘째 줄 \n")
                .scope(scope)
                .folder("~/project");
            div()
                .w(px(900.))
                .child(page_head(binder, &drawn_pane, head))
                .into_any_element()
        },
        &["core.settings-tab.back"],
    );
    assert_eq!(*pressed.borrow(), 1);
    let back = bounds(&tree, "core.settings-tab.back");
    assert_eq!(
        element(&tree, "core.settings-tab.back").role,
        Some("button")
    );
    let facts = &element(&tree, "core.settings-tab.back").facts;
    assert_eq!(
        (facts.text.as_deref(), facts.disabled),
        (Some("목록"), Some(false))
    );
    assert_eq!(
        element(&tree, "core.settings-tab.folder")
            .facts
            .text
            .as_deref(),
        Some("~/project")
    );
    assert_eq!(
        (back.origin.x, back.origin.y),
        (px(metric("set-pad-x")), px(metric("u-8")))
    );
    // The name of the plugin is the title, the heading core.settings-tab.title of settingsPageTitle (F1987-7.23).
    let title = element(&tree, "core.settings-tab.title");
    assert_eq!(
        (title.role, title.facts.level, title.facts.text.as_deref()),
        (Some("heading"), Some(2), Some("프로브"))
    );
    let name = bounds(&tree, "core.settings-tab.title");
    assert!(name.origin.y >= back.origin.y + back.size.height + px(metric("set-back-space")));
    let about: Vec<&Recorded> = tree
        .iter()
        .filter(|element| element.name == "core.settings-tab.plugins.about")
        .collect();
    // The description is one paragraph whose line breaks stay inside it, settingsPageDescription of the spec (F1987-7.27); the
    // gap under the title is its top padding.
    assert_eq!(about.len(), 1);
    // The element text is the text content of the snapshot rule (exposure.md, item text): each run of white space is one space.
    // The drawn paragraph keeps the line break.
    assert_eq!(
        (about[0].role, about[0].facts.text.as_deref()),
        (Some("paragraph"), Some("첫 줄 둘째 줄"))
    );
    let first = about[0].bounds.expect("the description in the layout");
    assert_eq!(first.origin.y, name.origin.y + name.size.height);
    let scope = bounds(&tree, "scope");
    let folder = bounds(&tree, "core.settings-tab.folder");
    assert_eq!(
        scope.origin.y, back.origin.y,
        "the side starts at the top of the head content"
    );
    assert!(
        scope.origin.x > name.origin.x + name.size.width,
        "the side stands beside the title block"
    );
    assert_eq!(folder.origin.y, scope.origin.y + scope.size.height);
}

/// The title of a section is the heading of level 3 core.settings-tab.section-title of controlsSectionTitle, and its description stands
/// under it (docs/spec/settings.md#controls, F1987-7.30).
#[test]
fn the_title_of_a_section_is_the_heading_core_settings_tab_section_title() {
    let pane = pane();
    let (tree, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        div()
            .w(px(600.))
            .child(section(
                binder,
                &pane,
                "theme",
                "테마",
                "보이는 값.",
                [(false, Line::own(div().h(px(20.))))],
                Vec::<AnyElement>::new(),
            ))
            .into_any_element()
    });
    let heading = element(&tree, "core.settings-tab.section-title");
    assert_eq!(
        (
            heading.role,
            heading.facts.level,
            heading.facts.text.as_deref()
        ),
        (Some("heading"), Some(3), Some("테마"))
    );
    let title = bounds(&tree, "core.settings-tab.section-title");
    let description = text(&texts, "보이는 값.").bounds();
    assert_eq!(description.origin.y, title.origin.y + title.size.height);
}

/// The head of a core page draws its title and its description, and a narrow head puts its side below the title block
/// (docs/spec/settings.md#page-head).
#[test]
fn the_head_of_a_core_page_draws_its_title_and_wraps_its_side_below_a_narrow_title() {
    let pane = pane();
    let (tree, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let badge = Control {
            binder: binder.clone(),
            name: "badge".into(),
            width: 300.,
            height: 20.,
        };
        let head = PageHead::page("모양", "테마와 글자 크기").badge(badge);
        div()
            .w(px(320.))
            .child(page_head(binder, &pane, head))
            .into_any_element()
    });
    let heading = element(&tree, "core.settings-tab.title");
    assert_eq!(
        (
            heading.role,
            heading.facts.level,
            heading.facts.text.as_deref()
        ),
        (Some("heading"), Some(2), Some("모양"))
    );
    let title = bounds(&tree, "core.settings-tab.title");
    // The gap under the title is the top padding of the description (F1987-7.27).
    let description = text(&texts, "테마와 글자 크기").bounds();
    assert_eq!(description.origin.y, title.origin.y + title.size.height);
    let badge = bounds(&tree, "badge");
    assert_eq!(
        badge.origin.y,
        description.origin.y + description.size.height + px(metric("u-8"))
    );
    assert!(
        tree.iter()
            .all(|element| element.name != "core.settings-tab.plugins.about")
    );
}

/// The tab draws the menu and the main column: the head takes the height of its content, the foot set-foot-h at the bottom of the tab,
/// and the pane core.settings-tab.pane the room between them; the undo toast core.settings-tab.toast with the role status is set-toast-h
/// high at the end of the foot and holds its undo button (docs/spec/settings.md#frame-components).
#[test]
fn the_main_column_gives_the_pane_the_room_between_the_head_and_the_foot() {
    let pane = pane();
    let drawn_pane = pane.clone();
    let scroll = Rc::new(PaneScroll::default());
    let (tree, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let pane = &drawn_pane;
        let head = Control {
            binder: binder.clone(),
            name: "head".into(),
            width: 300.,
            height: 60.,
        };
        let page = Control {
            binder: binder.clone(),
            name: "page".into(),
            width: 300.,
            height: 100.,
        };
        let undo = Control {
            binder: binder.clone(),
            name: "undo".into(),
            width: 60.,
            height: 24.,
        };
        let search = Control {
            binder: binder.clone(),
            name: "search".into(),
            width: 100.,
            height: 28.,
        };
        let column = main_column(
            pane,
            head,
            settings_pane(binder, pane, &scroll, "look", [page]),
            foot(
                pane,
                "saved at once",
                Some(toast(binder, pane, "theme changed", undo)),
            ),
        );
        settings_tab(
            pane,
            menu(
                binder,
                pane,
                look(),
                &|_| Rc::new(|_: &mut Window, _: &mut App| {}) as Press,
                search,
                Vec::new(),
            ),
            column,
        )
        .into_any_element()
    });
    let (head, pane_box, page) = (
        bounds(&tree, "head"),
        bounds(&tree, "core.settings-tab.pane"),
        bounds(&tree, "page"),
    );
    let foot_h = px(metric("set-foot-h"));
    assert_eq!(head.origin.x, px(metric("set-menu-w")));
    assert_eq!(pane_box.origin.y, head.origin.y + head.size.height);
    assert_eq!(
        pane_box.origin.y + pane_box.size.height,
        px(SHEET_WINDOW.1) - foot_h
    );
    assert_eq!(
        (page.origin.x, page.origin.y),
        (
            pane_box.origin.x + px(metric("set-pad-x")),
            pane_box.origin.y + px(metric("u-8"))
        )
    );
    let toast = element(&tree, "core.settings-tab.toast");
    let place = toast.bounds.expect("the toast in the layout");
    assert_eq!(
        (toast.role, place.size.height),
        (Some("status"), px(metric("set-toast-h")))
    );
    assert_eq!(
        place.origin.x + place.size.width,
        px(SHEET_WINDOW.0 - metric("u-8"))
    );
    let undo = bounds(&tree, "undo");
    assert!(
        undo.origin.x + undo.size.width <= place.origin.x + place.size.width
            && undo.origin.x > place.origin.x
    );
    let saving = text(&texts, "saved at once").bounds();
    assert!(saving.origin.y > px(SHEET_WINDOW.1) - foot_h && saving.origin.x < place.origin.x);
}

/// The pane keeps its scroll while its page keeps its scroll key and returns to its top when the key changes
/// (docs/spec/settings.md#frame-components).
#[test]
fn the_pane_returns_to_its_top_when_its_scroll_key_changes() {
    let pane = pane();
    let scroll = PaneScroll::default();
    let down = Point {
        x: px(0.),
        y: px(-120.),
    };
    // A page of the key look, scrolled down, keeps its offset when it draws again.
    let _ = settings_pane(&Rc::new(Binder::default()), &pane, &scroll, "look", [div()]);
    scroll.handle().set_offset(down);
    let _ = settings_pane(&Rc::new(Binder::default()), &pane, &scroll, "look", [div()]);
    assert_eq!(scroll.handle().offset(), down);
    let _ = settings_pane(
        &Rc::new(Binder::default()),
        &pane,
        &scroll,
        "workspace",
        [div()],
    );
    assert_eq!(scroll.handle().offset(), Point::default());
}

/// The key line wraps: each key and its label stay together, and a pair that does not fit beside the one before it starts a new line
/// set-keys-gap-y below it (docs/spec/settings.md#order-rows).
#[test]
fn the_key_line_wraps_its_pairs() {
    let pane = pane();
    let (_, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |_| {
        let keys = vec![
            KeyPair {
                key: "Ctrl+1".into(),
                label: "left sidebar".into(),
            },
            KeyPair {
                key: "Ctrl+2".into(),
                label: "right sidebar".into(),
            },
        ];
        div()
            .w(px(150.))
            .child(key_line(&pane, keys, Vec::new()))
            .into_any_element()
    });
    let (first, label) = (
        text(&texts, "Ctrl+1").bounds(),
        text(&texts, " left sidebar").bounds(),
    );
    let second = text(&texts, "Ctrl+2").bounds();
    assert_eq!(label.origin.x, first.origin.x + first.size.width);
    assert_eq!(second.origin.x, first.origin.x);
    assert!(second.origin.y >= first.origin.y + first.size.height + px(metric("set-keys-gap-y")));
}

/// The head of a sample card takes the mono font of the font setting, `mono-system` for a sans font, and its body the font of the font
/// setting, as `--set-preview-font` and `--font` of the page (docs/spec/settings.md#look).
#[test]
fn the_look_preview_takes_the_fonts_of_the_font_setting() {
    let stack = |id: &str| {
        soksak_workbench_gpuikit::components::FontStack::declared(declarations().font_stack(id))
    };
    let sans = PreviewLook::declared("midnight", "dark", 8., 8., "sans-system", 13.)
        .expect("the declaration holds the look");
    // The head font is the theme token set-preview-font and the body font the token font of the palette (F1987-61.06).
    let fonts = |look: &PreviewLook| {
        let palette = look.look.palette;
        (
            palette.font_token("set-preview-font"),
            palette.font_token("font"),
        )
    };
    assert_eq!(fonts(&sans), (stack("mono-system"), stack("sans-system")));
    let mono = PreviewLook::declared("midnight", "dark", 8., 8., "mono-d2coding", 13.)
        .expect("the declaration holds the look");
    assert_eq!(
        fonts(&mono),
        (stack("mono-d2coding"), stack("mono-d2coding"))
    );
}

/// The box of the look preview is a group of the accessibility tree named by the label of its section, which no text of the page
/// shows, as the box .c-pv of the design takes aria-label Preview (docs/spec/settings.md#look).
#[gpui_kit::test]
fn the_look_preview_is_a_group_named_by_the_label_of_its_section(app: &mut TestAppContext) {
    app.update(|cx| read_font_families(cx));
    let binder = Rc::new(Binder::default());
    let (_, cx) = app.add_window_view(|_, _| Page {
        binder: binder.clone(),
        draw: Box::new(|_| {
            let look = PreviewLook::declared("midnight", "dark", 8., 8., "mono-system", 13.)
                .expect("the declaration holds the look");
            let card = |name: &str| PreviewCard {
                name: name.to_string().into(),
                lines: vec![vec![("~/project1".into(), PreviewTone::Bold)]],
            };
            div()
                .w(px(600.))
                .child(look_preview(
                    &look,
                    "미리보기",
                    [card("터미널"), card("브라우저")],
                ))
                .into_any_element()
        }),
    });
    cx.simulate_resize(size(px(SHEET_WINDOW.0), px(SHEET_WINDOW.1)));
    cx.run_until_parked();
    let groups: Vec<Option<String>> = cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
        test_support::snapshots(window)
            .into_iter()
            .filter(|snapshot| snapshot.role() == Some(gpui_kit::Role::Group))
            .map(|snapshot| snapshot.label().map(str::to_string))
            .collect()
    });
    assert_eq!(groups, [Some("미리보기".to_string())]);
}

/// The box of the rows of a Status is a list of the accessibility tree named by the label of its item, as in every host
/// (docs/spec/settings.md#controls).
#[gpui_kit::test]
fn a_status_is_a_list_named_by_the_label_of_its_item(app: &mut TestAppContext) {
    app.update(|cx| read_font_families(cx));
    let binder = Rc::new(Binder::default());
    let (_, cx) = app.add_window_view(|_, _| Page {
        binder: binder.clone(),
        draw: Box::new(|binder| {
            let look = look();
            let lines = vec![StatusLine {
                state: "설치됨".into(),
                tone: Tone::Ok,
                label: "MCP 등록".into(),
                path: "~/.claude.json".into(),
                action: None,
            }];
            div()
                .w(px(600.))
                .child(status(binder, &look, "에이전트 설정", lines))
                .into_any_element()
        }),
    });
    cx.simulate_resize(size(px(SHEET_WINDOW.0), px(SHEET_WINDOW.1)));
    cx.run_until_parked();
    let lists: Vec<Option<String>> = cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
        test_support::snapshots(window)
            .into_iter()
            .filter(|snapshot| snapshot.role() == Some(gpui_kit::Role::List))
            .map(|snapshot| snapshot.label().map(str::to_string))
            .collect()
    });
    assert_eq!(lists, [Some("에이전트 설정".to_string())]);
}

/// The look preview draws its two sample cards side by side in its box of set-preview-height; at the gap 0 the cards share one line, so
/// the box pads them by the line width, and the head of a card holds the dot CardHeadDot of u-3 and the name card-head-gap after it
/// (docs/spec/settings.md#look).
#[test]
fn the_look_preview_draws_its_two_cards_in_its_box_at_the_applied_gap() {
    let look = PreviewLook::declared("midnight", "light", 8., 0., "mono-system", 13.)
        .expect("the declaration holds the look");
    let border = look.look.palette.bw;
    let (tree, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let card = |name: &str| PreviewCard {
            name: name.to_string().into(),
            lines: vec![vec![
                ("~/project1".into(), PreviewTone::Bold),
                (" $ sok status".into(), PreviewTone::Plain),
            ]],
        };
        div()
            .flex()
            .flex_col()
            .w(px(600.))
            .child(Control {
                binder: binder.clone(),
                name: "above".into(),
                width: 10.,
                height: 10.,
            })
            .child(look_preview(
                &look,
                "미리보기",
                [card("terminal"), card("browser")],
            ))
            .child(Control {
                binder: binder.clone(),
                name: "below".into(),
                width: 10.,
                height: 10.,
            })
            .into_any_element()
    });
    let (above, below) = (bounds(&tree, "above"), bounds(&tree, "below"));
    assert_eq!(
        below.origin.y - above.origin.y - above.size.height,
        px(metric("set-preview-height"))
    );
    let (first, second) = (
        text(&texts, "terminal").bounds(),
        text(&texts, "browser").bounds(),
    );
    assert_eq!(
        first.origin.x,
        border * 3. + px(metric("card-head-pad") + metric("u-3") + metric("card-head-gap"))
    );
    assert_eq!(first.origin.y, second.origin.y);
    assert!(
        second.origin.x > px(300.),
        "the second card stands beside the first at {second:?}"
    );
    assert_eq!(
        texts
            .iter()
            .filter(|text| text.text() == "~/project1")
            .count(),
        2
    );
}

use soksak_workbench_gpuikit::{
    binder::Press,
    components::Look,
    components_settings::{OrderItem, order, order_row, side_list},
};

/// look is the look of the controls of the theme midnight in the dark scheme at the base text size.
fn look() -> Look {
    Look {
        palette: Palette::declared("midnight", "dark").expect("the declaration holds the theme"),
        size: declarations().number("text-base"),
    }
}

/// counter is a press that adds name to the log.
fn counter(log: &Rc<RefCell<Vec<String>>>, name: &str) -> Press {
    let log = log.clone();
    let name = name.to_string();
    Rc::new(move |_, _| log.borrow_mut().push(name.clone()))
}

/// The sides of an Order in the order of the design, with the moves of each row: no up on the first row and no down on the last.
fn sides(log: &Rc<RefCell<Vec<String>>>) -> Vec<OrderItem> {
    let names = ["왼쪽", "오른쪽", "위", "아래"];
    names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let up = (index > 0).then(|| counter(log, &format!("{name} up")));
            let down = (index + 1 < names.len()).then(|| counter(log, &format!("{name} down")));
            OrderItem::new(*name, up, down)
        })
        .collect()
}

/// An Order is one box with the line width at each side whose rows of set-order-row-h follow each other, so four rows and the box are
/// four rows and two lines high; a row holds its number in set-order-n after set-order-pad-start, its label u-4 after the number and
/// its buttons ↑ and ↓ at set-order-pad-end before the end of the box. The first row has no move up and the last no move down, and the
/// press of a move runs its handler (docs/spec/settings.md#order-rows).
#[test]
fn an_order_draws_its_rows_one_after_another_with_their_moves() {
    let look = look();
    let log = Rc::new(RefCell::new(Vec::new()));
    let rows = log.clone();
    let (tree, texts) = drawn_and_pressed(
        SHEET_WINDOW.0,
        SHEET_WINDOW.1,
        move |binder| {
            div()
                .flex()
                .flex_col()
                .w(px(600.))
                .child(order(binder, &look, "order", sides(&rows)))
                .child(Control {
                    binder: binder.clone(),
                    name: "below".into(),
                    width: 10.,
                    height: 10.,
                })
                .into_any_element()
        },
        &[],
    );
    let border = look.palette.bw;
    assert_eq!(
        bounds(&tree, "below").origin.y,
        px(4. * metric("set-order-row-h")) + border * 2.
    );
    let moves: Vec<&Recorded> = tree
        .iter()
        .filter(|element| element.name == "core.settings-tab.order")
        .collect();
    assert_eq!(moves.len(), 8);
    assert!(moves[0].press.is_none() && moves[7].press.is_none());
    assert!(moves[1..7].iter().all(|button| button.press.is_some()));
    let down = moves[1].bounds.expect("the move in the layout");
    assert_eq!(
        down.origin.x + down.size.width,
        px(600. - metric("set-order-pad-end")) - border
    );
    assert_eq!(down.size.width, px(metric("button-sm-h")));
    let number = text(&texts, "1").bounds();
    assert_eq!(number.origin.x, border + px(metric("set-order-pad-start")));
    assert_eq!(number.size.width, px(metric("set-order-n")));
    assert_eq!(
        text(&texts, "왼쪽").bounds().origin.x,
        number.origin.x + number.size.width + px(metric("u-4"))
    );
    let second = moves[3].bounds.expect("the move in the layout");
    assert!(second.origin.y > down.origin.y + down.size.height);
    let log = log.clone();
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    for index in [1, 2] {
        let press = moves[index].press.clone().expect("a press");
        cx.update(|window, cx| press(window, cx));
    }
    assert_eq!(*log.borrow(), ["왼쪽 down", "오른쪽 up"]);
}

/// A side list draws each side as the generated settingsSideRow, the element core.settings-tab.side-row with the role listitem,
/// set-side-row-min-h high with its padding, the rule line of the list between two rows, the number at set-side-pad-start and the
/// side name set-side-n and u-4 after it; the set select stands in its column of set-order-select-w, u-4 before the further controls
/// and the moves (docs/spec/settings.md#order-rows).
#[test]
fn a_side_list_draws_its_rows_with_the_select_column_and_the_controls() {
    let look = look();
    let bw = look.palette.bw;
    let log = Rc::new(RefCell::new(Vec::new()));
    let (tree, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let rows = sides(&log)
            .into_iter()
            .enumerate()
            .map(|(index, row)| {
                row.select(Control {
                    binder: binder.clone(),
                    name: format!("select {index}"),
                    width: 120.,
                    height: 28.,
                })
                .control(Control {
                    binder: binder.clone(),
                    name: format!("switch {index}"),
                    width: 34.,
                    height: 20.,
                })
                .note("포커스 동안만 보임")
            })
            .collect();
        div()
            .w(px(900.))
            .child(side_list(binder, &look, "sidebarOrder", "사이드바", rows))
            .into_any_element()
    });
    let rows: Vec<&Recorded> = tree
        .iter()
        .filter(|element| element.name == "core.settings-tab.side-row")
        .collect();
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|row| row.role == Some("listitem")));
    let first = rows[0].bounds.expect("a row in the layout");
    let second = rows[1].bounds.expect("a row in the layout");
    assert_eq!(first.size.height, px(metric("set-side-row-min-h")));
    assert_eq!(
        second.origin.y,
        first.origin.y + first.size.height + bw
    );
    let number = text(&texts, "1").bounds();
    assert_eq!(number.origin.x, px(metric("set-side-pad-start")));
    let name = text(&texts, "왼쪽").bounds();
    assert_eq!(
        name.origin.x,
        number.origin.x + px(metric("set-side-n") + metric("u-4"))
    );
    let select = bounds(&tree, "select 0");
    let switch = bounds(&tree, "switch 0");
    assert_eq!(
        switch.origin.x,
        select.origin.x + px(metric("set-order-select-w") + metric("u-4"))
    );
    let down = tree
        .iter()
        .filter(|element| element.name == "core.settings-tab.order")
        .nth(1)
        .and_then(|element| element.bounds)
        .expect("the move of the first row");
    assert_eq!(
        down.origin.x + down.size.width,
        px(900. - metric("set-side-pad-end"))
    );
}

/// An order row holds the card and the line under its box u-4 apart (docs/spec/settings.md#frame-components).
#[test]
fn an_order_row_puts_the_line_space_2_under_the_card() {
    let (tree, _) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        div()
            .w(px(600.))
            .child(order_row(
                &look(),
                Control {
                    binder: binder.clone(),
                    name: "card".into(),
                    width: 600.,
                    height: 130.,
                },
                Some(Control {
                    binder: binder.clone(),
                    name: "keys".into(),
                    width: 200.,
                    height: 18.,
                }),
            ))
            .into_any_element()
    });
    let (card, keys) = (bounds(&tree, "card"), bounds(&tree, "keys"));
    assert_eq!(
        keys.origin.y,
        card.origin.y + card.size.height + px(metric("u-4"))
    );
}

use soksak_workbench_gpuikit::{
    components_controls::Tone,
    components_settings::{SetupHandlers, StatusLine, setup_status_rows, status},
    components_setup::{SETUP_EMPTY, SetupPart, setup_status},
};

/// run runs each press in a window of the test platform.
fn run(presses: &[Press]) {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    for press in presses {
        cx.update(|window, cx| press(window, cx));
    }
}

/// presses is the press handler of each element of the name name in the order of the tree; an element without a handler gives none.
fn presses(tree: &[Recorded], name: &str) -> Vec<Option<Press>> {
    tree.iter()
        .filter(|element| element.name == name)
        .map(|element| element.press.clone())
        .collect()
}

/// A Status draws each row as the element core.settings-tab.status-row with the role listitem: the badge set-input-pad after the start
/// of the row, the label set-status-badge-w and set-slider-gap after the badge column, set-status-pad-y under the top of the row, and
/// the action Button set-input-pad before its end, which runs its handler. The rows follow each other inside the box, settingsStatusList
/// of the spec, the line bw of the rule between two, and a Status without rows draws no row (docs/spec/settings.md#controls,
/// F1987-8.83).
#[test]
fn a_status_draws_its_rows_with_the_badge_column_and_the_action() {
    let look = look();
    let log = Rc::new(RefCell::new(Vec::new()));
    let fix = counter(&log, "fix");
    let (tree, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let lines = vec![
            StatusLine {
                state: "설치됨".into(),
                tone: Tone::Ok,
                label: "스킬".into(),
                path: "~/.claude/skills/soksak/SKILL.md".into(),
                action: None,
            },
            StatusLine {
                state: "다름".into(),
                tone: Tone::Warn,
                label: "MCP 등록".into(),
                path: "~/.claude.json".into(),
                action: Some(("고치기".into(), fix.clone())),
            },
        ];
        div()
            .w(px(600.))
            .child(status(binder, &look, "연동 상태", lines))
            .child(status(binder, &look, "", Vec::new()))
            .into_any_element()
    });
    let rows: Vec<&Recorded> = tree
        .iter()
        .filter(|element| element.name == "core.settings-tab.status-row")
        .collect();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.role == Some("listitem")));
    let (first, second) = (
        rows[0].bounds.expect("a row in the layout"),
        rows[1].bounds.expect("a row in the layout"),
    );
    assert_eq!(
        second.origin.y,
        first.origin.y + first.size.height + look.palette.bw
    );
    let badge = bounds(&tree, "core.settings-tab.badge");
    assert_eq!(badge.origin.x, first.origin.x + px(metric("set-input-pad")));
    let label = text(&texts, "스킬").bounds();
    assert_eq!(
        label.origin.x,
        first.origin.x
            + px(metric("set-input-pad") + metric("set-status-badge-w") + metric("set-slider-gap"))
    );
    assert_eq!(
        label.origin.y,
        first.origin.y + px(metric("set-status-pad-y"))
    );
    let path = text(&texts, "~/.claude/skills/soksak/SKILL.md").bounds();
    assert_eq!(path.origin.y, label.origin.y + label.size.height);
    let action = element(&tree, "core.settings-tab.button");
    let place = action.bounds.expect("the action in the layout");
    assert_eq!(
        place.origin.x + place.size.width,
        second.origin.x + second.size.width - px(metric("set-input-pad"))
    );
    let mcp = text(&texts, "MCP 등록").bounds();
    assert_eq!(
        place.origin.x,
        mcp.origin.x + mcp.size.width + px(metric("set-slider-gap"))
    );
    run(&[action.press.clone().expect("the action press")]);
    assert_eq!(*log.borrow(), ["fix"]);
}

/// SetupStatus draws the summary row with the check and the install of every part that needs one, then the row of each part with its
/// action: the path part switches itself off, and a skill or mcp part installs its kind. Without a part it shows the empty line and
/// the install of every part is disabled (docs/spec/settings.md#agents).
#[test]
fn the_setup_status_draws_the_summary_and_runs_the_actions_of_its_parts() {
    let pane = pane();
    let look = look();
    let part = |part: &str, state: &str, reason: &str, enabled: Option<bool>| SetupPart {
        part: part.into(),
        file: format!("/{part}"),
        state: state.into(),
        reason: reason.into(),
        enabled,
        error: String::new(),
    };
    let state = setup_status(&[
        part("path", "ok", "", Some(true)),
        part("skill", "missing", "differs", None),
        part("mcp", "missing", "absent", None),
    ])
    .expect("the parts are known");
    let empty = setup_status(&[]).expect("no part");
    let log = Rc::new(RefCell::new(Vec::new()));
    let handlers = |log: &Rc<RefCell<Vec<String>>>| {
        let (install, change) = (log.clone(), log.clone());
        SetupHandlers {
            check: counter(log, "check"),
            install: Rc::new(move |parts: Vec<String>, _: &mut Window, _: &mut App| {
                install
                    .borrow_mut()
                    .push(format!("install {}", parts.join(" ")))
            }),
            change: Rc::new(move |enabled: bool, _: &mut Window, _: &mut App| {
                change.borrow_mut().push(format!("change {enabled}"))
            }),
        }
    };
    let drawn_log = log.clone();
    let (tree, _) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        div()
            .w(px(800.))
            .flex()
            .flex_col()
            .children(setup_status_rows(
                binder,
                &pane,
                &look,
                &state,
                handlers(&drawn_log),
            ))
            .into_any_element()
    });
    assert_eq!(
        tree.iter()
            .filter(|element| element.name == "core.settings-tab.status-row")
            .count(),
        3
    );
    // The summary and the state of each part are badges.
    assert_eq!(
        tree.iter()
            .filter(|element| element.name == "core.settings-tab.badge")
            .count(),
        4
    );
    let mut pressed: Vec<Press> = Vec::new();
    for name in [
        "core.settings-tab.setup-check",
        "core.settings-tab.setup-install-all",
        "core.settings-tab.setup-change",
    ] {
        pressed.push(element(&tree, name).press.clone().expect("a press"));
    }
    pressed.extend(
        presses(&tree, "core.settings-tab.setup-install")
            .into_iter()
            .map(|press| press.expect("an install press")),
    );
    run(&pressed);
    assert_eq!(
        *log.borrow(),
        [
            "check",
            "install skill mcp",
            "change false",
            "install skill",
            "install mcp"
        ]
    );
    let pane = self::pane();
    let look = self::look();
    let empty_log = Rc::new(RefCell::new(Vec::new()));
    let (tree, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        div()
            .w(px(800.))
            .children(setup_status_rows(
                binder,
                &pane,
                &look,
                &empty,
                handlers(&empty_log),
            ))
            .into_any_element()
    });
    text(&texts, SETUP_EMPTY);
    assert!(
        element(&tree, "core.settings-tab.setup-install-all")
            .press
            .is_none()
    );
}

use gpui_kit::SharedString;
use soksak_workbench_gpuikit::{
    components_controls::SelectOption,
    components_settings::{SetCard, SetEditor, set_editor, set_list},
};

/// SetList draws the row of each set as the element core.settings-tab.set-card with the role group, whose name stands
/// set-card-pad-x inside its edge, with the editor of the edited set u-4 under its row and the button New set u-4 under the
/// last row at the start. The edited row offers Done, a confirmed row its answers in place of its buttons, and a set without a name
/// shows the text (no name). The editor holds the name field after the label column of set-label-w, the error line u-2 under the
/// field, and runs the handlers of its layout, its chip removals, its section select and Done
/// (docs/spec/settings.md#sidebar-sets, docs/spec/settings.md#set-editor).
#[test]
fn a_set_list_draws_its_cards_with_the_editor_and_runs_their_buttons() {
    let look = look();
    let log = Rc::new(RefCell::new(Vec::new()));
    let rows = log.clone();
    let (tree, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let log = &rows;
        let choose = |name: &'static str| {
            let log = log.clone();
            Rc::new(move |value: SharedString, _: &mut Window, _: &mut App| {
                log.borrow_mut().push(format!("{name} {value}"))
            })
        };
        let editor = SetEditor::new(
            "a",
            Control {
                binder: binder.clone(),
                name: "name field".into(),
                width: 200.,
                height: 28.,
            },
            "list",
            choose("layout"),
            choose("add"),
            counter(log, "done"),
        )
        .error("이름이 필요하다.")
        .section("파일", None, counter(log, "remove 0"))
        .section(
            "검색",
            Some("검색(search) 플러그인 필요".into()),
            counter(log, "remove 1"),
        )
        .option(SelectOption {
            value: "git.changes".into(),
            text: "변경".into(),
            hint: Some("git".into()),
        });
        let cards = vec![
            SetCard::new(
                "a",
                "세트 A",
                "목록",
                counter(log, "finish a"),
                counter(log, "ask a"),
            )
            .usage("왼쪽")
            .section("파일", None)
            .section("검색", Some("검색(search) 플러그인 필요".into()))
            .editing()
            .editor(set_editor(binder, &look, editor)),
            SetCard::new(
                "b",
                "세트 B",
                "탭",
                counter(log, "edit b"),
                counter(log, "ask b"),
            )
            .confirm("삭제할까?", counter(log, "no b"), counter(log, "yes b")),
            SetCard::new(
                "c",
                " ",
                "목록",
                counter(log, "edit c"),
                counter(log, "ask c"),
            ),
        ];
        div()
            .w(px(800.))
            .child(set_list(
                binder,
                &look,
                cards,
                counter(log, "create"),
                Vec::new(),
            ))
            .into_any_element()
    });
    let cards: Vec<Bounds<Pixels>> = tree
        .iter()
        .filter(|element| element.name == "core.settings-tab.set-card")
        .map(|element| {
            assert_eq!(element.role, Some("group"));
            element.bounds.expect("a card in the layout")
        })
        .collect();
    assert_eq!(cards.len(), 3);
    let border = look.palette.bw;
    assert_eq!(
        text(&texts, "세트 A").bounds().origin.x,
        cards[0].origin.x + border + px(metric("set-card-pad-x"))
    );
    text(&texts, "(이름 없음)");
    let field = bounds(&tree, "name field");
    assert_eq!(
        field.origin.x,
        cards[0].origin.x + border + px(metric("u-6") + metric("set-label-w") + metric("u-6"))
    );
    assert!(field.origin.y > cards[0].origin.y + cards[0].size.height + px(metric("u-4")));
    // The error line is controlsHelpLine of the spec, whose role is status in every host (docs/spec/components/controls.json).
    let error = element(&tree, "core.settings-tab.text-error");
    assert_eq!(error.role, Some("status"));
    assert!(
        error
            .facts
            .text
            .as_deref()
            .is_some_and(|text| !text.is_empty())
    );
    assert_eq!(
        error.bounds.expect("the error in the layout").origin.y,
        field.origin.y + field.size.height + px(metric("u-2"))
    );
    let create = bounds(&tree, "core.settings-tab.create");
    assert_eq!(create.origin.x, cards[2].origin.x);
    assert_eq!(
        create.origin.y,
        cards[2].origin.y + cards[2].size.height + px(metric("u-4"))
    );
    assert!(create.size.width < cards[2].size.width);
    let count = |name: &str| tree.iter().filter(|element| element.name == name).count();
    assert_eq!(count("core.settings-tab.edit"), 3);
    assert_eq!(count("core.settings-tab.delete"), 2);
    assert_eq!(count("core.settings-tab.value-chip"), 4);
    assert_eq!(count("core.settings-tab.row-act"), 2);
    let mut pressed: Vec<Press> = Vec::new();
    for name in [
        "core.settings-tab.edit",
        "core.settings-tab.confirm-no",
        "core.settings-tab.confirm-yes",
        "core.settings-tab.create",
        "core.settings-tab.row-act",
    ] {
        pressed.push(element(&tree, name).press.clone().expect("a press"));
    }
    pressed.extend(
        presses(&tree, "core.settings-tab.layout")
            .into_iter()
            .map(|press| press.expect("a segment press")),
    );
    pressed.extend(
        presses(&tree, "core.settings-tab.edit")
            .into_iter()
            .skip(1)
            .flatten(),
    );
    run(&pressed);
    assert_eq!(
        *log.borrow(),
        [
            "finish a",
            "no b",
            "yes b",
            "create",
            "remove 0",
            "layout list",
            "layout tabs",
            "done",
            "edit c"
        ]
    );
}

use soksak_workbench_gpuikit::components_controls::Badge;
use soksak_workbench_gpuikit::components_settings::{
    PluginRow, PluginTool, browse_card, plugin_list, plugin_tool,
};

/// mark is a Mark of the side 22 named name.
fn mark(binder: &Rc<Binder>, name: &str) -> Control {
    Control {
        binder: binder.clone(),
        name: name.into(),
        width: 22.,
        height: 22.,
    }
}

/// The list of Installed draws the core update row, the outdated sidecar row and each plugin row one under another: the Mark
/// set-plugin-row-pad-x after the start of a row, the name set-plugin-lead-gap after the Mark, and the actions in the column of
/// set-control-w that ends set-plugin-row-pad-x before the end of the row, u-4 apart. The actions run their handlers, the notices of
/// the core update stand under its row, and a busy row disables its actions (docs/spec/settings.md#installed).
#[test]
fn a_plugin_list_draws_its_rows_with_the_mark_the_head_and_the_actions() {
    let look = look();
    let log = Rc::new(RefCell::new(Vec::new()));
    let rows = log.clone();
    let (tree, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let log = &rows;
        let switch = log.clone();
        let head = vec![
            PluginRow::app(mark(binder, "mark core"))
                .badge(Badge::new("업데이트 0.0.9", Tone::Acc, look))
                .meta("core · v0.0.8")
                .release(counter(log, "release"))
                .app_update(counter(log, "app update"))
                .notice("probeplain 0.0.3 (^0.0.3): 0.0.9에 맞는 버전 없음"),
            PluginRow::outdated("terminal-host", mark(binder, "mark sidecar"))
                .meta("사이드카 · terminal-host · v0.0.1")
                .replace("세션 2개를 끝내고 적용", counter(log, "replace")),
        ];
        let rows = vec![
            PluginRow::installed("probeplain", "Probe Plain", mark(binder, "mark probeplain"))
                .badge(Badge::new("search 필요", Tone::Warn, look))
                .meta("프로브 · @sok-check/probe-plain · v0.0.3")
                .install("search", counter(log, "install search"))
                .update(counter(log, "update probeplain"))
                .switch(
                    true,
                    Rc::new(move |on: bool, _: &mut Window, _: &mut App| {
                        switch.borrow_mut().push(format!("switch {on}"))
                    }),
                )
                .open(counter(log, "open probeplain")),
            PluginRow::installed("web", "Web", mark(binder, "mark web"))
                .operation("web update 진행 중")
                .update(counter(log, "update web"))
                .busy(true),
        ];
        div()
            .w(px(900.))
            .child(plugin_list(binder, &look, head, rows))
            .into_any_element()
    });
    let row = |name: &str| bounds(&tree, name);
    let (app, outdated, plain, web) = (
        row("core.settings-tab.plugins.app"),
        row("core.settings-tab.plugins.outdated"),
        tree.iter()
            .find(|element| element.name == "core.settings-tab.plugin-row")
            .and_then(|element| element.bounds)
            .expect("the row of probeplain"),
        tree.iter()
            .filter(|element| element.name == "core.settings-tab.plugin-row")
            .nth(1)
            .and_then(|element| element.bounds)
            .expect("the row of web"),
    );
    // A row and its notices are one item of settingsPluginList, whose look between draws the rule line, bw thick, between two items.
    let notice = bounds(&tree, "core.settings-tab.plugins.incompatible");
    let bw = look.palette.bw;
    assert_eq!(notice.origin.y, app.origin.y + app.size.height);
    assert_eq!(outdated.origin.y, notice.origin.y + notice.size.height + bw);
    assert_eq!(plain.origin.y, outdated.origin.y + outdated.size.height + bw);
    assert_eq!(web.origin.y, plain.origin.y + plain.size.height + bw);
    let pad = px(metric("set-plugin-row-pad-x"));
    let lead = bounds(&tree, "mark probeplain");
    assert_eq!(lead.origin.x, plain.origin.x + pad);
    assert_eq!(
        text(&texts, "Probe Plain").bounds().origin.x,
        lead.origin.x + lead.size.width + px(metric("set-plugin-lead-gap"))
    );
    let actions: Vec<Bounds<Pixels>> = tree
        .iter()
        .filter(|element| element.name == "core.settings-tab.plugins.action")
        .map(|element| element.bounds.expect("an action in the layout"))
        .collect();
    assert_eq!(actions.len(), 3);
    assert_eq!(
        actions[0].origin.x,
        plain.origin.x + plain.size.width - pad - px(metric("set-control-w"))
    );
    assert_eq!(
        actions[1].origin.x,
        actions[0].origin.x + actions[0].size.width + px(metric("u-4"))
    );
    assert_eq!(
        bounds(&tree, "core.settings-tab.plugin").size.width,
        px(metric("button-sm-h"))
    );
    assert!(
        tree.iter()
            .filter(|element| element.name == "core.settings-tab.plugins.action")
            .nth(2)
            .expect("the update of web")
            .press
            .is_none()
    );
    let mut pressed: Vec<Press> = Vec::new();
    for name in [
        "core.settings-tab.plugins.app-release",
        "core.settings-tab.plugins.app-update",
        "core.settings-tab.plugins.replace",
        "core.settings-tab.plugins.switch",
        "core.settings-tab.plugin",
    ] {
        pressed.push(element(&tree, name).press.clone().expect("a press"));
    }
    pressed.extend(
        presses(&tree, "core.settings-tab.plugins.action")
            .into_iter()
            .flatten(),
    );
    run(&pressed);
    assert_eq!(
        *log.borrow(),
        [
            "release",
            "app update",
            "replace",
            "switch false",
            "open probeplain",
            "install search",
            "update probeplain"
        ]
    );
}

/// The tool row of PluginHead holds the search in set-tool-search-w, the filter u-4 after it with its five counted choices and
/// the update of all at the end of the line, with u-6 under the line; the browse card of InstalledList stands set-browse-card-mt
/// under what precedes it, its button set-browse-card-pad-x inside its end (docs/spec/settings.md#installed).
#[test]
fn the_plugin_tool_and_the_browse_card_place_their_parts() {
    let look = look();
    let log = Rc::new(RefCell::new(Vec::new()));
    let rows = log.clone();
    let (tree, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let filter = rows.clone();
        let tool = PluginTool::new(
            Control {
                binder: binder.clone(),
                name: "search".into(),
                width: 10.,
                height: 28.,
            },
            "all",
            [6, 4, 1, 2, 1],
            Rc::new(move |value: SharedString, _: &mut Window, _: &mut App| {
                filter.borrow_mut().push(format!("filter {value}"))
            }),
        )
        .update_all(2, counter(&rows, "update all"));
        div()
            .flex()
            .flex_col()
            .w(px(900.))
            .child(plugin_tool(binder, &look, tool))
            .child(Control {
                binder: binder.clone(),
                name: "rows".into(),
                width: 900.,
                height: 40.,
            })
            .child(browse_card(binder, &look, 24, 18, counter(&rows, "browse")))
            .into_any_element()
    });
    let search = bounds(&tree, "search");
    let filter = bounds(&tree, "core.settings-tab.segmented");
    assert_eq!(
        filter.origin.x,
        search.origin.x + px(metric("set-tool-search-w") + metric("u-4"))
    );
    assert_eq!(
        tree.iter()
            .filter(|element| element.name == "core.settings-tab.filter")
            .count(),
        5
    );
    let all = bounds(&tree, "core.settings-tab.plugins.update-all");
    assert_eq!(all.origin.x + all.size.width, px(900.));
    let rows = bounds(&tree, "rows");
    assert_eq!(
        rows.origin.y,
        [search, filter, all]
            .iter()
            .map(|part| part.origin.y + part.size.height)
            .fold(px(0.), Pixels::max)
            + px(metric("u-6"))
    );
    let nav = bounds(&tree, "core.settings-tab.nav");
    assert_eq!(
        nav.origin.x + nav.size.width,
        px(900. - metric("set-browse-card-pad-x")) - look.palette.bw
    );
    let title = text(&texts, "플러그인 찾아보기").bounds();
    assert_eq!(
        title.origin.y.min(nav.origin.y),
        rows.origin.y
            + rows.size.height
            + px(metric("set-browse-card-mt") + metric("set-browse-card-pad-y"))
            + look.palette.bw
    );
    let mut pressed: Vec<Press> = presses(&tree, "core.settings-tab.filter")
        .into_iter()
        .skip(3)
        .take(1)
        .flatten()
        .collect();
    pressed.push(
        element(&tree, "core.settings-tab.plugins.update-all")
            .press
            .clone()
            .expect("a press"),
    );
    pressed.push(
        element(&tree, "core.settings-tab.nav")
            .press
            .clone()
            .expect("a press"),
    );
    run(&pressed);
    assert_eq!(*log.borrow(), ["filter updates", "update all", "browse"]);
}

use soksak_workbench_gpuikit::components_settings::{BrowseHead, browse_head, browse_more};

/// BrowseHead draws the search and the sort in set-browse-sort-w at the end of its first line, the chips of the categories
/// set-cat-h high and set-browse-cats-gap apart on the line u-4 under it, and the maker and the switch on the third line; a
/// category without a plugin is disabled except All, and each control runs its handler with its value, as the button of the next
/// rows runs its own; the sort takes a value (docs/spec/settings.md#browse).
#[test]
fn the_browse_head_places_its_lines_and_runs_its_controls() {
    let look = look();
    let log = Rc::new(RefCell::new(Vec::new()));
    let rows = log.clone();
    let (tree, _) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let log = &rows;
        let change = |name: &'static str| {
            let log = log.clone();
            Rc::new(move |value: SharedString, _: &mut Window, _: &mut App| {
                log.borrow_mut().push(format!("{name} {value}"))
            })
        };
        let hide = log.clone();
        let category = |value: &str, text: &str, count: usize| Choice {
            value: value.to_string().into(),
            text: text.to_string().into(),
            icon: None,
            count: Some(count),
            disabled: value != "all" && count == 0,
        };
        let head = BrowseHead {
            sort: "installs".into(),
            on_sort: change("sort"),
            categories: vec![
                category("all", "전체", 3),
                category("agent", "에이전트", 2),
                category("git", "깃", 0),
                category("tool", "도구", 1),
            ],
            category: "all".into(),
            on_category: change("category"),
            maker: "all".into(),
            on_maker: change("maker"),
            hide: false,
            on_hide: Rc::new(move |on: bool, _: &mut Window, _: &mut App| {
                hide.borrow_mut().push(format!("hide {on}"))
            }),
            total: 12,
            matched: Some(3),
        };
        div()
            .flex()
            .flex_col()
            .w(px(800.))
            .child(browse_head(
                binder,
                &look,
                Control {
                    binder: binder.clone(),
                    name: "search".into(),
                    width: 10.,
                    height: 28.,
                },
                head,
            ))
            .child(browse_more(binder, &look, 30, counter(log, "more")))
            .into_any_element()
    });
    let sort = bounds(&tree, "core.settings-tab.browse-sort");
    assert_eq!(sort.size.width, px(metric("set-browse-sort-w")));
    assert_eq!(sort.origin.x + sort.size.width, px(800.));
    let chips: Vec<&Recorded> = tree
        .iter()
        .filter(|element| element.name == "core.settings-tab.browse-category")
        .collect();
    assert_eq!(chips.len(), 4);
    assert!(chips.iter().all(|chip| chip.role == Some("radio")));
    assert!(chips[2].press.is_none());
    assert_eq!(
        chips
            .iter()
            .map(|chip| chip.facts.disabled)
            .collect::<Vec<_>>(),
        [Some(false), Some(false), Some(true), Some(false)]
    );
    assert!(chips.iter().all(|chip| {
        chip.facts
            .text
            .as_deref()
            .is_some_and(|text| !text.is_empty())
    }));
    let (first, second) = (
        chips[0].bounds.expect("a chip in the layout"),
        chips[1].bounds.expect("a chip in the layout"),
    );
    assert_eq!(first.size.height, px(metric("set-cat-h")));
    assert_eq!(
        second.origin.x,
        first.origin.x + first.size.width + px(metric("set-browse-cats-gap"))
    );
    let search = bounds(&tree, "search");
    assert_eq!(
        first.origin.y,
        search.origin.y.min(sort.origin.y)
            + search.size.height.max(sort.size.height)
            + px(metric("u-4"))
    );
    assert_eq!(
        tree.iter()
            .filter(|element| element.name == "core.settings-tab.browse-maker")
            .count(),
        3
    );
    assert!(
        element(&tree, "core.settings-tab.browse-sort")
            .value
            .is_some()
    );
    let mut pressed: Vec<Press> = vec![chips[1].press.clone().expect("a press")];
    pressed.extend(
        presses(&tree, "core.settings-tab.browse-maker")
            .into_iter()
            .nth(1)
            .flatten(),
    );
    for name in [
        "core.settings-tab.browse-hide",
        "core.settings-tab.browse-more",
    ] {
        pressed.push(element(&tree, name).press.clone().expect("a press"));
    }
    run(&pressed);
    assert_eq!(
        *log.borrow(),
        ["category agent", "maker official", "hide true", "more"]
    );
}

use soksak_workbench_gpuikit::components_settings::{
    Account, NewAccount, account_list, account_new,
};

/// AccountList draws each account as the element core.settings-tab.account with the role group: the identifier, the kind in
/// set-account-kind-w and the login badge on its head, its lines u-4 under one another, and the button of its login state with
/// the removal; a running login offers its cancel, an unknown state no login button. The form of a new account holds the field, the
/// kind in set-account-kind-w and the add, which has no press without its handler, and the error line under them
/// (docs/spec/settings.md#plugin-page).
#[test]
fn an_account_list_draws_its_accounts_and_the_form_of_a_new_account() {
    let look = look();
    let log = Rc::new(RefCell::new(Vec::new()));
    let rows = log.clone();
    let (tree, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let log = &rows;
        let account = |id: &str, login: Option<bool>| {
            Account::new(
                id.to_string(),
                ("claude", "Claude Code"),
                login,
                counter(log, &format!("login {id}")),
                counter(log, &format!("cancel {id}")),
                counter(log, &format!("logout {id}")),
                counter(log, &format!("remove {id}")),
            )
        };
        let accounts = vec![
            account("work", Some(true))
                .until("2026-12-31")
                .source("~/.claude")
                .usage("5시간 40%"),
            account("home", Some(false)),
            account("lab", None).running(),
            account("spare", None),
        ];
        let kind = log.clone();
        let form = NewAccount {
            plugin: "claude".into(),
            kinds: vec![SelectOption {
                value: "claude".into(),
                text: "Claude".into(),
                hint: None,
            }],
            kind: "claude".into(),
            on_kind: Rc::new(move |value: SharedString, _: &mut Window, _: &mut App| {
                kind.borrow_mut().push(format!("kind {value}"))
            }),
            error: Some("이미 있는 계정".into()),
            add: None,
            key: None,
        };
        div()
            .flex()
            .flex_col()
            .w(px(600.))
            .child(account_list(
                binder,
                &look,
                accounts,
                account_new(
                    binder,
                    &look,
                    Control {
                        binder: binder.clone(),
                        name: "account id".into(),
                        width: 200.,
                        height: 28.,
                    },
                    form,
                ),
            ))
            .into_any_element()
    });
    let accounts: Vec<&Recorded> = tree
        .iter()
        .filter(|element| element.name == "core.settings-tab.account")
        .collect();
    assert_eq!(accounts.len(), 4);
    assert!(accounts.iter().all(|account| account.role == Some("group")));
    let name = text(&texts, "work").bounds();
    let kind = text(&texts, "claude").bounds();
    assert_eq!(kind.size.width, px(metric("set-account-kind-w")));
    assert_eq!(
        kind.origin.x,
        name.origin.x + name.size.width + px(metric("u-2"))
    );
    let source = bounds(&tree, "core.settings-tab.account-source");
    assert!(source.origin.y > name.origin.y + name.size.height);
    let count = |name: &str| tree.iter().filter(|element| element.name == name).count();
    assert_eq!(count("core.settings-tab.account-state"), 4);
    assert_eq!(count("core.settings-tab.account-logout"), 1);
    assert_eq!(count("core.settings-tab.account-login"), 1);
    assert_eq!(count("core.settings-tab.account-login-cancel"), 1);
    assert_eq!(count("core.settings-tab.account-remove"), 4);
    let field = bounds(&tree, "account id");
    let select = bounds(&tree, "core.settings-tab.account-kind");
    assert_eq!(select.size.width, px(metric("set-account-kind-w")));
    assert_eq!(
        select.origin.y,
        field.origin.y + field.size.height + px(metric("u-4"))
    );
    assert!(
        element(&tree, "core.settings-tab.account-add")
            .press
            .is_none()
    );
    // The error line is controlsHelpLine of the spec, whose role is status in every host (docs/spec/components/controls.json).
    assert_eq!(
        element(&tree, "core.settings-tab.text-error").role,
        Some("status")
    );
    let mut pressed: Vec<Press> = Vec::new();
    for name in [
        "core.settings-tab.account-logout",
        "core.settings-tab.account-login",
        "core.settings-tab.account-login-cancel",
    ] {
        pressed.push(element(&tree, name).press.clone().expect("a press"));
    }
    pressed.extend(
        presses(&tree, "core.settings-tab.account-remove")
            .into_iter()
            .flatten(),
    );
    run(&pressed);
    assert_eq!(
        *log.borrow(),
        [
            "logout work",
            "login home",
            "cancel lab",
            "remove work",
            "remove home",
            "remove lab",
            "remove spare"
        ]
    );
}

use gpui_kit::Pixels as Points;
use soksak_workbench_gpuikit::components_controls::{
    Button, Chip, Choice, ControlsButton, ControlsSegmented, ControlsSelect, ControlsToggle,
};

/// SheetDrawn is the sheet page of the components of this test: the element tree and the texts of the frame.
struct SheetDrawn {
    tree: Vec<Recorded>,
    texts: Vec<test_support::TextSnapshot>,
}

impl SheetDrawn {
    /// nth is the bounds of the element index of the elements of the name name, in the order of the tree.
    fn nth(&self, name: &str, index: usize) -> Bounds<Points> {
        self.tree
            .iter()
            .filter(|element| element.name == name)
            .nth(index)
            .and_then(|element| element.bounds)
            .unwrap_or_else(|| panic!("no element {index} of {name} in the layout"))
    }

    /// text is the bounds of the text text.
    fn text(&self, text: &str) -> Bounds<Points> {
        self::text(&self.texts, text).bounds()
    }
}

/// sheet_drawn draws the components of the sheet that this crate draws without the state of a window: the Buttons of both sizes and
/// their icon forms, the Toggle, the Segmented, the Select, a Chip, an Order, a Status with its action and the Theme, one under another
/// at the window of the sheet condition.
fn sheet_drawn() -> SheetDrawn {
    let look = look();
    let log = Rc::new(RefCell::new(Vec::new()));
    let (tree, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let button =
            |label: &str| Button::new(binder, "core.settings-tab.button", label.to_string(), look);
        let choice = |value: &str| Choice {
            value: value.to_string().into(),
            text: value.to_string().into(),
            icon: None,
            count: None,
            disabled: false,
        };
        div()
            .flex()
            .flex_col()
            .items_start()
            .w(px(600.))
            .child(button("버튼"))
            .child(button("작은 버튼").small())
            .child(ControlsButton::new(
                binder,
                "core.settings-tab.button",
                "추가",
                "",
                "",
                Some("settings-plus".into()),
                true,
                false,
                false,
                "secondary",
                "md",
                look.unframed(),
            ))
            .child(ControlsButton::new(
                binder,
                "core.settings-tab.button",
                "작은 추가",
                "",
                "",
                Some("settings-plus".into()),
                true,
                false,
                false,
                "secondary",
                "sm",
                look.unframed(),
            ))
            .child(ControlsToggle::new(
                binder,
                "core.settings-tab.set",
                "토글",
                true,
                look.unframed(),
            ))
            .child(
                ControlsSegmented::new(
                    binder,
                    "core.settings-tab.segmented",
                    "core.settings-tab.layout",
                    vec![choice("turn"), choice("parallel")],
                    look.unframed(),
                )
                .now("turn"),
            )
            .child(
                ControlsSelect::new(
                    binder,
                    "core.settings-tab.choice",
                    "core.settings-tab.choice",
                    "core.settings-tab.select-value",
                    vec![SelectOption {
                        value: "open".into(),
                        text: "열기".into(),
                        hint: None,
                    }],
                    look.unframed(),
                )
                .now("open"),
            )
            .child(Chip::new(
                binder,
                "core.settings-tab.value-chip",
                "DOM",
                look,
            ))
            .child(
                div()
                    .w(px(600.))
                    .child(order(binder, &look, "order", sides(&log))),
            )
            .child(div().w(px(600.)).child(status(
                binder,
                &look,
                "연동 상태",
                vec![StatusLine {
                    state: "설치됨".into(),
                    tone: Tone::Ok,
                    label: "스킬".into(),
                    path: "~/.claude/skills/soksak/SKILL.md".into(),
                    action: Some(("고치기".into(), counter(&log, "fix"))),
                }],
            )))
            .child(div().w(px(600.)).child(theme_swatches(
                binder,
                &look,
                swatches(&log, "midnight"),
            )))
            .into_any_element()
    });
    SheetDrawn { tree, texts }
}

/// SheetReader reads one measure of the sheet from the drawn page.
type SheetReader = fn(&SheetDrawn) -> f32;

/// sheet_readers are the readers of the measures that the bounds of the drawn sheet hold, by component and measure name. A border of
/// a box sits between its edge and its padding.
fn sheet_readers() -> Vec<(&'static str, SheetReader)> {
    fn border() -> f32 {
        look().palette.bw.into()
    }
    vec![
        ("Button height", |d| {
            d.nth("core.settings-tab.button", 0).size.height.into()
        }),
        ("Button height.sm", |d| {
            d.nth("core.settings-tab.button", 1).size.height.into()
        }),
        ("Button icon-width", |d| {
            d.nth("core.settings-tab.button", 2).size.width.into()
        }),
        ("Button icon-width.sm", |d| {
            d.nth("core.settings-tab.button", 3).size.width.into()
        }),
        ("Toggle width", |d| {
            d.nth("core.settings-tab.set", 0).size.width.into()
        }),
        ("Toggle height", |d| {
            d.nth("core.settings-tab.set", 0).size.height.into()
        }),
        ("Segmented height", |d| {
            d.nth("core.settings-tab.segmented", 0).size.height.into()
        }),
        ("Segmented padding", |d| {
            let (box_, first) = (
                d.nth("core.settings-tab.segmented", 0),
                d.nth("core.settings-tab.layout", 0),
            );
            f32::from(first.origin.x - box_.origin.x) - border()
        }),
        ("Segmented gap", |d| {
            let (first, second) = (
                d.nth("core.settings-tab.layout", 0),
                d.nth("core.settings-tab.layout", 1),
            );
            (second.origin.x - first.origin.x - first.size.width).into()
        }),
        ("Select height", |d| {
            d.nth("core.settings-tab.choice", 0).size.height.into()
        }),
        ("Chip height", |d| {
            d.nth("core.settings-tab.value-chip", 0).size.height.into()
        }),
        ("Badge height", |d| {
            d.nth("core.settings-tab.badge", 0).size.height.into()
        }),
        ("Order row-height", |d| {
            let (first, second) = (
                d.nth("core.settings-tab.order", 1),
                d.nth("core.settings-tab.order", 3),
            );
            (second.origin.y - first.origin.y).into()
        }),
        ("Order row-padding-left", |d| {
            f32::from(d.text("1").origin.x) - border()
        }),
        ("Order row-padding-right", |d| {
            let down = d.nth("core.settings-tab.order", 1);
            600. - f32::from(down.origin.x + down.size.width) - border()
        }),
        ("Order row-gap", |d| {
            let (number, label) = (d.text("1"), d.text("왼쪽"));
            (label.origin.x - number.origin.x - number.size.width).into()
        }),
        ("Order number-width", |d| d.text("1").size.width.into()),
        ("Status padding-x", |d| {
            let (row, badge) = (
                d.nth("core.settings-tab.status-row", 0),
                d.nth("core.settings-tab.badge", 0),
            );
            (badge.origin.x - row.origin.x).into()
        }),
        ("Status padding-y", |d| {
            let row = d.nth("core.settings-tab.status-row", 0);
            (d.text("스킬").origin.y - row.origin.y).into()
        }),
        ("Status gap", |d| {
            let (label, action) = (d.text("스킬"), d.nth("core.settings-tab.button", 4));
            (action.origin.x - label.origin.x - label.size.width).into()
        }),
        ("Theme grid-gap", |d| {
            let (first, second) = (
                d.nth("core.settings-tab.theme", 0),
                d.nth("core.settings-tab.theme", 1),
            );
            (second.origin.x - first.origin.x - first.size.width).into()
        }),
        ("Theme card-padding", |d| {
            let (swatch, name) = (d.nth("core.settings-tab.theme", 0), d.text("midnight"));
            f32::from(swatch.origin.y + swatch.size.height - name.origin.y - name.size.height)
                - border()
        }),
        ("Status column-1", |d| {
            let (label, action, badge) = (
                d.text("스킬"),
                d.nth("core.settings-tab.button", 4),
                d.nth("core.settings-tab.badge", 0),
            );
            let gap = action.origin.x - label.origin.x - label.size.width;
            (label.origin.x - gap - badge.origin.x).into()
        }),
    ]
}

/// The reasons for which the bounds of the drawn sheet do not hold a measure.
const UNREAD_FONT: &str =
    "the element tree holds no font size; the text sizes of the component are its declared tokens";
const UNREAD_RADIUS: &str = "the element tree holds no corner radius";
const UNREAD_BORDER: &str = "the element tree holds no border width";
const UNREAD_OPACITY: &str =
    "the element tree holds no opacity, and the sheet page shows no disabled or missing state";
const UNREAD_PAINTER: &str =
    "the component draws the part inside its element without an element of its own";
const UNREAD_INPUT: &str = "the control needs an input state of a window, which this sheet page draws without; components_controls_test draws it";
const UNREAD_DEMO: &str = "no part of a component: the wrapper width of a demonstration row, or the Gecko range thumb, which no host draws";
const UNREAD_COLUMNS: &str = "the bounds hold the width that the columns share; the least width sets only the count of the columns, which the_theme_swatches_fill_as_many_columns_as_their_width_holds checks";
const UNREAD_STATE: &str = "a part that the sheet page does not show";

/// sheet_unread are the measures that the bounds of the drawn sheet do not hold, with the reason.
fn sheet_unread() -> Vec<(String, &'static str)> {
    let mut unread: Vec<(String, &'static str)> = [
        ("Button padding-x", UNREAD_PAINTER),
        ("Button padding-x.sm", UNREAD_PAINTER),
        ("Button font-size", UNREAD_FONT),
        ("Button font-size.sm", UNREAD_FONT),
        ("Button radius", UNREAD_RADIUS),
        ("Button border-width", UNREAD_BORDER),
        ("Button disabled-opacity", UNREAD_OPACITY),
        ("Toggle radius", UNREAD_RADIUS),
        ("Toggle knob-size", UNREAD_PAINTER),
        ("Toggle knob-inset", UNREAD_PAINTER),
        ("Toggle knob-travel", UNREAD_PAINTER),
        ("Toggle disabled-opacity", UNREAD_OPACITY),
        ("Segmented radius", UNREAD_RADIUS),
        ("Segmented border-width", UNREAD_BORDER),
        ("Segmented option-padding-x", UNREAD_PAINTER),
        ("Segmented option-radius", UNREAD_RADIUS),
        ("Segmented option-font-size", UNREAD_FONT),
        ("Segmented disabled-opacity", UNREAD_OPACITY),
        ("Select padding-left", UNREAD_PAINTER),
        ("Select padding-right", UNREAD_PAINTER),
        ("Select gap", UNREAD_PAINTER),
        ("Select radius", UNREAD_RADIUS),
        ("Select border-width", UNREAD_BORDER),
        ("Select font-size", UNREAD_FONT),
        ("Select disabled-opacity", UNREAD_OPACITY),
        ("Select design-width", UNREAD_DEMO),
        ("Select design-width.disabled", UNREAD_DEMO),
        ("Slider thumb-size.moz", UNREAD_DEMO),
        ("Badge padding-x", UNREAD_PAINTER),
        ("Badge gap", UNREAD_STATE),
        ("Badge radius", UNREAD_RADIUS),
        ("Badge font-size", UNREAD_FONT),
        ("Chip padding-x", UNREAD_PAINTER),
        ("Chip padding-right.removable", UNREAD_STATE),
        ("Chip gap", UNREAD_STATE),
        ("Chip radius", UNREAD_RADIUS),
        ("Chip border-width", UNREAD_BORDER),
        ("Chip font-size", UNREAD_FONT),
        ("Chip badge-height", UNREAD_STATE),
        ("Chip badge-font-size", UNREAD_STATE),
        ("Chip remove-button", UNREAD_STATE),
        ("Chip miss-opacity", UNREAD_OPACITY),
        ("Order row-font-size", UNREAD_FONT),
        ("Order list-radius", UNREAD_RADIUS),
        ("Order list-border-width", UNREAD_BORDER),
        ("Order design-width", UNREAD_DEMO),
        ("Status list-radius", UNREAD_RADIUS),
        ("Status label-font-size", UNREAD_FONT),
        ("Status path-font-size", UNREAD_FONT),
        ("Theme grid-min-column", UNREAD_COLUMNS),
        ("Theme card-radius", UNREAD_RADIUS),
        ("Theme preview-height", UNREAD_PAINTER),
        ("Theme preview-radius", UNREAD_RADIUS),
        ("Theme name-font-size", UNREAD_FONT),
    ]
    .into_iter()
    .map(|(name, reason)| (name.to_string(), reason))
    .collect();
    let sheet = read("docs/spec/cases/form-components-sheet.json");
    for component in sheet["components"].as_array().expect("components") {
        let name = component["name"].as_str().expect("a name");
        let reason = match name {
            "Text" | "Number" | "Search" => UNREAD_INPUT,
            "Slider" => UNREAD_INPUT,
            _ => continue,
        };
        for measure in component["measures"].as_array().expect("measures") {
            let measure = measure["name"].as_str().expect("a measure name");
            let full = format!("{name} {measure}");
            if !unread.iter().any(|(named, _)| *named == full) {
                unread.push((full, reason));
            }
        }
    }
    unread
}

/// sheet_measures are the name, the value and the source of each measure of the design sheet.
fn sheet_measures() -> Vec<(String, f32, String)> {
    let sheet = read("docs/spec/cases/form-components-sheet.json");
    let mut measures = Vec::new();
    for component in sheet["components"].as_array().expect("components") {
        let name = component["name"].as_str().expect("a name");
        for measure in component["measures"].as_array().expect("measures") {
            measures.push((
                format!(
                    "{name} {}",
                    measure["name"].as_str().expect("a measure name")
                ),
                measure["value"].as_f64().expect("a value") as f32,
                measure["source"].as_str().expect("a source").to_string(),
            ));
        }
    }
    measures
}

/// Every measure of the design sheet that the bounds of the drawn components hold is the value that the gpuikit workbench draws,
/// within half a point (docs/spec/cases/form-components-sheet.json).
#[test]
fn every_measure_of_the_design_sheet_that_the_bounds_hold_is_the_value_that_gpuikit_draws() {
    let drawn = sheet_drawn();
    let readers = sheet_readers();
    let mut findings = Vec::new();
    for (name, value, source) in sheet_measures() {
        let Some((_, reader)) = readers.iter().find(|(read, _)| *read == name) else {
            continue;
        };
        let got = reader(&drawn);
        if (got - value).abs() > 0.5 {
            findings.push(format!("{name}: {got}, the design {value} ({source})"));
        }
    }
    findings.sort();
    assert!(findings.is_empty(), "{}", findings.join("\n"));
}

/// Every measure of the design sheet is either read from the drawn components or named with the reason that their bounds do not hold
/// it, so a measure added to the sheet fails until it is read or named, and a reader or a reason without a measure fails too.
#[test]
fn every_measure_of_the_design_sheet_is_read_from_the_gpuikit_sheet_or_named_with_its_reason() {
    let readers = sheet_readers();
    let unread = sheet_unread();
    let measures = sheet_measures();
    let mut findings = Vec::new();
    for (name, _, _) in &measures {
        let read = readers.iter().filter(|(each, _)| each == name).count();
        let named = unread.iter().filter(|(each, _)| each == name).count();
        if read + named != 1 {
            findings.push(format!(
                "{name}: read {read} and named {named}; it must be exactly one"
            ));
        }
    }
    for name in readers
        .iter()
        .map(|(name, _)| name.to_string())
        .chain(unread.iter().map(|(name, _)| name.clone()))
    {
        if !measures.iter().any(|(measure, _, _)| *measure == name) {
            findings.push(format!("{name}: the sheet has no such measure"));
        }
    }
    findings.sort();
    assert!(findings.is_empty(), "{}", findings.join("\n"));
}

// The fonts of the special components, laid out by a text system that records the font of each line.

#[path = "support/fonts.rs"]
mod fonts;
#[path = "support/tooltip.rs"]
mod tooltip_place;

use soksak_workbench_gpuikit::{
    components::{FontStack, mono_font, path_breaks},
    components_settings::plugin_row,
};

/// The settings draw the values of code in the UI mono font of the declaration (ui-mono-font), as the web tab does: the meta line
/// of a plugin, the number of a row of an Order and of a side list, the path of the folder caption and of a Status row, and the
/// identifier and the kind value of an account, each in the family and the fallbacks that the stack takes over the families of the
/// text system. The label of a row stays in the font of the tab (docs/spec/settings.md#controls).
#[test]
fn the_meta_number_path_and_account_lines_take_the_ui_mono_font() {
    let (mut app, fonts) = fonts::app(&["D2Coding", "JetBrains Mono", "Menlo"]);
    let binder = Rc::new(Binder::default());
    // The theme forest draws in sans-system: the mono-system font of midnight reads the system mono font as ui-mono-font does on
    // macOS (genericFonts), so only a sans theme tells the font of the tab from ui-mono-font.
    let look = Look {
        palette: Palette::declared("forest", "dark").expect("the declaration holds the theme"),
        size: declarations().number("text-base"),
    };
    let drawn_pane = pane();
    let (_, cx) = app.add_window_view(|_, _| Page {
        binder: binder.clone(),
        draw: Box::new(move |binder| {
            let none = || Rc::new(|_: &mut Window, _: &mut App| {}) as Press;
            let head = PageHead::page("Head", "").folder("~/project");
            let rows = vec![OrderItem::new("Left", None, Some(none()))];
            let sides = vec![OrderItem::new("Right", None, Some(none()))];
            let lines = vec![StatusLine {
                state: "ok".into(),
                tone: Tone::Ok,
                label: "Skill".into(),
                path: "~/.claude/skills/SKILL.md".into(),
                action: None,
            }];
            let plugin =
                PluginRow::installed("git", "Git", mark(binder, "mark git")).meta("git - v0.0.3");
            let accounts = vec![Account::new(
                "work",
                ("claude", "Claude Code"),
                Some(true),
                none(),
                none(),
                none(),
                none(),
            )];
            div()
                .flex()
                .flex_col()
                .w(px(900.))
                .child(page_head(binder, &drawn_pane, head))
                .child(order(binder, &look, "order", rows))
                .child(side_list(binder, &look, "sides", "사이드", sides))
                .child(status(binder, &look, "Status", lines))
                .child(plugin_row(binder, &look, plugin))
                .child(account_list(binder, &look, accounts, div()))
                .into_any_element()
        }),
    });
    cx.simulate_resize(size(px(SHEET_WINDOW.0), px(SHEET_WINDOW.1)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let mono = fonts.chosen(&FontStack::declared(declarations().token("ui-mono-font")));
    let family = |text: &str| fonts.line(text);
    let mut findings = Vec::new();
    // The folder caption lays out its path with a break after each separator (docs/spec/settings.md#page-head, F1987-8.21).
    let folder = path_breaks("~/project".into());
    for text in [
        &*folder,
        "1",
        "~/.claude/skills/SKILL.md",
        "git - v0.0.3",
        "work",
        "claude",
    ] {
        if family(text) != mono {
            findings.push(format!("{text:?}: {:?}", family(text)));
        }
    }
    for text in ["Left", "Right", "Skill", "Git"] {
        if family(text) == mono {
            findings.push(format!("{text:?}: the mono font"));
        }
    }
    assert!(findings.is_empty(), "{}", findings.join("\n"));
}

/// The count of a category chip (`.set-cat__n`) and the key of a key line (`.set-keys kbd`) take the UI mono font of the declaration,
/// in the family and the fallbacks that the stack takes over the families of the text system; the text of a chip and the label of a
/// key stay in the font of the tab.
#[test]
fn the_category_counts_and_the_line_keys_take_the_ui_mono_font() {
    let (mut app, fonts) = fonts::app(&["D2Coding", "JetBrains Mono", "Menlo"]);
    let binder = Rc::new(Binder::default());
    let look = look();
    let pane = pane();
    let (_, cx) = app.add_window_view(|_, _| Page {
        binder: binder.clone(),
        draw: Box::new(move |binder| {
            let none = || Rc::new(|_: SharedString, _: &mut Window, _: &mut App| {});
            let category = |value: &str, text: &str, count: usize| Choice {
                value: value.to_string().into(),
                text: text.to_string().into(),
                icon: None,
                count: Some(count),
                disabled: value != "all" && count == 0,
            };
            let head = BrowseHead {
                sort: "installs".into(),
                on_sort: none(),
                categories: vec![category("all", "All", 7), category("tool", "Tools", 4)],
                category: "all".into(),
                on_category: none(),
                maker: "all".into(),
                on_maker: none(),
                hide: false,
                on_hide: Rc::new(|_: bool, _: &mut Window, _: &mut App| {}),
                total: 7,
                matched: None,
            };
            let keys = vec![KeyPair {
                key: "Ctrl+1".into(),
                label: "left".into(),
            }];
            div()
                .flex()
                .flex_col()
                .w(px(800.))
                .child(browse_head(
                    binder,
                    &look,
                    Control {
                        binder: binder.clone(),
                        name: "search".into(),
                        width: 10.,
                        height: 28.,
                    },
                    head,
                ))
                .child(key_line(&pane, keys, Vec::new()))
                .into_any_element()
        }),
    });
    cx.simulate_resize(size(px(SHEET_WINDOW.0), px(SHEET_WINDOW.1)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let mono = fonts.chosen(&mono_font());
    let mut findings = Vec::new();
    for text in ["7", "4", "Ctrl+1"] {
        if fonts.line(text) != mono {
            findings.push(format!("{text:?}: {:?}", fonts.line(text)));
        }
    }
    for text in ["All", "Tools", " left"] {
        if fonts.line(text) == mono {
            findings.push(format!("{text:?}: the mono font"));
        }
    }
    assert!(findings.is_empty(), "{}", findings.join("\n"));
}

/// The kind value of an account shows the label of the kind as its tooltip at the pointer after the delay, as the page workbench
/// gives `.set-account__kind` the label as its `title` (docs/spec/settings.md#plugin-page).
#[gpui_kit::test]
fn the_kind_value_of_an_account_shows_the_label_of_the_kind_as_its_tooltip(
    app: &mut TestAppContext,
) {
    app.update(|cx| read_font_families(cx));
    let binder = Rc::new(Binder::default());
    let (_, cx) = app.add_window_view(|_, _| Page {
        binder: binder.clone(),
        draw: Box::new(|binder| {
            let none = || Rc::new(|_: &mut Window, _: &mut App| {}) as Press;
            let accounts = vec![Account::new(
                "work",
                ("claude", "Claude Code"),
                Some(true),
                none(),
                none(),
                none(),
                none(),
            )];
            div()
                .w(px(600.))
                .child(account_list(binder, &look(), accounts, div()))
                .into_any_element()
        }),
    });
    cx.simulate_resize(size(px(SHEET_WINDOW.0), px(SHEET_WINDOW.1)));
    let frame = |cx: &mut gpui_kit::VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| {
            test_support::begin_frame(window);
            window.refresh();
            window.draw(cx).clear(cx);
            test_support::texts(window)
        })
    };
    let kind = frame(cx)
        .into_iter()
        .find(|snapshot| snapshot.text() == "claude")
        .expect("the row draws the kind value");
    // The pointer stands on whole points, which the device pixels of the tooltip place keep.
    let center = kind.bounds().center();
    let at = gpui_kit::point(
        px(f32::from(center.x).round()),
        px(f32::from(center.y).round()),
    );
    cx.simulate_mouse_move(at, None, gpui_kit::Modifiers::none());
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    let tooltips: Vec<_> = frame(cx)
        .into_iter()
        .filter(|snapshot| snapshot.text() == "Claude Code" && snapshot.visible())
        .map(|snapshot| snapshot.bounds().origin)
        .collect();
    assert_eq!(
        tooltips,
        [tooltip_place::text_at(at, &look())],
        "the label of the kind stands one point right of and below the pointer"
    );
}

// The Theme of the component set ([theme](../../../docs/spec/settings.md#theme)).

use soksak_workbench_gpuikit::components_settings::{ThemeSwatch, theme_swatches};

/// catalog is the theme names of the declaration in the order of the catalog.
fn catalog() -> Vec<String> {
    declarations()
        .setting_choices("theme")
        .expect("the declaration holds the themes")
        .into_iter()
        .map(|theme| theme.as_str().expect("a theme name").to_string())
        .collect()
}

/// swatches are the swatches of the catalog in the dark scheme with the theme now selected; the press of each adds its theme to log.
fn swatches(log: &Rc<RefCell<Vec<String>>>, now: &str) -> Vec<ThemeSwatch> {
    catalog()
        .into_iter()
        .map(|name| ThemeSwatch {
            palette: Palette::declared(&name, "dark").expect("the declaration holds the theme"),
            on: name == now,
            press: counter(log, &name),
            name: name.into(),
        })
        .collect()
}

/// The theme swatches stand in as many columns of at least theme-swatch-min-w as their width holds, theme-grid-gap apart, and share
/// that width also when fewer swatches fill the last row; the rows stand theme-grid-gap apart. A swatch is the element
/// core.settings-tab.theme with the role radio that runs core.settings.theme, and a press runs the handler of its swatch.
#[test]
fn the_theme_swatches_fill_as_many_columns_as_their_width_holds() {
    let (min, gap) = (metric("theme-swatch-min-w"), metric("theme-grid-gap"));
    let themes = catalog();
    for (width, count) in [
        (min, 1),
        (2. * min + gap - 1., 1),
        (2. * min + gap, 2),
        (600., 7),
    ] {
        let log = Rc::new(RefCell::new(Vec::new()));
        let drawn_log = log.clone();
        let (tree, _) = drawn_and_pressed(
            SHEET_WINDOW.0,
            SHEET_WINDOW.1,
            move |binder| {
                div()
                    .w(px(width))
                    .child(theme_swatches(
                        binder,
                        &look(),
                        swatches(&drawn_log, "nord"),
                    ))
                    .into_any_element()
            },
            &["core.settings-tab.theme"],
        );
        let shown: Vec<&Recorded> = tree
            .iter()
            .filter(|element| element.name == "core.settings-tab.theme")
            .collect();
        assert_eq!(shown.len(), themes.len(), "a swatch for each theme");
        assert_eq!(
            shown
                .iter()
                .map(|element| (element.facts.text.clone(), element.facts.disabled))
                .collect::<Vec<_>>(),
            themes
                .iter()
                .map(|theme| (Some(theme.to_string()), Some(false)))
                .collect::<Vec<_>>(),
            "each swatch states the name of its theme"
        );
        assert!(
            shown.iter().all(|element| element.role == Some("radio")
                && element.command.as_deref() == Some("core.settings.theme")),
            "each swatch is a radio that runs core.settings.theme"
        );
        let cells: Vec<Bounds<Pixels>> = shown
            .iter()
            .map(|element| element.bounds.expect("a swatch in the layout"))
            .collect();
        let first = cells[0];
        let column = (width - gap * (count - 1) as f32) / count as f32;
        for (index, cell) in cells.iter().enumerate() {
            let (row, at) = (index / count, index % count);
            let x = f32::from(first.origin.x) + (column + gap) * at as f32;
            let y = f32::from(first.origin.y) + (f32::from(first.size.height) + gap) * row as f32;
            // The layout places each bound on the device pixels, half a point apart in the test window.
            assert!(
                (f32::from(cell.origin.x) - x).abs() <= 0.5
                    && (f32::from(cell.origin.y) - y).abs() <= 0.5
                    && (f32::from(cell.size.width) - column).abs() <= 0.5
                    && cell.size.height == first.size.height,
                "at the width {width} the swatch {index} is {cell:?}, not the cell {row}, {at} of {column} wide at {x}, {y}"
            );
        }
        assert_eq!(*log.borrow(), ["midnight"], "the press of the first swatch");
    }
}

/// The swatches are the radios of the accessibility tree, each named by its theme, and only the swatch of the shown theme is checked.
#[gpui_kit::test]
fn the_swatch_of_the_shown_theme_is_the_one_checked_radio(app: &mut TestAppContext) {
    app.update(|cx| read_font_families(cx));
    let binder = Rc::new(Binder::default());
    let (_, cx) = app.add_window_view(|_, _| Page {
        binder: binder.clone(),
        draw: Box::new(|binder| {
            let log = Rc::new(RefCell::new(Vec::new()));
            div()
                .w(px(600.))
                .child(theme_swatches(binder, &look(), swatches(&log, "paper")))
                .into_any_element()
        }),
    });
    cx.simulate_resize(size(px(SHEET_WINDOW.0), px(SHEET_WINDOW.1)));
    cx.run_until_parked();
    let snapshots: Vec<_> = cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
        test_support::snapshots(window)
            .into_iter()
            .filter(|snapshot| snapshot.role() == Some(gpui_kit::Role::RadioButton))
            .map(|snapshot| {
                (
                    snapshot.bounds(),
                    snapshot.label().map(str::to_string),
                    snapshot.checked(),
                )
            })
            .collect()
    });
    // The accessibility tree holds no order, so each swatch element names the radio at its bounds, in the order of the elements.
    let radios: Vec<(Option<String>, Option<bool>)> = binder
        .tree()
        .iter()
        .filter(|element| element.name == "core.settings-tab.theme")
        .map(|element| {
            let bounds = element.bounds.expect("a swatch in the layout");
            snapshots
                .iter()
                .find(|(at, _, _)| *at == bounds)
                .map(|(_, label, checked)| (label.clone(), *checked))
                .unwrap_or_else(|| panic!("no radio at the swatch {bounds:?}"))
        })
        .collect();
    let want: Vec<(Option<String>, Option<bool>)> = catalog()
        .into_iter()
        .map(|name| {
            let on = name == "paper";
            (Some(name), Some(on))
        })
        .collect();
    assert_eq!(radios, want);
}

// The scope marks of a row ([scope of a control](../../../docs/spec/settings.md#scope-of-a-control)).

use soksak_workbench_gpuikit::components_settings::{ScopeMark, scope_mark};

/// A row draws its scope marks after its control in the control column of set-control-w, whose items wrap (.set-row__control flex-wrap,
/// settingsRow of the spec): each mark stands after the one before it on its line, or at the start of a lower line when the column is full.
/// The badge of a project value and the badge of a global setting are groups without a press, the reset control is the icon-only button
/// core.settings-tab.reset titled by the label of its row, and the chip of a project value is the button core.settings-tab.applied; a press
/// of the reset control or of the chip runs its handler.
#[test]
fn a_row_draws_its_scope_marks_after_its_control() {
    let pane = pane();
    let log = Rc::new(RefCell::new(Vec::new()));
    let (reset, applied) = (counter(&log, "reset"), counter(&log, "applied"));
    let (tree, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let marks: Vec<AnyElement> = vec![
            ScopeMark::Override {
                project: "alpha".into(),
            },
            ScopeMark::Reset {
                label: "테마".into(),
                press: reset.clone(),
            },
            ScopeMark::Global,
            ScopeMark::Applied {
                project: "alpha".into(),
                value: "forest".into(),
                key: "theme".into(),
                press: applied.clone(),
            },
        ]
        .into_iter()
        .map(|mark| scope_mark(binder, &look(), mark))
        .collect();
        div()
            .w(px(800.))
            .child(settings_row(
                &pane,
                "테마",
                "",
                Control {
                    binder: binder.clone(),
                    name: "control".into(),
                    width: 40.,
                    height: 20.,
                },
                marks,
            ))
            .into_any_element()
    });
    let names = [
        "core.settings-tab.override",
        "core.settings-tab.reset",
        "core.settings-tab.badge",
        "core.settings-tab.applied",
    ];
    let shown = |name: &str| {
        tree.iter()
            .find(|element| element.name == name)
            .and_then(|element| element.bounds)
            .unwrap_or_else(|| panic!("no element {name} with bounds"))
    };
    let control = shown("control");
    let mut before = control;
    for name in names {
        let mark = shown(name);
        assert!(
            mark.origin.x >= before.origin.x + before.size.width
                || mark.origin.y >= before.origin.y + before.size.height,
            "{name} stands after the marks before it, on its line or a lower one"
        );
        before = mark;
    }
    for text in ["alpha 값", "전역 전용", "alpha: forest"] {
        assert!(
            texts.iter().any(|snapshot| snapshot.text() == text),
            "no text {text}"
        );
    }
    let roles: Vec<Option<&str>> = names
        .iter()
        .map(|name| {
            tree.iter()
                .find(|element| element.name == *name)
                .and_then(|element| element.role)
        })
        .collect();
    // A badge is the element of the role group, as controlsBadge of docs/spec/components/controls.json declares (F1987-30.19).
    assert_eq!(
        roles,
        [Some("group"), Some("button"), Some("group"), Some("button")]
    );
    let pressed: Vec<Press> = names
        .iter()
        .flat_map(|name| presses(&tree, name))
        .flatten()
        .collect();
    assert_eq!(
        pressed.len(),
        2,
        "the reset control and the chip take a press"
    );
    run(&pressed);
    assert_eq!(*log.borrow(), ["reset", "applied"]);
}

// The colors that the settings components draw ([values](../../../docs/spec/settings.md#values)).

use gpui_kit::{Hsla, InteractiveElement, Modifiers, point};
use soksak_workbench_gpuikit::components::mix;

/// Painted is a quad of a frame in points: its bounds as (x, y, width, height), its fill, the color of its line and the widths of its
/// line at the top, the right, the bottom and the left.
#[derive(Debug)]
struct Painted {
    at: (f32, f32, f32, f32),
    fill: Option<Hsla>,
    line: Hsla,
    widths: [f32; 4],
}

/// Framed is what painted reads of a frame: the element tree, the quads, and the bounds of each part that the test page marks with a
/// debug selector of PARTS.
struct Framed {
    tree: Vec<Recorded>,
    quads: Vec<Painted>,
    parts: Vec<(&'static str, Bounds<Pixels>)>,
}

/// PARTS are the debug selectors with which a test page marks the parts that have no element name: the tab, the menu, the section, the
/// foot and the editor of a set.
const PARTS: [&str; 5] = ["tab", "menu", "section", "foot", "editor"];

impl Framed {
    /// part is the bounds of the part that the test page marks with the debug selector selector.
    fn part(&self, selector: &str) -> Bounds<Pixels> {
        self.parts
            .iter()
            .find(|(name, _)| *name == selector)
            .map(|(_, bounds)| *bounds)
            .unwrap_or_else(|| panic!("the page marks no part {selector}"))
    }

    /// at is the quads that stand at the bounds of the first element of the name name.
    fn at(&self, name: &str) -> Vec<&Painted> {
        within(&self.quads, bounds(&self.tree, name))
    }

    /// at_part is the quads that stand at the bounds of the part that the test page marks with the debug selector selector.
    fn at_part(&self, selector: &str) -> Vec<&Painted> {
        within(&self.quads, self.part(selector))
    }
}

/// within is the quads whose bounds are b.
fn within(quads: &[Painted], b: Bounds<Pixels>) -> Vec<&Painted> {
    let place = (
        f32::from(b.origin.x),
        f32::from(b.origin.y),
        f32::from(b.size.width),
        f32::from(b.size.height),
    );
    quads.iter().filter(|quad| quad.at == place).collect()
}

/// painted draws draw in a window of the sheet condition, with the pointer on the middle of the first element of the name hover when
/// one is given, and returns the element tree, the quads of the frame and the bounds of the marked parts.
fn painted(
    app: &mut TestAppContext,
    draw: impl Fn(&Rc<Binder>) -> AnyElement + 'static,
    hover: Option<&str>,
) -> Framed {
    app.update(|cx| read_font_families(cx));
    let binder = Rc::new(Binder::default());
    let (_, cx) = app.add_window_view(|_, _| Page {
        binder: binder.clone(),
        draw: Box::new(draw),
    });
    cx.simulate_resize(size(px(SHEET_WINDOW.0), px(SHEET_WINDOW.1)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    if let Some(name) = hover {
        // The pointer stands on whole points, as the pointer of the platform does.
        let center = bounds(&binder.tree(), name).center();
        let at = point(
            px(f32::from(center.x).round()),
            px(f32::from(center.y).round()),
        );
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
    }
    let quads = cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .map(|quad| Painted {
                at: (
                    quad.bounds.origin.x.0 / scale,
                    quad.bounds.origin.y.0 / scale,
                    quad.bounds.size.width.0 / scale,
                    quad.bounds.size.height.0 / scale,
                ),
                fill: quad.background.as_solid(),
                line: quad.border_color,
                widths: [
                    quad.border_widths.top.0 / scale,
                    quad.border_widths.right.0 / scale,
                    quad.border_widths.bottom.0 / scale,
                    quad.border_widths.left.0 / scale,
                ],
            })
            .collect()
    });
    let parts = PARTS
        .into_iter()
        .filter_map(|selector| cx.debug_bounds(selector).map(|bounds| (selector, bounds)))
        .collect();
    Framed {
        tree: binder.tree(),
        quads,
        parts,
    }
}

/// Expected is one color that the design gives an object: the name of the object, whether the color is its fill or its line, the
/// quads of the object and the color.
struct Expected<'a> {
    object: &'a str,
    fill: bool,
    quads: Vec<&'a Painted>,
    color: Hsla,
}

/// differences is a line for each expected color that no quad of its object paints.
fn differences(expected: Vec<Expected>) -> Vec<String> {
    expected
        .into_iter()
        .filter(|expected| {
            !expected.quads.iter().any(|quad| match expected.fill {
                true => quad.fill == Some(expected.color),
                false => quad.line == expected.color,
            })
        })
        .map(|expected| {
            let part = if expected.fill { "fill" } else { "line" };
            let drawn: Vec<String> = expected
                .quads
                .iter()
                .map(|quad| match expected.fill {
                    true => format!("{:?}", quad.fill),
                    false => format!("{:?}", quad.line),
                })
                .collect();
            format!(
                "{} {part}: {drawn:?}, want {:?}",
                expected.object, expected.color
            )
        })
        .collect()
}

/// tab_page draws the settings tab with a menu of a chosen core page item and a plain plugin item, a section of a row and a sub row in
/// its pane, and the foot with the undo toast; each part without an element name stands in a box of its own size that a debug selector
/// marks.
fn tab_page(binder: &Rc<Binder>) -> AnyElement {
    let pane = pane();
    let none = || Rc::new(|_: &mut Window, _: &mut App| {}) as Press;
    let item = |name: &str, id: &str, label: &str| {
        MenuItem::new(
            name.to_string(),
            id.to_string(),
            label.to_string(),
            "chevron",
            Command::new(name.to_string(), serde_json::json!({})),
        )
    };
    let row = || div().h(px(20.));
    let press = |_: &Command| none();
    let menu = menu(
        binder,
        &pane,
        look(),
        &press,
        div(),
        vec![MenuGroup {
            label: "일반".into(),
            items: vec![
                item("core.settings-tab.nav", "chosen", "보기").selected(true),
                item("core.settings-tab.plugin-item", "plain", "단축키"),
            ],
        }],
    );
    let rows = section(
        binder,
        &pane,
        "rows",
        "",
        "",
        [(false, Line::own(row())), (true, Line::own(row()))],
        Vec::<AnyElement>::new(),
    );
    let foot = foot(&pane, "저장됨", Some(toast(binder, &pane, "바꿈", div())));
    div()
        .size_full()
        .debug_selector(|| "tab".into())
        .child(settings_tab(
            &pane,
            div()
                .h_full()
                .flex_shrink_0()
                .debug_selector(|| "menu".into())
                .child(menu),
            main_column(
                &pane,
                div(),
                div().flex_grow(1.).child(
                    div()
                        .w_full()
                        .debug_selector(|| "section".into())
                        .child(rows),
                ),
                div()
                    .w_full()
                    .flex_shrink_0()
                    .debug_selector(|| "foot".into())
                    .child(foot),
            ),
        ))
        .into_any_element()
}

/// The settings tab draws the surfaces and the lines of the design: the tab on bg1, the menu on the card color, the chosen menu item on
/// acc-soft and an item under the pointer on bg4, the foot on bg1 with the undo toast on bg4 inside the edge line, and the box of a
/// section and the line between its rows in the rule color with the branch line of a sub row in the edge color
/// ([menu](../../../docs/spec/settings.md#menu), [controls](../../../docs/spec/settings.md#controls),
/// [saving and undo](../../../docs/spec/settings.md#saving-and-undo)).
#[gpui_kit::test]
fn the_settings_tab_draws_the_surfaces_and_lines_of_the_design(app: &mut TestAppContext) {
    let p = look().palette;
    let bw = f32::from(p.bw);
    let frame = painted(app, tab_page, None);
    let hovered = painted(app, tab_page, Some("core.settings-tab.plugin-item"));
    let b = frame.part("section");
    let (top, bottom) = (f32::from(b.origin.y), f32::from(b.origin.y + b.size.height));
    let (left, right) = (f32::from(b.origin.x), f32::from(b.origin.x + b.size.width));
    let in_section = |quad: &&Painted| {
        quad.at.1 >= top && quad.at.1 < bottom && quad.at.0 >= left && quad.at.0 < right
    };
    let lined = |widths: [f32; 4]| -> Vec<&Painted> {
        frame
            .quads
            .iter()
            .filter(in_section)
            .filter(|quad| quad.widths == widths)
            .collect()
    };
    // GPUI paints the border of a quad without corners as strips in the color of the line, quads without line widths whose fill is
    // that color (Window::insert_quad); the line between two rows is such a border.
    let strips: Vec<&Painted> = frame
        .quads
        .iter()
        .filter(in_section)
        .filter(|quad| quad.widths == [0.; 4] && quad.fill == Some(quad.line))
        .collect();
    let expected = vec![
        Expected {
            object: "the tab",
            fill: true,
            quads: frame.at_part("tab"),
            color: p.bg1.into(),
        },
        Expected {
            object: "the menu",
            fill: true,
            quads: frame.at_part("menu"),
            color: p.card.into(),
        },
        Expected {
            object: "the chosen menu item",
            fill: true,
            quads: frame.at("core.settings-tab.nav"),
            color: p.acc_soft.into(),
        },
        Expected {
            object: "the menu item under the pointer",
            fill: true,
            quads: hovered.at("core.settings-tab.plugin-item"),
            color: p.bg4.into(),
        },
        Expected {
            object: "the foot",
            fill: true,
            quads: frame.at_part("foot"),
            color: p.bg1.into(),
        },
        Expected {
            object: "the toast",
            fill: true,
            quads: frame.at("core.settings-tab.toast"),
            color: p.bg4.into(),
        },
        Expected {
            object: "the toast",
            fill: false,
            quads: frame.at("core.settings-tab.toast"),
            color: p.edge.into(),
        },
        Expected {
            object: "the section box",
            fill: false,
            quads: lined([bw; 4]),
            color: p.rule.into(),
        },
        Expected {
            object: "the line between two rows",
            fill: false,
            quads: strips,
            color: p.rule.into(),
        },
        Expected {
            object: "the branch of a sub row",
            fill: false,
            quads: lined([0., 0., bw, bw]),
            color: p.edge.into(),
        },
    ];
    let found = differences(expected);
    assert!(
        found.is_empty(),
        "{} differences:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// The editor of a set stands inside the rail line, as `.set-edit` of the design
/// ([set editor](../../../docs/spec/settings.md#set-editor)).
#[gpui_kit::test]
fn the_set_editor_draws_its_line_in_the_rail_color(app: &mut TestAppContext) {
    let p = look().palette;
    let frame = painted(
        app,
        |binder| {
            let none = || Rc::new(|_: SharedString, _: &mut Window, _: &mut App| {});
            let editor = SetEditor::new(
                "a",
                div().w(px(200.)).h(px(28.)),
                "list",
                none(),
                none(),
                Rc::new(|_: &mut Window, _: &mut App| {}),
            );
            div()
                .w(px(600.))
                .child(
                    div()
                        .w_full()
                        .debug_selector(|| "editor".into())
                        .child(set_editor(binder, &look(), editor)),
                )
                .into_any_element()
        },
        None,
    );
    let found = differences(vec![Expected {
        object: "the set editor",
        fill: false,
        quads: frame.at_part("editor"),
        color: p.rail.into(),
    }]);
    assert!(
        found.is_empty(),
        "{} differences:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// A category chip under the pointer moves its line from the edge color toward the text color by set-hover-edge-mix, as
/// `.bl-cat:hover` of the design ([browse](../../../docs/spec/settings.md#browse)).
#[gpui_kit::test]
fn a_category_chip_under_the_pointer_moves_its_line_toward_the_text_color(
    app: &mut TestAppContext,
) {
    let p = look().palette;
    let draw = |binder: &Rc<Binder>| {
        let none = || Rc::new(|_: SharedString, _: &mut Window, _: &mut App| {});
        let category = |value: &str, text: &str, count: usize| Choice {
            value: value.to_string().into(),
            text: text.to_string().into(),
            icon: None,
            count: Some(count),
            disabled: value != "all" && count == 0,
        };
        let head = BrowseHead {
            sort: "installs".into(),
            on_sort: none(),
            categories: vec![category("tool", "Tools", 4), category("all", "All", 7)],
            category: "all".into(),
            on_category: none(),
            maker: "all".into(),
            on_maker: none(),
            hide: false,
            on_hide: Rc::new(|_: bool, _: &mut Window, _: &mut App| {}),
            total: 7,
            matched: None,
        };
        div()
            .w(px(800.))
            .child(browse_head(
                binder,
                &look(),
                div().w(px(10.)).h(px(28.)),
                head,
            ))
            .into_any_element()
    };
    let frame = painted(app, draw, Some("core.settings-tab.browse-category"));
    let hover = mix(p.fg, declarations().share("set-hover-edge-mix"), p.edge);
    let found = differences(vec![Expected {
        object: "the category chip under the pointer",
        fill: false,
        quads: frame.at("core.settings-tab.browse-category"),
        color: hover.into(),
    }]);
    assert!(
        found.is_empty(),
        "{} differences:\n{}",
        found.len(),
        found.join("\n")
    );
}

use soksak_workbench_gpuikit::components_settings::SettingsSectionNote;

/// The note line under the box of a section is SettingsSectionNote of the spec: it follows the box, and its frame holds set-desc-after-gap
/// above the text and set-grp-d-gap under it (docs/spec/settings.md#plugin-page, F1987-7.31).
#[test]
fn the_note_under_the_box_of_a_section_stands_set_desc_after_gap_below_the_box() {
    let pane = pane();
    let note = "설치하면 왼쪽 ‘설정이 있는 플러그인’에 들어오고, 이 페이지에 그 설정이 나타난다.";
    let (_, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        div()
            .w(px(600.))
            .child(section(
                binder,
                &pane,
                "untitled",
                "",
                "",
                [(false, Line::own(div().h(px(20.))))],
                [SettingsSectionNote::new(note, pane.parts)],
            ))
            .into_any_element()
    });
    let line = text(&texts, note).bounds();
    assert!(line.origin.y >= px(20.), "the note stands under the box");
    assert!(
        line.size.height
            > px(metric("set-desc-after-gap") + metric("set-grp-d-gap") + metric("set-text-help")),
        "the frame of the note holds its gaps and its line"
    );
    // w-reading is a width of the scale, not a chrome metric, and follows neither the text size nor the radius.
    assert!(line.size.width <= px(declarations().scale_steps(13., 10.)["w-reading"]));
}

/// The description of a row is the paragraph ControlsRowDescription of the spec under the name of its row, within the label column
/// (docs/spec/settings.md#rows, F1987-7.32).
#[test]
fn the_description_of_a_row_stands_under_its_name() {
    let pane = pane();
    let (_, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |_| {
        div()
            .w(px(600.))
            .child(settings_row(
                &pane,
                "모서리",
                "카드 모서리의 둥글기.",
                div().w(px(40.)).h(px(20.)),
                Vec::<AnyElement>::new(),
            ))
            .into_any_element()
    });
    let name = text(&texts, "모서리").bounds();
    let description = text(&texts, "카드 모서리의 둥글기.").bounds();
    assert!(description.origin.y >= name.origin.y + name.size.height);
    assert_eq!(description.origin.x, name.origin.x);
}

use soksak_workbench_gpuikit::components_settings::SettingsMenuCount;

/// The plain count at the end of a menu item is SettingsMenuCount of the spec, the description text of the design (.c-desc) at
/// set-text-help: the count of the menu item stands as high as the count drawn alone (docs/spec/settings.md#menu, F1987-7.33).
#[test]
fn the_plain_count_of_a_menu_item_is_settings_menu_count() {
    let pane = pane();
    let drawn_pane = pane.clone();
    let (_, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let groups = vec![MenuGroup {
            label: "설정".into(),
            items: vec![
                MenuItem::new(
                    "core.settings-tab.nav".to_string(),
                    "installed".to_string(),
                    "설치됨".to_string(),
                    "settings-look",
                    Command::new(
                        "core.settings-tab.nav",
                        serde_json::json!({"page": "installed"}),
                    ),
                )
                .count("3"),
            ],
        }];
        let search = Control {
            binder: binder.clone(),
            name: "search".into(),
            width: 120.,
            height: 28.,
        };
        div()
            .size_full()
            .flex()
            .items_start()
            .child(menu(
                binder,
                &drawn_pane,
                look(),
                &|_: &Command| Rc::new(|_: &mut Window, _: &mut App| {}) as Press,
                search,
                groups,
            ))
            .child(SettingsMenuCount::new("4", drawn_pane.parts))
            .into_any_element()
    });
    let item = text(&texts, "3").bounds();
    let alone = text(&texts, "4").bounds();
    assert_eq!(item.size.height, alone.size.height);
}

use soksak_workbench_gpuikit::components_controls::ControlsRowName;

/// The name line of a row is the text ControlsRowName of the spec at set-text and weight 550: a line that fills the label column of the
/// row, the row less its padding set-row-pad-x at each side, the gap set-row-gap and the control column set-control-w (.c-row and .c-ctl of
/// the design), is as wide and as high as the name drawn alone in a column of that width (docs/spec/settings.md#rows, F1987-7.34).
#[test]
fn the_name_of_a_row_is_controls_row_name() {
    let pane = pane();
    let row_pane = pane.clone();
    let (_, in_row) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |_| {
        div()
            .w(px(600.))
            .child(settings_row(
                &row_pane,
                "모서리",
                "",
                div().w(px(40.)).h(px(20.)),
                Vec::<AnyElement>::new(),
            ))
            .into_any_element()
    });
    let label = 600.
        - 2. * metric("set-row-pad-x")
        - metric("set-row-gap")
        - metric("set-control-w");
    let (_, alone) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |_| {
        div()
            .flex()
            .flex_col()
            .w(px(label))
            .child(ControlsRowName::new("모서리", pane.parts))
            .into_any_element()
    });
    let row = text(&in_row, "모서리").bounds();
    let name = text(&alone, "모서리").bounds();
    assert_eq!(
        (row.size.width, row.size.height),
        (name.size.width, name.size.height)
    );
}

/// The box of the rows of a section is ControlsBox of the spec, a group of the accessibility tree named after its section, as the page
/// and mygo name it (docs/spec/settings.md#rows, F1987-7.35).
#[gpui_kit::test]
fn the_box_of_a_section_is_a_group_named_after_the_section(app: &mut TestAppContext) {
    app.update(|cx| read_font_families(cx));
    let binder = Rc::new(Binder::default());
    let (_, cx) = app.add_window_view(|_, _| Page {
        binder: binder.clone(),
        draw: Box::new(|binder| {
            let pane = pane();
            let row = settings_row(
                &pane,
                "모서리",
                "",
                div().w(px(40.)).h(px(20.)),
                None::<AnyElement>,
            );
            div()
                .w(px(600.))
                .child(section(
                    binder,
                    &pane,
                    "look",
                    "모양",
                    "",
                    [(false, Line::row(row))],
                    Vec::<AnyElement>::new(),
                ))
                .into_any_element()
        }),
    });
    cx.simulate_resize(size(px(SHEET_WINDOW.0), px(SHEET_WINDOW.1)));
    cx.run_until_parked();
    let groups: Vec<Option<String>> = cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
        test_support::snapshots(window)
            .into_iter()
            .filter(|snapshot| snapshot.role() == Some(gpui_kit::Role::Group))
            .map(|snapshot| snapshot.label().map(str::to_string))
            .collect()
    });
    assert!(
        groups.contains(&Some("모양 카드".to_string())),
        "the groups are {groups:?}"
    );
}

/// The box of the rows of a Status is settingsStatusList of the spec, a list of the accessibility tree named by the label of its item,
/// as the page and mygo name it (docs/spec/settings.md#declarations, F1987-8.83).
#[gpui_kit::test]
fn the_box_of_a_status_is_a_list_named_by_its_item(app: &mut TestAppContext) {
    app.update(|cx| read_font_families(cx));
    let binder = Rc::new(Binder::default());
    let (_, cx) = app.add_window_view(|_, _| Page {
        binder: binder.clone(),
        draw: Box::new(|binder| {
            let lines = vec![StatusLine {
                state: "설치됨".into(),
                tone: Tone::Ok,
                label: "스킬".into(),
                path: "~/.claude/skills".into(),
                action: None,
            }];
            div()
                .w(px(600.))
                .child(status(binder, &look(), "연동 상태", lines))
                .into_any_element()
        }),
    });
    cx.simulate_resize(size(px(SHEET_WINDOW.0), px(SHEET_WINDOW.1)));
    cx.run_until_parked();
    let lists: Vec<Option<String>> = cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
        test_support::snapshots(window)
            .into_iter()
            .filter(|snapshot| snapshot.role() == Some(gpui_kit::Role::List))
            .map(|snapshot| snapshot.label().map(str::to_string))
            .collect()
    });
    assert_eq!(lists, [Some("연동 상태".to_string())]);
}

use soksak_workbench_gpuikit::components_settings::SettingsBackLink;

/// The back link of a plugin page is SettingsBackLink of the spec: the link in the head is as wide and as high as the link drawn alone
/// in a row at the line height of the pane, as every text of the tab takes it (docs/spec/settings.md), set-back-pad-y above and below its
/// line (docs/spec/settings.md#plugin-page, F1987-7.36).
#[test]
fn the_back_link_of_a_plugin_page_is_settings_back_link() {
    let pane = pane();
    let head_pane = pane.clone();
    let (in_head, _) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let back = BackLink {
            label: "목록".into(),
            press: Rc::new(|_, _| {}),
        };
        div()
            .w(px(900.))
            .child(page_head(
                binder,
                &head_pane,
                PageHead::plugin(back, "프로브", ""),
            ))
            .into_any_element()
    });
    let line = pane.line_height;
    let (alone, _) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        div()
            .flex()
            .flex_row()
            .w(px(900.))
            .line_height(gpui_kit::relative(line))
            .child(
                SettingsBackLink::new(
                    binder,
                    "core.settings-tab.back",
                    "목록",
                    "",
                    "settings-left",
                    pane.parts,
                )
                .on_press(Rc::new(|_, _| {})),
            )
            .into_any_element()
    });
    let head = bounds(&in_head, "core.settings-tab.back");
    let link = bounds(&alone, "core.settings-tab.back");
    assert_eq!(
        (head.size.width, head.size.height),
        (link.size.width, link.size.height)
    );
}

/// The side menu is SettingsMenu of the spec: in a window lower than its items it stays as high as the window and scrolls them, so the
/// search field on top keeps its place and the menu does not grow the tab (docs/spec/settings.md#menu, F1987-7.37).
#[test]
fn the_menu_is_settings_menu_and_scrolls_its_items_in_its_height() {
    let pane = pane();
    let (tree, _) = drawn(400., 160., move |binder| {
        let search = Control {
            binder: binder.clone(),
            name: "search".into(),
            width: 120.,
            height: 28.,
        };
        let items = (0..12)
            .map(|at| {
                MenuItem::new(
                    "core.settings-tab.nav",
                    format!("page-{at}"),
                    format!("페이지 {at}"),
                    "chevron",
                    Command::new(
                        "core.settings-tab.nav",
                        serde_json::json!({"page": format!("page-{at}")}),
                    ),
                )
            })
            .collect();
        div()
            .h(px(160.))
            .flex()
            .child(menu(
                binder,
                &pane,
                look(),
                &|_: &Command| Rc::new(|_: &mut Window, _: &mut App| {}) as Press,
                search,
                vec![MenuGroup {
                    label: "설정".into(),
                    items,
                }],
            ))
            .into_any_element()
    });
    let search = bounds(&tree, "search");
    let pad = declarations().length("set-menu-pad-y");
    assert_eq!(search.origin.y, pad);
}

/// An item of the menu is SettingsMenuItem of the spec: a button of the role button, as the page and mygo name it, whose end holds the
/// dot of an enabled plugin at the end of the item inside the padding u-4 (docs/spec/settings.md#menu, F1987-7.38).
#[test]
fn the_menu_item_is_settings_menu_item_with_its_end_at_the_end() {
    let pane = pane();
    let (tree, _) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |binder| {
        let search = Control {
            binder: binder.clone(),
            name: "search".into(),
            width: 120.,
            height: 28.,
        };
        let item = MenuItem::new(
            "core.settings-tab.plugin-item",
            "plugin:probe",
            "프로브",
            "chevron",
            Command::new(
                "core.settings-tab.plugin",
                serde_json::json!({"plugin": "probe"}),
            ),
        )
        .selected(true)
        .dot();
        div()
            .size_full()
            .flex()
            .child(menu(
                binder,
                &pane,
                look(),
                &|_: &Command| Rc::new(|_: &mut Window, _: &mut App| {}) as Press,
                search,
                vec![MenuGroup {
                    label: "플러그인".into(),
                    items: vec![item],
                }],
            ))
            .into_any_element()
    });
    let item = tree
        .iter()
        .find(|element| element.name == "core.settings-tab.plugin-item")
        .expect("the item is drawn");
    assert_eq!(item.role, Some("button"));
    let place = item.bounds.expect("an item in the layout");
    let dot = bounds(&tree, "core.settings-tab.dot");
    assert_eq!(
        dot.origin.x + dot.size.width,
        place.origin.x + place.size.width - px(metric("u-4"))
    );
}

/// Two sections without a title are two boxes: the box of each is keyed by the key of its section, so GPUI keeps one accessible group
/// for each and not one for both under the empty name (docs/spec/settings.md#controls, F1987-7.39). Each section is a group named after its
/// title too, settingsSection of the spec (F1987-31.07), keyed by its section, so the two untitled sections are two groups and their boxes
/// two more, each the last element of its own key.
#[gpui_kit::test]
fn two_sections_without_a_title_are_two_groups(app: &mut TestAppContext) {
    app.update(|cx| read_font_families(cx));
    let binder = Rc::new(Binder::default());
    let (_, cx) = app.add_window_view(|_, _| Page {
        binder: binder.clone(),
        draw: Box::new(|binder| {
            let pane = pane();
            let row = || {
                settings_row(
                    &pane,
                    "모서리",
                    "",
                    div().w(px(40.)).h(px(20.)),
                    None::<AnyElement>,
                )
            };
            div()
                .w(px(600.))
                .child(section(
                    binder,
                    &pane,
                    "first",
                    "",
                    "",
                    [(false, Line::row(row()))],
                    Vec::<AnyElement>::new(),
                ))
                .child(section(
                    binder,
                    &pane,
                    "second",
                    "",
                    "",
                    [(false, Line::row(row()))],
                    Vec::<AnyElement>::new(),
                ))
                .into_any_element()
        }),
    });
    cx.simulate_resize(size(px(SHEET_WINDOW.0), px(SHEET_WINDOW.1)));
    cx.run_until_parked();
    let groups: Vec<String> = cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
        let mut keys: Vec<String> = test_support::snapshots(window)
            .into_iter()
            .filter(|snapshot| {
                snapshot.role() == Some(gpui_kit::Role::Group)
                    && snapshot.label().unwrap_or("").is_empty()
            })
            .filter_map(|snapshot| match snapshot.path().last() {
                Some(ElementId::Name(name)) => Some(name.to_string()),
                _ => None,
            })
            .collect();
        keys.sort();
        keys
    });
    assert_eq!(
        groups,
        ["group:first", "group:second", "section:first", "section:second"],
        "two sections and their two boxes, each its own group"
    );
}

/// The row Requires of the page before installation is the line SettingsPluginNeeds of the required plugins, the .pl-v of the design
/// (`pluginPreviewC`): each name has its badge after it, and the next plugin stands after that badge on the same line, not under it
/// (docs/spec/settings.md#plugin-page).
#[test]
fn the_required_plugins_of_the_row_needs_stand_on_one_line() {
    let pane = pane();
    let (_, texts) = drawn(SHEET_WINDOW.0, SHEET_WINDOW.1, move |_| {
        div()
            .w(px(600.))
            .child(
                SettingsPluginNeeds::new(pane.parts)
                    .part(
                        SettingsPluginNeed::new(pane.parts)
                            .part(SettingsPluginNeedName::new("고스트", pane.parts))
                            .part(div().w(px(40.)).h(px(16.))),
                    )
                    .part(
                        SettingsPluginNeed::new(pane.parts)
                            .part(SettingsPluginNeedName::new("터미널", pane.parts))
                            .part(div().w(px(40.)).h(px(16.))),
                    ),
            )
            .into_any_element()
    });
    let first = text(&texts, "고스트").bounds();
    let second = text(&texts, "터미널").bounds();
    assert_eq!(
        second.origin.y, first.origin.y,
        "the second plugin stands under the first"
    );
    assert!(
        second.origin.x >= first.origin.x + first.size.width + px(40.) + px(metric("u-4")),
        "the second plugin does not stand after the badge of the first and u-4"
    );
}

/// The look preview draws its box, its cards, their heads, their bodies and the spans of the sample lines with the parts generated from
/// settings.json, in the frame look of the applied radius, gap and font, and sets no look of its own, as the page does
/// ([look](../../../docs/spec/settings.md#look), F1987-61.06).
#[test]
fn the_look_preview_draws_the_generated_preview_parts() {
    let look = PreviewLook::declared("midnight", "dark", 8., 0., "mono-d2coding", 15.)
        .expect("the declaration holds the look");
    let palette = look.look.palette;
    assert_eq!(
        (palette.r, palette.gap, palette.font, look.look.size),
        (px(8.), px(0.), "mono-d2coding", 15.)
    );
    let source = include_str!("../src/components_settings.rs");
    // look_preview draws its cards with preview_card, which stands just before it.
    let start = source.find("fn preview_card(").expect("preview_card");
    let at = source.find("pub fn look_preview(").expect("look_preview");
    let end = at + source[at..].find("\n}\n").expect("the end of look_preview");
    let drawn = &source[start..end];
    for part in [
        "SettingsPreview::new(",
        "SettingsPreviewCard::new(",
        "SettingsPreviewHead::new(",
        "CardHeadDot::new(",
        "SettingsPreviewBody::new(",
        "SettingsPreviewSpan::new(",
    ] {
        assert!(drawn.contains(part), "the look preview does not call {part}");
    }
    for setter in [
        ".bg(",
        ".border(",
        ".rounded(",
        ".gap(",
        ".p(",
        ".text_size(",
        ".text_color(",
        ".stack_font(",
    ] {
        assert!(!drawn.contains(setter), "the look preview sets the look {setter} itself");
    }
}
