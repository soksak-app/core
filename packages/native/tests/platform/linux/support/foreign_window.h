// The container of a child web view that wry 0.58 makes in an X window (create_container_x11_window and create_gtk_window in
// src/webkitgtk/mod.rs), for the checks of the window operations on a GtkWindow whose GdkWindow is a foreign child window
// (docs/spec/hosts.md#linux-state). wry creates a container X window as a child of the window of the application, wraps it with
// gdk_x11_window_foreign_new_for_display, sets that GdkWindow as the window of a new GtkWindow at its realize, adds a box with the
// web view, shows the GtkWindow and places it in its parent with gtk_window_move and gdk_window_resize.
#pragma once

#include <X11/Xlib.h>
#include <gtk/gtk.h>

/// Wraps a new container X window of width × height at (x, y) of top in window the way wry does and gives window its content after
/// the realize, as wry adds its box after it: the box and the web view of window, which mainWindowCreate made. A box that is added
/// before the realize would be realized in the GdkWindow that GtkWindow made for itself, which no one maps.
void foreignContainer(GtkWindow *window, Window top, int x, int y, int width, int height);

/// Names window as the widget of its foreign GdkWindow. wry sets the foreign GdkWindow without naming the GtkWindow as its widget,
/// which the unrealize of a destroyed GtkWindow asserts, so a check calls it for each container before mainWindowEnd destroys the
/// containers. GDK sends the foreign window of a destroyed GtkWindow WM_DELETE_WINDOW, as a window manager would, and warns that it
/// receives that event for a window that is no top-level window of its own. The top-level window outlives the containers, because
/// a GtkWindow whose foreign window the X server destroyed ends the process with an X error at its destroy.
void foreignContainerEnd(GtkWindow *window);
