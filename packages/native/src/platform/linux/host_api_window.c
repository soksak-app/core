#include "host_api_window.h"
#include "main_thread_linux.h"
#include "window_reveal.h"

// The native calls of this file run on the thread that runs the default GLib main context (main_thread_linux.h).

// The macOS implementation shortens the resize animation of AppKit, whose duration delays the page behind the window frame. GTK 3
// has no resize animation: a resize or a maximize of the window configures its X window at once, and the window manager, not the
// application, owns any animation of the frame, so the operation has nothing to change on Linux.
void main_windowResizeInstant(void) {}

static void showOnMain(void *window) { sp_window_show(window); }
void main_sp_window_show(uintptr_t window) { hostRunOnMain(showOnMain, (void *)window); }
