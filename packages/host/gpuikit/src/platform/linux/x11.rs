//! The window operations of the Linux implementation on the X window of a GPUI window. GPUI keeps its X connection private, so
//! the adapter opens its own connection to the same display through x11rb, the X protocol library that GPUI uses, and reads
//! and changes the window by its window id, which every client of the display shares. The changes follow the Extended
//! Window Manager Hints that GPUI sends for the same requests (gpui-pre-linux 0.3.15, `src/linux/x11/window.rs`), so a window
//! manager answers them as it answers GPUI.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use soksak_host::framework::{LogicalPosition, LogicalSize, WindowEvent};
use x11rb::connection::Connection as _;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{self, ConnectionExt as _};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::super::WindowListener;

/// The connection of the adapter, the root window of its screen and the atoms that the operations use.
pub(super) struct Display {
    connection: RustConnection,
    root: xproto::Window,
    atoms: Atoms,
}

x11rb::atom_manager! {
    /// The atoms of the window operations.
    Atoms: AtomsCookie {
        UTF8_STRING,
        WM_PROTOCOLS,
        WM_DELETE_WINDOW,
        _NET_WM_NAME,
        _NET_ACTIVE_WINDOW,
        _NET_WM_STATE,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_HIDDEN,
    }
}

static DISPLAY: OnceLock<Result<Display, String>> = OnceLock::new();

/// The connection of the adapter, which the first call opens on the display that DISPLAY names, as GPUI and GDK do.
pub(super) fn display() -> Result<&'static Display, String> {
    DISPLAY
        .get_or_init(|| {
            let (connection, screen) = x11rb::connect(None)
                .map_err(|error| format!("the X display does not answer: {error}"))?;
            let root = connection.setup().roots[screen].root;
            let atoms = Atoms::new(&connection)
                .map_err(|error| format!("X atoms: {error}"))?
                .reply()
                .map_err(|error| format!("X atoms: {error}"))?;
            Ok(Display {
                connection,
                root,
                atoms,
            })
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// The scale factor of each window, by window id, which GPUI gave when the adapter read the window. The X11 client of GPUI
/// reads its scale factor once when it connects (`get_scale_factor` in `src/linux/x11/client.rs`), so the value holds for the
/// life of the window.
static SCALES: OnceLock<Mutex<HashMap<u32, f64>>> = OnceLock::new();

/// Records the scale factor that GPUI gave for the window.
pub(super) fn set_scale(window: u32, scale: f64) {
    crate::frontend::locked(SCALES.get_or_init(Default::default), "window scales")
        .insert(window, scale);
}

/// The scale factor of the window.
pub(super) fn scale(window: u32) -> Result<f64, String> {
    crate::frontend::locked(SCALES.get_or_init(Default::default), "window scales")
        .get(&window)
        .copied()
        .ok_or_else(|| format!("window {window} was not read from GPUI"))
}

fn failed(what: &str, error: impl std::fmt::Display) -> String {
    format!("X {what}: {error}")
}

impl Display {
    fn flush(&self) -> Result<(), String> {
        self.connection
            .flush()
            .map_err(|error| failed("flush", error))
    }

    /// The title of the window, from `_NET_WM_NAME`.
    pub(super) fn title(&self, window: u32) -> Result<String, String> {
        let reply = self
            .connection
            .get_property(
                false,
                window,
                self.atoms._NET_WM_NAME,
                self.atoms.UTF8_STRING,
                0,
                u32::MAX,
            )
            .map_err(|error| failed("title", error))?
            .reply()
            .map_err(|error| failed("title", error))?;
        String::from_utf8(reply.value).map_err(|error| failed("title", error))
    }

    /// Sets `WM_NAME` and `_NET_WM_NAME`, as GPUI sets the title.
    pub(super) fn set_title(&self, window: u32, title: &str) -> Result<(), String> {
        self.connection
            .change_property8(
                xproto::PropMode::REPLACE,
                window,
                xproto::AtomEnum::WM_NAME,
                xproto::AtomEnum::STRING,
                title.as_bytes(),
            )
            .map_err(|error| failed("title", error))?
            .check()
            .map_err(|error| failed("title", error))?;
        self.connection
            .change_property8(
                xproto::PropMode::REPLACE,
                window,
                self.atoms._NET_WM_NAME,
                self.atoms.UTF8_STRING,
                title.as_bytes(),
            )
            .map_err(|error| failed("title", error))?
            .check()
            .map_err(|error| failed("title", error))
    }

    /// Sends a client message about window to the root window, where a window manager reads it.
    fn send_to_root(&self, window: u32, kind: xproto::Atom, data: [u32; 5]) -> Result<(), String> {
        let message = xproto::ClientMessageEvent::new(32, window, kind, data);
        self.connection
            .send_event(
                false,
                self.root,
                xproto::EventMask::SUBSTRUCTURE_REDIRECT | xproto::EventMask::SUBSTRUCTURE_NOTIFY,
                message,
            )
            .map_err(|error| failed("client message", error))?;
        self.flush()
    }

    /// Asks the window manager to activate the window with `_NET_ACTIVE_WINDOW`, as GPUI activates a window.
    pub(super) fn focus(&self, window: u32) -> Result<(), String> {
        self.send_to_root(
            window,
            self.atoms._NET_ACTIVE_WINDOW,
            [1, x11rb::CURRENT_TIME, 0, 0, 0],
        )
    }

    /// Whether the input focus of the display is the window or a window inside it, such as the container of a web view.
    pub(super) fn is_focused(&self, window: u32) -> Result<bool, String> {
        let mut focus = self
            .connection
            .get_input_focus()
            .map_err(|error| failed("input focus", error))?
            .reply()
            .map_err(|error| failed("input focus", error))?
            .focus;
        // The focus is None (0) or PointerRoot (1) when no window holds it.
        while focus > 1 && focus != self.root {
            if focus == window {
                return Ok(true);
            }
            focus = self
                .connection
                .query_tree(focus)
                .map_err(|error| failed("window tree", error))?
                .reply()
                .map_err(|error| failed("window tree", error))?
                .parent;
        }
        Ok(false)
    }

    /// Sends `WM_DELETE_WINDOW` to the window, the close request of a window manager, which GPUI answers with its close
    /// handlers.
    pub(super) fn close(&self, window: u32) -> Result<(), String> {
        let message = xproto::ClientMessageEvent::new(
            32,
            window,
            self.atoms.WM_PROTOCOLS,
            [self.atoms.WM_DELETE_WINDOW, x11rb::CURRENT_TIME, 0, 0, 0],
        );
        self.connection
            .send_event(false, window, xproto::EventMask::NO_EVENT, message)
            .map_err(|error| failed("close", error))?;
        self.flush()
    }

    fn geometry(&self, window: u32) -> Result<xproto::GetGeometryReply, String> {
        self.connection
            .get_geometry(window)
            .map_err(|error| failed("geometry", error))?
            .reply()
            .map_err(|error| failed("geometry", error))
    }

    /// The size of the window in logical pixels.
    pub(super) fn size(&self, window: u32) -> Result<LogicalSize, String> {
        let geometry = self.geometry(window)?;
        let scale = scale(window)?;
        Ok(LogicalSize::new(
            f64::from(geometry.width) / scale,
            f64::from(geometry.height) / scale,
        ))
    }

    /// The top left of the window on the root window in logical pixels.
    pub(super) fn position(&self, window: u32) -> Result<LogicalPosition, String> {
        let reply = self
            .connection
            .translate_coordinates(window, self.root, 0, 0)
            .map_err(|error| failed("position", error))?
            .reply()
            .map_err(|error| failed("position", error))?;
        let scale = scale(window)?;
        Ok(LogicalPosition::new(
            f64::from(reply.dst_x) / scale,
            f64::from(reply.dst_y) / scale,
        ))
    }

    fn configure(&self, window: u32, values: &xproto::ConfigureWindowAux) -> Result<(), String> {
        self.connection
            .configure_window(window, values)
            .map_err(|error| failed("configure", error))?
            .check()
            .map_err(|error| failed("configure", error))
    }

    pub(super) fn set_size(&self, window: u32, size: LogicalSize) -> Result<(), String> {
        let scale = scale(window)?;
        self.configure(
            window,
            &xproto::ConfigureWindowAux::new()
                .width((size.width * scale).round() as u32)
                .height((size.height * scale).round() as u32),
        )
    }

    pub(super) fn set_position(
        &self,
        window: u32,
        position: LogicalPosition,
    ) -> Result<(), String> {
        let scale = scale(window)?;
        self.configure(
            window,
            &xproto::ConfigureWindowAux::new()
                .x((position.x * scale).round() as i32)
                .y((position.y * scale).round() as i32),
        )
    }

    /// Adds (1) or removes (0) the maximized states with `_NET_WM_STATE`, as GPUI zooms a window.
    pub(super) fn set_maximized(&self, window: u32, maximized: bool) -> Result<(), String> {
        self.send_to_root(
            window,
            self.atoms._NET_WM_STATE,
            [
                u32::from(maximized),
                self.atoms._NET_WM_STATE_MAXIMIZED_VERT,
                self.atoms._NET_WM_STATE_MAXIMIZED_HORZ,
                1,
                0,
            ],
        )
    }

    /// The `_NET_WM_STATE` atoms of the window, which the window manager sets; a display without one sets none.
    fn states(&self, window: u32) -> Result<Vec<xproto::Atom>, String> {
        let reply = self
            .connection
            .get_property(
                false,
                window,
                self.atoms._NET_WM_STATE,
                xproto::AtomEnum::ATOM,
                0,
                1024,
            )
            .map_err(|error| failed("window state", error))?
            .reply()
            .map_err(|error| failed("window state", error))?;
        Ok(reply.value32().into_iter().flatten().collect())
    }

    pub(super) fn is_maximized(&self, window: u32) -> Result<bool, String> {
        let states = self.states(window)?;
        Ok(states.contains(&self.atoms._NET_WM_STATE_MAXIMIZED_VERT)
            && states.contains(&self.atoms._NET_WM_STATE_MAXIMIZED_HORZ))
    }

    pub(super) fn is_fullscreen(&self, window: u32) -> Result<bool, String> {
        Ok(self
            .states(window)?
            .contains(&self.atoms._NET_WM_STATE_FULLSCREEN))
    }

    pub(super) fn is_minimized(&self, window: u32) -> Result<bool, String> {
        Ok(self
            .states(window)?
            .contains(&self.atoms._NET_WM_STATE_HIDDEN))
    }
}

/// The listeners of each window by window id, with the last position and size that a ConfigureNotify gave.
struct Observed {
    listeners: Vec<WindowListener>,
    frame: Option<(i16, i16, u16, u16)>,
}

static OBSERVED: OnceLock<Mutex<HashMap<u32, Observed>>> = OnceLock::new();

/// The thread that reads the events of the connection, which the first observation starts.
static EVENTS: OnceLock<Result<(), String>> = OnceLock::new();

/// Reports the resize, move, focus and destruction of the window to changed and to listener, when one is given. The adapter
/// selects the structure and focus events of the window on its own connection, and a thread of the adapter reads them and
/// runs changed and the listeners on the main thread.
pub(super) fn observe(
    window: u32,
    listener: Option<WindowListener>,
    changed: fn(u32, &WindowEvent),
) -> Result<(), String> {
    let display = display()?;
    let first = {
        let mut observed =
            crate::frontend::locked(OBSERVED.get_or_init(Default::default), "observed windows");
        let first = !observed.contains_key(&window);
        let entry = observed.entry(window).or_insert_with(|| Observed {
            listeners: Vec::new(),
            frame: None,
        });
        entry.listeners.extend(listener);
        first
    };
    if first {
        display
            .connection
            .change_window_attributes(
                window,
                &xproto::ChangeWindowAttributesAux::new().event_mask(
                    xproto::EventMask::STRUCTURE_NOTIFY | xproto::EventMask::FOCUS_CHANGE,
                ),
            )
            .map_err(|error| failed("event selection", error))?
            .check()
            .map_err(|error| failed("event selection", error))?;
    }
    EVENTS
        .get_or_init(|| {
            std::thread::Builder::new()
                .name("x11-window-events".to_string())
                .spawn(move || read_events(display, changed))
                .map(|_| ())
                .map_err(|error| format!("the X event thread did not start: {error}"))
        })
        .clone()
}

/// Reports the destruction of the window to its listeners before its X window is destroyed and ends its observation, so the
/// DestroyNotify that the destruction gives later reports nothing to them.
pub(super) fn report_destroyed(window: u32) {
    let observed =
        crate::frontend::locked(OBSERVED.get_or_init(Default::default), "observed windows")
            .remove(&window);
    for listener in observed.iter().flat_map(|entry| &entry.listeners) {
        listener(&WindowEvent::Destroyed);
    }
}

/// Reads the events of the connection until it closes and runs the listeners of each event on the main thread.
fn read_events(display: &'static Display, changed: fn(u32, &WindowEvent)) {
    loop {
        let event = match display.connection.wait_for_event() {
            Ok(event) => event,
            Err(error) => {
                soksak_host::application_log::log_error("window events", failed("events", error));
                return;
            }
        };
        let (window, events) = match event {
            Event::ConfigureNotify(event) => {
                let mut observed = crate::frontend::locked(
                    OBSERVED.get_or_init(Default::default),
                    "observed windows",
                );
                let Some(entry) = observed.get_mut(&event.window) else {
                    continue;
                };
                let frame = (event.x, event.y, event.width, event.height);
                let mut events = Vec::new();
                if entry
                    .frame
                    .is_none_or(|last| (last.2, last.3) != (frame.2, frame.3))
                {
                    events.push(WindowEvent::Resized);
                }
                if entry
                    .frame
                    .is_none_or(|last| (last.0, last.1) != (frame.0, frame.1))
                {
                    events.push(WindowEvent::Moved);
                }
                entry.frame = Some(frame);
                (event.window, events)
            }
            // A focus change inside the window, between its own windows, keeps the focus of the window.
            Event::FocusIn(event) if event.detail != xproto::NotifyDetail::INFERIOR => {
                (event.event, vec![WindowEvent::Focused(true)])
            }
            Event::FocusOut(event) if event.detail != xproto::NotifyDetail::INFERIOR => {
                (event.event, vec![WindowEvent::Focused(false)])
            }
            Event::DestroyNotify(event) => (event.window, vec![WindowEvent::Destroyed]),
            _ => continue,
        };
        if events.is_empty() {
            continue;
        }
        let posted = crate::service::post(Box::new(move |_| {
            for event in &events {
                changed(window, event);
                fire(window, event);
            }
            if events.contains(&WindowEvent::Destroyed) {
                crate::frontend::locked(OBSERVED.get_or_init(Default::default), "observed windows")
                    .remove(&window);
            }
        }));
        if let Err(error) = posted {
            soksak_host::application_log::log_error("window events", error);
            return;
        }
    }
}

/// Runs the listeners of window with event.
fn fire(window: u32, event: &WindowEvent) {
    let observed =
        crate::frontend::locked(OBSERVED.get_or_init(Default::default), "observed windows");
    if let Some(entry) = observed.get(&window) {
        for listener in &entry.listeners {
            listener(event);
        }
    }
}
