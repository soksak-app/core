//! The components of the project home draw the launcher at the measures of their look and record the buttons of a row, the line of
//! no match and the path row with their roles and presses ([project home](../../../docs/spec/projects.md#project-home)).

#[path = "support/fonts.rs"]
mod fonts;
#[path = "support/frame.rs"]
mod frame;

use std::{cell::Cell, rc::Rc};

use frame::{draw, draw_in, find, rect};
use gpui_kit::{Bounds, IntoElement, ParentElement, Styled, div, point, px, size};
use soksak_workbench_gpuikit::{
    binder::Press,
    components::{FontStack, Look, Palette},
    components_home::{
        HomeLook, HomeProject, HomeRowPress, HomeRowState, home_frame, home_git_row, home_keys,
        home_list, home_no_results, home_path, home_row, is_git_address, mark_color, mark_hue,
    },
    declarations::declarations,
};

/// look is the look of the theme midnight in the dark scheme at the base text size.
fn look() -> HomeLook {
    HomeLook::declared(&Look {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: declarations().number("text-base"),
    })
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
            &look,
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
        })
        .collect();
    let (binder, mut cx) = draw(move |binder| {
        div()
            .w(px(600.))
            .child(home_list(
                &look,
                projects.iter().enumerate().map(|(index, project)| {
                    home_row(
                        binder,
                        project,
                        HomeRowState {
                            selected: index == 0,
                            separated: index > 0,
                        },
                        &look,
                        &press,
                        None::<gpui_kit::Div>,
                        (div(), div()),
                    )
                }),
            ))
            .into_any_element()
    });
    for name in ["core.home.open", "core.home.pin", "core.home.remove-ask"] {
        assert_eq!(find(&binder, name, 0).role, Some("button"), "{name}");
        assert_eq!(find(&binder, name, 1).role, Some("button"), "{name}");
    }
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
            .child(home_no_results(binder, "zeta", &look))
            .child(home_path(
                binder,
                "~/work",
                &look,
                open.clone(),
                div().w(px(40.)).h(px(24.)),
            ))
            .into_any_element()
    });
    let none = find(&binder, "core.home.no-results", 0);
    assert_eq!(rect(&none).size.width, px(600.));
    let path = find(&binder, "core.home.path", 0);
    assert_eq!(
        rect(&path).origin.y,
        rect(&none).origin.y + rect(&none).size.height
    );
    cx.press(&path);
    assert_eq!(presses.get(), 1);
}

#[test]
fn the_mark_of_an_id_takes_the_hue_of_the_design_hash() {
    assert_eq!(mark_hue("alpha"), 38);
    assert_eq!(mark_color("alpha", 0.42, 0.42), 0x98773e);
    assert_eq!(mark_hue("프로젝트"), 291);
    assert_eq!(mark_color("프로젝트", 0.42, 0.42), 0x8b3e98);
    // A code point outside the basic plane folds its first UTF-16 code unit.
    assert_eq!(mark_hue("a😀"), 44);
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
    let look = look();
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
    };
    draw_in(app, move |binder| {
        div()
            .w(px(600.))
            .child(home_list(
                &look,
                [home_row(
                    binder,
                    &project,
                    HomeRowState {
                        selected: false,
                        separated: false,
                    },
                    &look,
                    &press,
                    None::<gpui_kit::Div>,
                    (div(), div()),
                )],
            ))
            .child(home_git_row("git@host:alpha.git", &look, div()))
            .child(home_keys(&look, &[("Enter", "open")]))
            .into_any_element()
    });
    let mono = fonts.chosen(&FontStack::declared(
        declarations().font_stack("mono-system"),
    ));
    for text in ["/work/alpha", "git@host:alpha.git", "Enter"] {
        assert_eq!(fonts.line(text), mono, "{text}");
    }
    for text in ["alpha", "open"] {
        assert_ne!(fonts.line(text), mono, "{text}");
    }
}
