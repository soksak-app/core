//! The window facts, the on-screen state, the window numbers, the display list, the move, the order, the hit test, the refresh
//! rate, the full screen request and the colour space of the Linux module (src/platform/linux/window.rs) against real
//! GTK windows on the X server.

use super::gtk_window::TestWindow;

#[cfg(feature = "diagnostics")]
/// The framework window of a real GtkWindow, as the framework adapter gives it to the host.
fn framework_window(window: &TestWindow) -> soksak_host::framework::Window {
    use soksak_host::framework::AppHandle;
    use soksak_host_test_support::test_framework::{Fixture, FixtureFrontend};
    use std::sync::Arc;

    let app = AppHandle::new(Arc::new(Fixture::default()));
    app.window_of(Arc::new(FixtureFrontend::with_native(window.window, Ok(0))))
}

// The facts of a window are read in two parts: the GTK facts on the main thread and the stacking order from the X server after
// the main-thread step. A window that GTK has not realized has no facts, and a read that is dropped unfinished releases its facts.
// contract: platform.linux.window-facts-are-the-answers-of-the-library
pub fn the_facts_of_a_window_are_read_in_two_parts() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    let read = platform.window_facts_begin(window.window)?;
    let facts = platform.window_facts_finish(read)?;
    if !facts.is_object() || facts.get("order").is_none() {
        return Err(format!("the facts hold no order of the window: {facts}"));
    }
    let dropped = platform.window_facts_begin(window.window)?;
    drop(dropped);
    let unrealized = TestWindow::new(40, 40);
    match platform.window_facts_begin(unrealized.window) {
        Err(error) if error.starts_with("window state: ") => Ok(()),
        Err(error) => Err(format!(
            "the facts of an unrealized window failed with {error:?}"
        )),
        Ok(_) => Err("the facts of an unrealized window were read".into()),
    }
}

// A window is on screen while the X server shows it, and not after it was hidden.
pub fn a_window_is_on_screen_while_it_is_shown() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    if !platform.window_on_screen(window.window)? {
        return Err("a shown window is not on screen".into());
    }
    window.hide();
    if platform.window_on_screen(window.window)? {
        return Err("a hidden window is on screen".into());
    }
    match platform.window_on_screen(0) {
        Err(error) => (error == "window on screen: the window is gone")
            .then_some(())
            .ok_or(format!("the window 0 failed with {error:?}")),
        Ok(on_screen) => Err(format!("the window 0 answered {on_screen}")),
    }
}

// The window numbers are the X window of the window first and then the X windows of its transient windows; a window without an X
// window has none, which is an error.
#[cfg(feature = "diagnostics")]
pub fn the_window_numbers_name_the_window_and_its_transient_windows() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    let dialog = TestWindow::new(80, 80);
    dialog.transient_for(&window);
    dialog.show();
    let numbers = platform.window_numbers(&framework_window(&window))?;
    if numbers != vec![window.number(), dialog.number()] {
        return Err(format!(
            "the numbers {numbers:?} are not the window {} and its dialog {}",
            window.number(),
            dialog.number()
        ));
    }
    let unrealized = TestWindow::new(40, 40);
    match platform.window_numbers(&framework_window(&unrealized)) {
        Err(error) if error.starts_with("window numbers: ") => Ok(()),
        other => Err(format!("an unrealized window answered {other:?}")),
    }
}

// The display list is the monitors of GDK; the screen of Xvfb is one monitor of 1280 x 800 at the origin.
// contract: platform.linux.window-facts-are-the-answers-of-the-library
pub fn the_display_list_holds_the_monitors_of_the_x_server() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let screens = platform.screens()?;
    let first = screens
        .as_array()
        .and_then(|list| list.first())
        .ok_or(format!("the display list holds no display: {screens}"))?;
    let measure = |name: &str| first.get(name).and_then(serde_json::Value::as_f64);
    if (
        measure("x"),
        measure("y"),
        measure("width"),
        measure("height"),
    ) != (Some(0.0), Some(0.0), Some(1280.0), Some(800.0))
        || !first
            .get("visible")
            .is_some_and(serde_json::Value::is_object)
    {
        return Err(format!(
            "the first display is not the screen of Xvfb: {first}"
        ));
    }
    Ok(())
}

// A window moves to the position of the request, and the raise and the lower order a shown window and refuse a hidden one.
// contract: platform.linux.window-move-and-order-go-through-the-library
pub fn a_window_moves_and_is_ordered_through_the_library() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    platform.move_window(window.window, 200.0, 150.0)?;
    super::gtk_window::wait_until(|| {
        let facts = platform
            .window_facts_begin(window.window)
            .and_then(|read| platform.window_facts_finish(read));
        match facts {
            Ok(facts) => {
                (facts["frame"]["x"] == 200 && facts["frame"]["y"] == 150).then_some(Ok(()))
            }
            Err(error) => Some(Err(error)),
        }
    })?;
    platform.raise_window(window.window)?;
    platform.lower_window(window.window)?;
    window.hide();
    if platform.raise_window(window.window).is_ok() || platform.lower_window(window.window).is_ok()
    {
        return Err("a hidden window was ordered".into());
    }
    if platform.move_window(0, 0.0, 0.0).is_ok() {
        return Err("the window 0 moved".into());
    }
    Ok(())
}

// The hit test answers the deepest widget at the point with its frame in window coordinates; a window without a web view has
// none in the chain, and the window 0 has no hit.
// contract: platform.linux.window-facts-are-the-answers-of-the-library
pub fn the_hit_test_answers_the_widget_at_the_point() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    let found = platform.hit(window.window, 10.0, 10.0)?;
    if !found.chain.is_empty()
        || !found.identifier.is_empty()
        || found.view_class.as_deref() != Some("GtkFixed")
        || found.view_frame != Some((0.0, 0.0, 320.0, 200.0))
    {
        return Err(format!(
            "the hit is {:?} {:?} {:?} {:?}, want no web view and the GtkFixed of 320 x 200",
            found.chain, found.identifier, found.view_class, found.view_frame
        ));
    }
    match platform.hit(0, 10.0, 10.0) {
        Err(error) if error.starts_with("window hit testing: ") => Ok(()),
        Err(error) => Err(format!("the window 0 failed with {error:?}")),
        Ok(_) => Err("the window 0 has a hit".into()),
    }
}

// The mode of Xvfb reports no refresh rate, so a window on its screen has none; the window 0 is an error.
// contract: platform.linux.refresh-rate-is-the-rate-of-the-library
pub fn a_window_on_a_monitor_without_a_rate_has_no_refresh_rate() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    if let Some(rate) = platform.window_refresh_rate(window.window)? {
        return Err(format!("the screen of Xvfb has the refresh rate {rate}"));
    }
    match platform.window_refresh_rate(0) {
        Err(error) => (error == "window refresh rate: the window is gone")
            .then_some(())
            .ok_or(format!("the window 0 failed with {error:?}")),
        Ok(rate) => Err(format!("the window 0 answered {rate:?}")),
    }
}

// Xvfb runs no window manager, so a full screen request of a shown window is answered as refused in its turn through the
// callback, and a handle that is no window is an error.
// contract: platform.linux.full-screen-request-is-answered-through-its-callback
pub fn a_full_screen_request_is_answered_through_its_callback() -> Result<(), String> {
    use soksak_host::platform::FullscreenResult;
    use std::cell::RefCell;
    use std::rc::Rc;

    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    let answers = Rc::new(RefCell::new(Vec::new()));
    let record = answers.clone();
    platform.fullscreen(
        window.window,
        true,
        Box::new(move |result, message| record.borrow_mut().push((result, message))),
    )?;
    let answered = answers.borrow().clone();
    if answered
        != vec![(
            FullscreenResult::Refused,
            "no window manager supports _NET_WM_STATE_FULLSCREEN".to_string(),
        )]
    {
        return Err(format!("the request was answered {answered:?}"));
    }
    let unanswered = Rc::new(RefCell::new(false));
    let record = unanswered.clone();
    match platform.fullscreen(0, true, Box::new(move |_, _| *record.borrow_mut() = true)) {
        Err(error)
            if error.starts_with("the window does not support full screen")
                && !*unanswered.borrow() =>
        {
            Ok(())
        }
        other => Err(format!("the window 0 answered {other:?}")),
    }
}

#[link(name = "webkit2gtk-4.1")]
unsafe extern "C" {
    fn webkit_web_context_new() -> *mut std::ffi::c_void;
    fn webkit_web_view_new_with_context(context: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    fn webkit_web_view_download_uri(
        view: *mut std::ffi::c_void,
        uri: *const std::ffi::c_char,
    ) -> *mut std::ffi::c_void;
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_bin_get_child(bin: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    fn gtk_container_add(container: *mut std::ffi::c_void, widget: *mut std::ffi::c_void);
    fn gtk_widget_show(widget: *mut std::ffi::c_void);
}

#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_object_unref(object: *mut std::ffi::c_void);
}

// The dialogs of a window whose main web view is registered are held through the library: a download of the web view is a request
// with its name and its address, its answer ends when the file was written at the answered path, an answer of a request that waits
// no more fails with the reason of the library, and a second hold of the window is refused until the first ends.
// contract: platform.linux.window-dialogs-are-held-through-the-library
pub fn the_dialogs_of_a_window_are_held_and_answered_through_the_library() -> Result<(), String> {
    use super::gtk_window::wait_until;
    use std::sync::mpsc;

    let platform = soksak_host::platform::current()?;
    let folder = tempfile::tempdir().map_err(|error| format!("temporary folder: {error}"))?;
    let source = folder.path().join("source.txt");
    std::fs::write(&source, "downloaded").map_err(|error| format!("source file: {error}"))?;
    let target = folder.path().join("target.txt");
    let uri = format!("file://{}", source.display());
    // SAFETY: GTK runs on this thread; the test holds the context until the window destroyed the web view.
    let context = unsafe { webkit_web_context_new() };
    let window = TestWindow::shown(40, 40);
    // SAFETY: the window holds the GtkFixed of TestWindow, which takes the web view, and the window destroys the web view with
    // itself.
    let view = unsafe {
        let view = webkit_web_view_new_with_context(context);
        gtk_container_add(
            gtk_bin_get_child(window.window as *mut std::ffi::c_void),
            view,
        );
        gtk_widget_show(view);
        view
    };
    let held = (|| -> Result<(), String> {
        platform.set_main_webview(window.window, view as usize)?;
        let (sender, requests) = mpsc::channel();
        let hold = platform.hold_dialogs(
            window.window,
            Box::new(move |number, json| sender.send((number, json)).expect("the test waits")),
        )?;
        match platform.hold_dialogs(window.window, Box::new(|_, _| {})) {
            Err(error) if error == "the dialogs of the window are held already" => {}
            other => return Err(format!("a second hold of the window answered {other:?}")),
        }
        let text = std::ffi::CString::new(uri.clone()).map_err(|error| error.to_string())?;
        // SAFETY: the web view is alive, and the download is a new reference that the test releases.
        let download = unsafe { webkit_web_view_download_uri(view, text.as_ptr()) };
        let (number, json) = wait_until(|| requests.try_recv().ok());
        let request: serde_json::Value =
            serde_json::from_str(&json).map_err(|error| format!("request {json}: {error}"))?;
        if request["kind"] != "download"
            || request["suggestedName"] != "source.txt"
            || request["url"] != uri.as_str()
        {
            return Err(format!("the held download was the request {json}"));
        }
        let (sender, ends) = mpsc::channel();
        let applied = sender.clone();
        platform.answer_dialog(
            number,
            vec![target.display().to_string()],
            false,
            Box::new(move |result| applied.send(result).expect("the test waits")),
        );
        let end = wait_until(|| ends.try_recv().ok());
        // SAFETY: the download is the reference of webkit_web_view_download_uri.
        unsafe { g_object_unref(download) };
        end?;
        let written =
            std::fs::read_to_string(&target).map_err(|error| format!("target: {error}"))?;
        if written != "downloaded" {
            return Err(format!("the answered download wrote {written:?}"));
        }
        platform.answer_dialog(
            number,
            vec![target.display().to_string()],
            false,
            Box::new(move |result| sender.send(result).expect("the test waits")),
        );
        match wait_until(|| ends.try_recv().ok()) {
            Err(error) if error == format!("no request {number} waits") => {}
            other => {
                return Err(format!(
                    "an answer of a request that waits no more gave {other:?}"
                ));
            }
        }
        platform.release_dialogs(hold);
        let again = platform.hold_dialogs(window.window, Box::new(|_, _| {}))?;
        platform.release_dialogs(again);
        Ok(())
    })();
    drop(window);
    // SAFETY: context holds the reference of the test, and no web view of the context is left after the destroy.
    unsafe { g_object_unref(context) };
    super::webview_test::wait_for_child_processes()?;
    held
}

// A monitor for which no colour manager declares a profile gives a window no colour space.
// contract: platform.linux.window-facts-are-the-answers-of-the-library
#[cfg(feature = "diagnostics")]
pub fn a_window_on_a_monitor_without_a_profile_has_no_colour_space() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    let facts = platform.window_color_space(window.window)?;
    if facts != serde_json::json!({"name": null, "iccSHA256": null}) {
        return Err(format!("the colour space is {facts}"));
    }
    Ok(())
}

// A window without a main web view presents through a function: the settled wait of the window calls the function on the main thread
// and answers once the function answers, with its failure when it fails or drops its answer, and the library releases the function
// when the presentation ends.
// contract: platform.linux.function-presentation-answers-the-settled-wait
pub fn a_settled_wait_presents_a_window_through_its_function() -> Result<(), String> {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    // Each case answers the presentation as its function decides and returns the answer of the settled wait and whether the
    // library released the function.
    let settle = |answer: fn(soksak_host::platform::Presented) -> Result<(), String>| {
        let released = Rc::new(Cell::new(false));
        let held = Released(Rc::clone(&released));
        let block = platform.function_presentation(Box::new(move |presented| {
            let _held = &held;
            answer(presented)
        }))?;
        let settled = Rc::new(RefCell::new(None));
        let record = Rc::clone(&settled);
        platform.after_settled(
            window.window,
            block,
            Box::new(move |answer| *record.borrow_mut() = Some(answer.map(drop))),
        )?;
        let answer = super::gtk_window::wait_until(|| settled.borrow_mut().take());
        super::gtk_window::wait_until(|| released.get().then_some(()));
        Ok::<_, String>(answer)
    };
    let presented = settle(|presented| {
        presented(Ok(()));
        Ok(())
    })?;
    let failed = settle(|presented| {
        presented(Err("the frame did not present".into()));
        Ok(())
    })?;
    let refused = settle(|_| Err("the window draws no frame".into()))?;
    let dropped = settle(|presented| {
        drop(presented);
        Ok(())
    })?;
    let answers = [presented, failed, refused, dropped];
    if answers
        != [
            Ok(()),
            Err("the frame did not present".to_string()),
            Err("the window draws no frame".to_string()),
            Err("the presentation of the window ended without an answer".to_string()),
        ]
    {
        return Err(format!("the settled waits answered {answers:?}"));
    }
    Ok(())
}

/// Sets its flag when the function of a presentation that holds it is released.
struct Released(std::rc::Rc<std::cell::Cell<bool>>);

impl Drop for Released {
    fn drop(&mut self) {
        self.0.set(true);
    }
}
