// The diagnostic input reference on Linux: an ordinary GtkTextView above the composition of one window
// (docs/spec/endpoint.md#diagnostic-builds, docs/spec/hosts.md#linux-state), as the functions of the same names of the macOS
// input_reference.h. The window handle is the GtkWindow of the framework.
#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>

// Reply and failure are borrowed UTF-8 strings, valid only during the callback. Exactly one is non-NULL.
typedef void (*sp_input_reference_done)(void *context, const char *reply, const char *failure);

// Call on the main thread. Actions are open, read, focus, wait-document, wait and close; only the two waits accept expected.
// Open puts the text view as the top overlay child of the window composition (webview_geometry.h) without a change of the focus
// or the activation; a window without a composition is refused. The document is the text of the buffer with the preedit of the
// input method context of the text view at the cursor, and marked is the range of that preedit. focused tells that the text view
// is the focus widget of the window, and inputContextCurrent that it has the keyboard focus (gtk_widget_has_focus), the state in
// which GTK gives its input method context the focus. Wait observes the buffer and the preedit without a limit and requires no
// marked text; wait-document does not require it. Close and the destruction of the window remove the reference and cancel a
// pending wait.
void sp_input_reference(void *window, const char *action, const char *expected, sp_input_reference_done done, void *context);

// Whether widget is the text view of the open reference of window. The reference is a widget of the host outside the
// workbench, so a focus widget in it is a native view also in a window whose workbench is native UI. Call on the main thread.
bool sp_input_reference_holds(GtkWindow *window, GtkWidget *widget);

// Ends the pending wait of the reference of window, if any: its done gets the failure `input reference did not reach the expected
// document before <reason>: <state>`, the state as the JSON of a read. Call on the main thread.
void sp_input_reference_end(void *window, const char *reason);
