#pragma once

#include <gtk/gtk.h>

// The observer of the layout transactions of the process on Linux (docs/spec/native-surfaces.md#layout-transaction), as
// surfaceLayoutObserve of the macOS implementation. A layout transaction of a window calls sp_surface_layout_started when a
// preparation of the window starts, before its ready, and sp_surface_layout_ended when the transaction of the window ends, and
// each calls the observer with the window. Call every function on the thread that runs the default GLib main context.
typedef void (*sp_surface_layout_observer)(GtkWindow *window);

// Registers the observer and replaces the earlier one.
void sp_surface_layout_observe(sp_surface_layout_observer started, sp_surface_layout_observer ended);

// Calls the registered observer of a started or an ended transaction of window; without an observer they call nothing.
void sp_surface_layout_started(GtkWindow *window);
void sp_surface_layout_ended(GtkWindow *window);
