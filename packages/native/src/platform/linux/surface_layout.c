// The observer of the layout transactions (surface_layout_linux.h).
#include "surface_layout_linux.h"

static sp_surface_layout_observer layoutStarted, layoutEnded;

void sp_surface_layout_observe(sp_surface_layout_observer started, sp_surface_layout_observer ended) {
    layoutStarted = started;
    layoutEnded = ended;
}

void sp_surface_layout_started(GtkWindow *window) {
    if (layoutStarted) layoutStarted(window);
}

void sp_surface_layout_ended(GtkWindow *window) {
    if (layoutEnded) layoutEnded(window);
}
