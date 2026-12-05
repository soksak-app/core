#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>

// The open presses of the pointers of sp_input_pointer on Linux (input_inject.h), which the keyboard of the workbench reads
// (window_keyboard.h), as the function of the same name of the macOS input_press_context.h.

// Whether any pointer of sp_input_pointer holds an open press of the button, 0 left and 1 right, in window. Main thread.
bool sp_input_press_open(GtkWindow *window, int button);
