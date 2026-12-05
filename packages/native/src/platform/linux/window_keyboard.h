#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>

// The keyboard of the workbench of a window on Linux (docs/spec/native-surfaces.md#keyboard-of-a-surface,
// docs/spec/native-modals.md#keyboard), as the functions of the same names of the macOS webview_geometry.h. The window handle is
// the GtkWindow of the framework. Call every function on the thread that runs the default GLib main context.
//
// The key wait of a window keeps its keys while the decision of the workbench or a modal waits: the keys that a caller injects
// through sp_input_key and the key events that GDK reads from the X server. No pointer event waits, and no time or count ends a
// wait. A wait ends at its events, and the keys then go in their order to the widget that holds the keyboard of the window; a key
// that comes while the keys go, or that a key's delivery makes wait again, waits again in its order.

// Gives the keyboard of window to the workbench: the registered main web view, or, in a window without one, the first widget of
// the content of the window that takes the keyboard. While a modal waits or holds the keyboard, the call records the move and
// leaves the keyboard where it is; the close of the modal runs the recorded move. A move, that of the close of a modal included,
// waits while a left press of a person or of a pointer of sp_input_pointer is open in the window, and the moves that wait run at
// the release of that press in their order (docs/spec/native-surfaces.md#keyboard-of-a-surface).
void sp_window_focus_workbench(void *window);

// Gives the keyboard of the window of the surface host surface to the surface (sp_surface_give_keyboard of webview_geometry.h), as
// a move of the keyboard that sp_window_focus_workbench describes. awaitsRegion tells that the surface declared an image region
// that has not shown. A surface that left its window by the time the move runs leaves the keyboard to the workbench.
void sp_window_focus_surface(GtkWidget *surface, bool awaitsRegion);

// Gives the keyboard of the window of the image region region to the region, as a move of the keyboard that
// sp_window_focus_workbench describes. A region that closed by the time the move runs leaves the keyboard to its surface host.
void sp_window_focus_region(GtkWidget *region);

// A view, a document region or an image region of the surface host surface held the keyboard of its window and closed or hid, and
// GTK left the window without a focus widget: the keyboard goes on inside the surface (sp_surface_give_keyboard of
// webview_geometry.h), as a move of the keyboard that sp_window_focus_workbench describes, which waits for the release of an open
// left press (docs/spec/native-surfaces.md#keyboard-of-a-surface). The move is no call of a host, so it changes no last move, and a
// move that waited gives the keyboard only when the moves before it at the release left the window without a focus widget.
void sp_window_focus_surface_after_close(GtkWidget *surface);

// The surface host surface closes: a last move to it becomes a move to the workbench, and a keyboard inside it goes to the
// workbench now, unless a move waits for the release of a press. Call it before the host leaves its window.
void sp_window_surface_closing(GtkWidget *surface);

// Gives the keyboard of the window of the web view view to view at once, as the move of a person's click does
// (gtk_widget_grab_focus): the host gives it to a modal web view that takes the keyboard. Returns false and sets *error to a
// text that the caller frees with free when view is no web view in a shown window or GTK left the keyboard with another widget.
bool sp_window_focus_webview(void *view, char **error);

// The workbench decided where the keyboard goes: the keys that waited for the decision go, once no modal waits. A window whose
// keys do not wait changes nothing.
void sp_window_keys_decided(void *window);

// The workbench of window ended: the process of its page exited, the page reloads or a new one starts. The keys that waited for
// its decision go as at sp_window_keys_decided.
void sp_window_keys_page_ended(void *window);

// Lets the keys of window wait from the show of a modal web view until sp_window_modal_hold_end. An open modal wait stays as it is.
void sp_window_modal_hold(void *window);

// Ends the modal wait of window, after the modal web view took the keyboard or when the modal closed or failed before that. A modal
// that did not take the keyboard leaves it to the last recorded move. The keys go, once the decision does not wait either. A
// window without a modal wait changes nothing.
void sp_window_modal_hold_end(void *window);

// Returns the keyboard of window to the last move that sp_window_focus_workbench asked for, or to the workbench without one, when
// the modal web view closing closes. Returns false and changes nothing while another modal waits or holds the keyboard. closing
// may be NULL when the modal has left the window.
bool sp_window_keyboard_after_modal(void *window, void *closing);

// sp_window_focus_webview and sp_window_keyboard_after_modal for the language host libraries, which run them on the thread of the
// default main context (main_thread_linux.h).
bool main_sp_window_focus_webview(void *view, char **error);
bool main_sp_window_keyboard_after_modal(void *window, void *closing);

// Installs the event function of GDK of the library once (gdk_event_handler_set), which the key wait, the end of the layout
// transactions by a press or a key down (surface_layout_linux.h) and the watch of the input of a person (input_inject.c) share; no
// other code of the library installs one.
void sp_window_input_watch(void);

// The number of the dispatch of event by the event function of the library, which counts from 1, when the event function
// dispatches event now; 0 for any other event. An event that GDK read from the X server, or that sp_window_dispatch_event gave
// after sp_window_input_watch, is dispatched there; an event that code of the process gives to gtk_main_do_event, such as a wheel
// event that WebKitGTK did not handle and gives again as a copy, is not.
unsigned long sp_window_event_dispatch(GdkEvent *event);

// Gives event, which the caller made in the process, to the event function of GDK as GDK gives an event that it read from the X
// server: to the event function of the library once sp_window_input_watch installed it, and otherwise to gtk_main_do_event, which
// GTK installs in gtk_init and which no framework of the hosts replaces. The caller keeps event.
void sp_window_dispatch_event(GdkEvent *event);

// Opens the wait of the keys of window for the decision of the workbench, as the release of a left press on the workbench of a
// window that holds a surface does (docs/spec/native-surfaces.md#keyboard-of-a-surface).
void sp_window_keys_wait_for_decision(GtkWindow *window);

// Reads the key wait of window: returns whether its keys wait, and sets *decision and *modal to what they wait for.
bool sp_window_keys_wait_state(GtkWindow *window, bool *decision, bool *modal);

// Ends a key event that waited, which the caller of sp_window_keys_take made for window: it delivers the event when dropped is
// false, and when dropped is true the close of window dropped the event before its turn. context is the context of
// sp_window_keys_take, which the call ends. The call owns no event: the key wait frees it after the call.
typedef void (*sp_window_key_deliver)(GtkWindow *window, GdkEvent *event, void *context, bool dropped);

// The key wait of window takes the key event event when the keys of window wait, and then owns it; deliver is called once for it,
// with context, when the wait ends or the close of window drops it. injected tells a key of sp_input_key from a key of the X server.
// Returns false, and takes nothing, when the keys of window do not wait.
bool sp_window_keys_take(GtkWindow *window, GdkEvent *event, bool injected, sp_window_key_deliver deliver, void *context);

// A press of window: it ends the wait for the decision of the workbench, so the keys that waited go before the press. The caller
// delivers the press after the call.
void sp_window_keys_pressed(GtkWindow *window);

// A left press of window (down) or its release (up) passes to the widgets of window, before GTK delivers it: target is the GdkWindow
// that the press or the release goes to. The release of a left press that began on the workbench of a window that holds a surface
// opens the wait for the decision of the workbench (docs/spec/native-surfaces.md#keyboard-of-a-surface). The workbench is a widget
// of the content of the window outside its surface hosts and outside its modal web views; a modal web view, a web view of the
// window other than the main web view, takes the keyboard itself, and a press on a title bar of the window, which is no content,
// asks no decision. The event function of the library follows the presses of a person; sp_input_pointer calls it for the first
// left press and the last left release of its pointers in the window.
void sp_window_pointer_passing(GtkWindow *window, bool down, GdkWindow *target);

// A left press on the workbench of the composition window window (down) or its release, which GPUI receives on a connection of its
// own, so no GdkWindow is its target (workbench_presses_linux.h): the press counts as a press of sp_window_pointer_passing on the
// workbench, and its release opens the wait for the decision of the workbench when window holds a surface.
void sp_window_workbench_left_press(GtkWindow *window, bool down);

// The release of a left press of window was delivered, or, with lost, the press of a person ended without its release in the
// window, because another client took the pointer: the move of the keyboard that waits runs once no other left press of the
// window is open.
void sp_window_press_released(GtkWindow *window, bool lost);
