#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>
#include <stdint.h>
#include <webkit2/webkit2.h>

// The registration of the main web view of a window on Linux, beside sp_window_main_webview of window_facts.h, which returns the
// registered web view of a GtkWindow. The main web view is the web view of the framework that shows the main page in the window
// (docs/spec/hosts.md#linux-state).
//
// Registers main as the main web view of window. Returns false and sets *failure to a static text when main is not in window
// or window has another main web view. A second call with the registered web view returns true. The registration ends when
// main is finalized, so sp_window_main_webview never returns a web view that no longer exists. Call it on the thread that runs
// the default GLib main context.
bool sp_window_register_main(GtkWindow *window, WebKitWebView *main, const char **failure);

// The top-level window of a GtkWindow whose GdkWindow is a foreign window (docs/spec/hosts.md#linux-state). wry makes the
// container of a child web view on X11 a GtkWindow around a foreign X window, a child of the window of the application, whose
// position, stacking and opacity belong to that window. The operations that concern the window itself, the placement, the
// raise and restack of a show, the opacity of a reveal and the frame, content and on-screen facts, act on the top-level window:
// the nearest X window from the GdkWindow toward the root window that holds WM_STATE, which an ICCCM window manager sets on the
// client windows that it manages, or the child of the root window when none does, as without a window manager.
//
// Sets *top to that top-level window, or to 0 when the GdkWindow of window is a window of GDK, which GTK places, stacks and makes
// transparent itself. Returns false and sets *failure (freed with free) when window is not realized or the X server answers a read
// of the window tree with an error, such as for a window that it no longer knows. The reads go through the XCB connection of the
// Xlib connection of GDK after its pending requests, so the error of a read returns here instead of reaching the error handler of
// GDK. Call it on the thread that runs the default GLib main context.
bool sp_window_foreign_top(GtkWindow *window, uint32_t *top, char **failure);

// The origin of the screen coordinates in the coordinates of the root window of display, in the pixels of GDK: the top left of
// the primary monitor of GDK, which is the RandR monitor that the X server marks primary, or the first monitor when the X server
// marks none (docs/spec/exposure.md, docs/spec/hosts.md#linux-state). A point of the screen coordinates is the point of the root
// window minus the origin. Returns false and sets *failure (freed with free) when the display has no monitor. Call it on the
// thread that runs the default GLib main context.
bool sp_screen_origin(GdkDisplay *display, int *x, int *y, char **failure);
