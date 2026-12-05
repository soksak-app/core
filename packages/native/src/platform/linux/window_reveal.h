#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>

// Places a new window, before the host shows it, centered in the work area of the monitor of the frontmost mapped toplevel window
// of the application, the monitor that holds most of that window, and of the primary monitor when the application maps no other
// window. A framework creates a window at a position of its own or of the window manager, which for an application with windows
// on several monitors need not be the monitor of its frontmost window. The window is moved with gtk_window_move, which positions
// the frame of a window manager with the gravity of the window, and the size that is centered is the size of its content, because
// the frame of a window that is not mapped yet has no size. The host moves or sizes the window after this call when it restores a
// stored frame.
//
// A container window, the GtkWindow that wry makes for a child web view in another X window, stands for its top-level window
// (sp_window_foreign_top of window_facts_linux.h): the function centers that window with its size and moves it with XMoveWindow,
// and the container keeps its position in it. The containers of one top-level window are one window of the application.
//
// Call it on the thread that runs the default GLib main context. Returns false when the display has no monitor or the X server
// answers a read or the move of a window with an error, and writes an error string that the caller releases with free() to
// error. On success error is NULL.
bool sp_window_place_new(GtkWindow *window, char **error);

// The first presentation of a new window on the screen.
//
// WebKitGTK draws only the web view of a mapped window, so a page drawn after the window is shown leaves the window empty while it
// opens. This function makes the window transparent (the opacity of the toplevel, _NET_WM_WINDOW_OPACITY 0), and, when the first
// load of the registered main web view ends (WEBKIT_LOAD_FINISHED of load-changed, which also follows a failed load) and the
// main web view is mapped, makes it opaque at the next after-paint of the frame clock that paints the main web view and calls the
// waiters of sp_window_after_reveal. The caller shows the window after this function, and the window draws the page while it is
// transparent. A load that ended before the call still has its URI and is judged as ended. For a container window
// (sp_window_foreign_top of window_facts_linux.h) the opacity is that of its top-level window, and the container keeps none. The
// clock is the frame clock of the window.
//
// Only a compositing manager applies the opacity of a window: under a window manager that does not compose, and on Xvfb, the
// window is visible while its reveal is pending. On a page that draws in every frame, the after-paint can show an earlier frame
// than the first screen of the page (frame_clock_presentation_test.c); the end of the next presentation update of the web view
// is a patch of the WebKit fork (docs/spec/hosts.md#linux-state).
//
// Call it on the thread that runs the default GLib main context. Returns false when no main web view is registered for the window,
// and writes an error string that the caller releases with free() to error. On success error is NULL. A call while a reveal of
// the window is pending changes nothing and returns true.
bool sp_window_reveal_after_load(GtkWindow *window, char **error);

// The call of sp_window_after_reveal: revealed is true when the window was revealed, and false when the window was destroyed while
// its reveal was pending.
typedef void (*sp_window_revealed)(void *context, bool revealed);

// Calls done(context, true) once window is revealed: at once for a window whose reveal is not pending, and otherwise right after
// sp_window_reveal_after_load made it opaque, in the order of the calls. A window that is destroyed while its reveal is pending
// calls done(context, false). A window that waits for its reveal shows nothing under a compositing manager, so a wait for the
// screen that shows its state waits for the reveal first. Call it on the thread that runs the default GLib main context.
void sp_window_after_reveal(GtkWindow *window, sp_window_revealed done, void *context);

// Puts a window on the screen without taking the input focus from another application (docs/spec/hosts.md#linux-state).
//
// The application is active when one of its toplevel windows has the input focus. An active application presents the window: it
// maps it, raises it and gives it the input focus. An application that is not active maps the window without the input focus and
// orders it directly above its own frontmost window in the stacking order of the X server, or behind every window when it shows no
// other window, and leaves a window that is already its only mapped window where it is. A window manager gives the window the input
// focus when a person activates it. Without a window manager, the show of a container window by an application that is not active
// gives its top-level window the input focus, without a raise, while the focus is None, or PointerRoot or the root window with the
// pointer over no other top-level window, because the X server would then deliver the keys to no window of that framework. Before
// the window, it shows the registered main web view and each container between it and the window, which a framework can leave
// hidden until it shows the window, and no other widget. For a container window it raises, focuses or orders the top-level window
// of the container, which the framework maps itself, and leaves the order of the containers in that window; a failure to read that
// window is written to the application log as `window show`, and the show then changes nothing. A NULL window, the handle 0, is no
// window, and its show changes nothing, as the show of a nil window does on macOS.
//
// Call it on the thread that runs the default GLib main context.
void sp_window_show(GtkWindow *window);

// Moves the input focus of the X server to the top-level window (sp_window_foreign_top of window_facts_linux.h) of window, a
// container window such as a composition window, with SetInputFocus, RevertToParent and time, an X time that the caller reads,
// inside a trap of X errors. It raises no window and asks no window manager: the caller calls it while a window of the application
// holds the focus, and ICCCM 4.1.7 lets a client of the Locally Active model move the focus among its own windows then. Sets
// *serial to the serial of SetInputFocus on the connection of GDK: the X server gives each event the serial of the last request of
// the connection that it handled before the event, so an event with an earlier serial precedes the request. Returns false and
// sets *failure (freed with free) when window has no such top-level window or the X server refuses the request. Call it on the
// thread that runs the default GLib main context.
bool sp_window_focus_foreign_top(GtkWindow *window, guint32 time, unsigned long *serial, char **failure);

// Raises the top-level X window top of another client and asks for its input focus with time, as sp_window_focus_foreign_top does
// for the top-level window that it reads: through _NET_ACTIVE_WINDOW when a window manager supports it, and otherwise with
// RaiseWindow and SetInputFocus inside a trap of X errors, so a window that its client destroyed after the caller read it ends no
// process. Returns false and sets *failure (freed with free), which names the refused request, when GDK makes no GdkWindow for
// top or the X server refuses a request. Call it on the thread that runs the default GLib main context.
bool sp_window_focus_top(GdkDisplay *display, unsigned long top, guint32 time, char **failure);

// Activates the top-level X window top of another client as the show of an active application activates the top-level window of
// a container window: sp_window_focus_top with the later of the user time of GDK and _NET_WM_USER_TIME of top when a window manager
// supports _NET_ACTIVE_WINDOW, because a window manager may refuse a request whose time precedes the last event of a person in top,
// and with the current time of the X server without one, because the user time of GDK precedes the focus changes that GDK did not
// read, which would make the X server ignore the request. Returns false and sets *failure (freed with free) as sp_window_focus_top
// does. Call it on the thread that runs the default GLib main context.
bool sp_window_activate_top(GdkDisplay *display, unsigned long top, char **failure);

// The call of sp_window_show_hold_next with the window whose show it held.
typedef void (*sp_window_held)(void *context, GtkWindow *window);

// Holds the next show of a window that is not mapped, for a diagnostic recording of a new window that starts before the window
// goes on screen (sp_capture_hold_new_window). The next sp_window_show of a window that GTK does not map leaves that window off the
// screen and calls held(context, window) once; every other show is unchanged. A held window that is destroyed ends the held show.
// Returns false while a hold is set or a show is held. Only a diagnostic recording sets a hold, so a show of an application that
// records nothing never meets one.
//
// Call it on the thread that runs the default GLib main context.
bool sp_window_show_hold_next(sp_window_held held, void *context);

// Ends the hold: shows the held window as sp_window_show does and waits until the X server processed the requests of the show,
// or drops a hold that no show took. Returns the shown window with the reference of the hold, which the caller releases with
// g_object_unref, or NULL when no show was held. A call without a hold changes nothing.
//
// Call it on the thread that runs the default GLib main context.
GtkWindow *sp_window_show_release_held(void);
