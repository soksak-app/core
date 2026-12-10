//! The project tab components, the generated ProjectColumnTab chips of the spec in ProjectColumn, draw the column of the project tabs at the measures of their look and record its tabs, their close
//! controls and its add button with their roles and presses ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).

#[path = "support/frame.rs"]
mod frame;

use std::{cell::Cell, rc::Rc};

use frame::{draw, find, rect};
use gpui_kit::{Bounds, IntoElement, ParentElement, Styled, div, point, px, size};
use soksak_workbench_gpuikit::{
    binder::Press,
    components::{FrameLook, Palette},
    components_chrome::ChromeBarAdd,
    components_home::{ProjectColumn, ProjectColumnTab, ProjectColumnTabClose, ProjectRow},
    declarations::declarations,
};

/// look is the look of the theme midnight in the dark scheme at the base text size and the frame factor 1.
fn look() -> FrameLook {
    FrameLook {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: declarations().number("text-base"),
        frame: 1.,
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
    let (open, close) = (counted(&presses, 1), counted(&presses, 10));
    let add = counted(&presses, 100);
    let (binder, mut cx) = draw(move |binder| {
        div()
            .flex()
            .flex_row()
            .h(px(400.))
            .child(
                ProjectColumn::new(
                    binder,
                    "core.projects.column",
                    "프로젝트 탭",
                    "left",
                    look,
                )
                .children(["alpha", "beta"].into_iter().map(|id| {
                    ProjectColumnTab::new(binder, "core.project-tab", id, id, look)
                        .on_press(open.clone())
                        .close(ProjectColumnTabClose::new(
                            binder,
                            "core.project-tab.close",
                            close.clone(),
                            look,
                        ))
                }))
                .child(
                    ChromeBarAdd::new(binder, "core.project-tab.add", "+", "column", look)
                        .on_press(add.clone()),
                ),
            )
            .into_any_element()
    });
    let column = find(&binder, "core.projects.column", 0);
    assert_eq!(column.role, Some("group"));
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
    let facts = |name: &str, index: usize| {
        let element = find(&binder, name, index);
        (element.facts.text, element.facts.disabled)
    };
    assert_eq!(
        facts("core.project-tab", 1),
        (Some("beta".into()), Some(false))
    );
    assert_eq!(
        facts("core.project-tab.close", 1),
        (Some("✕".into()), Some(false))
    );
    assert_eq!(
        facts("core.project-tab.add", 0),
        (Some("+".into()), Some(false))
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
        div()
            .flex()
            .flex_col()
            .w(px(300.))
            .child(ProjectRow::new("프로젝트 탭", look).child(
                soksak_workbench_gpuikit::components_binder::Bound::new(
                    binder.clone(),
                    "core.project-tab",
                    div().w(px(40.)).h(px(20.)),
                ),
            ))
            .into_any_element()
    });
    // The child stands inside the padding, below the line of the top edge.
    assert_eq!(
        rect(&find(&binder, "core.project-tab", 0)),
        Bounds::new(point(px(5.), px(1. + 5.)), size(px(40.), px(20.)))
    );
}
