#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>
#include <stdint.h>

// The observations of a window on Linux (docs/spec/hosts.md#linux-state): the first responder, the sheets, the cursor and the
// occlusion, which window_facts.h declares with blocks for macOS, and the scale factor. A change is a C function with a context pointer instead of a
// block, because GCC compiles no block and Linux has no block runtime, as the main-thread functions of main_thread_linux.h take
// one. Each function runs on the thread of the default GLib main context, which also runs each change.
typedef void (*sp_window_changed)(void *context);
typedef void (*sp_window_on_screen_changed)(void *context, bool onScreen);
typedef void (*sp_window_context_release)(void *context);

// Calls changed with context each time GTK sets the focus widget of window (the signal `set-focus`), after the change, so the
// facts that it reads hold the new responder (`responder` of sp_window_facts_begin). Returns the observation, which the caller ends
// once with sp_window_end_responder_observation of window_facts.h, or NULL when there is no window or no change. The observation
// refers to the window weakly and ends when the window is destroyed; the destruction first unsets the focus widget
// (gtk_window_set_focus with NULL in the disposal of GtkWindow), which is the last change. A later observation of the window ends an
// existing one, which the caller still passes to the end.
void *sp_window_observe_responder(GtkWindow *window, sp_window_changed changed, void *context);

// Returns the observation of the sheets of window, which the caller ends once with sp_window_end_sheet_observation of
// window_facts.h, or NULL when there is no window or no change. GTK attaches no sheet to a window: a GTK dialog is a toplevel
// window of its own, transient for its parent, which the facts count in `children`, and the facts hold `sheet` null. So no sheet
// begins or ends, and the observation never calls changed.
void *sp_window_observe_sheet(GtkWindow *window, sp_window_changed changed, void *context);

// Calls changed with context each time the cursor of a GdkWindow of a web view in window changes (the property `cursor` of
// GdkWindow, which WebKitGTK sets for the page under the pointer) while window is the virtual key window (input_virtual.h), as the
// macOS observation reports the cursor that the application set for the virtual key window. Returns the observation, which the
// caller ends once with sp_window_end_cursor_observation, or NULL when there is no window or no change. The observation refers to
// the window weakly.
void *sp_window_observe_cursor(GtkWindow *window, sp_window_changed changed, void *context);

// Ends the observation that sp_window_observe_cursor returned and frees it, so its change is not called again. It does not use
// the window, so it may run after the window was destroyed.
void sp_window_end_cursor_observation(void *observation);

// Calls changed with context and whether window is on screen (sp_window_on_screen of window_facts.h) each time that state
// changes. The state is judged again after each change of the stacking of the X server, which the library reads from the events
// of the children of the root window (SubstructureNotify), and after each change of the state of window and of the size of the
// screen, once per turn of the default main context. The observation ends when window is destroyed, and a later observation of
// window replaces it; each end calls release with context once, which no change follows. Returns false, and calls nothing,
// when there is no window or no change.
bool sp_window_observe_occlusion(GtkWindow *window, sp_window_on_screen_changed changed, sp_window_context_release release,
    void *context);

// sp_window_observe_occlusion for the language host libraries: window is the address of the GtkWindow, and the observation starts
// on the thread of the default main context (main_thread_linux.h). Its changes and its release run on the worker while that
// thread waits. Returns false, and calls nothing, when there is no window, no change or no release.
bool main_sp_window_observe_occlusion(uintptr_t window, sp_window_on_screen_changed changed, sp_window_context_release release,
    void *context);

typedef void (*sp_window_scale_changed)(void *context, int scale);

// Calls changed with context and the new scale factor of window each time the property `scale-factor` of the GtkWindow changes,
// after the change. GTK changes it when the window moves to a monitor of another scale or the scale of its monitor changes, and
// the scale factor is the backing scale of the window that the library reads with gtk_widget_get_scale_factor. The observation
// ends when window is destroyed and then calls release with context once, which no change follows. Each call adds an
// observation. Returns false, and calls nothing, when there is no window or no change or release.
bool sp_window_observe_scale(GtkWindow *window, sp_window_scale_changed changed, sp_window_context_release release, void *context);

// sp_window_observe_scale for the language host libraries: window is the address of the GtkWindow, and the observation starts on
// the thread of the default main context (main_thread_linux.h). Its changes and its release run on the worker while the main
// thread waits, as the end of the web process of webview_process_end.h does.
bool main_sp_window_observe_scale(uintptr_t window, sp_window_scale_changed changed, sp_window_context_release release,
    void *context);
