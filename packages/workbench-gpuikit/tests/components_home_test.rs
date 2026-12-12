//! The components of the project home draw the launcher at the measures of their look and record the buttons of a row, the line of
//! no match and the path row with their roles and presses ([project home](../../../docs/spec/projects.md#project-home)).

#[path = "support/fonts.rs"]
mod fonts;
#[path = "support/frame.rs"]
mod frame;
// The test uses a part of the shared window support.
#[allow(dead_code)]
#[path = "support/window.rs"]
mod window;

use std::{cell::Cell, rc::Rc};

use frame::{draw, draw_in, find, rect};
use gpui_kit::{
    Bounds, IntoElement, ParentElement, Styled, TestAppContext, base::test_support, div, point, px,
    size,
};
use soksak_workbench_gpuikit::{
    binder::Press,
    components::{FontStack, Look, Palette, hue, hue_color},
    components_controls::{Button, Variant},
    components_home::{
        HomeEntry, HomeEntryHint, HomeEntryValue, HomeFootCap, HomeKeys, HomeList, HomeLook,
        HomeNoResults, HomeProject, HomeRowPress, HomeRowState, HomeSearch, home_frame,
        is_git_address, project_line,
    },
    declarations::declarations,
};

/// base_look is the look of the window in the theme midnight in the dark scheme at the base text size.
fn base_look() -> Look {
    Look {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: declarations().number("text-base"),
    }
}

/// look is the home look of [`base_look`].
fn look() -> HomeLook {
    HomeLook::declared(&base_look())
}

/// counted returns a press handler that adds step to count at each run.
fn counted(count: &Rc<Cell<usize>>, step: usize) -> Press {
    let count = count.clone();
    Rc::new(move |_, _| count.set(count.get() + step))
}

#[test]
fn the_launcher_column_stands_at_the_home_width_inside_its_padding() {
    let look = look();
    let (binder, _cx) = draw(move |binder| {
        home_frame(
            1000.,
            700.,
            false,
            &look,
            HomeKeys {
                previous: Rc::new(|_, _| {}),
                next: Rc::new(|_, _| {}),
                open: Rc::new(|_, _| {}),
                confirm: None,
            },
            [soksak_workbench_gpuikit::components_binder::Bound::new(
                binder.clone(),
                "core.home.no-results",
                div().w_full().h(px(10.)),
            )],
        )
        .into_any_element()
    });
    // The column is centred in the frame at the home width, below the top padding.
    assert_eq!(
        rect(&find(&binder, "core.home.no-results", 0)),
        Bounds::new(
            point(px((1000. - 660.) / 2.), px(48.)),
            size(px(660.), px(10.))
        )
    );
}

/// launcher draws the launcher with the line of no match at width 1000 by 700, hidden while workspace holds.
fn launcher(workspace: bool) -> Rc<soksak_workbench_gpuikit::binder::Binder> {
    let look = look();
    let (binder, _cx) = draw(move |binder| {
        home_frame(
            1000.,
            700.,
            workspace,
            &look,
            HomeKeys {
                previous: Rc::new(|_, _| {}),
                next: Rc::new(|_, _| {}),
                open: Rc::new(|_, _| {}),
                confirm: None,
            },
            [soksak_workbench_gpuikit::components_binder::Bound::new(
                binder.clone(),
                "core.home.no-results",
                div().w_full().h(px(10.)),
            )],
        )
        .into_any_element()
    });
    binder
}

// The launcher hides on the work screen, as the page hides it under body[data-screen=workspace] (F1987-56.04): the screen of the
// home holds the flag of the body context of homeScreen, and a hidden screen lays out none of its items.
#[test]
fn the_launcher_hides_on_the_work_screen() {
    let shown = launcher(false);
    assert!(find(&shown, "core.home.no-results", 0).bounds.is_some());
    let hidden = launcher(true);
    assert!(
        hidden
            .tree()
            .iter()
            .all(|element| element.name != "core.home.no-results"),
        "the launcher draws its items on the work screen"
    );
}

#[test]
fn a_row_records_its_name_pin_and_remove_buttons_with_their_presses() {
    let look = look();
    let presses = Rc::new(Cell::new(0));
    let press = HomeRowPress {
        open: counted(&presses, 1),
        pin: counted(&presses, 10),
        remove: counted(&presses, 100),
    };
    let projects: Vec<HomeProject> = ["alpha", "beta"]
        .into_iter()
        .map(|id| HomeProject {
            id: id.into(),
            title: id.into(),
            root: format!("/work/{id}").into(),
            pinned: false,
            spaces: 2,
            day: "어제".into(),
            missing: false,
            broken: false,
        })
        .collect();
    let (binder, mut cx) = draw(move |binder| {
        div()
            .w(px(600.))
            .child(
                HomeList::new(binder, "core.home.list", "프로젝트", look.frame).children(
                    projects.iter().enumerate().map(|(index, project)| {
                        project_line(
                            binder,
                            project,
                            HomeRowState {
                                selected: index == 0,
                                separated: index > 0,
                            },
                            &look,
                            &press,
                            None::<gpui_kit::Div>,
                        )
                    }),
                ),
            )
            .into_any_element()
    });
    for name in ["core.home.open", "core.home.pin", "core.home.remove-ask"] {
        assert_eq!(find(&binder, name, 0).role, Some("button"), "{name}");
        assert_eq!(find(&binder, name, 1).role, Some("button"), "{name}");
    }
    let facts = |name: &str, index: usize| {
        let element = find(&binder, name, index);
        (element.facts.text, element.facts.disabled)
    };
    assert_eq!(
        facts("core.home.open", 1),
        (Some("beta".into()), Some(false))
    );
    assert_eq!(
        facts("core.home.pin", 1),
        (Some("beta 위에 고정".into()), Some(false))
    );
    // A row button is the action size and stands at the end of its row, inside the end padding of the row and the list line.
    let remove = rect(&find(&binder, "core.home.remove-ask", 0));
    let row_look = crate::look();
    assert_eq!(remove.size, size(px(row_look.act_w), px(row_look.act_h)));
    assert_eq!(remove.origin.x + remove.size.width, px(600. - 1. - 8.));
    let pin = rect(&find(&binder, "core.home.pin", 0));
    assert_eq!(pin.origin.x + pin.size.width + px(2.), remove.origin.x);
    // The second row starts below the first row and its rule line; a row is at least the row height.
    let first = rect(&find(&binder, "core.home.pin", 0));
    let second = rect(&find(&binder, "core.home.pin", 1));
    assert!(
        second.origin.y - first.origin.y >= px(48.),
        "the rows overlap"
    );
    cx.press(&find(&binder, "core.home.open", 1));
    cx.press(&find(&binder, "core.home.pin", 1));
    cx.press(&find(&binder, "core.home.remove-ask", 0));
    assert_eq!(presses.get(), 111);
}

#[test]
fn the_lines_that_stand_in_for_rows_record_their_names() {
    let look = look();
    let presses = Rc::new(Cell::new(0));
    let open = counted(&presses, 1);
    let (binder, mut cx) = draw(move |binder| {
        div()
            .w(px(600.))
            .child(
                HomeNoResults::new("“zeta”와 맞는 프로젝트가 없다.", look.frame)
                    .named(binder, "core.home.no-results"),
            )
            .child(
                HomeEntry::new(look.frame)
                    .child(HomeEntryHint::new("이 경로를 프로젝트로 연다:", look.frame))
                    .child(HomeEntryValue::new("~/work", look.frame))
                    .child(
                        Button::new(binder, "core.home.path", "열기", base_look())
                            .variant(Variant::Primary)
                            .on_press(open.clone()),
                    ),
            )
            .into_any_element()
    });
    let none = find(&binder, "core.home.no-results", 0);
    assert_eq!(rect(&none).size.width, px(600.));
    assert_eq!(
        none.facts.text.as_deref(),
        Some("“zeta”와 맞는 프로젝트가 없다.")
    );
    let path = find(&binder, "core.home.path", 0);
    assert_eq!(path.role, Some("button"), "the open button of the path row");
    assert!(
        rect(&path).origin.y > rect(&none).origin.y + rect(&none).size.height,
        "the path row follows the line of no match"
    );
    assert!(rect(&path).right() <= px(600.));
    cx.press(&path);
    assert_eq!(presses.get(), 1);
}

#[test]
fn the_mark_of_an_id_takes_the_hue_of_the_design_hash() {
    assert_eq!(hue("alpha"), 38);
    assert_eq!(hue_color("alpha", 0.42, 0.42), gpui_kit::rgb(0x98773e));
    assert_eq!(hue("프로젝트"), 291);
    assert_eq!(hue_color("프로젝트", 0.42, 0.42), gpui_kit::rgb(0x8b3e98));
    // A code point outside the basic plane folds its first UTF-16 code unit.
    assert_eq!(hue("a😀"), 44);
}

#[test]
fn a_git_address_is_known_by_its_scheme_or_its_ending() {
    for query in [
        "https://host/repo",
        "http://host/repo",
        "ssh://host/repo",
        "git@host:repo",
        "repo.git",
    ] {
        assert!(is_git_address(query), "{query}");
    }
    for query in ["~/work", "/work", "alpha"] {
        assert!(!is_git_address(query), "{query}");
    }
}

/// The path of a row, a git address and the keys of the key hint line take the mono font of the home, the stack of the declared font
/// mono-system, in the family and the fallbacks that the stack takes over the families of the text system; the name of a row and the
/// label of a key stay in the font of the window (`.ln-path`, `.ln-foot kbd` of the design).
#[test]
fn the_path_the_address_and_the_keys_take_the_mono_font() {
    // The theme forest draws in sans-system: the mono-system font of midnight reads the system mono font as ui-mono-font does on
    // macOS (genericFonts), so only a sans theme tells the font of the window from ui-mono-font.
    let look = HomeLook::declared(&Look {
        palette: Palette::declared("forest", "dark").unwrap(),
        size: declarations().number("text-base"),
    });
    let (app, fonts) = fonts::app(&["Menlo", "SFMono-Regular"]);
    let press = HomeRowPress {
        open: counted(&Rc::new(Cell::new(0)), 1),
        pin: counted(&Rc::new(Cell::new(0)), 1),
        remove: counted(&Rc::new(Cell::new(0)), 1),
    };
    let project = HomeProject {
        id: "alpha".into(),
        title: "alpha".into(),
        root: "/work/alpha".into(),
        pinned: false,
        spaces: 2,
        day: "day".into(),
        missing: false,
        broken: false,
    };
    draw_in(app, move |binder| {
        div()
            .w(px(600.))
            .child(
                HomeList::new(binder, "core.home.list", "프로젝트", look.frame).children([
                    project_line(
                        binder,
                        &project,
                        HomeRowState {
                            selected: false,
                            separated: false,
                        },
                        &look,
                        &press,
                        None::<gpui_kit::Div>,
                    ),
                ]),
            )
            .child(
                HomeEntry::new(look.frame)
                    .child(HomeEntryValue::new("git@host:alpha.git", look.frame))
                    .child(div()),
            )
            .child(HomeFootCap::new("Enter", look.frame))
            .into_any_element()
    });
    // The path, the address and the keys are in ui-mono-font of the spec (homeEntryValue, homeFootCap), not in the mono-system
    // font of the settings.
    let mono = fonts.chosen(&FontStack::declared(declarations().token("ui-mono-font")));
    for text in ["/work/alpha", "git@host:alpha.git", "Enter"] {
        assert_eq!(fonts.line(text), mono, "{text}");
    }
    for text in ["alpha", "day"] {
        assert_ne!(fonts.line(text), mono, "{text}");
    }
}

/// A row whose folder the host cannot read marks it with the line Folder cannot be opened under the path, a row whose stored layout fails
/// with the line Layout cannot be opened, and a row of a readable folder and layout shows no such line (`.home-row__missing`,
/// [persistence](../../../docs/spec/projects.md#persistence)).
#[test]
fn a_row_whose_folder_is_missing_marks_it_under_the_path() {
    for (missing, broken) in [(false, false), (true, false), (false, true)] {
        let look = look();
        let (app, fonts) = fonts::app(&[]);
        let press = HomeRowPress {
            open: counted(&Rc::new(Cell::new(0)), 1),
            pin: counted(&Rc::new(Cell::new(0)), 1),
            remove: counted(&Rc::new(Cell::new(0)), 1),
        };
        let project = HomeProject {
            id: "alpha".into(),
            title: "alpha".into(),
            root: "/work/alpha".into(),
            pinned: false,
            spaces: 2,
            day: "day".into(),
            missing,
            broken,
        };
        draw_in(app, move |binder| {
            HomeList::new(binder, "core.home.list", "프로젝트", look.frame)
                .children([project_line(
                    binder,
                    &project,
                    HomeRowState {
                        selected: false,
                        separated: false,
                    },
                    &look,
                    &press,
                    None::<gpui_kit::Div>,
                )])
                .into_any_element()
        });
        assert_eq!(
            fonts.laid("폴더를 열 수 없음"),
            missing,
            "missing {missing}"
        );
        assert_eq!(
            fonts.laid("레이아웃을 열 수 없음"),
            broken,
            "broken {broken}"
        );
        assert!(fonts.laid("/work/alpha"), "the path stays");
    }
}

/// The search field of the home is the design `.ln-search` drawn from the spec: the box core.home.search-box, home-search-h high over
/// the width of the column, holds the icon, the bare field core.home.search and the key hint of core.home.search.focus in set-text-kbd
/// ([project home](../../../docs/spec/projects.md#project-home), F1987-7.88). An element request sets the text of the field, whose one
/// input starts after the icon.
#[gpui_kit::test]
fn the_home_search_is_the_generated_box_of_the_home_measures(app: &mut TestAppContext) {
    let (binder, input_states, cx) = window::draw(app, (1, 660.), |binder, inputs| {
        vec![
            HomeSearch::new(binder, &inputs[0], base_look())
                .key("Ctrl+O")
                .into_any_element(),
        ]
    });
    let boxes = window::named(&binder, "core.home.search-box");
    assert_eq!(boxes.len(), 1);
    assert_eq!(boxes[0].role, Some("group"));
    let frame = boxes[0].bounds.expect("the box in the layout");
    let length = |name: &str| f32::from(declarations().length(name));
    assert_eq!(frame.size, size(px(660.), px(length("home-search-h"))));
    let fields = window::named(&binder, "core.home.search");
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].role, Some("textbox"));
    assert_eq!(fields[0].facts.disabled, Some(false));
    let value = fields[0].value.clone().expect("the field takes a value");
    cx.update(|window, cx| value("~/code", window, cx));
    cx.run_until_parked();
    let inputs: Vec<_> = cx.update(|window, cx| {
        test_support::begin_frame(window);
        window.refresh();
        window.draw(cx).clear(cx);
        test_support::snapshots(window)
            .into_iter()
            .filter(|snapshot| snapshot.path().last() == Some(&"input-state".into()))
            .map(|snapshot| snapshot.bounds())
            .collect()
    });
    assert_eq!(text_of(cx, &input_states[0]), "~/code");
    // The one input of the field starts after the edge, the start padding home-search-pad-start, the icon and the gap
    // home-search-gap: 40 from the outer edge, the text start of the design (.ln-search input, padding-left 40 in a border box).
    assert_eq!(inputs.len(), 1, "the field holds one input: {inputs:?}");
    let edge = f32::from(Palette::declared("midnight", "dark").unwrap().bw);
    assert_eq!(
        inputs[0].origin.x,
        frame.origin.x
            + px(edge
                + length("home-search-pad-start")
                + length("home-search-icon")
                + length("home-search-gap"))
    );
}

/// text_of returns the text of the input state state.
fn text_of(
    cx: &mut gpui_kit::VisualTestContext,
    state: &gpui_kit::Entity<gpui_kit::base::input::InputState>,
) -> String {
    cx.update(|_, cx| state.read(cx).value().to_string())
}
