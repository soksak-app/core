#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>

// The title bar and the window buttons of a window on Linux (docs/spec/hosts.md#linux-state). An X11 window manager draws the
// title bar and the window buttons of a GtkWindow in its frame, outside the X window of the client, and a title bar that GTK draws
// itself (gtk_window_set_titlebar) lies above the child of the window. In both cases the page of the main web view lies below the
// title bar and no window button lies in the page, so the page leaves no area of its first row to the window buttons.
//
// Call each function on the thread that runs the default GLib main context.

// Writes the area of the window buttons in the page, {x, y, width, height} relative to the top left of the content, to out: all
// four are 0, because no window button lies in the page.
void windowControls(GtkWindow *window, double *out);

// Returns the height (pt) of the title bar in the content of the window: 0, because no title bar lies in the page. Returns -1 for a
// handle that is not a GtkWindow.
double windowTitlebarHeight(GtkWindow *window);

// Checks a title bar height (pt) for the window and changes nothing, because no title bar lies in the page. Returns false and writes
// a malloc'd sentence to failure, which the caller frees, when height is not a positive finite number or the handle is not a
// GtkWindow; the failure is also written to the application log.
bool windowSetTitlebarHeight(GtkWindow *window, double height, char **failure);
