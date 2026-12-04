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

// The top-level window of a GtkWindow whose GdkWindow is a foreign window (docs/spec/hosts.md#linux-state). wry makes the
// container of a child web view on X11 a GtkWindow around a foreign X window, a child of the window of the application, whose
// position, stacking and opacity belong to that window. The operations that concern the window itself, the placement, the
// raise and restack of a show, the opacity of a reveal and the frame, content and on-screen facts, act on the top-level window:
// the nearest X window from the GdkWindow toward the root window that holds WM_STATE, which an ICCCM window manager sets on the
// client windows that it manages, or the child of the root window when none does, as without a window manager.
//
// Sets *top to that top-level window, or to 0 when the GdkWindow of window is a window of GDK, which GTK places, stacks and makes
// transparent itself. Returns false and sets *failure (freed with free) when window is not realized or the X server answers a read
// of the window tree with an error, such as for a window that it no longer knows. The reads go through the XCB connection of the
// Xlib connection of GDK after its pending requests, so the error of a read returns here instead of reaching the error handler of
// GDK. Call it on the thread that runs the default GLib main context.
bool sp_window_foreign_top(GtkWindow *window, uint32_t *top, char **failure);

// The window number of window: the X window that names it to the capture tool (windowNumbers, the still and the recording) and in
// the settle state of the layout transactions, the top-level window (sp_window_foreign_top) of a GtkWindow around a foreign
// GdkWindow and the X window of the GdkWindow of any other GtkWindow, so the number of a window of the gpuikit host is the X
// window of the GPUI window. Sets *number to 0 for a window that is not realized, which has no X window. Returns false and sets
// *failure (freed with free) when the X server answers the read of the window tree with an error. Call it on the thread that runs
// the default GLib main context.
bool sp_window_number(GtkWindow *window, uint32_t *number, char **failure);

// The place of the X window of window in its top-level window (sp_window_foreign_top), in the pixels of GDK: the window coordinates
// of the top-level window, which the facts, the hit test and the injected pointer input take and give (window_facts.h), are the
// coordinates of the GdkWindow of window plus this place. Sets *x and *y to 0 for a GtkWindow whose GdkWindow is a window of GDK,
// which is its own top-level window. Returns false and sets *failure (freed with free) as sp_window_foreign_top does, or when the X
// server answers the read of the place with an error. Call it on the thread that runs the default GLib main context.
bool sp_window_top_place(GtkWindow *window, int *x, int *y, char **failure);

// The GdkWindow that GTK created window in: the parent window of the widget whose window it is (gtk_widget_get_parent_window), the
// window of the widget for another window of a widget, such as the window of an overlay child that GtkOverlay makes, and the parent
// that GDK gives for a window of no widget. GDK makes a window whose parent is a foreign window a child of the root window, so
// gdk_window_get_parent does not lead from the window of a widget in a GtkWindow around a foreign GdkWindow to that GdkWindow, while
// GDK gives the position of such a window in its X parent, the foreign window.
GdkWindow *sp_window_parent(GdkWindow *window);

// The windows that GTK created in window (sp_window_parent), from the top one down as GDK keeps the children of a window. For a
// foreign window these are the children of the root window whose window of creation it is. The caller frees the list with
// g_list_free.
GList *sp_window_children(GdkWindow *window);

// The frame clock that paints the GdkWindow of the realized widget: the frame clock of the top-level window of that GdkWindow. GDK
// gives each top-level GdkWindow a frame clock that paints it and its child windows, and makes a window whose parent is a foreign
// window a top-level window of its own, so the clock of a widget in a GtkWindow around a foreign GdkWindow is the clock of its own
// window. GDK freezes the frame clock of a top-level window while it is not mapped, so the function returns NULL for a top-level
// window that is not viewable, as for a widget that is not realized.
GdkFrameClock *sp_widget_frame_clock(GtkWidget *widget);

// The frame clock that paints the content of window (sp_widget_frame_clock): the frame clock of its GdkWindow, or for a GtkWindow
// around a foreign GdkWindow, which GDK gives no frame clock, the frame clock of its main web view, the one that the reveal waits
// for. NULL as sp_widget_frame_clock gives it, or for a foreign window without a registered main web view.
GdkFrameClock *sp_window_frame_clock(GtkWindow *window);

// The GdkWindows that paint window, each by its own frame clock: the GdkWindow of window, or for a GtkWindow around a foreign
// GdkWindow the viewable windows that GTK created in it (sp_window_children). GDK freezes the frame clock of a top-level window
// while it is not mapped, so a window that is not viewable, such as the GdkWindow that the GtkWindow made for itself before the
// foreign window replaced it, paints no frame. An empty list for a window that is not realized. The caller frees the list with
// g_list_free.
GList *sp_window_painted(GtkWindow *window);

// The origin of the screen coordinates in the coordinates of the root window of display, in the pixels of GDK: the top left of
// the primary monitor of GDK, which is the RandR monitor that the X server marks primary, or the first monitor when the X server
// marks none (docs/spec/exposure.md, docs/spec/hosts.md#linux-state). A point of the screen coordinates is the point of the root
// window minus the origin. Returns false and sets *failure (freed with free) when the display has no monitor. Call it on the
// thread that runs the default GLib main context.
bool sp_screen_origin(GdkDisplay *display, int *x, int *y, char **failure);
