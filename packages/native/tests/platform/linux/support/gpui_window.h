// A GPUI window with its composition window for the checks of the window operations on a composition window
// (composition_window.h, docs/spec/hosts.md#linux-state). A client of its own stands for GPUI: on a connection of its own it creates
// the top-level window and the focus proxy, an InputOnly child window of size 1 × 1 at (-1, -1) that selects the keys, names the
// proxy in _GPUI_FOCUS_PROXY of the top-level window and maps both, as GPUI does. The library makes the composition window in the
// top-level window (sp_composition_window_create). The stand-in reads no event of its connection and moves no input focus to the
// target of the keyboard; composition_window_test checks the library against a stand-in that does.
#pragma once

#include <X11/Xlib.h>
#include <gtk/gtk.h>
#include <webkit2/webkit2.h>

typedef struct {
    // The connection of the stand-in, its top-level window and its focus proxy.
    Display *client;
    Window top;
    Window proxy;
    // The composition window that the library made in top.
    GtkWindow *window;
} gpuiWindow;

/// Creates the top-level window of width × height at (x, y) of the root window with its focus proxy, maps both and makes the
/// composition window in it, which shows. Ends the check when the stand-in opens no connection or the library makes no composition
/// window.
gpuiWindow gpuiWindowOpen(int x, int y, int width, int height);

/// Moves view, the web view of page, a window of mainWindowCreate that was not shown, into the composition of window as a native
/// web view (sp_composition_add_view) at the frame of width × height at (x, y) of the composition, and destroys page.
void gpuiWindowTakeView(gpuiWindow *window, GtkWindow *page, WebKitWebView *view, int x, int y, int width, int height);

/// Closes the composition window, as the gpuikit adapter closes it before GPUI removes its window, then destroys the top-level
/// window and closes the connection of the stand-in.
void gpuiWindowClose(gpuiWindow *window);
