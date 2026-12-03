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
// Call it on the thread that runs the default GLib main context. Returns false when the display has no monitor, and writes an
// error string that the caller releases with free() to error. On success error is NULL.
bool sp_window_place_new(GtkWindow *window, char **error);

// The first presentation of a new window on the screen.
//
// WebKitGTK draws only the web view of a mapped window, so a page drawn after the window is shown leaves the window empty while it
// opens. This function makes the window transparent (the opacity of the toplevel, _NET_WM_WINDOW_OPACITY 0), and, when the first
// load of the registered main web view ends (WEBKIT_LOAD_FINISHED of load-changed, which also follows a failed load) and the
// window is mapped, makes it opaque at the next after-paint of the frame clock of the window and calls the waiters of
// sp_window_after_reveal. The caller shows the window after this function, and the window draws the page while it is
// transparent. A load that ended before the call still has its URI and is judged as ended.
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
// other window, and leaves a window that is already its only mapped window where it is. A window manager gives the window the
// input focus when a person activates it. Before the window, it shows the registered main web view and each container between it
// and the window, which a framework can leave hidden until it shows the window, and no other widget.
//
// Call it on the thread that runs the default GLib main context.
void sp_window_show(GtkWindow *window);
