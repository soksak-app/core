// The container of a child web view that the wry fork makes in an X window of another client (new_x11 and create_gtk_window in
// src/webkitgtk/mod.rs), for the checks of the window operations on a container window (docs/spec/hosts.md#linux-state). wry
// realizes a new GtkWindow, whose GdkWindow GDK creates with a frame clock, turns off the frame synchronization of that GdkWindow,
// reparents it into a foreign GdkWindow of the X window of the application, adds a box with the web view, shows the GtkWindow and
// places it in its parent with gtk_window_move, gdk_window_resize and an allocation.
#pragma once

#include <X11/Xlib.h>
#include <gtk/gtk.h>

/// Makes window, which mainWindowCreate made, the container of width × height at (x, y) of top the way wry does.
void foreignContainer(GtkWindow *window, Window top, int x, int y, int width, int height);

/// Ends the container of window as the drop of a wry web view does: destroys window, whose destruction destroys its GdkWindow and
/// the X window of the container through GDK and leaves top mapped, and waits until GTK destroyed window.
void foreignContainerEnd(GtkWindow *window);
