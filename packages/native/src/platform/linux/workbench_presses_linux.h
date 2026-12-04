#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>

// The presses of the workbench of a gpuikit window on Linux (docs/spec/hosts.md#gpuikit-decisions, K2). GPUI reads the events of
// its X window on a connection of its own, so the event function of GDK (window_keyboard.h) receives no press of the workbench.
// The library observes the raw button events of the root window on the connection of GDK (raw_events_linux.h) and selects no
// event on the GPUI window: the press that a second client selects on a window can give that client the implicit grab of the
// press, and GPUI would lose the motion and the release of a drag.
//
// A raw press of a button other than a step of the wheel belongs to the workbench of the composition window composition when
// the X server finds the pointer in the GPUI window, the X parent of the X window of composition, and not in composition, whose
// input region holds its surface hosts outside its window overlays: the window under the pointer that the X server reports, which
// follows the input regions, is the GPUI window or a window inside it outside composition. The press ends the open layout
// transactions (sp_surface_layout_end_by_input), then ends the wait of the keys of composition for the decision of the workbench
// (sp_window_keys_pressed), as a press of a view does. A left press is a press on the workbench for the keyboard
// (sp_window_workbench_left_press), and its raw release, which the implicit grab gives to GPUI as well, opens the wait for the
// decision of the workbench and runs the moves of the keyboard that waited for the release (sp_window_press_released). Each press
// of the workbench is a delivery of the observed source `workbench_presses.press`. A move and a scroll end nothing on Linux.

// Observes the presses of the workbench of composition until it is destroyed; a second call for the same window changes nothing.
// Returns false and sets *failure to a text that the caller frees with g_free when composition is not realized or the selection of
// the raw events fails. Call it on the thread that runs the default GLib main context.
bool sp_workbench_presses_watch(GtkWindow *composition, char **failure);
