#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>

// The full screen state of a window on Linux (docs/spec/hosts.md#linux-state). An X11 window manager owns the full screen state of
// a client window: a client asks for it with the _NET_WM_STATE client message of the Extended Window Manager Hints, and the window
// manager reports the state in the _NET_WM_STATE property of the window. The request therefore goes to the top-level window of the
// GtkWindow, the top-level window of a foreign GdkWindow (sp_window_foreign_top of window_facts_linux.h) or the X window of a
// window of GDK, and the property change that shows the asked state answers it.

// The result of a full screen request, the FullscreenResult values of the hosts, as on macOS.
enum {
    // The window manager reports the asked state, or the window was already in it.
    SP_FULLSCREEN_DONE = 0,
    // The window is not shown or is minimized, no window manager supports _NET_WM_STATE_FULLSCREEN, or a later request replaced
    // the request.
    SP_FULLSCREEN_REFUSED = 1,
    // The window closed during the request.
    SP_FULLSCREEN_CLOSED = 2,
    // The X server answered a read of the state of the window or the request with an error.
    SP_FULLSCREEN_FAILED = 3,
};

// The answer of a request: result and a static message, NULL for SP_FULLSCREEN_DONE.
typedef void (*sp_window_fullscreen_done)(void *context, int result, const char *message);

// Asks the window manager to switch window to full screen or back and calls done(context, ...) once with the result, on the thread
// that runs the default GLib main context. A refusal and a window already in the asked state are answered in the turn of the call.
// A request while another one waits replaces it, and the earlier one is answered as replaced. The request has no time limit: the
// property change of the asked state, a later request and the close of the window answer it; a window manager that ignores the
// request reports no failure, so the request then waits. A failure of the X server is answered as SP_FULLSCREEN_FAILED, with its
// error in the application log. Returns false, and calls done never, when window is no GtkWindow.
bool sp_window_fullscreen(GtkWindow *window, bool on, sp_window_fullscreen_done done, void *context);
