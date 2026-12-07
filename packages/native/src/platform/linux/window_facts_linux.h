#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>
#include <stdint.h>
#include <webkit2/webkit2.h>

// The registration of the main web view of a window on Linux, beside sp_window_main_webview of window_facts.h, which returns the
// registered web view of a GtkWindow. The main web view is the web view of the framework that shows the main page in the window
// (docs/spec/hosts.md#linux-state).
//
// Registers main as the main web view of window. Returns false and sets *failure to a static text when main is not in window
// or window has another main web view. A second call with the registered web view returns true. The registration ends when
// GObject disposes main, which comes before its finalization, so sp_window_main_webview never returns a web view that was
// destroyed or no longer exists. Call it on the thread that runs the default GLib main context.
bool sp_window_register_main(GtkWindow *window, WebKitWebView *main, const char **failure);

// The refusal of sp_window_register_main without the registration: NULL when main can be registered as the main web view of window
// or is registered already, and otherwise the static text that sp_window_register_main sets. The registration of the language
// host libraries judges main with it before its steps and registers main only after every step succeeded. Call it on the thread
// that runs the default GLib main context.
const char *sp_window_main_refusal(GtkWindow *window, WebKitWebView *main);

// The registration of the main web view for the language host libraries whose framework gives the web view, as nativeWindowSetMainWebview
// of host_api_webview.h, which finds the web view in the widget tree of the window, registers it: window is the address of the GtkWindow
// and main the address of the WebKitWebView that the framework shows the main page in. Registers main as sp_window_register_main does
// and prepares it as nativeWindowSetMainWebview does, and registers it only after every step of the preparation succeeded, so a
// failed step leaves no registration, on the thread of the default main context (main_thread_linux.h). Returns NULL, or
// the reason of the failure, which the caller frees with free: a main that is missing or in another window is refused with "the main
// web view to register is missing or belongs to another window". A second call with the registered web view returns NULL.
char *main_sp_window_register_main_webview(uintptr_t window, void *main);

// The foreign top-level window of a composition window (composition_window.h, docs/spec/hosts.md#linux-state): the GPUI window
// that holds the composition window at its top left. GDK created the GdkWindow of the composition window as a top-level window and
// the library reparented it into the X window of GPUI, which GDK did not create, so its position, stacking and opacity belong to the
// GPUI window, which a window manager manages as a client window and which is a child of the root window without one. The
// operations that concern the window itself, the placement, the raise and restack of a show and the frame, content and on-screen
// facts, act on the GPUI window. A GtkWindow that is no composition window is its own top-level window, which GTK places and
// stacks itself, also when another client reparented its GdkWindow into an X window of its own.
//
// Sets *top to the X window of the GPUI window of window, or to 0 when window is no composition window. Returns false and sets
// *failure (freed with free) when window has no X window of GDK. Call it on the thread that runs the default GLib main context.
bool sp_window_foreign_top(GtkWindow *window, uint32_t *top, char **failure);

// The window number of window: the X window that names it to the capture tool (windowNumbers, the still and the recording) and in
// the settle state of the layout transactions, the GPUI window (sp_window_foreign_top) of a composition window and the X window of
// the GdkWindow of any other GtkWindow, so the number of a window of the gpuikit host is the X window of the GPUI window. Sets
// *number to 0 for a window that is not realized, which has no X window. Call it on the thread that runs the default GLib main
// context.
bool sp_window_number(GtkWindow *window, uint32_t *number, char **failure);

// Sets *focused to whether the input focus of the X server lies in the GPUI window (sp_window_foreign_top) of window, a composition
// window: on that window or on a window inside it, such as the focus proxy of GPUI or the composition window. Returns false and
// sets *failure (freed with free) when window is no composition window or the X server answers a read with an error. Call it on the
// thread that runs the default GLib main context.
bool sp_window_top_focused(GtkWindow *window, bool *focused, char **failure);

// The frame clock that paints the GdkWindow of the realized widget: the frame clock of the top-level window of that GdkWindow. GDK
// gives each top-level GdkWindow a frame clock that paints it and its child windows, also the GdkWindow of a composition window,
// which keeps its type and its frame clock in its GPUI window. GDK freezes the frame clock of a top-level window while it is not
// mapped, so the function returns NULL for a top-level window that is not viewable, as for a widget that is not realized.
GdkFrameClock *sp_widget_frame_clock(GtkWidget *widget);

// The origin of the screen coordinates in the coordinates of the root window of display, in the pixels of GDK: the top left of
// the primary monitor of GDK, which is the RandR monitor that the X server marks primary, or the first monitor when the X server
// marks none (docs/spec/exposure.md, docs/spec/hosts.md#linux-state). A point of the screen coordinates is the point of the root
// window minus the origin. Returns false and sets *failure (freed with free) when the display has no monitor. Call it on the
// thread that runs the default GLib main context.
bool sp_screen_origin(GdkDisplay *display, int *x, int *y, char **failure);
