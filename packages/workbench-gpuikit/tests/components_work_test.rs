//! The work area components in a window of the GPUI test platform: the work area places the work beside the columns of the project
//! tabs and above their row, and the placeholder centers its line and its button
//! ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).

use std::rc::Rc;

use gpui_kit::{
    Bounds, Context, IntoElement, ParentElement, Pixels, Render, Styled, TestAppContext, Window,
    div, point, px, size,
};
use soksak_workbench_gpuikit::{
    binder::Binder,
    components::{Look, Palette},
    components_binder::{Bound, Root},
    components_work::{ProjectTabs, WorkParts, placeholder, work_area},
    declarations::declarations,
};

/// probe is an element that fills its room and records the name `name`.
fn probe(binder: &Rc<Binder>, name: &'static str) -> impl IntoElement {
    Bound::new(binder.clone(), name, div().size_full())
}

fn look() -> Look {
    Look {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
    }
}

struct Work {
    binder: Rc<Binder>,
    tabs: ProjectTabs,
}

impl Render for Work {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let binder = &self.binder;
        let tabs = self.tabs;
        let part =
            |width: Pixels, name| (width > px(0.)).then(|| probe(binder, name).into_any_element());
        Root::new(binder.clone()).child(work_area(
            px(800.),
            px(600.),
            tabs,
            WorkParts {
                work: probe(binder, "core.plane").into_any_element(),
                left: part(tabs.left, "core.projects.column"),
                right: part(tabs.right, "core.projects.column"),
                bottom: part(tabs.bottom, "core.project-tab"),
            },
        ))
    }
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Option<Bounds<Pixels>> {
    Some(Bounds::new(
        point(px(x), px(y)),
        size(px(width), px(height)),
    ))
}

fn draw(tabs: ProjectTabs) -> Vec<(String, Option<Bounds<Pixels>>)> {
    let binder = Rc::new(Binder::default());
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Work {
        binder: binder.clone(),
        tabs,
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    binder
        .tree()
        .iter()
        .map(|element| (element.name.to_string(), element.bounds))
        .collect()
}

#[test]
fn the_work_area_places_the_work_beside_the_columns_and_above_the_row_of_the_project_tabs() {
    assert_eq!(
        draw(ProjectTabs::default()),
        [("core.plane".to_string(), rect(0., 0., 800., 600.))]
    );
    assert_eq!(
        draw(ProjectTabs {
            left: px(120.),
            right: px(80.),
            bottom: px(30.),
        }),
        [
            ("core.projects.column".to_string(), rect(0., 0., 120., 570.)),
            ("core.plane".to_string(), rect(120., 0., 600., 570.)),
            (
                "core.projects.column".to_string(),
                rect(720., 0., 80., 570.)
            ),
            ("core.project-tab".to_string(), rect(0., 570., 800., 30.)),
        ]
    );
}

struct Placeholder {
    binder: Rc<Binder>,
}

impl Render for Placeholder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let binder = &self.binder;
        Root::new(binder.clone()).child(
            div().w(px(400.)).h(px(300.)).child(placeholder(
                &look(),
                "The plugin is not loaded.",
                Some(
                    Bound::new(
                        binder.clone(),
                        "core.card.placeholder-action",
                        div().w(px(60.)).h(px(20.)),
                    )
                    .into_any_element(),
                ),
            )),
        )
    }
}

#[test]
fn the_placeholder_centers_its_button_under_its_line() {
    let binder = Rc::new(Binder::default());
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Placeholder {
        binder: binder.clone(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let bounds = binder.tree()[0].bounds.expect("the button has no bounds");
    assert_eq!(bounds.origin.x, px(170.), "the button is not centered");
    // The line and the gap stand above the button, and the column of the two is centered in the height.
    let size = look().size;
    let line = size * declarations().number("line-height");
    let gap = f32::from(declarations().length("placeholder-gap")) + size;
    let top = (300. - (line + gap + 20.)) / 2. + line + gap;
    assert!(
        (f32::from(bounds.origin.y) - top).abs() < 1.,
        "the button stands at {:?}, not under the line at {top}",
        bounds.origin.y
    );
}
