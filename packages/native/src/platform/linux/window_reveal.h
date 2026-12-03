#pragma once

#include <gtk/gtk.h>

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
