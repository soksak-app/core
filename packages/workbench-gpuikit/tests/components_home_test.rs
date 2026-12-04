//! The components of the project home draw the launcher at the measures of their look and record the buttons of a row, the line of
//! no match and the path row with their roles and presses ([project home](../../../docs/spec/projects.md#project-home)).

#[path = "support/frame.rs"]
mod frame;

use std::{cell::Cell, rc::Rc};

use frame::{draw, find, rect};
use gpui_kit::{Bounds, IntoElement, ParentElement, Styled, div, hsla, point, px, size};
use soksak_workbench_gpuikit::{
    binder::Press,
    components_home::{
        HomeLook, HomeProject, HomeRowPress, HomeRowState, home_frame, home_list, home_no_results,
        home_path, home_row, is_git_address, mark_color, mark_hue,
    },
};

/// look is a fixture of the home look with the measures of the chrome metrics of the declarations at the base text size.
fn look() -> HomeLook {
    let grey = hsla(0., 0., 0.5, 1.);
    HomeLook {
        width: 660.,
        pad_top: 48.,
        pad_x: 24.,
        pad_bottom: 28.,
        gap: 12.,
        brand_gap: 10.,
        brand_below: 6.,
        text: 12.5,
        line_height: 1.45,
        search_h: 46.,
        search_icon_x: 14.,
        search_icon_y: 14.,
        search_icon: 16.,
        search_key_top: 14.,
        search_key_end: 12.,
        kbd_text: 11.,
        acts_gap: 6.,
        acts_h: 32.,
        list_r: 10.,
        group_pad_top: 8.,
        group_pad_x: 12.,
        group_pad_bottom: 4.,
        group_weight: 650.,
        text_xs: 11.,
        text_help: 11.5,
        row_min_h: 48.,
        row_pad_y: 7.,
        row_pad_end: 8.,
        row_pad_start: 12.,
        row_gap: 12.,
        name_text: 13.,
        name_gap: 6.,
        ra_gap: 2.,
        act_w: 24.,
        act_h: 24.,
        act_icon: 16.,
        confirm_mix: 0.08,
        control_text: 12.5,
        radius: 4.,
        border_width: 1.,
        mark: 28.,
        mark_r: 6.,
        mark_saturation: 0.42,
        mark_lightness: 0.42,
        mark_fg: grey,
        mark_text: 12.,
        empty_pad_y: 18.,
        empty_pad_x: 14.,
        empty_gap: 10.,
        foot_gap: 14.,
        foot_pad_y: 2.,
        foot_pad_x: 4.,
        kbd_r: 4.,
        kbd_pad_x: 4.,
        kbd_gap: 4.,
        mono: "Menlo".into(),
        bg1: grey,
        card: grey,
        rule: grey,
        edge: grey,
        fg: grey,
        fg2: grey,
        fg3: grey,
        muted: grey,
        acc_soft: grey,
        bg4: grey,
        no: grey,
    }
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
            [soksak_workbench_gpuikit::components_sidebar::Named::new(
                binder,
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
    assert_eq!(remove.size, size(px(24.), px(24.)));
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
