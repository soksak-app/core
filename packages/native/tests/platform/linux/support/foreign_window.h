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

/// Ends the container of window in the order of the drop of a wry web view: the web view, which the content of window holds, then
/// the container X window, and waits until GTK destroyed window. GDK destroys the X windows of the web view itself, hears the
/// DestroyNotify of the container through the structure events that this function selects, marks the foreign GdkWindow destroyed and
/// sends window GDK_DESTROY, at which GTK destroys window without a request for an X window that no longer exists. wry names no
/// widget of the foreign GdkWindow, so this function names window, to which GDK sends the event. A GtkWindow whose foreign window
/// was destroyed without the structure events unmaps that window at its destroy and ends the process with BadWindow; a GtkWindow
/// that is destroyed before its container sends the container WM_DELETE_WINDOW, as a window manager would, and GDK, whose
/// connection created the container, receives that event and warns that it names no top-level window of its own. The top-level
/// window outlives the containers, because its destroy destroys the containers in the X server.
void foreignContainerEnd(GtkWindow *window);
