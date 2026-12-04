//! The project tab components draw the column of the project tabs at the measures of their look and record its tabs, their close
//! controls and its add button with their roles and presses ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).

#[path = "support/frame.rs"]
mod frame;

use std::{cell::Cell, rc::Rc};

use frame::{draw, find, rect};
use gpui_kit::{Bounds, IntoElement, ParentElement, Styled, div, hsla, point, px, size};
use soksak_workbench_gpuikit::{
    binder::Press,
    components_projects::{
        Place, ProjectTab, ProjectsLook, column_tab, project_column, project_row,
    },
};

/// look is a fixture of the project tab look with the measures of the chrome metrics of the declarations at the base text size.
fn look() -> ProjectsLook {
    let grey = hsla(0., 0., 0.5, 1.);
    ProjectsLook {
        column_pad: 5.,
        column_gap: 4.,
        tabs_gap: 4.,
        tab_h: 36.,
        tab_pad: 4.,
        tab_x_inset: 2.,
        bar_x_pad: 3.,
        add_h: 24.,
        add_text: 14.,
        radius: 4.,
        text: 12.,
        border_width: 1.,
        chip_hover_mix: 0.1,
        card: grey,
        edge: grey,
        fg: grey,
        muted: grey,
    }
}

/// counted returns a press handler that adds step to count at each run.
fn counted(count: &Rc<Cell<usize>>, step: usize) -> Press {
    let count = count.clone();
    Rc::new(move |_, _| count.set(count.get() + step))
}

#[test]
fn the_column_holds_its_tabs_then_the_add_button_inside_its_padding() {
    let look = look();
    let presses = Rc::new(Cell::new(0));
    let tabs: Vec<ProjectTab> = ["alpha", "beta"]
        .into_iter()
        .map(|id| ProjectTab {
            id: id.into(),
            title: id.into(),
            color: look.fg,
            fill: look.card,
            open: counted(&presses, 1),
            close: counted(&presses, 10),
        })
        .collect();
    let add = counted(&presses, 100);
    let (binder, mut cx) = draw(move |binder| {
        div()
            .flex()
            .flex_row()
            .child(project_column(
                binder,
                64.,
                400.,
                Place::Left,
                &look,
                tabs.iter()
                    .map(|tab| column_tab(binder, tab, &look, None::<gpui_kit::Div>)),
                add.clone(),
            ))
            .into_any_element()
    });
    let column = find(&binder, "core.projects.column", 0);
    assert_eq!(column.role, None);
    assert_eq!(
        rect(&column),
        Bounds::new(point(px(0.), px(0.)), size(px(64.), px(400.)))
    );
    // A tab stands inside the padding, as wide as the column without its padding and its line, and tab-h high.
    let first = find(&binder, "core.project-tab", 0);
    assert_eq!(first.role, Some("button"));
    assert_eq!(
        rect(&first),
        Bounds::new(point(px(5.), px(5.)), size(px(64. - 10. - 1.), px(36.)))
    );
    let second = find(&binder, "core.project-tab", 1);
    assert_eq!(rect(&second).origin.y, px(5. + 36. + 4.));
    // The close control stands at the top right of its tab, inside the inset.
    let close = rect(&find(&binder, "core.project-tab.close", 1));
    assert_eq!(close.origin.y, px(5. + 36. + 4. + 2.));
    assert_eq!(close.origin.x + close.size.width, px(64. - 5. - 1. - 2.));
    let add = find(&binder, "core.project-tab.add", 0);
    assert_eq!(add.role, Some("button"));
    assert_eq!(
        rect(&add),
        Bounds::new(
            point(px(5.), px(5. + 2. * (36. + 4.))),
            size(px(64. - 10. - 1.), px(24.))
        )
    );
    cx.press(&second);
    cx.press(&find(&binder, "core.project-tab.close", 0));
    cx.press(&add);
    assert_eq!(presses.get(), 111);
}

#[test]
fn the_row_of_the_project_tabs_lays_its_children_in_one_line() {
    let look = look();
    let (binder, _cx) = draw(move |binder| {
        project_row(
            300.,
            31.,
            &look,
            [soksak_workbench_gpuikit::components_sidebar::Named::new(
                binder,
                "core.project-tab",
                div().w(px(40.)).h(px(20.)),
            )],
        )
        .into_any_element()
    });
    // The child stands inside the padding, below the line of the top edge.
    assert_eq!(
        rect(&find(&binder, "core.project-tab", 0)),
        Bounds::new(point(px(5.), px(1. + 5.)), size(px(40.), px(20.)))
    );
}
