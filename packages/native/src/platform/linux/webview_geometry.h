#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>
#include <stddef.h>
#include <webkit2/webkit2.h>

// The surface hosts of the windows on Linux (docs/spec/native-surfaces.md#surface-host-container, docs/spec/hosts.md#linux-state),
// as the functions of the same names of the macOS webview_geometry.h. Call every function on the thread that runs the default GLib
// main context.
//
// The window composition is a GtkOverlay. Around the main web view it takes the place of the web view in its parent and holds the
// web view as its child; the native view of a window without a main web view is a composition without a child. An overlay child
// of the composition fills it: the container of the surface hosts, which passes the pointer through
// (gtk_overlay_set_overlay_pass_through): GDK gives a pointer event in it only to a GdkWindow of its descendants whose input region
// holds the point, and otherwise to the window below, the main web view or the widget of the framework under the native view. The
// layer of shapes (host_api_shapes.h), a second overlay child above the container, fills the composition and takes no pointer. A
// surface host has a GdkWindow of its own that passes the pointer through, and so has its native plane, the widget that fills the
// host and in which its image regions (image_region_linux.h) and its document regions (document_region_linux.h) stand. An image
// region has an empty input region, so the pointer passes through it as well, and a host takes no pointer, as a surface host
// without a web view of its own on macOS; a host has no web view of its own on Linux, because no Linux operation makes a view
// document yet. A document region is a web view of the plane and no modal web view. The container, a host and a plane draw inside a region of their own, the part of the container outside the cuts, the clip
// of a host and the part of a plane outside the visible DOM overlays, and take the pointer in the same region. The coordinates of a
// frame, a window overlay and a clip are the logical pixels of GTK from the top left of the composition, which are the coordinates
// of the page of the main web view.

// Wraps main, the registered main web view, in the window composition, or returns the composition that already wraps it. Returns
// NULL and sets *failure to a static text when main is in no container. nativeWindowSetMainWebview calls it.
GtkWidget *sp_webview_window_composition(WebKitWebView *main, const char **failure);

// The composition that holds the surface hosts of window: the composition of its registered main web view, or its native view once
// the framework put that view in the window. NULL for a window with neither.
GtkWidget *sp_window_composition(GtkWindow *window);

// The native view of window: an empty composition that the framework puts in the window. The first call makes it, and the window
// keeps a reference to it until the window is finalized.
GtkWidget *sp_window_native_view(GtkWindow *window);

// The layer of shapes of composition (host_api_shapes.h), a GtkFixed above the container of the surface hosts that fills the
// composition and takes no pointer, or NULL for a widget that is no composition.
GtkWidget *sp_composition_shapes(GtkWidget *composition);

// Creates a surface host, hidden, without a layer, below every host of the container of composition that has one. Returns NULL and
// writes the reason to the application log when composition is no composition in a window.
GtkWidget *sp_surface_create(GtkWidget *composition);

// Gives the surface host the layer of the seat of its surface, 10, 20 or 30 (docs/spec/native-surfaces.md#surface-host-container): the
// hosts of a container stand in the order of their layers and the hosts of one layer in the order in which they took it, so a new
// layer puts the host at the top of that layer and the layer that the host holds moves nothing.
void sp_surface_set_layer(void *surface, int layer);

// Puts the surface host at the top of its layer, as the raise of a layer that was pressed does
// (docs/spec/native-surfaces.md#surface-host-container). A host of layer 20 has rounded corners and a shadow host directly below it,
// which sp_surface_set_layer gives and takes.
void sp_surface_raise(void *surface);

// Clips the surface host to the rectangle in its own coordinates when clipped is true, and removes the clip when it is false. The
// host draws and takes the pointer only inside the rectangle.
void sp_surface_set_clip(void *surface, bool clipped, double x, double y, double width, double height);

// Removes the surface host from its container and destroys it with the widgets that it holds, so the document regions of its plane
// and its view close as sp_document_close closes them. Records the keys that it kept as native.surface.keys_dropped with
// reason "closed".
void sp_surface_close(void *surface);

// Gives the keyboard of the window to the surface host, as a move of window_keyboard.h (docs/spec/native-surfaces.md#keyboard-of-a-surface).
// sp_surface_focus_for_region moves it for an image region that the surface declared and that has not shown.
void sp_surface_focus(void *surface);
void sp_surface_focus_for_region(void *surface);

// Gives the keyboard of the window of the surface host surface to the surface now, by the rule of
// docs/spec/native-surfaces.md#keyboard-of-a-surface: a region of the surface that holds the keyboard keeps it; otherwise the
// region of the surface that last held the keyboard while it shows takes it, then the first shown region. Without a shown region,
// a host that awaits its region holds the keyboard itself and keeps up to 256 key presses, which its page does not see and which
// its first region receives in their order when it shows; a key over the limit is dropped. Otherwise the keyboard goes to the web
// view of the view of the surface (sp_surface_place_view), and for a surface without a view to the main web view, whose page is
// the surface module of the surface.
void sp_surface_give_keyboard(GtkWidget *surface, bool awaitsRegion);

// Puts the image region region in the native plane of the surface host surface, after its other regions. Returns false and
// writes the reason to the application log when surface is no surface host.
bool sp_surface_add_region(void *surface, GtkWidget *region);

// The surface host of the image region region, or NULL for a widget in no native plane.
GtkWidget *sp_region_surface_host(GtkWidget *region);

// Gives the keyboard of the window of the image region region to the region now; its host stops holding the keyboard for it.
void sp_surface_give_region_keyboard(GtkWidget *region);

// The image region region shows (its map): it takes the keyboard when its host holds it for a region, and it receives the keys
// that its host kept, in their order.
void sp_surface_region_shown(GtkWidget *region);

// The image region region leaves the surface host surface: a later move of the keyboard to the host no longer finds it, and a
// keyboard that it holds goes to the surface by the rule of sp_surface_give_keyboard. A second call changes nothing.
void sp_surface_region_removing(GtkWidget *surface, GtkWidget *region);

// Sets the input region of the GdkWindow window of the realized widget, or every point for NULL: GDK gives a pointer event to the
// window or a window inside it only in that region. sp_window_input_holds reads it back.
void sp_widget_set_input(GtkWidget *widget, GdkWindow *window, cairo_region_t *input);

// Places the web view of a view (document_view.h) in the surface host surface below its native plane, so the overlay mask of the
// plane does not cut the view and the regions of the view stand above it. Writes the reason to the application log and places
// nothing when surface is no surface host.
void sp_surface_place_view(void *surface, GtkWidget *view);

// The native plane of the surface host, or NULL for a handle that is no surface host.
GtkWidget *sp_surface_native_plane(void *surface);

// The window overlays of the composition of window (sp_window_composition) as (x, y, w, h, cut) in the coordinates of the
// composition: the main web view, or in a window without one the view below the native view, takes the pointer in each rectangle,
// and the container of the surface hosts draws nothing in each rectangle whose cut is not 0. Writes the reason to the application
// log and changes nothing for a window without a composition.
void sp_surface_set_window_overlays(GtkWindow *window, const double *rects, size_t count);

// The frame of the surface host in the coordinates of its composition. The edges are rounded to the logical pixels of GTK, which
// places a widget only at a whole logical pixel; webviewGetFrame reads the frame that the host took.
void webviewSetFrame(void *surface, double x, double y, double width, double height);
void webviewGetFrame(void *surface, double *out);

// Shows or hides the surface host.
void webviewSetSurfaceHidden(void *surface, bool hidden);

// Sets the opacity of the surface host, from 0 to 1. A host of opacity 0 takes no pointer.
void webviewSetSurfaceAlpha(void *surface, double alpha);

// The DOM overlays of the page of the surface host: five values per overlay, the left, top, right and bottom insets in CSS pixels
// and 1 when it is visible. The native plane draws nothing and takes no pointer under a visible overlay.
void webviewSetSurfaceOverlays(void *surface, const double *values, size_t count);

// Whether the input region that the library set on the GdkWindow window holds the point x, y of the window. A window without an
// input region of the library holds every point.
bool sp_window_input_holds(GdkWindow *window, int x, int y);

// The native web views of the host (nativeWebviewCreate, the modal web views of docs/spec/native-modals.md) are overlay children of
// the window composition above the container of the surface hosts and the layer of shapes, so the window overlays and the clips
// of the surface hosts change nothing of them. A view stands below the views that the composition held before it, until
// sp_composition_view_raise puts it on top of them, and its GdkWindow takes the pointer in its whole frame.

// Puts webview in the composition view at an empty frame. Returns false and sets *failure to a static text when view is no
// composition.
bool sp_composition_add_view(GtkWidget *view, WebKitWebView *webview, const char **failure);

// Whether view is a native web view of a composition that is not destroyed.
bool sp_composition_view_is(void *view);

// The frame of the native web view in the coordinates of its composition, rounded to the logical pixels of GTK.
void sp_composition_view_frame(void *view, double x, double y, double width, double height);

// Puts the native web view on top of the other native web views of its composition.
void sp_composition_view_raise(void *view);

// The native web view draws inside the rectangle of its frame with corners of radius, in logical pixels; 0 draws square corners.
// The radius changes no point where the view takes the pointer, as the corner radius of a layer on macOS does not.
void sp_composition_view_radius(void *view, double radius);

// The web views of a framework, such as the modal web views of the Tauri host, are web views that the framework puts in its window
// outside the window composition: Tauri puts each web view of a window in a GtkFixed with a GdkWindow of its own. The gpuikit host
// has no web view of a framework on Linux: its web views are the native web views and the document regions of the composition
// window (composition_window.h). The host calls these functions on the main thread. A function that refuses its web view returns
// false and sets *error to the reason, which the caller frees with free; a web view that is in no GtkFixed is refused with "the web
// view is not in a GtkFixed".

// Places view at the frame in the coordinates of the page of the main web view of its window, with the edges rounded to the logical
// pixels of GTK. In a GtkFixed the frame starts at the place of the window composition when the composition is a child of the same
// GtkFixed, and at the origin of the GtkFixed otherwise; the size request of view is the size of the frame.
bool sp_webview_place(void *view, double x, double y, double width, double height, char **error);

// Puts view on top of the views beside it: in a GtkFixed its GdkWindow on top of the GdkWindows of the other children, which
// GtkContainer draws in the order of their GdkWindows and GDK gives the pointer in the same order. A web view that is not realized
// has no GdkWindow yet, and GDK puts the window that its realize makes on top of its siblings, as it does at each show of a window.
bool sp_webview_raise(void *view, char **error);

// view draws inside the rectangle of its allocation with corners of radius, in logical pixels, as a native web view does
// (sp_composition_view_radius); 0 draws square corners. The radius changes no point where the view takes the pointer.
bool sp_webview_round_corners(void *view, double radius, char **error);

// With render, keeps view rendering while other windows cover its window; without, ends that request. WebKitGTK has no occlusion
// detection: it renders a web view while the view is mapped, on a monitor, not minimized and not suspended
// (webkitWebViewBaseUpdateVisibility), so a covered view renders in either case and the request changes nothing. A view that is
// hidden or whose window is minimized renders nothing in either case.
bool sp_webview_render_occluded(void *view, bool render, char **error);

// sp_webview_place, sp_webview_raise, sp_webview_round_corners and sp_webview_render_occluded for the language host libraries,
// which run them on the thread of the default main context (main_thread_linux.h).
bool main_sp_webview_place(void *view, double x, double y, double width, double height, char **error);
bool main_sp_webview_raise(void *view, char **error);
bool main_sp_webview_round_corners(void *view, double radius, char **error);
bool main_sp_webview_render_occluded(void *view, bool render, char **error);

// Adds the surface hosts of window to hosts, in the order of their container.
void sp_window_surface_hosts(GtkWindow *window, GPtrArray *hosts);

// The surface host that is widget or holds it, found while going up from widget to its toplevel, or NULL.
GtkWidget *sp_surface_host_of(GtkWidget *widget);

// For diagnostic builds: the number of elements of the main document of view, with the elements of every open shadow root in it,
// and the number of its documents (the main document and its frames), evaluated in the page content world or, when document is
// true, in the content world "soksak-document" of document regions. done is called once on the thread of the default GLib main
// context with error NULL and the counts, or with a description of the failure and zero counts, also for a view that is no
// WebKitWebView. The caller keeps context until done is called.
typedef void (*sp_page_objects_done)(void *context, long elements, long documents, const char *error);
void sp_webview_count_objects(void *view, bool document, sp_page_objects_done done, void *context);
