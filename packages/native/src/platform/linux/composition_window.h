#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>

// The composition window of a gpuikit window on Linux (docs/spec/hosts.md#gpuikit-decisions, K2): the GtkWindow that holds the window
// composition of a GPUI window, which the library takes as the window of that GPUI window. Call every function on the thread that
// runs the default GLib main context.
//
// The library creates the GtkWindow with the steps of create_gtk_window of wry-v0.58.2-soksak.3: GDK realizes its GdkWindow as a
// top-level window with a frame clock of its own, the frame synchronization of GDK is off, because no window manager manages a
// window inside the GPUI window and answers it, and the GdkWindow is reparented into the X window of GPUI at its top left with the
// content size of that window, which it follows. The GtkWindow holds a vertical box with the native view of the window
// (sp_window_native_view of webview_geometry.h) and the menu bar of the application at the top of the box (menu_bar.h). The
// library observes the presses of the workbench of the window and the key downs of its focus proxy (sp_workbench_presses_watch of
// workbench_presses_linux.h).
//
// The keyboard: GPUI owns the focus proxy of its window, an InputOnly child window of the GPUI window of size 1 x 1 at (-1, -1) on
// which GPUI selects the keys, and GPUI alone moves the X input focus inside its window: to the target of the keyboard, which the
// library names in the property _GPUI_FOCUS_TARGET of type WINDOW of the GPUI window, at the WM_TAKE_FOCUS of an activation with
// the time of that message, at a FocusIn that leaves the focus on the GPUI window itself with the time of that event, and again
// with the time of the last activation whenever the library changes the target while the focus lies in the GPUI window. The target
// is the composition window while it has a focus widget and the focus proxy otherwise; the library deletes the property, which
// names the proxy, when it destroys the composition window. GPUI knows the time of each activation of its window, so the X server
// ignores a move that a later focus change of another client made stale (SetInputFocus of dix/events.c), and the library, which
// reads no event of an activation, names no time for a move inside the GPUI window. The X server delivers a key to the focus window
// alone when the window under the pointer lies outside it, so the keys of the workbench go to GPUI and the keys of a view to GTK
// wherever the pointer lies.
//
// The composition window is active while its GPUI window has the focus, on the proxy as well, as the window of a view on macOS
// stays the key window while GPUI is the first responder: WebKitGTK takes the active state of its web views from the focus changes
// of their toplevel. The library counts the focus of the GPUI window from its focus changes as GDK counts the focus of a toplevel,
// so a keyboard grab of another window takes it; it gives the composition window a focus change made in the process
// (input_virtual.h) when the GPUI window gets or loses the focus, and stops the focus change out that GDK gives the composition
// window while the GPUI window has the focus.
//
// No window manager manages the composition window, so the window operations that concern its top-level window, the window
// number, the frame, the stacking, the show and the activation, take the GPUI window as that window (sp_window_foreign_top of
// window_facts_linux.h). The library gives the GPUI window the focus only through its show and activation. The show asks through
// _NET_ACTIVE_WINDOW when a window manager supports it and the X server otherwise. The show names the later of the user time
// of GDK and _NET_WM_USER_TIME of the GPUI window, which GPUI sets from its keys and presses, or either alone when the other is
// absent, and without a window manager the current time; without a window manager, the show of an application that is not active
// gives the focus only when no window holds it, and raises no window. In an application that is really active the activation moves
// the focus to the GPUI window with SetInputFocus at the current time of the X server, raises no window and asks no window
// manager, and ends when the focus lies in the GPUI window and the composition window is active; in one that is not, it moves no
// focus of the X server and makes the composition window the virtual key window (input_virtual.h), as for any other window.
//
// The framework destroys the composition window before it destroys its GPUI window, whose destroy would destroy the X window of the
// composition window under GDK.

// Creates the composition window of the GPUI window gpui, the X window id of a top-level window of GPUI, whose focus proxy is the
// X window focusProxy, shows it and returns it. Returns NULL and sets *error to a text that the caller frees with free when gpui is
// no window of the X display of GDK, focusProxy is no child window of gpui, or the X server refuses a request.
GtkWindow *sp_composition_window_create(unsigned long gpui, unsigned long focusProxy, char **error);

// Reads the focus proxy that the GPUI window gpui names in its property _GPUI_FOCUS_PROXY of type WINDOW into *proxy. Returns false
// and sets *error to a text that the caller frees with free when GDK has no X11 display or gpui names no focus proxy, as a window
// that is no GPUI window or no longer exists.
bool sp_composition_window_focus_proxy(unsigned long gpui, unsigned long *proxy, char **error);

// The top inset of the workbench of a composition window: the height at which GTK places the native view below the menu bar, which
// the root of the workbench takes as its top inset, so the window points of the workbench and of the composition agree.
typedef void (*sp_composition_window_inset)(void *context, double inset);

// Opens the composition window of the GPUI window gpui for the framework adapter: reads the focus proxy that gpui names
// (sp_composition_window_focus_proxy), creates the window (sp_composition_window_create) and calls inset with context in a task of
// hostRunOnWorker (main_thread_linux.h) with the top inset each time GTK lays out the native view, the first time after the
// window shows, until the window closes. Returns NULL and sets *error to a text that the caller frees with free when either step
// fails.
GtkWindow *sp_composition_window_open(unsigned long gpui, sp_composition_window_inset inset, void *context, char **error);

// Closes a composition window: destroys it, after which inset is not called again. Returns false and sets *error to a text that the
// caller frees with free when window is no composition window, which it leaves as it is.
bool sp_composition_window_close(GtkWindow *window, char **error);

// The two functions above on the thread that runs the default GLib main context, for the framework adapter.
void *main_sp_composition_window_open(unsigned long gpui, sp_composition_window_inset inset, void *context, char **error);
bool main_sp_composition_window_close(void *window, char **error);

// Whether window is a composition window that sp_composition_window_create made.
bool sp_composition_window_is(GtkWindow *window);

// Whether window is a composition window whose GPUI window has the focus: the focus of the X server lies in the GPUI window and no
// keyboard grab of another window holds it, as GDK counts the focus of a toplevel from the focus changes that it read. The
// application is really active, the window is the key window and the activation of the window ends on this state
// (window_facts.c, input_inject.c). Main thread.
bool sp_composition_window_key(GtkWindow *window);

// The keyboard of a container window of a web view in a GPUI window, such as the GtkWindow that wry makes for the main web view of
// the page workbench: the X server gives a key to the focus window alone when the window under the pointer lies outside it, and
// GPUI keeps the focus on its proxy while no target is named, so the web view receives a key only while the target of the keyboard
// of the GPUI window is the container window. The library names the X window of window in _GPUI_FOCUS_TARGET of the GPUI window,
// the X parent of window, when a widget of window takes the focus (set-focus, which WebKit causes at a press and
// sp_window_focus_workbench and sp_window_focus_webview cause through gtk_widget_grab_focus) and, when named is true, at once while
// window is mapped and has a focus widget. It deletes the property, which then names the proxy, when window loses its focus widget,
// unmaps or is destroyed while the property names it. A later call for the same window only names it when named is true. Returns
// false and sets *error to a text that the caller frees with free when window is no realized GtkWindow, is a composition window,
// which names its own target, or lies in an X window that names no focus proxy in _GPUI_FOCUS_PROXY.
bool sp_container_window_keyboard(GtkWindow *window, bool named, char **error);

// sp_container_window_keyboard on the thread that runs the default GLib main context, for the framework adapters.
bool main_sp_container_window_keyboard(void *window, bool named, char **error);

// Whether a focus change of the GPUI window with the XInput 2 detail detail gives or takes its focus, as GDK counts the focus of a
// toplevel: the details Ancestor, Virtual, Nonlinear and NonlinearVirtual. The detail Inferior moves the focus inside the window,
// and the details Pointer and PointerRoot concern the pointer focus, which the library does not count (composition_window.c).
bool sp_composition_window_focus_counted(int detail);
