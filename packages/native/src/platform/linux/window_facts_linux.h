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

// The registration of the main web view for the language host libraries whose framework gives the web view, as nativeWindowSetMainWebview
// of host_api_webview.h, which finds the web view in the widget tree of the window, registers it: window is the address of the GtkWindow
// and main the address of the WebKitWebView that the framework shows the main page in. Registers main as sp_window_register_main does
// and prepares it as nativeWindowSetMainWebview does, on the thread of the default main context (main_thread_linux.h). Returns NULL, or
// the reason of the failure, which the caller frees with free: a main that is missing or in another window is refused with "the main
// web view to register is missing or belongs to another window". A second call with the registered web view returns NULL.
char *main_sp_window_register_main_webview(uintptr_t window, void *main);

// The foreign top-level window of a container window (docs/spec/hosts.md#linux-state). The wry fork makes the container of a child
// web view on X11 a GtkWindow whose GdkWindow GDK created and then reparented into the X window of the application, which wry
// received and GDK did not create; that GdkWindow is a container window, whose position, stacking and opacity belong to the window
// of the application. GDK treats a foreign parent as the root window, so the function reads the X parent of the GdkWindow from the
// X server and judges it a container window when GDK keeps a foreign GdkWindow for that parent, which wry made for the reparent;
// the frame of a reparenting window manager is no window of GDK. The operations that concern the window itself, the placement, the
// raise and restack of a show, the opacity of a reveal and the frame, content and on-screen facts, act on the top-level window: the
// nearest X window from the GdkWindow toward the root window that holds WM_STATE, which an ICCCM window manager sets on the client
// windows that it manages, or the child of the root window when none does, as without a window manager. The composition window
// of a gpuikit window (composition_window.h) is a container window of the same form: GDK created its GdkWindow, and the library
// reparents it into the X window of GPUI through a foreign GdkWindow that GDK keeps.
//
// Sets *top to that top-level window, or to 0 when window is no container window, which GTK places, stacks and makes transparent
// itself. Returns false and sets *failure (freed with free) when window is not realized or the X server answers a read of the
// window tree with an error, such as for a window that it no longer knows. The reads go through the XCB connection of the Xlib
// connection of GDK after its pending requests, so the error of a read returns here instead of reaching the error handler of GDK.
// Call it on the thread that runs the default GLib main context.
bool sp_window_foreign_top(GtkWindow *window, uint32_t *top, char **failure);

// The window number of window: the X window that names it to the capture tool (windowNumbers, the still and the recording) and in
// the settle state of the layout transactions, the top-level window (sp_window_foreign_top) of a container window and the X window
// of the GdkWindow of any other GtkWindow, so the number of a window of the gpuikit host is the X
// window of the GPUI window. Sets *number to 0 for a window that is not realized, which has no X window. Returns false and sets
// *failure (freed with free) when the X server answers the read of the window tree with an error. Call it on the thread that runs
// the default GLib main context.
bool sp_window_number(GtkWindow *window, uint32_t *number, char **failure);

// Sets *focused to whether the input focus of the X server lies in the top-level window (sp_window_foreign_top) of window, a
// composition window or a GtkWindow around a foreign GdkWindow: on that window or on a window inside it, such as the focus proxy of
// GPUI or the composition window. Returns false and sets *failure (freed with free) when window has no such top-level window or the
// X server answers a read with an error. Call it on the thread that runs the default GLib main context.
bool sp_window_top_focused(GtkWindow *window, bool *focused, char **failure);

// The place of the X window of window in its top-level window (sp_window_foreign_top), in the pixels of GDK: the window coordinates
// of the top-level window, which the facts, the hit test and the injected pointer input take and give (window_facts.h), are the
// coordinates of the GdkWindow of window plus this place. Sets *x and *y to 0 for a window that is no container window, which is
// its own top-level window. Returns false and sets *failure (freed with free) as sp_window_foreign_top does, or when the X server
// answers the read of the place with an error. Call it on the thread that runs the default GLib main context.
bool sp_window_top_place(GtkWindow *window, int *x, int *y, char **failure);

// The frame clock that paints the GdkWindow of the realized widget: the frame clock of the top-level window of that GdkWindow. GDK
// gives each top-level GdkWindow a frame clock that paints it and its child windows, also the GdkWindow of a container window,
// which keeps its type and its frame clock in its foreign parent. GDK freezes the frame clock of a top-level window while it is not
// mapped, so the function returns NULL for a top-level window that is not viewable, as for a widget that is not realized.
GdkFrameClock *sp_widget_frame_clock(GtkWidget *widget);

// The origin of the screen coordinates in the coordinates of the root window of display, in the pixels of GDK: the top left of
// the primary monitor of GDK, which is the RandR monitor that the X server marks primary, or the first monitor when the X server
// marks none (docs/spec/exposure.md, docs/spec/hosts.md#linux-state). A point of the screen coordinates is the point of the root
// window minus the origin. Returns false and sets *failure (freed with free) when the display has no monitor. Call it on the
// thread that runs the default GLib main context.
bool sp_screen_origin(GdkDisplay *display, int *x, int *y, char **failure);
