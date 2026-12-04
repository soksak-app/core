//! Tests of the Linux implementation of the GPUI framework adapter on an X11 display. GTK and GPUI run on the main thread of
//! the process, so this target runs its tests there through the runner of tests/support. The target exists on every system,
//! because Cargo declares a test target for all of them, and holds its tests only on Linux, where `make test-gpuikit-linux`
//! runs it under Xvfb.

#[cfg(target_os = "linux")]
#[path = "../../support/main_thread.rs"]
mod main_thread;

#[cfg(target_os = "linux")]
use gpui_kit as gpui;
#[cfg(target_os = "linux")]
use gpui_kit::AppContext as _;

/// What the window of the test reported: the GPU of GPUI and the message of the page of the web view.
#[cfg(target_os = "linux")]
#[derive(Default)]
struct Report {
    gpu: Option<gpui::GpuSpecs>,
    message: Option<String>,
    error: Option<String>,
}

/// The size of the web view in the window, in logical pixels.
#[cfg(target_os = "linux")]
const VIEW: (f64, f64) = (320.0, 200.0);

/// The time limit of the test, after which it fails; the page answers within a second under Xvfb.
#[cfg(target_os = "linux")]
const LIMIT: std::time::Duration = std::time::Duration::from_secs(60);

/// The empty root view of the GPUI window.
#[cfg(target_os = "linux")]
struct Empty;

#[cfg(target_os = "linux")]
impl gpui::Render for Empty {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        gpui::div()
    }
}

// The display of this test has the default resolution of Xvfb, whose screen size in millimetres gives no 96 dots per inch, so
// a web view that takes the scale factor of the screen size has a size other than its logical size.
// contract: gpuikit.platform.linux-child-web-view-runs-in-the-gpui-window
#[cfg(target_os = "linux")]
fn a_child_web_view_of_the_gpui_window_loads_its_page_and_answers() -> Result<(), String> {
    use soksak_host_gpuikit::platform::linux;
    use std::cell::RefCell;
    use std::rc::Rc;

    let report = Rc::new(RefCell::new(Report::default()));
    let application = linux::application()?;
    let shared = Rc::clone(&report);
    application.run(move |cx: &mut gpui::App| {
        let report = shared;
        let fail = |report: &Rc<RefCell<Report>>, cx: &mut gpui::App, error: String| {
            report.borrow_mut().error = Some(error);
            cx.quit();
        };
        if let Err(error) = linux::start_main_context(cx) {
            return fail(&report, cx, error);
        }
        let bounds = gpui::Bounds {
            origin: gpui::Point::new(gpui::px(0.), gpui::px(0.)),
            size: gpui::Size::new(gpui::px(640.), gpui::px(480.)),
        };
        let window = cx.open_window(
            gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Empty),
        );
        let window = match window {
            Ok(window) => window,
            Err(error) => return fail(&report, cx, format!("open window: {error}")),
        };
        let (sender, mut answers) = futures::channel::mpsc::unbounded::<String>();
        let built = window.update(cx, |_, window, _| {
            report.borrow_mut().gpu = window.gpu_specs();
            let parent = linux::parent_window(window)?;
            let builder = wry::WebViewBuilder::new()
                .with_ipc_handler(move |request| {
                    // default: a receiver that ended keeps no answer, because the test already ended.
                    let _ = sender.unbounded_send(request.body().clone());
                })
                .with_html(
                    "<!doctype html><script>const report = () => \
                     window.ipc.postMessage(`${innerWidth}x${innerHeight}`); \
                     addEventListener('load', report); addEventListener('resize', report);</script>",
                );
            let bounds = wry::Rect {
                position: wry::dpi::LogicalPosition::new(10.0, 10.0).into(),
                size: wry::dpi::LogicalSize::new(VIEW.0, VIEW.1).into(),
            };
            linux::build_child(builder, &parent, bounds).map_err(|error| format!("child web view: {error}"))
        });
        let view = match built {
            Ok(Ok(view)) => view,
            Ok(Err(error)) => return fail(&report, cx, error),
            Err(error) => return fail(&report, cx, format!("window update: {error}")),
        };
        let limit = cx.background_executor().timer(LIMIT);
        let expected = format!("{}x{}", VIEW.0, VIEW.1);
        cx.spawn(async move |cx| {
            use futures::FutureExt as _;
            // The web process can lay out the page before the size of the placement reaches it, so the page reports its
            // size at its load and at each resize, and the test ends at the size of the placement or at the time limit.
            let settled = async {
                while let Some(answer) = futures::StreamExt::next(&mut answers).await {
                    let done = answer == expected;
                    report.borrow_mut().message = Some(answer);
                    if done {
                        return;
                    }
                }
            };
            futures::select! {
                _ = Box::pin(settled.fuse()) => {}
                _ = limit.fuse() => {
                    report.borrow_mut().error = Some(format!(
                        "the page did not report {expected} within {LIMIT:?}; its last report: {:?}",
                        report.borrow().message
                    ));
                }
            }
            drop(view);
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    let report = report.borrow();
    if let Some(error) = &report.error {
        return Err(error.clone());
    }
    let gpu = report
        .gpu
        .as_ref()
        .ok_or("GPUI gave no GPU of the window")?;
    println!(
        "gpu: {} / {} / {} (software: {})",
        gpu.device_name, gpu.driver_name, gpu.driver_info, gpu.is_software_emulated
    );
    // The checks declare the Mesa Vulkan software driver (lavapipe), whose driver name is llvmpipe; the GL adapter of wgpu
    // reports no driver name (docs/spec/hosts.md#linux-state).
    if gpu.driver_name != "llvmpipe" {
        return Err(format!(
            "GPUI renders with the driver {:?} ({}), not with the declared lavapipe",
            gpu.driver_name, gpu.driver_info
        ));
    }
    let expected = format!("{}x{}", VIEW.0, VIEW.1);
    match &report.message {
        Some(message) if *message == expected => Ok(()),
        other => Err(format!("the page answered {other:?}, expected {expected}")),
    }
}

/// Runs work with a child web view of a GPUI window on the main thread of a GPUI application and returns its answer.
#[cfg(target_os = "linux")]
fn with_child_web_view(
    work: impl FnOnce(&wry::WebView) -> Result<(), String> + 'static,
) -> Result<(), String> {
    use soksak_host_gpuikit::platform::linux;
    use std::cell::RefCell;
    use std::rc::Rc;

    let answer: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
    let application = linux::application()?;
    let shared = Rc::clone(&answer);
    application.run(move |cx: &mut gpui::App| {
        let answered = (|| {
            linux::start_main_context(cx)?;
            let window = cx
                .open_window(gpui::WindowOptions::default(), |_, cx| cx.new(|_| Empty))
                .map_err(|error| format!("open window: {error}"))?;
            window
                .update(cx, |_, window, _| {
                    let parent = linux::parent_window(window)?;
                    let bounds = wry::Rect {
                        position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(),
                        size: wry::dpi::LogicalSize::new(VIEW.0, VIEW.1).into(),
                    };
                    let builder = wry::WebViewBuilder::new().with_html("<!doctype html>");
                    let view = linux::build_child(builder, &parent, bounds)
                        .map_err(|error| format!("child web view: {error}"))?;
                    work(&view)
                })
                .map_err(|error| format!("window update: {error}"))?
        })();
        *shared.borrow_mut() = Some(answered);
        // The event loop of GPUI starts after this callback, so the quit runs in a task of that loop.
        cx.spawn(async move |cx| cx.update(|cx| cx.quit())).detach();
    });
    // default: an application that ended before its start callback ran gave no answer, which is the failure of the test.
    answer
        .borrow_mut()
        .take()
        .unwrap_or_else(|| Err("the application ended before it started".to_string()))
}

// The shared native library finds the main web view in the widget tree of the window that it receives, so the window that the
// adapter gives the host library is the GtkWindow that wry made for the container of the web view, not the X window of GPUI.
// contract: gpuikit.platform.linux-main-web-view-registers-its-gtk-window
#[cfg(target_os = "linux")]
fn the_main_web_view_registers_the_gtk_window_that_holds_it() -> Result<(), String> {
    with_child_web_view(|view| {
        // The library answers the registration only after it found the web view in the tree of the window and registered it
        // as the main web view of that window.
        soksak_host_gpuikit::platform::linux::register_main(view).map(drop)
    })
}

// GTK gives an event of a GdkWindow to the widget that is registered on it, so the GtkWindow that wry made around the X window
// of the container must be that widget: the focus change that the shared native library sends for the virtual key window,
// and the keys of the window, arrive only then.
// contract: gpuikit.platform.linux-container-window-takes-focus
#[cfg(target_os = "linux")]
fn the_gtk_window_of_the_container_takes_the_focus_of_its_x_window() -> Result<(), String> {
    use gtk::glib::translate::ToGlibPtr as _;
    use gtk::prelude::*;
    use soksak_host_gpuikit::platform::linux;

    with_child_web_view(|view| {
        let host_window = linux::register_main(view)?;
        // SAFETY: register_main returned the address of the GtkWindow that the web view holds while it lives.
        let window: gtk::Window = unsafe {
            gtk::glib::translate::from_glib_none(host_window as *mut gtk::ffi::GtkWindow)
        };
        let gdk_window = window
            .window()
            .ok_or("the GtkWindow of the container has no GdkWindow")?;
        let gdk_pointer: *mut gtk::gdk::ffi::GdkWindow = gdk_window.to_glib_none().0;
        let mut owner: gtk::glib::ffi::gpointer = std::ptr::null_mut();
        // SAFETY: gdk_window_get_user_data writes one pointer into owner for a live GdkWindow.
        unsafe { gtk::gdk::ffi::gdk_window_get_user_data(gdk_pointer, &mut owner) };
        if owner != host_window {
            return Err(format!(
                "the GdkWindow of the X window gives its events to {owner:?}, not to its GtkWindow {host_window:?}"
            ));
        }
        // SAFETY: the event is a new focus-change event that holds its own reference of the window and is freed after GTK
        // handled it; gtk_main_do_event runs on the main thread of GTK, which runs this callback.
        unsafe {
            let event = gtk::gdk::ffi::gdk_event_new(gtk::gdk::ffi::GDK_FOCUS_CHANGE);
            let focus = event as *mut gtk::gdk::ffi::GdkEventFocus;
            (*focus).window = gtk::glib::gobject_ffi::g_object_ref(gdk_pointer as *mut _) as *mut _;
            (*focus).send_event = 1;
            (*focus).in_ = 1;
            gtk::ffi::gtk_main_do_event(event);
            gtk::gdk::ffi::gdk_event_free(event);
        }
        if !window.is_active() {
            return Err(
                "the focus change of the X window did not make its GtkWindow active".to_string(),
            );
        }
        Ok(())
    })
}

// The menu bar sits above the web view in the GtkWindow of the main web view; an item of the host runs its call when it is
// chosen and when the window receives its key.
// contract: gpuikit.platform.linux-menu-bar-runs-the-host-items
#[cfg(target_os = "linux")]
fn the_menu_bar_of_the_window_runs_the_items_of_the_host() -> Result<(), String> {
    use gtk::prelude::*;
    use soksak_host::menu::{Menu, MenuItem};
    use soksak_host_gpuikit::platform::linux;
    use std::sync::{Arc, Mutex, PoisonError};

    with_child_web_view(|view| {
        let host_window = linux::register_main(view)?;
        // SAFETY: register_main returned the address of the GtkWindow that the web view holds while it lives.
        let window: gtk::Window = unsafe {
            gtk::glib::translate::from_glib_none(host_window as *mut gtk::ffi::GtkWindow)
        };
        let chosen = Arc::new(Mutex::new(Vec::<String>::new()));
        let sink = Arc::clone(&chosen);
        linux::menu::set_menu(
            vec![Menu {
                id: "file",
                title: Some("File".to_string()),
                items: vec![MenuItem::Command {
                    id: "core.settings.open",
                    title: "Settings".to_string(),
                    key: Some("cmd+,"),
                }],
            }],
            // default: a poisoned lock still holds the list, which the test reads after the calls.
            move |id| {
                sink.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(id.to_string())
            },
        )?;
        let container = window
            .child()
            .and_then(|child| child.downcast::<gtk::Box>().ok())
            .ok_or("the window holds no box")?;
        let children = container.children();
        let bar = children
            .first()
            .and_then(|child| child.clone().downcast::<gtk::MenuBar>().ok())
            .ok_or("the first child of the box is not a menu bar")?;
        // The registration of the main web view puts it into the window composition, a GtkOverlay that takes its place in the
        // box (docs/spec/hosts.md#linux-state), so the page is the web view or the overlay that holds it.
        let web_view = children
            .iter()
            .find(|child| {
                child.is::<webkit2gtk::WebView>()
                    || (*child)
                        .clone()
                        .downcast::<gtk::Overlay>()
                        .ok()
                        .and_then(|overlay| overlay.child())
                        .is_some_and(|inner| inner.is::<webkit2gtk::WebView>())
            })
            .ok_or("the box holds no web view and no composition of one")?;
        // wry lays out the window only when it places the web view, so the menu bar has a place only when the adapter lays
        // the window out again after it added the bar.
        let (bar_place, view_place) = (bar.allocation(), web_view.allocation());
        if bar_place.height() <= 1 || view_place.y() != bar_place.y() + bar_place.height() {
            return Err(format!(
                "the menu bar lies at {:?} and the web view at {:?}, not the web view below the bar",
                (
                    bar_place.x(),
                    bar_place.y(),
                    bar_place.width(),
                    bar_place.height()
                ),
                (
                    view_place.x(),
                    view_place.y(),
                    view_place.width(),
                    view_place.height()
                ),
            ));
        }
        let file = bar
            .children()
            .first()
            .and_then(|item| item.clone().downcast::<gtk::MenuItem>().ok())
            .ok_or("the menu bar holds no menu")?;
        let item = file
            .submenu()
            .and_then(|menu| menu.downcast::<gtk::Menu>().ok())
            .and_then(|menu| menu.children().first().cloned())
            .and_then(|item| item.downcast::<gtk::MenuItem>().ok())
            .ok_or("the File menu holds no item")?;
        item.activate();
        let pressed = gtk::accel_groups_activate(
            &window,
            *gtk::gdk::keys::constants::comma,
            gtk::gdk::ModifierType::CONTROL_MASK,
        );
        if !pressed {
            return Err("the window has no accelerator for control and comma".to_string());
        }
        let chosen = chosen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if chosen != ["core.settings.open", "core.settings.open"] {
            return Err(format!(
                "the menu ran {chosen:?}, expected the settings item twice"
            ));
        }
        Ok(())
    })
}

// The desktop opens a link with the D-Bus call Open of org.freedesktop.Application under the application identifier; the test
// starts a private session bus and makes that call from a connection of its own, as a desktop does.
// contract: gpuikit.platform.linux-deep-links-arrive-through-the-session-bus
#[cfg(target_os = "linux")]
fn a_deep_link_arrives_through_the_open_call_of_the_session_bus() -> Result<(), String> {
    use gtk::gio;
    use gtk::glib;
    use gtk::prelude::*;
    use soksak_host_gpuikit::platform::linux::deep_links;
    use std::cell::RefCell;
    use std::rc::Rc;

    const ID: &str = "app.soksak.test.DeepLinks";
    const LINK: &str = "soksak://core/open?path=%2Ftmp";
    let bus = gio::TestDBus::new(gio::TestDBusFlags::NONE);
    bus.up();
    let ran = (|| {
        let received = Rc::new(RefCell::new(Vec::<String>::new()));
        let sink = Rc::clone(&received);
        let (_application, registration) =
            deep_links::register(ID, move |url| sink.borrow_mut().push(url))?;
        if registration != deep_links::Registration::Primary {
            return Err(format!(
                "the registration is {registration:?} on a bus of its own"
            ));
        }
        let address = bus.bus_address().ok_or("the private bus has no address")?;
        let desktop = gio::DBusConnection::for_address_sync(
            &address,
            gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
                | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
            None,
            gio::Cancellable::NONE,
        )
        .map_err(|error| format!("the desktop connection: {error}"))?;
        let parameters = (
            vec![LINK.to_string()],
            std::collections::HashMap::<String, glib::Variant>::new(),
        )
            .to_variant();
        let replied: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
        let reply = Rc::clone(&replied);
        desktop.call(
            Some(ID),
            "/app/soksak/test/DeepLinks",
            "org.freedesktop.Application",
            "Open",
            Some(&parameters),
            None,
            gio::DBusCallFlags::NONE,
            LIMIT.as_millis() as i32,
            gio::Cancellable::NONE,
            move |result| {
                *reply.borrow_mut() = Some(result.map(|_| ()).map_err(|error| error.to_string()));
            },
        );
        let context = glib::MainContext::default();
        while replied.borrow().is_none() {
            context.iteration(true);
        }
        let reply = replied.borrow_mut().take();
        reply.ok_or("the Open call gave no reply")??;
        let received = received.borrow();
        if *received != [LINK] {
            return Err(format!(
                "the application received {received:?}, expected [{LINK}]"
            ));
        }
        Ok(())
    })();
    bus.down();
    ran
}

fn main() {
    #[cfg(target_os = "linux")]
    main_thread::run(&[
        (
            "a_child_web_view_of_the_gpui_window_loads_its_page_and_answers",
            a_child_web_view_of_the_gpui_window_loads_its_page_and_answers,
        ),
        (
            "the_main_web_view_registers_the_gtk_window_that_holds_it",
            the_main_web_view_registers_the_gtk_window_that_holds_it,
        ),
        (
            "the_gtk_window_of_the_container_takes_the_focus_of_its_x_window",
            the_gtk_window_of_the_container_takes_the_focus_of_its_x_window,
        ),
        (
            "the_menu_bar_of_the_window_runs_the_items_of_the_host",
            the_menu_bar_of_the_window_runs_the_items_of_the_host,
        ),
        (
            "a_deep_link_arrives_through_the_open_call_of_the_session_bus",
            a_deep_link_arrives_through_the_open_call_of_the_session_bus,
        ),
    ]);
}
