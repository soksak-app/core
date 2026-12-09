//! The tests of the Windows implementation of the GPUI framework adapter on the desktop of a signed-in session, which the target
//! tests/platform/windows/windows_window_test.rs runs on the main thread of its process.

use gpui_kit as gpui;
use gpui_kit::AppContext as _;

/// The empty root view of the GPUI window.
struct Empty;

impl gpui::Render for Empty {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        gpui::div()
    }
}

/// Runs work with a GPUI window of the Windows application of the adapter on the main thread and returns its answer.
fn with_window(
    work: impl FnOnce(&mut gpui::Window, &mut gpui::App) -> Result<(), String> + 'static,
) -> Result<(), String> {
    use soksak_host_gpuikit::platform::windows;
    use std::cell::RefCell;
    use std::rc::Rc;

    let answer: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
    let application = windows::application()?;
    let shared = Rc::clone(&answer);
    application.run(move |cx: &mut gpui::App| {
        let answered = (|| {
            let bounds = gpui::Bounds {
                origin: gpui::Point::new(gpui::px(100.), gpui::px(100.)),
                size: gpui::Size::new(gpui::px(640.), gpui::px(480.)),
            };
            let window = cx
                .open_window(
                    gpui::WindowOptions {
                        window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
                        ..Default::default()
                    },
                    |_, cx| cx.new(|_| Empty),
                )
                .map_err(|error| format!("open window: {error}"))?;
            window
                .update(cx, |_, window, cx| work(window, cx))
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

// contract: gpuikit.platform.windows-application-opens-a-gpui-window
pub fn the_windows_application_opens_a_gpui_window() -> Result<(), String> {
    with_window(|window, _| {
        let gpu = window.gpu_specs().ok_or("GPUI gave no GPU of the window")?;
        println!(
            "gpu: {} / {} / {} (software: {})",
            gpu.device_name, gpu.driver_name, gpu.driver_info, gpu.is_software_emulated
        );
        Ok(())
    })
}

/// Whether two logical lengths name the same physical pixel at scale.
fn same_length(a: f64, b: f64, scale: f64) -> bool {
    ((a - b) * scale).abs() < 1.0
}

// contract: gpuikit.platform.windows-window-operations-act-on-the-hwnd
pub fn the_window_operations_act_on_the_hwnd_of_the_gpui_window() -> Result<(), String> {
    use soksak_host::framework::{LogicalPosition, LogicalSize, WindowEvent};
    use soksak_host_gpuikit::platform::windows::{self, window};
    use std::sync::{Arc, Mutex, PoisonError};

    with_window(|gpui_window, _| {
        let handle = windows::parent_window(gpui_window)?.window();
        let events = Arc::new(Mutex::new(Vec::<WindowEvent>::new()));
        let sink = Arc::clone(&events);
        // default: a poisoned lock still holds the list, which the test reads after the operations.
        window::observe(
            handle,
            Box::new(move |event| {
                sink.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(*event)
            }),
        )?;
        window::set_title(handle, "soksak 창 test")?;
        let title = window::title(handle)?;
        if title != "soksak 창 test" {
            return Err(format!("the title is {title:?} after it was set"));
        }
        let scale = window::scale_factor(handle)?;
        if scale <= 0.0 {
            return Err(format!("the scale factor is {scale}"));
        }
        window::set_size(handle, LogicalSize::new(500.0, 300.0))?;
        let size = window::size(handle)?;
        if !same_length(size.width, 500.0, scale) || !same_length(size.height, 300.0, scale) {
            return Err(format!("the size is {size:?} after 500x300 was set"));
        }
        window::set_position(handle, LogicalPosition::new(140.0, 120.0))?;
        let position = window::position(handle)?;
        if !same_length(position.x, 140.0, scale) || !same_length(position.y, 120.0, scale) {
            return Err(format!(
                "the position is {position:?} after 140,120 was set"
            ));
        }
        window::maximize(handle)?;
        if !window::is_maximized(handle)? {
            return Err("the window is not maximized after maximize".to_string());
        }
        window::unmaximize(handle)?;
        if window::is_maximized(handle)? {
            return Err("the window is maximized after unmaximize".to_string());
        }
        if window::is_fullscreen(handle)? {
            return Err("a window with its caption is reported in full screen".to_string());
        }
        if window::is_minimized(handle)? {
            return Err("a shown window is reported minimized".to_string());
        }
        let events = events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        for expected in [WindowEvent::Resized, WindowEvent::Moved] {
            if !events.contains(&expected) {
                return Err(format!(
                    "the listener received {events:?}, without {expected:?}"
                ));
            }
        }
        window::close_window(handle)
    })
}

/// The size of the client area to which the test resizes the window, in logical pixels.
const RESIZED: (f64, f64) = (500.0, 400.0);

/// The time limit of each wait of a test, after which it fails.
const LIMIT: std::time::Duration = std::time::Duration::from_secs(30);

// The process that listens first owns the deep link window of its application identifier, and the address that a later start
// sends to that window is delivered to it. The test listens under an identifier of its own process and writes no scheme of the
// user.
// contract: gpuikit.platform.windows-deep-link-of-a-later-start-arrives
pub fn the_deep_link_of_a_later_start_arrives_at_the_listening_process() -> Result<(), String> {
    use soksak_host_gpuikit::platform::windows::deep_links::{self, Registration};
    use std::cell::RefCell;
    use std::rc::Rc;

    let received = Rc::new(RefCell::new(Vec::<String>::new()));
    let answer: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
    let application = soksak_host_gpuikit::platform::windows::application()?;
    let (sink, shared) = (Rc::clone(&received), Rc::clone(&answer));
    application.run(move |cx: &mut gpui::App| {
        let answered = (|| {
            let id = format!("app.soksak.test.{}", std::process::id());
            if deep_links::running_window(&id).is_some() {
                return Err(format!("a window of {id} exists before the test listens"));
            }
            let (registration, _) =
                deep_links::listen(&id, move |url| sink.borrow_mut().push(url))?;
            if registration != Registration::Primary {
                return Err(format!("the first listener of {id} is {registration:?}"));
            }
            let window = deep_links::running_window(&id)
                .ok_or_else(|| format!("no deep link window of {id} after the listen"))?;
            deep_links::send(window, "soksak://core/open?path=%E6%B8%AC")?;
            let (second, named) = deep_links::listen(&id, |_| {})?;
            if second != Registration::Remote || named != Some(window) {
                return Err(format!(
                    "a second listener of {id} is {second:?} with {named:?}, not remote with the window"
                ));
            }
            Ok(())
        })();
        *shared.borrow_mut() = Some(answered);
        cx.spawn(async move |cx| cx.update(|cx| cx.quit())).detach();
    });
    // default: an application that ended before its start callback ran gave no answer, which is the failure of the test.
    answer
        .borrow_mut()
        .take()
        .unwrap_or_else(|| Err("the application ended before it started".to_string()))?;
    let received = received.borrow();
    if *received != ["soksak://core/open?path=%E6%B8%AC"] {
        return Err(format!("the listener received {received:?}"));
    }
    Ok(())
}

// The application menu of the adapter is installed in the GPUI window with its menu bar hidden, which has no place under the
// page title bar, and the window gives the host the menu under the window property of the application menu; an item of the host runs its call when it is chosen, which sends the WM_COMMAND of the item to the window,
// and when the loop takes the key message of the item from the queue of the window.
// contract: gpuikit.platform.windows-hidden-menu-runs-the-host-items
pub fn the_hidden_menu_of_the_window_runs_the_items_of_the_host() -> Result<(), String> {
    use ::windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use ::windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardState, SetKeyboardState, VK_CONTROL, VK_OEM_COMMA,
    };
    use ::windows::Win32::UI::WindowsAndMessaging::{
        GetMenu, GetMenuItemCount, GetMenuItemID, GetPropW, GetSubMenu, HMENU, MSG, PM_REMOVE,
        PeekMessageW, PostMessageW, SendMessageW, WM_COMMAND, WM_KEYDOWN, WM_NULL,
    };
    use soksak_host::menu::{Menu, MenuItem};
    use soksak_host_gpuikit::platform::windows::{self, menu};
    use std::sync::{Arc, Mutex, PoisonError};

    with_window(|gpui_window, _| {
        let handle = windows::parent_window(gpui_window)?.window();
        let window = HWND(handle);
        menu::add_window(handle)?;
        let chosen = Arc::new(Mutex::new(Vec::<String>::new()));
        let sink = Arc::clone(&chosen);
        menu::set_menu(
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
        let popup = menu::popup_menu().ok_or("set_menu installed no menu")?;
        // SAFETY: the handle names the window of the test, a window of this thread, and the menus belong to the installed menu.
        let item = unsafe {
            if !GetMenu(window).is_invalid() {
                return Err("the window shows a menu bar after set_menu".to_string());
            }
            let given = GetPropW(
                window,
                &::windows::core::HSTRING::from(soksak_host::menu::WINDOW_MENU_PROPERTY),
            );
            if given.0 as isize != popup {
                return Err(format!(
                    "the window gives the host the menu {:?}, not the installed menu {popup:#x}",
                    given.0
                ));
            }
            let popup = HMENU(popup as *mut std::ffi::c_void);
            let menus = GetMenuItemCount(Some(popup));
            if menus != 1 {
                return Err(format!("the menu holds {menus} menus, not the File menu"));
            }
            let file = GetSubMenu(popup, 0);
            if file.is_invalid() {
                return Err("the first menu opens no submenu".to_string());
            }
            GetMenuItemID(file, 0)
        };
        if item == u32::MAX {
            return Err("the File menu holds no command item".to_string());
        }
        // SAFETY: the window is a window of this thread, which handles the message before SendMessageW returns.
        unsafe {
            SendMessageW(
                window,
                WM_COMMAND,
                Some(WPARAM(item as usize)),
                Some(LPARAM(0)),
            )
        };
        let mut keys = [0u8; 256];
        // SAFETY: the arrays hold the 256 key states of the thread.
        unsafe { GetKeyboardState(&mut keys) }.map_err(|error| format!("key state: {error}"))?;
        let previous = keys;
        keys[usize::from(VK_CONTROL.0)] = 0x80;
        // SAFETY: as above; the previous state is set again after the key message.
        unsafe { SetKeyboardState(&keys) }.map_err(|error| format!("key state: {error}"))?;
        let mut message = MSG::default();
        // SAFETY: the window is a window of this thread, and message is valid for one write. The hook of the menu runs when
        // PeekMessageW takes the message from the queue, as when the loop of GPUI takes it.
        let taken = unsafe {
            PostMessageW(
                Some(window),
                WM_KEYDOWN,
                WPARAM(usize::from(VK_OEM_COMMA.0)),
                LPARAM(1),
            )
        }
        .map(|()| {
            // SAFETY: as above.
            unsafe {
                PeekMessageW(
                    &mut message,
                    Some(window),
                    WM_KEYDOWN,
                    WM_KEYDOWN,
                    PM_REMOVE,
                )
            }
            .as_bool()
        });
        // SAFETY: the array holds the 256 key states of the thread.
        unsafe { SetKeyboardState(&previous) }.map_err(|error| format!("key state: {error}"))?;
        if !taken.map_err(|error| format!("post the key message: {error}"))? {
            return Err("the key message is not in the queue of the window".to_string());
        }
        if message.message != WM_NULL {
            return Err(format!(
                "the loop took the key message {:#x}, not the WM_NULL of a translated key",
                message.message
            ));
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

/// The visible dialog that window owns, or None. Windows reports no event when a thread of the process opens a dialog, so the
/// panel test looks for it.
fn owned_dialog(window: usize) -> Result<Option<usize>, String> {
    use ::windows::Win32::Foundation::{HWND, LPARAM};
    use ::windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GW_OWNER, GetClassNameW, GetWindow, IsWindowVisible,
    };
    use ::windows::core::BOOL;

    /// The owner that the enumeration looks for and the dialog that it found.
    struct Search {
        owner: usize,
        found: Option<usize>,
    }

    unsafe extern "system" fn visit(candidate: HWND, search: LPARAM) -> BOOL {
        // SAFETY: the enumeration passes the search of owned_dialog, which lives during EnumWindows.
        let search = unsafe { &mut *(search.0 as *mut Search) };
        let mut class = [0u16; 16];
        // SAFETY: the candidate is a top-level window that the enumeration names.
        let owned = unsafe { GetWindow(candidate, GW_OWNER) }
            .is_ok_and(|owner| owner.0 as usize == search.owner)
            && unsafe { IsWindowVisible(candidate) }.as_bool();
        // SAFETY: as above, and class holds the name.
        let length = unsafe { GetClassNameW(candidate, &mut class) };
        if owned && String::from_utf16_lossy(&class[..length.max(0) as usize]) == "#32770" {
            search.found = Some(candidate.0 as usize);
        }
        BOOL(1)
    }

    let mut search = Search {
        owner: window,
        found: None,
    };
    // SAFETY: the procedure reads the search only during the call.
    unsafe { EnumWindows(Some(visit), LPARAM(&mut search as *mut Search as isize)) }
        .map_err(|error| format!("enumerate the windows: {error}"))?;
    Ok(search.found)
}

/// Waits for the dialog that window owns, checks that the window is disabled while it shows, sends it command and returns its
/// title.
fn answer_panel(window: usize, command: i32) -> Result<String, String> {
    use ::windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use ::windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
    use ::windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, PostMessageW, WM_COMMAND};

    let started = std::time::Instant::now();
    let dialog = loop {
        if let Some(dialog) = owned_dialog(window)? {
            break HWND(dialog as *mut std::ffi::c_void);
        }
        if started.elapsed() > LIMIT {
            return Err(format!("no dialog of the window showed within {LIMIT:?}"));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    let mut title = [0u16; 256];
    // SAFETY: the dialog is a window, and title holds its text.
    let length = unsafe { GetWindowTextW(dialog, &mut title) };
    // SAFETY: as above.
    let enabled = unsafe { IsWindowEnabled(HWND(window as *mut std::ffi::c_void)) }.as_bool();
    // SAFETY: as above; the dialog handles the command in its own thread.
    unsafe {
        PostMessageW(
            Some(dialog),
            WM_COMMAND,
            WPARAM(command as usize),
            LPARAM(0),
        )
    }
    .map_err(|error| format!("answer the dialog: {error}"))?;
    if enabled {
        return Err("the window stays enabled while its dialog shows".to_string());
    }
    Ok(String::from_utf16_lossy(&title[..length.max(0) as usize]))
}

// The folder and the save panels are the file dialogs of the system owned by the window, which they disable while they show; a
// cancel answers no path, and the save answers the chosen path. The panels run on threads other than the main thread of GPUI,
// which keeps its message loop while they show.
// contract: gpuikit.platform.windows-panels-are-dialogs-of-the-window
pub fn the_panels_of_the_window_return_the_chosen_path_or_none() -> Result<(), String> {
    use ::windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDOK};
    use soksak_host_gpuikit::platform::windows::{self, panels};
    use std::cell::RefCell;
    use std::rc::Rc;

    let error: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(Some(
        "the application ended before the panels answered".to_string(),
    )));
    let application = windows::application()?;
    let shared = Rc::clone(&error);
    application.run(move |cx: &mut gpui::App| {
        let error = shared;
        let bounds = gpui::Bounds {
            origin: gpui::Point::new(gpui::px(100.), gpui::px(100.)),
            size: gpui::Size::new(gpui::px(640.), gpui::px(480.)),
        };
        let opened = cx
            .open_window(
                gpui::WindowOptions {
                    window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |_, cx| cx.new(|_| Empty),
            )
            .map_err(|failure| format!("open window: {failure}"))
            .and_then(|opened| {
                opened
                    .update(cx, |_, gpui_window, _| {
                        windows::parent_window(gpui_window).map(|parent| parent.window() as usize)
                    })
                    .map_err(|failure| format!("window update: {failure}"))
                    .and_then(|window| window)
            });
        let window = match opened {
            Ok(window) => window,
            Err(failure) => {
                *error.borrow_mut() = Some(failure);
                return cx.quit();
            }
        };
        let (sender, answers) = std::sync::mpsc::channel::<Result<(), String>>();
        std::thread::spawn(move || {
            let checked = (|| {
                let folder =
                    tempfile::tempdir().map_err(|failure| format!("temp dir: {failure}"))?;
                let answering = std::thread::spawn(move || answer_panel(window, IDCANCEL.0));
                let chosen =
                    panels::choose_folder(window as *mut std::ffi::c_void, "soksak 폴더 test");
                let title = answering
                    .join()
                    .map_err(|_| "the folder answer ended with a panic".to_string())??;
                if chosen?.is_some() {
                    return Err("the cancelled folder panel answered a path".to_string());
                }
                if title != "soksak 폴더 test" {
                    return Err(format!("the folder panel is titled {title:?}"));
                }
                let answering = std::thread::spawn(move || answer_panel(window, IDOK.0));
                let chosen = panels::save_file(
                    window as *mut std::ffi::c_void,
                    "chosen.txt",
                    Some(folder.path().to_path_buf()),
                );
                answering
                    .join()
                    .map_err(|_| "the save answer ended with a panic".to_string())??;
                // The dialog answers the long form of the folder, which the temporary folder may name in its short form.
                let place = |path: &std::path::Path| dunce::canonicalize(path).ok();
                match chosen? {
                    Some(path)
                        if path.file_name() == Some("chosen.txt".as_ref())
                            && path.parent().and_then(place).is_some()
                            && path.parent().and_then(place) == place(folder.path()) =>
                    {
                        Ok(())
                    }
                    other => Err(format!(
                        "the save panel answered {other:?}, not chosen.txt in {:?}",
                        folder.path()
                    )),
                }
            })();
            // default: a receiver that ended keeps no answer, because the test already ended.
            let _ = sender.send(checked);
        });
        let executor = cx.background_executor().clone();
        cx.spawn(async move |cx| {
            let started = std::time::Instant::now();
            // The main thread runs the message loop of GPUI while it waits, so it polls the answer of the test thread.
            let answer = loop {
                match answers.try_recv() {
                    Ok(answer) => break answer,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        break Err("the panel thread ended without an answer".to_string());
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {}
                }
                if started.elapsed() > LIMIT * 3 {
                    break Err(format!("the panels did not answer within {:?}", LIMIT * 3));
                }
                executor.timer(std::time::Duration::from_millis(50)).await;
            };
            *error.borrow_mut() = answer.err();
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    match error.borrow_mut().take() {
        Some(failure) => Err(failure),
        None => Ok(()),
    }
}

/// The child windows of the window parent from the top of their order.
fn children_from_top(parent: usize) -> Vec<usize> {
    use ::windows::Win32::Foundation::HWND;
    use ::windows::Win32::UI::WindowsAndMessaging::{GW_CHILD, GW_HWNDNEXT, GetWindow};

    let mut children = Vec::new();
    // default: GetWindow fails for a window without a child and after the last child window, which ends the walk.
    let mut child = unsafe { GetWindow(HWND(parent as *mut _), GW_CHILD) }.ok();
    while let Some(current) = child {
        children.push(current.0 as usize);
        // default: GetWindow fails after the last child window, which ends the walk.
        child = unsafe { GetWindow(current, GW_HWNDNEXT) }.ok();
    }
    children
}

/// The client area of window in screen coordinates: its top left and its size in physical pixels.
fn client_on_screen(window: usize) -> Result<(i32, i32, i32, i32), String> {
    use ::windows::Win32::Foundation::{HWND, POINT, RECT};
    use ::windows::Win32::Graphics::Gdi::ClientToScreen;
    use ::windows::Win32::UI::WindowsAndMessaging::GetClientRect;
    let window = HWND(window as *mut std::ffi::c_void);
    let mut client = RECT::default();
    // SAFETY: GetClientRect writes one RECT and fails for a handle that names no window.
    unsafe { GetClientRect(window, &mut client) }
        .map_err(|error| format!("the window {window:?} has no client area: {error}"))?;
    let mut origin = POINT::default();
    // SAFETY: ClientToScreen writes one POINT.
    if !unsafe { ClientToScreen(window, &mut origin) }.as_bool() {
        return Err(format!(
            "the client area of {window:?} has no place on the screen"
        ));
    }
    Ok((
        origin.x,
        origin.y,
        client.right - client.left,
        client.bottom - client.top,
    ))
}

/// The native view of the composition of window, checked to be a shown child window of window over its whole client area at the
/// top of its child windows (a GPUI window of the test has no window buttons).
fn composed_view(window: usize, step: &str) -> Result<usize, String> {
    use ::windows::Win32::Foundation::HWND;
    use ::windows::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetParent, GetWindowLongPtrW, WS_VISIBLE,
    };
    let view = soksak_host::platform::native_view(window)?;
    // SAFETY: GetParent accepts any handle.
    let parent = unsafe { GetParent(HWND(view as *mut std::ffi::c_void)) }
        .map(|parent| parent.0 as usize)
        .map_err(|error| {
            format!("after {step} the native view {view:#x} has no parent: {error}")
        })?;
    if parent != window {
        return Err(format!(
            "after {step} the native view {view:#x} is a child of {parent:#x}, not of the GPUI window {window:#x}"
        ));
    }
    // SAFETY: GetWindowLongPtrW reads the style of a window.
    let style = unsafe { GetWindowLongPtrW(HWND(view as *mut std::ffi::c_void), GWL_STYLE) } as u32;
    if style & WS_VISIBLE.0 == 0 {
        return Err(format!("after {step} the native view {view:#x} is hidden"));
    }
    let (covered, client) = (client_on_screen(view)?, client_on_screen(window)?);
    if covered != client {
        return Err(format!(
            "after {step} the native view covers {covered:?}, not the client area {client:?} of the GPUI window"
        ));
    }
    let order = children_from_top(window);
    if order.first() != Some(&view) {
        return Err(format!(
            "after {step} the order of the child windows from the top is {order:#x?}: the native view {view:#x} is not on top"
        ));
    }
    Ok(view)
}

// A window of Windows has no main page: the composition of a GPUI window is the native view of the host library, a shown child
// window of the GPUI window over its whole client area directly below the window buttons, placed again at each resize; the window that
// the host reads is the GPUI window, and the workbench starts at the top of the client area, because the menu bar is hidden.
// contract: gpuikit.platform.windows-composition-is-the-native-view
pub fn the_composition_of_a_window_is_the_native_view_over_its_client_area() -> Result<(), String> {
    use soksak_host::framework::LogicalSize;
    use soksak_host_gpuikit::platform::windows::{self, window};
    use std::cell::RefCell;
    use std::rc::Rc;

    with_window(|gpui_window, _| {
        let handle = windows::parent_window(gpui_window)?.window();
        let insets: Rc<RefCell<Vec<f64>>> = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&insets);
        let composed = windows::compose(
            gpui_window,
            Box::new(move |inset| sink.borrow_mut().push(inset)),
        )?;
        if composed != handle {
            return Err(format!(
                "the composition answered the window {composed:?}, not the GPUI window {handle:?}"
            ));
        }
        if *insets.borrow() != [0.0] {
            return Err(format!(
                "the composition gave the insets {:?}, not 0",
                insets.borrow()
            ));
        }
        let view = composed_view(handle as usize, "the composition")?;
        window::set_size(handle, LogicalSize::new(RESIZED.0, RESIZED.1))?;
        if composed_view(handle as usize, "a resize")? != view {
            return Err("the resize gave the window another native view".to_string());
        }
        let again = windows::compose(gpui_window, Box::new(|_| {}))?;
        if again != handle || composed_view(handle as usize, "a second composition")? != view {
            return Err(
                "a second composition gave another window or another native view".to_string(),
            );
        }
        window::close_window(handle)
    })
}

// A surface host of a composed window lies in its native view, and a resize of the window or a move of the keyboard to the workbench
// keeps it there with the view over the client area (docs/spec/native-surfaces.md#surface-hosts-on-windows).
// contract: gpuikit.platform.windows-surface-hosts-lie-in-the-native-view
pub fn the_surface_hosts_of_a_composed_window_lie_in_its_native_view() -> Result<(), String> {
    use ::windows::Win32::Foundation::HWND;
    use ::windows::Win32::UI::WindowsAndMessaging::GetParent;
    use soksak_host::framework::LogicalSize;
    use soksak_host_gpuikit::platform::windows::{self, window};

    with_window(|gpui_window, _| {
        let handle = windows::compose(gpui_window, Box::new(|_| {}))?;
        let window_id = handle as usize;
        let platform = soksak_host::platform::current()?;
        let surface = platform.create_surface(window_id)?;
        platform.set_surface_hidden_handle(surface, false)?;
        let require_inside = |step: &str| -> Result<(), String> {
            let view = composed_view(window_id, step)?;
            // SAFETY: GetParent accepts any handle.
            let parent = unsafe { GetParent(HWND(surface as *mut std::ffi::c_void)) }
                .map(|parent| parent.0 as usize)
                .map_err(|error| format!("after {step} the surface host has no parent: {error}"))?;
            if parent != view {
                return Err(format!(
                    "after {step} the surface host {surface:#x} is a child of {parent:#x}, not of the native view {view:#x}"
                ));
            }
            Ok(())
        };
        require_inside("the creation")?;
        window::set_size(handle, LogicalSize::new(RESIZED.0, RESIZED.1))?;
        require_inside("a resize")?;
        platform.focus_workbench(window_id)?;
        require_inside("the keyboard of the workbench")?;
        window::close_window(handle)
    })
}
