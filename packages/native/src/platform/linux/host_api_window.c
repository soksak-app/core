#include "host_api_window.h"
#include "main_thread_linux.h"
#include "window_reveal.h"
#include "window_facts.h"

#include <gtk/gtk.h>

// The native calls of this file run on the thread that runs the default GLib main context (main_thread_linux.h).

// The macOS implementation shortens the resize animation of AppKit, whose duration delays the page behind the window frame. GTK 3
// has no resize animation: a resize or a maximize of the window configures its X window at once, and the window manager, not the
// application, owns any animation of the frame, so the operation has nothing to change on Linux.
void main_windowResizeInstant(void) {}

static void showOnMain(void *window) { sp_window_show(window); }
void main_sp_window_show(uintptr_t window) { hostRunOnMain(showOnMain, (void *)window); }

typedef struct {
    uintptr_t window;
    long *order;
    void *read;
} factsBeginCall;

// The GTK facts of the window; the host asks the X server for the order of the window with sp_window_facts_finish after its
// main-thread step. The view that holds the surfaces of a window is the child of the GtkWindow, because no Linux operation makes a
// window composition yet.
static void factsBeginOnMain(void *context) {
    factsBeginCall *call = context;
    GtkWidget *window = (GtkWidget *)call->window;
    GtkWidget *view = window != NULL && GTK_IS_WINDOW(window) ? gtk_bin_get_child(GTK_BIN(window)) : NULL;
    call->read = sp_window_facts_begin(window, view, call->order);
}
void *main_sp_window_facts_begin(uintptr_t window, long *order) {
    factsBeginCall call = { window, order, NULL };
    hostRunOnMain(factsBeginOnMain, &call);
    return call.read;
}

typedef struct {
    uintptr_t window;
    bool onScreen;
} onScreenCall;

static void onScreenOnMain(void *context) {
    onScreenCall *call = context;
    call->onScreen = sp_window_on_screen((void *)call->window);
}
bool main_sp_window_on_screen(uintptr_t window) {
    onScreenCall call = { window, false };
    hostRunOnMain(onScreenOnMain, &call);
    return call.onScreen;
}
