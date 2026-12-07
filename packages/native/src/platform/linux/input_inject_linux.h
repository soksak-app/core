// The parts of the input of a window on Linux (input_inject.c) that the action of a person (input_person.h) and the input
// reference (input_reference.h) share with it: the content of a window, the GdkWindow that GDK routes a point to and the pointer
// events that the library makes in the process. Call every function on the thread that runs the default GLib main context.
#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>

// Whether window is mapped and not iconified, which a window must be to take input.
bool sp_input_window_shown(GtkWindow *window);

// The top left of the content of window in the coordinates of its GdkWindow, the toplevel coordinates of the input: a point x, y
// of the content is the point *x + x, *y + y of the GdkWindow; the content of a composition window is its GPUI window, which
// holds it at its top left. Returns false and sets *failure (freed with free) when the window has no content.
bool sp_input_content_origin(GtkWindow *window, int *x, int *y, char **failure);

// The deepest shown GdkWindow under window at its point x, y that holds the point in its input region, as GDK routes the event of
// a person, with the point in its coordinates in *localX, *localY; window itself when no window inside it holds the point.
GdkWindow *sp_input_window_at(GdkWindow *window, double x, double y, double *localX, double *localY);

// A button event of type for target at its point x, y: button 0 is the left and 1 the right button, and buttons the mask of the
// buttons held before the event (bit 0 left, bit 1 right). The device is the pointer of the default seat. The caller frees the
// event with gdk_event_free.
GdkEvent *sp_input_button_event(GdkEventType type, GdkWindow *target, double x, double y, int button, unsigned long buttons);

// A motion event for target at its point x, y with the held buttons, as sp_input_button_event makes it.
GdkEvent *sp_input_motion_event(GdkWindow *target, double x, double y, unsigned long buttons);

// A smooth scroll event for target at its point x, y that moves the area of the widget of target by deltaX, deltaY pixels, in the
// scroll units of that area, as sp_input_button_event makes it.
GdkEvent *sp_input_scroll_event(GdkWindow *target, double x, double y, double deltaX, double deltaY);
