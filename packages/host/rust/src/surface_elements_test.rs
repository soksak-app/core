//! The native view elements of a window without a main page hold their views until the next frame after they left, and the start of
//! such a window sets no title bar of a page. The same cases run in the Go language host library (`src/surface_elements_test.go`).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use crate::framework::{AppHandle, Manager};
use crate::platform::Handle;
use crate::test_framework::{Fixture, FixtureFrontend, application_without_main_page};
use crate::windows::{NativeFailure, WindowData, Windows, register_records};

use super::{
    ElementViews, SurfaceElement, SurfaceElements, element_of, end_elements, publish, set_element,
    start_titlebar_step,
};

/// Records the views that an element retained and did not release, and the work that waits for the next frame, which the test runs
/// as the frame; failing makes the window present no frame.
#[derive(Default)]
struct Views {
    held: RefCell<Vec<Handle>>,
    frames: RefCell<Vec<Box<dyn FnOnce()>>>,
    failing: bool,
}

impl Views {
    fn held(&self) -> Vec<Handle> {
        self.held.borrow().clone()
    }

    /// Presents the next frame of the window.
    fn present(&self) {
        let frames: Vec<_> = self.frames.borrow_mut().drain(..).collect();
        for frame in frames {
            frame();
        }
    }
}

impl ElementViews for Views {
    fn retain(&self, view: Handle) -> Result<(), String> {
        self.held.borrow_mut().push(view);
        Ok(())
    }

    fn release(&self, view: Handle) -> Result<(), String> {
        let mut held = self.held.borrow_mut();
        let index = held
            .iter()
            .position(|held| *held == view)
            .expect("a view that is not held was released");
        held.remove(index);
        Ok(())
    }

    fn after_next_frame(&self, done: Box<dyn FnOnce()>) -> Result<(), String> {
        if self.failing {
            return Err("the window closed".to_string());
        }
        self.frames.borrow_mut().push(done);
        Ok(())
    }
}

fn views(failing: bool) -> Rc<Views> {
    Rc::new(Views {
        failing,
        ..Views::default()
    })
}

// contract: surface-layout.element-holds-its-views-until-the-next-frame
#[test]
fn an_element_holds_its_views_until_the_next_frame_after_it_left() {
    let elements = SurfaceElements::default();
    let views = views(false);
    let element = SurfaceElement { surface: 1, key: 2 };
    publish(&elements, "a", element, views.clone());
    assert_eq!(elements.get("a"), Some(element));
    publish(&elements, "a", SurfaceElement::NONE, views.clone());
    assert_eq!(
        elements.get("a"),
        None,
        "a frame still reads the element that left"
    );
    assert_eq!(
        views.held().len(),
        2,
        "a frame that drew before the element left may still name its views"
    );
    views.present();
    assert!(
        views.held().is_empty(),
        "the views are held after the next frame: {:?}",
        views.held()
    );
}

// contract: surface-layout.element-holds-its-views-until-the-next-frame
#[test]
fn an_element_of_a_new_view_page_replaces_the_one_of_the_ended_page() {
    let elements = SurfaceElements::default();
    let views = views(false);
    publish(
        &elements,
        "a",
        SurfaceElement { surface: 1, key: 2 },
        views.clone(),
    );
    publish(
        &elements,
        "a",
        SurfaceElement { surface: 1, key: 3 },
        views.clone(),
    );
    views.present();
    assert_eq!(views.held(), [1, 3]);
}

// A window without a main web view that presents no frame fails its settled presentation.
// contract: surface-layout.element-holds-its-views-until-the-next-frame
#[test]
fn an_element_releases_its_views_when_no_frame_can_follow() {
    let elements = SurfaceElements::default();
    let views = views(true);
    publish(
        &elements,
        "a",
        SurfaceElement { surface: 1, key: 2 },
        views.clone(),
    );
    publish(&elements, "a", SurfaceElement::NONE, views.clone());
    assert!(
        views.held().is_empty(),
        "{:?} are held after the window closed",
        views.held()
    );
}

// A closed window draws no frame that could still name the views of its elements, so its close removes each element and hands its
// views back after the frame that the window presents last.
// contract: surface-layout.element-holds-its-views-until-the-next-frame
#[test]
fn a_closed_window_releases_the_views_of_its_elements() {
    let elements = SurfaceElements::default();
    let views = views(false);
    publish(
        &elements,
        "a",
        SurfaceElement { surface: 1, key: 2 },
        views.clone(),
    );
    publish(
        &elements,
        "b",
        SurfaceElement { surface: 3, key: 0 },
        views.clone(),
    );
    end_elements(&elements, views.clone());
    assert_eq!(
        elements.get("a"),
        None,
        "a frame still reads the element of a closed window"
    );
    assert_eq!(
        elements.get("b"),
        None,
        "a frame still reads the element of a closed window"
    );
    assert_eq!(views.held().len(), 3, "the close waits for no frame");
    views.present();
    assert!(views.held().is_empty());
}

/// An application whose framework has a main page or none, with the records of the window "main".
fn registered(main_page: bool) -> (AppHandle, crate::framework::Window) {
    let app = if main_page {
        AppHandle::new(Arc::new(Fixture::default()))
    } else {
        application_without_main_page()
    };
    let windows = Windows::default();
    register_records(&windows, "main", Arc::new(WindowData::default()));
    app.manage(windows);
    let window = app.window_of(Arc::new(FixtureFrontend::named("main")));
    (app, window)
}

// contract: surface-layout.element-holds-its-views-until-the-next-frame
#[test]
fn a_window_with_a_main_page_has_no_elements() {
    let (_app, window) = registered(true);
    set_element(&window, "a", SurfaceElement { surface: 1, key: 0 });
    assert_eq!(
        element_of(&window, "a"),
        None,
        "a window with a main page has an element"
    );
}

// A quit closes the last window while the start of its workbench runs, so the title bar step of a start that reaches a closed window
// leaves the native window alone and names no window, with or without a main page.
// contract: application.window.closed-start-sets-no-title-bar
#[test]
fn a_start_that_reaches_a_closed_window_sets_no_title_bar() {
    for main_page in [true, false] {
        let result = start_titlebar_step(
            &serde_json::json!({"textSize": 2.0}),
            main_page,
            false,
            |_| Err(NativeFailure::Closed),
            |_| Err(NativeFailure::Closed),
        );
        assert_eq!(
            result,
            Err(crate::start::NO_WINDOW.to_string()),
            "the start of a closed window (main page {main_page})"
        );
    }
}

// A window without a main page has no first row to wait for: a window that shows no frame yet takes the row of the common settings at
// once, and the workbench gives each later row with its layout. A window that shows the last frame of its previous workbench keeps
// the title bar of that frame until the first screen of the new workbench, which gives its row with its layout; its start still
// checks the setting.
// contract: application.window.no-main-page-starts-without-the-page-title-bar
#[test]
fn a_window_without_a_main_page_starts_without_the_page_title_bar() {
    for shown in [false, true] {
        let heights = RefCell::new(Vec::new());
        let pages = RefCell::new(0);
        start_titlebar_step(
            &serde_json::json!({"textSize": 2.0}),
            false,
            shown,
            |height| {
                heights.borrow_mut().push(height);
                Ok(())
            },
            |_| {
                *pages.borrow_mut() += 1;
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(
            *pages.borrow(),
            0,
            "the start asked for the title bar of a main page"
        );
        let want: &[f64] = if shown { &[] } else { &[72.0] };
        assert_eq!(
            *heights.borrow(),
            want,
            "the start of a window that shows a frame {shown}"
        );
        let refused = start_titlebar_step(
            &serde_json::json!({"textSize": "2"}),
            false,
            shown,
            |_| Ok(()),
            |_| Ok(()),
        );
        assert_eq!(
            refused,
            Err("common setting textSize must be a number, not a string".to_string()),
            "the start of a window that shows a frame {shown}"
        );
    }
}
