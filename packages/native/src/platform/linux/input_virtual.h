#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>

// The virtual key window on Linux (docs/spec/exposure.md#virtual-key-window): one toplevel of this process that holds the
// keyboard focus inside the application while the focus of the X server stays where a person left it. GTK makes a toplevel
// active and gives its focus widget the focus when the toplevel receives a GDK_FOCUS_CHANGE event with `in` true, and a WebKitGTK
// web view sends that state to its page, so the library gives the toplevel such an event made in the process through
// gtk_main_do_event and asks the X server for nothing (docs/spec/hosts.md#x11-display).
//
// The application is really active when a toplevel of it is active and is not the virtual key window: GTK sets that state at a
// focus change that the X server sent, and the library sets it for a composition window at a focus change of the X server in its
// GPUI window, with a focus change made in the process (composition_window.h). Real state wins: the first focus change of the X
// server that makes a toplevel of the application active ends the virtual key window.

// Makes window the virtual key window and reports whether it is. A window that is already active, really or virtually, answers
// true without a change. The application that is really active answers false. Another virtual key window ends first. A window
// that is not shown answers false, because GTK gives the focus only to a visible toplevel. Main thread.
bool sp_input_virtual_enter(GtkWindow *window);

// Ends the virtual key window with a GDK_FOCUS_CHANGE event with `in` false. reason names the ender. Without a virtual key
// window it does nothing. Main thread.
void sp_input_virtual_end(const char *reason);

// The X server focused window, a toplevel of the application or a composition window whose GPUI window holds the focus
// (composition_window.h): ends the virtual key window as a focus change of the X server ends it, and gives the virtual key window
// a focus change out only when it is another window. Without a virtual key window it does nothing. Main thread.
void sp_input_virtual_end_by_focus(GtkWindow *window);

// Gives window a focus change made in the process, with in true or false, through sp_input_virtual_deliver, so GTK makes it
// active or inactive as at a focus change of the X server. Main thread.
void sp_input_virtual_focus(GtkWindow *window, bool in);

// Whether window is the virtual key window.
bool sp_input_virtual_is(GtkWindow *window);

// Whether any window is the virtual key window. Main thread.
bool sp_input_virtual_any(void);

// Whether a toplevel of the application is active and is not the virtual key window. Main thread.
bool sp_input_virtual_real_active(void);

// The reason of the last end of a virtual key window, or NULL before the first end. The string is valid until the next end.
const char *sp_input_virtual_end_reason(void);

// Gives event, made in the process, to GTK. While it runs, the observation of the input of a person (input_inject.c) passes the
// event over, because only an event that GDK read from the X server is input of a person. Main thread.
void sp_input_virtual_deliver(GdkEvent *event);

// Whether sp_input_virtual_deliver runs now.
bool sp_input_virtual_delivering(void);
