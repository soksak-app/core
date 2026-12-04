#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>

// The composition window of a gpuikit window on Linux (docs/spec/hosts.md#gpuikit-decisions, K2): the GtkWindow that holds the window
// composition of a GPUI window, which the library takes as the window of that GPUI window. Call every function on the thread that
// runs the default GLib main context.
//
// The library creates the GtkWindow with the steps of create_gtk_window of wry-v0.58.2-soksak.3: GDK realizes its GdkWindow as a
// top-level window with a frame clock of its own, the frame synchronization of GDK is off, because no window manager manages a
// window inside the GPUI window and answers it, and the GdkWindow is reparented into the X window of GPUI at its top left with the
// content size of that window, which it follows. The GtkWindow holds a vertical box with the native view of the window
// (sp_window_native_view of webview_geometry.h); the framework packs its menu bar at the top of the box. The library observes the
// presses of the workbench of the window (sp_workbench_presses_watch of workbench_presses_linux.h).
//
// The keyboard: GPUI owns the focus proxy of its window, an InputOnly child window of the GPUI window of size 1 x 1 at (-1, -1) on
// which GPUI selects the keys, and moves the X input focus from the GPUI window to the proxy when the window manager gives it to the
// GPUI window. The library moves the X input focus only between the proxy and the composition window: to the composition window
// when a widget of it takes the focus or when the proxy receives the focus while the composition window has a focus widget, and to
// the proxy when the workbench takes the keyboard or when the composition window receives the focus without a focus widget. A move
// at a FocusIn takes the time of that event, and a move of the focus widget or of the workbench runs only while the focus lies on
// the proxy or the composition window and takes the time of the last FocusIn of either, so the X server ignores a move that a later
// focus change of another client made stale (SetInputFocus of dix/events.c). The X server delivers a key to the focus window alone
// when the window under the pointer lies outside it, so the keys of the workbench go to GPUI and the keys of a view to GTK wherever
// the pointer lies.
//
// The framework destroys the composition window before it destroys its GPUI window, whose destroy would destroy the X window of the
// composition window under GDK.

// Creates the composition window of the GPUI window gpui, the X window id of a top-level window of GPUI, whose focus proxy is the
// X window focusProxy, shows it and returns it. Returns NULL and sets *error to a text that the caller frees with free when gpui is
// no window of the X display of GDK, focusProxy is no child window of gpui, or the X server refuses a request.
GtkWindow *sp_composition_window_create(unsigned long gpui, unsigned long focusProxy, char **error);

// Whether window is a composition window that sp_composition_window_create made.
bool sp_composition_window_is(GtkWindow *window);

// Gives the keyboard of the composition window window to the workbench: removes the focus widget of the window and moves the X
// input focus from the composition window to the focus proxy. focusWorkbenchNow of window_keyboard.c calls it.
void sp_composition_window_focus_workbench(GtkWindow *window);
