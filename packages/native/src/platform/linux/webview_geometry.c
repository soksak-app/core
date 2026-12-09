// The surface hosts of the windows and the web views of a framework on Linux (webview_geometry.h).
#include "webview_geometry.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "application_log.h"
#include "event_ring.h"
#include "image_region_linux.h"
#include "window_facts.h"
#include "window_facts_linux.h"
#include "window_keyboard.h"
#include "webview_input.h"
#include "window_objects_linux.h"

// X11 gives a window a width and a height of 16 bits, so this rectangle holds every point of a window; a region that leaves
// rectangles out of a window starts from it.
static const cairo_rectangle_int_t everything = {0, 0, 65535, 65535};

typedef struct {
    double x, y, width, height;
    bool cut;
} windowOverlay;

// The record of a composition: its container of surface hosts, its layer of shapes above the container and its window overlays.
typedef struct {
    GtkWidget *container;
    GtkWidget *shapes;
    GArray *overlays;
} composition;

typedef struct {
    double left, top, right, bottom;
    bool visible;
} domOverlay;

// The record of a surface host.
typedef struct {
    GtkWidget *plane;
    // The layer of the seat of the surface, 0 before the host gives one, and the turn in which the host took it.
    int layer;
    unsigned long long layerTurn;
    // The shadow host of a host of layer 20, which stands directly below it in the container, or NULL.
    GtkWidget *shadow;
    bool clipped;
    cairo_rectangle_int_t clip;
    double alpha;
    GdkRectangle frame;
    GArray *overlays;
    bool awaitsRegion;
    GQueue keptKeys;
    unsigned droppedKeys;
    GPtrArray *regions;    // the image regions of the plane in the order of their creation
    GtkWidget *lastRegion; // the region of the host that last took the keyboard, or NULL
} surfaceHost;

// The number of key presses that a surface host keeps for its region.
enum { keptKeysLimit = 256 };

static void recordKeys(const char *name, uint8_t level, unsigned count, const char *reason) {
    char fields[96];
    if (reason) snprintf(fields, sizeof fields, "{\"count\":%u,\"reason\":\"%s\"}", count, reason);
    else snprintf(fields, sizeof fields, "{\"count\":%u}", count);
    // events: native.surface.key_kept, native.surface.keys_dropped
    sp_event(SP_CLASS_INPUT, level, name, fields);
}

static const char *const compositionKey = "soksak-composition";
static const char *const hostKey = "soksak-surface-host";
static const char *const nativeViewKey = "soksak-native-view";

// A GtkFixed that draws itself and its children only inside a region of its own coordinates, or everywhere without one. GTK 3
// draws the widgets of a toplevel through one cairo context, which gtk_container_propagate_draw passes from a container to its
// children, and clips a child only to its allocation: the region of a GdkWindow (gdk_window_shape_combine_region) of a window
// that GDK draws on the client side changes no drawing. The clip of the drawing is therefore the clip of this context.
#define SP_TYPE_CLIP_FIXED (sp_clip_fixed_get_type())
G_DECLARE_FINAL_TYPE(SPClipFixed, sp_clip_fixed, SP, CLIP_FIXED, GtkFixed)

struct _SPClipFixed {
    GtkFixed parent;
    cairo_region_t *shown;
    // The radius of the rounded corners of its drawing, 0 for square corners.
    double corner;
};

G_DEFINE_TYPE(SPClipFixed, sp_clip_fixed, GTK_TYPE_FIXED)

// The radius of the corners of the host of a layer, and the reach of its shadow around the host, in logical pixels: the blur of 40
// moved down by the offset of 14 (docs/spec/native-surfaces.md#surface-host-container).
enum { layerCorner = 10, shadowSide = 40, shadowTop = 26, shadowBottom = 54, shadowOffset = 14, shadowBlur = 40 };
// The layer of a layer seat, whose host draws the frame of a layer.
enum { layerSeat = 20 };

// Adds the rounded rectangle x, y, width, height with the corner radius to the path of cr.
static void roundedRectangle(cairo_t *cr, double x, double y, double width, double height, double radius) {
    radius = fmin(radius, fmin(width, height) / 2);
    cairo_new_sub_path(cr);
    cairo_arc(cr, x + width - radius, y + radius, radius, -G_PI / 2, 0);
    cairo_arc(cr, x + width - radius, y + height - radius, radius, 0, G_PI / 2);
    cairo_arc(cr, x + radius, y + height - radius, radius, G_PI / 2, G_PI);
    cairo_arc(cr, x + radius, y + radius, radius, G_PI, 3 * G_PI / 2);
    cairo_close_path(cr);
}

static gboolean clipFixedDraw(GtkWidget *widget, cairo_t *cr) {
    SPClipFixed *fixed = SP_CLIP_FIXED(widget);
    cairo_save(cr);
    if (fixed->shown) {
        gdk_cairo_region(cr, fixed->shown);
        cairo_clip(cr);
    }
    if (fixed->corner > 0) {
        roundedRectangle(cr, 0, 0, gtk_widget_get_allocated_width(widget), gtk_widget_get_allocated_height(widget), fixed->corner);
        cairo_clip(cr);
    }
    // GtkFixed draws its children in the order of its list; GtkContainer draws the children that have a GdkWindow in the order in
    // which their windows stand, the order in which GDK also gives them the pointer, so the drawing follows that order.
    gboolean handled = GTK_WIDGET_CLASS(g_type_class_peek(GTK_TYPE_CONTAINER))->draw(widget, cr);
    cairo_restore(cr);
    return handled;
}

static void clipFixedFinalize(GObject *object) {
    SPClipFixed *fixed = SP_CLIP_FIXED(object);
    if (fixed->shown) cairo_region_destroy(fixed->shown);
    G_OBJECT_CLASS(sp_clip_fixed_parent_class)->finalize(object);
}

static void sp_clip_fixed_class_init(SPClipFixedClass *class) {
    GTK_WIDGET_CLASS(class)->draw = clipFixedDraw;
    G_OBJECT_CLASS(class)->finalize = clipFixedFinalize;
}

static void sp_clip_fixed_init(SPClipFixed *fixed) {
    fixed->shown = NULL;
    fixed->corner = 0;
}

static void applyNativeShape(GtkWidget *composition);

// Takes shown, or NULL for no clip, as the region in which the widget draws, and asks for a draw of its composition. GDK takes the
// area of a GdkWindow as covered by that window, so a draw that only the window of a host asks for paints the host and not the
// main web view under the part of the host that the new region leaves out; a draw of the composition paints both.
static void setShown(GtkWidget *widget, cairo_region_t *shown) {
    SPClipFixed *fixed = SP_CLIP_FIXED(widget);
    if (fixed->shown) cairo_region_destroy(fixed->shown);
    fixed->shown = shown;
    GtkWidget *above = widget;
    while (above && !g_object_get_data(G_OBJECT(above), compositionKey)) above = gtk_widget_get_parent(above);
    gtk_widget_queue_draw(above ? above : widget);
    if (above) applyNativeShape(above);
}

static const char *const inputKey = "soksak-input-region";

// Sets the input region of the GdkWindow of a realized widget, or removes it when input is NULL; GDK gives a pointer event to the
// window or a window inside it only in that region. GDK 3 has no function that reads the input region of a window back, so the
// window keeps a copy for sp_window_input_holds, and a window without a region keeps none: cairo_region_copy(NULL) makes an empty
// region, which would hold no point.
void sp_widget_set_input(GtkWidget *widget, GdkWindow *window, cairo_region_t *input) {
    if (!window || !gtk_widget_get_realized(widget)) return;
    gdk_window_input_shape_combine_region(window, input, 0, 0);
    if (input) g_object_set_data_full(G_OBJECT(window), inputKey, cairo_region_copy(input), (GDestroyNotify)cairo_region_destroy);
    else g_object_set_data(G_OBJECT(window), inputKey, NULL);
}

bool sp_window_input_holds(GdkWindow *window, int x, int y) {
    cairo_region_t *input = g_object_get_data(G_OBJECT(window), inputKey);
    return !input || cairo_region_contains_point(input, x, y);
}


// The surface hosts that exist, so a call with a handle of a closed host is refused instead of reading freed memory.
static GHashTable *hosts;

static composition *compositionOf(GtkWidget *widget) {
    return widget && GTK_IS_OVERLAY(widget) ? g_object_get_data(G_OBJECT(widget), compositionKey) : NULL;
}

static surfaceHost *hostOf(void *handle, const char *operation) {
    surfaceHost *host = hosts && g_hash_table_contains(hosts, handle) ? g_object_get_data(G_OBJECT(handle), hostKey) : NULL;
    if (!host) {
        char text[160];
        snprintf(text, sizeof text, "%s names no surface host", operation);
        sp_log_error("surface", text);
    }
    return host;
}

// The GdkWindow that GtkOverlay made for an overlay child, or NULL before the overlay is realized.
static GdkWindow *layerWindow(GtkWidget *layer) {
    return gtk_widget_get_realized(layer) ? gtk_widget_get_parent_window(layer) : NULL;
}

// Leaves the rectangle out of region, covering every pixel that it touches.
static void subtractRect(cairo_region_t *region, double x, double y, double width, double height) {
    int left = (int)floor(x), top = (int)floor(y);
    cairo_rectangle_int_t rect = {left, top, (int)ceil(x + width) - left, (int)ceil(y + height) - top};
    if (rect.width > 0 && rect.height > 0) cairo_region_subtract_rectangle(region, &rect);
}

// The container takes the pointer outside every window overlay and draws outside every overlay that cuts. The container fills the
// GdkWindow that GtkOverlay made for it, so the coordinates of the container are those of that window.
static void applyWindowOverlays(composition *record) {
    cairo_region_t *input = NULL, *shown = NULL;
    for (guint index = 0; index < record->overlays->len; index++) {
        windowOverlay *overlay = &g_array_index(record->overlays, windowOverlay, index);
        if (!input) input = cairo_region_create_rectangle(&everything);
        subtractRect(input, overlay->x, overlay->y, overlay->width, overlay->height);
        if (!overlay->cut) continue;
        if (!shown) shown = cairo_region_create_rectangle(&everything);
        subtractRect(shown, overlay->x, overlay->y, overlay->width, overlay->height);
    }
    sp_widget_set_input(record->container, layerWindow(record->container), input);
    if (input) cairo_region_destroy(input);
    setShown(record->container, shown);
}

// Intersects region, in the coordinates of container, with the region in which the clipping widget fixed inside container draws.
static void intersectShown(cairo_region_t *region, GtkWidget *fixed, GtkWidget *container) {
    cairo_region_t *shown = SP_CLIP_FIXED(fixed)->shown;
    if (!shown) return;
    int x = 0, y = 0;
    gtk_widget_translate_coordinates(fixed, container, 0, 0, &x, &y);
    cairo_region_t *moved = cairo_region_copy(shown);
    cairo_region_translate(moved, x, y);
    cairo_region_intersect(region, moved);
    cairo_region_destroy(moved);
}

// The GdkWindow of a composition window (composition_window.h), which the library reparents into the X window of GPUI, is a native
// X window (docs/spec/hosts.md#linux-state): the X server draws its background, black, wherever the window paints nothing, and covers
// the window below it with it, because an X window without a compositing manager shows no window below it. The GdkWindow of the
// container then takes the bounding shape of the X Shape extension (gdk_window_shape_combine_region) of what
// draws in it: the children of the native planes of the shown surface hosts, inside the drawing regions of their plane, their host
// and the container. The X server clips the windows of the hosts to it as well. A GdkWindow that GDK draws on the client side draws
// through the cairo context of its toplevel, where the clipping widgets clip it, so only a native window takes the shape. The layer
// of shapes takes the shape of its shown shapes in the same way.
static void applyNativeShape(GtkWidget *overlay) {
    composition *record = compositionOf(overlay);
    GdkWindow *shapes = record ? layerWindow(record->shapes) : NULL;
    if (shapes && gdk_window_has_native(shapes)) {
        cairo_region_t *drawn = cairo_region_create();
        GList *children = gtk_container_get_children(GTK_CONTAINER(record->shapes));
        for (GList *child = children; child; child = child->next) {
            if (!gtk_widget_get_visible(child->data)) continue;
            GtkAllocation allocation;
            gtk_widget_get_allocation(child->data, &allocation);
            cairo_region_union_rectangle(drawn, &allocation);
        }
        g_list_free(children);
        gdk_window_shape_combine_region(shapes, drawn, 0, 0);
        cairo_region_destroy(drawn);
    }
    GdkWindow *layer = record ? layerWindow(record->container) : NULL;
    if (!layer || !gdk_window_has_native(layer)) return;
    cairo_region_t *drawn = cairo_region_create();
    GList *hosts = gtk_container_get_children(GTK_CONTAINER(record->container));
    for (GList *item = hosts; item; item = item->next) {
        GtkWidget *widget = item->data;
        surfaceHost *host = g_object_get_data(G_OBJECT(widget), hostKey);
        if (!host || !gtk_widget_get_visible(widget)) continue;
        GList *children = gtk_container_get_children(GTK_CONTAINER(host->plane));
        for (GList *child = children; child; child = child->next) {
            if (!gtk_widget_get_visible(child->data)) continue;
            GtkAllocation allocation;
            gtk_widget_get_allocation(child->data, &allocation);
            int x = 0, y = 0;
            gtk_widget_translate_coordinates(child->data, record->container, 0, 0, &x, &y);
            cairo_rectangle_int_t rect = {x, y, allocation.width, allocation.height};
            cairo_region_t *part = cairo_region_create_rectangle(&rect);
            intersectShown(part, host->plane, record->container);
            intersectShown(part, widget, record->container);
            cairo_region_union(drawn, part);
            cairo_region_destroy(part);
        }
        g_list_free(children);
    }
    g_list_free(hosts);
    intersectShown(drawn, record->container, record->container);
    gdk_window_shape_combine_region(layer, drawn, 0, 0);
    cairo_region_destroy(drawn);
}

static void containerRealized(GtkWidget *container, gpointer data) {
    (void)container;
    applyWindowOverlays(data);
}

// The hosts and their planes move, show and hide through the allocation of the container, which changes what draws in it, and so
// do the shapes through the allocation of their layer.
static void layerAllocated(GtkWidget *layer, GdkRectangle *allocation, gpointer data) {
    (void)layer;
    (void)allocation;
    applyNativeShape(data);
}

// The layer of shapes takes no pointer: a shape is a drawing over the surfaces, and the pointer goes to what lies below it.
static void shapesRealized(GtkWidget *shapes, gpointer data) {
    (void)data;
    cairo_region_t *none = cairo_region_create();
    sp_widget_set_input(shapes, layerWindow(shapes), none);
    cairo_region_destroy(none);
}

static void endComposition(gpointer data) {
    composition *record = data;
    g_array_unref(record->overlays);
    g_free(record);
    sp_window_object_change(SP_WINDOW_OBJECT_COMPOSITION, -1);
}

// An overlay child that fills the composition and passes the pointer to the window below where no window of its descendants takes it.
static GtkWidget *addLayer(GtkWidget *overlay) {
    GtkWidget *layer = g_object_new(SP_TYPE_CLIP_FIXED, NULL);
    gtk_overlay_add_overlay(GTK_OVERLAY(overlay), layer);
    gtk_overlay_set_overlay_pass_through(GTK_OVERLAY(overlay), layer, TRUE);
    gtk_widget_show(layer);
    return layer;
}

static gboolean childPosition(GtkOverlay *overlay, GtkWidget *child, GdkRectangle *allocation, gpointer data);

static GtkWidget *makeComposition(void) {
    GtkWidget *overlay = gtk_overlay_new();
    g_signal_connect(overlay, "get-child-position", G_CALLBACK(childPosition), NULL);
    composition *record = g_new0(composition, 1);
    record->overlays = g_array_new(FALSE, FALSE, sizeof(windowOverlay));
    g_object_set_data_full(G_OBJECT(overlay), compositionKey, record, endComposition);
    sp_window_object_change(SP_WINDOW_OBJECT_COMPOSITION, 1);
    record->container = addLayer(overlay);
    g_signal_connect_after(record->container, "realize", G_CALLBACK(containerRealized), record);
    g_signal_connect_after(record->container, "size-allocate", G_CALLBACK(layerAllocated), overlay);
    record->shapes = addLayer(overlay);
    g_signal_connect_after(record->shapes, "realize", G_CALLBACK(shapesRealized), NULL);
    g_signal_connect_after(record->shapes, "size-allocate", G_CALLBACK(layerAllocated), overlay);
    return overlay;
}

GtkWidget *sp_webview_window_composition(WebKitWebView *main, const char **failure) {
    GtkWidget *view = GTK_WIDGET(main);
    GtkWidget *parent = gtk_widget_get_parent(view);
    if (compositionOf(parent)) return parent;
    if (!GTK_IS_CONTAINER(parent)) {
        *failure = "the main web view is in no container, so no composition can wrap it";
        return NULL;
    }
    // The composition takes the place of the web view in its parent with the child properties of the web view there, such as the
    // packing of a GtkBox, so the parent lays it out as it laid out the web view.
    guint count = 0;
    GParamSpec **properties = gtk_container_class_list_child_properties(G_OBJECT_GET_CLASS(parent), &count);
    GValue *values = g_new0(GValue, count);
    for (guint index = 0; index < count; index++) {
        g_value_init(&values[index], properties[index]->value_type);
        gtk_container_child_get_property(GTK_CONTAINER(parent), view, properties[index]->name, &values[index]);
    }
    GtkWidget *top = gtk_widget_get_toplevel(view);
    bool focused = GTK_IS_WINDOW(top) && gtk_window_get_focus(GTK_WINDOW(top)) == view;
    bool allocated = gtk_widget_get_mapped(view);
    GtkAllocation allocation;
    gtk_widget_get_allocation(view, &allocation);
    GtkWidget *overlay = makeComposition();
    g_object_ref(view);
    gtk_container_remove(GTK_CONTAINER(parent), view);
    gtk_container_add(GTK_CONTAINER(overlay), view);
    g_object_unref(view);
    gtk_container_add(GTK_CONTAINER(parent), overlay);
    for (guint index = 0; index < count; index++) {
        if (properties[index]->flags & G_PARAM_WRITABLE)
            gtk_container_child_set_property(GTK_CONTAINER(parent), overlay, properties[index]->name, &values[index]);
        g_value_unset(&values[index]);
    }
    g_free(values);
    g_free(properties);
    gtk_widget_show(overlay);
    // The parent lays the composition out in its next layout pass; until then the composition takes the allocation of the web view
    // at once, so the web view keeps its size and place and a pointer event in the meantime reaches the page where it did.
    if (allocated) {
        GtkRequisition minimum;
        gtk_widget_get_preferred_size(overlay, &minimum, NULL);
        gtk_widget_size_allocate(overlay, &allocation);
    }
    if (focused) sp_widget_take_focus(view);
    return overlay;
}

GtkWidget *sp_window_native_view(GtkWindow *window) {
    GtkWidget *view = g_object_get_data(G_OBJECT(window), nativeViewKey);
    if (view) return view;
    view = g_object_ref_sink(makeComposition());
    g_object_set_data_full(G_OBJECT(window), nativeViewKey, view, g_object_unref);
    return view;
}

GtkWidget *sp_window_composition(GtkWindow *window) {
    WebKitWebView *main = sp_window_main_webview(window);
    GtkWidget *parent = main ? gtk_widget_get_parent(GTK_WIDGET(main)) : NULL;
    if (compositionOf(parent)) return parent;
    GtkWidget *view = g_object_get_data(G_OBJECT(window), nativeViewKey);
    return view && gtk_widget_get_toplevel(view) == GTK_WIDGET(window) ? view : NULL;
}

// The container of the surface hosts that holds host.
static GtkWidget *containerOf(GtkWidget *host) { return gtk_widget_get_parent(host); }

static const char *const shadowKey = "soksak-surface-shadow";

// The record of the host that orders widget in the container: its own, or that of the host of a shadow host.
static const surfaceHost *orderingHost(GtkWidget *widget) {
    GtkWidget *owner = g_object_get_data(G_OBJECT(widget), shadowKey);
    return g_object_get_data(G_OBJECT(owner ? owner : widget), hostKey);
}

// The order of two widgets of the container, the lower first: by layer, in one layer by the turn in which the host took it or was
// raised, and a shadow host directly below its host.
static gint compareLayers(gconstpointer first, gconstpointer second) {
    GtkWidget *one = *(GtkWidget *const *)first, *other = *(GtkWidget *const *)second;
    const surfaceHost *a = orderingHost(one), *b = orderingHost(other);
    if (a->layer != b->layer) return a->layer < b->layer ? -1 : 1;
    if (a->layerTurn != b->layerTurn) return a->layerTurn < b->layerTurn ? -1 : 1;
    bool oneShadow = g_object_get_data(G_OBJECT(one), shadowKey) != NULL;
    bool otherShadow = g_object_get_data(G_OBJECT(other), shadowKey) != NULL;
    if (oneShadow != otherShadow) return oneShadow ? -1 : 1;
    return 0;
}

// The GdkWindows of the hosts of container stand in the order of their layers (docs/spec/native-surfaces.md#surface-host-container):
// GDK puts a window on top of its siblings when it makes the window, at the realize of its host, and when it shows the window
// (gdk_window_show), at each map of its host, so the order is set again after each of them and after each new layer.
static void restackHosts(GtkWidget *container) {
    GList *children = gtk_container_get_children(GTK_CONTAINER(container));
    GPtrArray *hosts = g_ptr_array_new();
    for (GList *child = children; child; child = child->next) {
        bool ordered = g_object_get_data(G_OBJECT(child->data), hostKey) || g_object_get_data(G_OBJECT(child->data), shadowKey);
        if (ordered && gtk_widget_get_realized(child->data)) g_ptr_array_add(hosts, child->data);
    }
    g_ptr_array_sort(hosts, compareLayers);
    for (guint index = 0; index < hosts->len; index++) gdk_window_raise(gtk_widget_get_window(g_ptr_array_index(hosts, index)));
    g_ptr_array_unref(hosts);
    g_list_free(children);
}

// The region of the rectangle width by height without its rounded corners of radius, as rows of whole pixels: a pixel row of a corner
// keeps the pixels whose centre lies inside the arc.
static cairo_region_t *roundedRegion(int width, int height, int radius) {
    cairo_rectangle_int_t whole = {0, 0, width, height};
    cairo_region_t *region = cairo_region_create_rectangle(&whole);
    for (int row = 0; row < radius && row < height; row++) {
        double rise = radius - row - 0.5;
        int cut = (int)lround(radius - sqrt(fmax(radius * radius - rise * rise, 0)));
        if (cut <= 0) continue;
        cairo_rectangle_int_t corners[] = {{0, row, cut, 1}, {width - cut, row, cut, 1}, {0, height - 1 - row, cut, 1},
            {width - cut, height - 1 - row, cut, 1}};
        for (size_t index = 0; index < 4; index++) cairo_region_subtract_rectangle(region, &corners[index]);
    }
    return region;
}

// The clip limits what the host draws and where it takes the pointer, a host of layer 20 takes no pointer in its rounded corners, and
// a host of opacity 0 takes no pointer.
static void applyHostClip(GtkWidget *widget, surfaceHost *host) {
    cairo_region_t *input = host->alpha > 0 ? NULL : cairo_region_create();
    if (!input && host->clipped) input = cairo_region_create_rectangle(&host->clip);
    if (!input && host->layer == layerSeat) input = roundedRegion(host->frame.width, host->frame.height, layerCorner);
    sp_widget_set_input(widget, gtk_widget_get_window(widget), input);
    if (input) cairo_region_destroy(input);
    setShown(widget, host->clipped ? cairo_region_create_rectangle(&host->clip) : NULL);
}

// The native plane draws nothing and takes no pointer under each visible DOM overlay of the page of its surface. The page of a
// surface on Linux is the main page, whose zoom is that of the composition, so an inset in CSS pixels is a logical pixel.
static void applyPlaneMask(surfaceHost *host) {
    cairo_region_t *mask = NULL;
    for (guint index = 0; index < host->overlays->len; index++) {
        domOverlay *overlay = &g_array_index(host->overlays, domOverlay, index);
        if (!overlay->visible) continue;
        if (!mask) mask = cairo_region_create_rectangle(&everything);
        subtractRect(mask, overlay->left, overlay->top, fmax(host->frame.width - overlay->left - overlay->right, 0),
            fmax(host->frame.height - overlay->top - overlay->bottom, 0));
    }
    sp_widget_set_input(host->plane, gtk_widget_get_window(host->plane), mask);
    setShown(host->plane, mask);
}

static void hostRealized(GtkWidget *widget, gpointer data) {
    gdk_window_set_pass_through(gtk_widget_get_window(widget), TRUE);
    applyHostClip(widget, data);
    restackHosts(containerOf(widget));
}

static void hostMapped(GtkWidget *widget, gpointer data) {
    (void)data;
    restackHosts(containerOf(widget));
}

static void planeRealized(GtkWidget *plane, gpointer data) {
    gdk_window_set_pass_through(gtk_widget_get_window(plane), TRUE);
    applyPlaneMask(data);
}

static void hostDestroyed(GtkWidget *widget, gpointer data) {
    (void)data;
    g_hash_table_remove(hosts, widget);
}

static void endHost(gpointer data) {
    surfaceHost *host = data;
    g_array_unref(host->overlays);
    g_ptr_array_unref(host->regions);
    g_queue_clear_full(&host->keptKeys, (GDestroyNotify)gdk_event_free);
    g_free(host);
    sp_window_object_change(SP_WINDOW_OBJECT_SURFACE_HOST, -1);
}

// A key press that reaches the host, which holds the keyboard for its region: the host keeps it, or drops it over the limit.
static gboolean hostKeyPressed(GtkWidget *widget, GdkEventKey *event, gpointer data) {
    (void)widget;
    surfaceHost *host = data;
    if (host->keptKeys.length >= keptKeysLimit) {
        host->droppedKeys++;
        if (host->droppedKeys == 1) recordKeys("native.surface.keys_dropped", SP_EVENT_WARN, 1, "full");
        return TRUE;
    }
    g_queue_push_tail(&host->keptKeys, gdk_event_copy((GdkEvent *)event));
    recordKeys("native.surface.key_kept", SP_EVENT_DEBUG, host->keptKeys.length, NULL);
    return TRUE;
}

// The release of a kept key belongs to no widget: a region reads presses only.
static gboolean hostKeyReleased(GtkWidget *widget, GdkEventKey *event, gpointer data) {
    (void)widget;
    (void)event;
    (void)data;
    return TRUE;
}

// A clipping GtkFixed with a GdkWindow of its own, whose input region and pass-through a host and a plane set.
static GtkWidget *windowedFixed(void) {
    GtkWidget *fixed = g_object_new(SP_TYPE_CLIP_FIXED, NULL);
    gtk_widget_set_has_window(fixed, TRUE);
    return fixed;
}

// Draws the shadow of the frame of a layer of canvas 9 of Main.dc.html, 0 14px 40px rgba(20, 24, 40, 0.28), around the rounded
// rectangle of the host, which lies inside the shadow host at the reach of the shadow. Cairo has no blur, so the shadow is the sum of
// rounded rectangles that grow by one step from half the blur inside the rectangle to half the blur outside it, each of an equal part
// of the opacity, which falls off over the width of the blur as the Gaussian of CSS does.
static gboolean shadowDraw(GtkWidget *widget, cairo_t *cr, gpointer data) {
    (void)data;
    double width = gtk_widget_get_allocated_width(widget) - 2 * shadowSide;
    double height = gtk_widget_get_allocated_height(widget) - shadowTop - shadowBottom;
    if (width <= 0 || height <= 0) return FALSE;
    enum { steps = 20 };
    for (int step = 0; step < steps; step++) {
        double spread = -shadowBlur / 2.0 + shadowBlur * (step + 0.5) / steps;
        cairo_set_source_rgba(cr, 20 / 255.0, 24 / 255.0, 40 / 255.0, 0.28 / steps);
        roundedRectangle(cr, shadowSide - spread, shadowTop + shadowOffset - spread, width + 2 * spread, height + 2 * spread,
            fmax(layerCorner + spread, 0));
        cairo_fill(cr);
    }
    return FALSE;
}

// The shadow host passes the pointer through and takes no input anywhere.
static void shadowRealized(GtkWidget *widget, gpointer data) {
    (void)data;
    gdk_window_set_pass_through(gtk_widget_get_window(widget), TRUE);
    cairo_region_t *none = cairo_region_create();
    sp_widget_set_input(widget, gtk_widget_get_window(widget), none);
    cairo_region_destroy(none);
    restackHosts(containerOf(widget));
}

// The shadow host follows the frame, the visibility and the opacity of its host.
static void placeShadow(GtkWidget *widget, surfaceHost *host) {
    if (!host->shadow) return;
    gtk_fixed_move(GTK_FIXED(containerOf(widget)), host->shadow, host->frame.x - shadowSide, host->frame.y - shadowTop);
    gtk_widget_set_size_request(host->shadow, host->frame.width + 2 * shadowSide, host->frame.height + shadowTop + shadowBottom);
    gtk_widget_set_opacity(host->shadow, host->alpha);
    gtk_widget_set_visible(host->shadow, gtk_widget_get_visible(widget));
}

// Gives a host of layer 20 its rounded corners and its shadow host, and takes both from a host of another layer.
static void frameLayerHost(GtkWidget *widget, surfaceHost *host) {
    bool framed = host->layer == layerSeat;
    SP_CLIP_FIXED(widget)->corner = framed ? layerCorner : 0;
    if (framed && !host->shadow) {
        // The shadow host draws with its own GdkWindow, so the order of the windows puts it directly below its host.
        GtkWidget *shadow = gtk_drawing_area_new();
        gtk_widget_set_has_window(shadow, TRUE);
        g_object_set_data(G_OBJECT(shadow), shadowKey, widget);
        g_signal_connect(shadow, "draw", G_CALLBACK(shadowDraw), NULL);
        g_signal_connect_after(shadow, "realize", G_CALLBACK(shadowRealized), NULL);
        gtk_fixed_put(GTK_FIXED(containerOf(widget)), shadow, 0, 0);
        host->shadow = shadow;
        if (gtk_widget_get_realized(containerOf(widget))) gtk_widget_realize(shadow);
        placeShadow(widget, host);
    } else if (!framed && host->shadow) {
        gtk_widget_destroy(host->shadow);
        host->shadow = NULL;
    }
    applyHostClip(widget, host);
}

GtkWidget *sp_surface_create(GtkWidget *view) {
    composition *record = compositionOf(view);
    if (!record || !GTK_IS_WINDOW(gtk_widget_get_toplevel(view))) {
        sp_log_error("surface", "the view that holds the surface container is no composition in a window");
        return NULL;
    }
    if (!hosts) hosts = g_hash_table_new(NULL, NULL);
    surfaceHost *host = g_new0(surfaceHost, 1);
    host->alpha = 1;
    host->overlays = g_array_new(FALSE, FALSE, sizeof(domOverlay));
    host->regions = g_ptr_array_new();
    GtkWidget *widget = windowedFixed();
    host->plane = windowedFixed();
    g_object_set_data_full(G_OBJECT(widget), hostKey, host, endHost);
    sp_window_object_change(SP_WINDOW_OBJECT_SURFACE_HOST, 1);
    g_signal_connect_after(widget, "realize", G_CALLBACK(hostRealized), host);
    g_signal_connect_after(widget, "map", G_CALLBACK(hostMapped), NULL);
    g_signal_connect_after(host->plane, "realize", G_CALLBACK(planeRealized), host);
    g_signal_connect(widget, "destroy", G_CALLBACK(hostDestroyed), NULL);
    g_signal_connect(widget, "key-press-event", G_CALLBACK(hostKeyPressed), host);
    g_signal_connect(widget, "key-release-event", G_CALLBACK(hostKeyReleased), host);
    gtk_fixed_put(GTK_FIXED(widget), host->plane, 0, 0);
    gtk_widget_show(host->plane);
    gtk_fixed_put(GTK_FIXED(record->container), widget, 0, 0);
    g_hash_table_add(hosts, widget);
    // A host made in a realized container takes its GdkWindow now, so the order of the windows is the order of creation.
    if (gtk_widget_get_realized(record->container)) gtk_widget_realize(widget);
    return widget;
}

GtkWidget *sp_composition_shapes(GtkWidget *view) {
    composition *record = compositionOf(view);
    return record ? record->shapes : NULL;
}

// The last turn that a host took with its layer or a raise; each takes the next one.
static unsigned long long layerTurns;

void sp_surface_set_layer(void *surface, int layer) {
    surfaceHost *host = hostOf(surface, "the layer");
    if (!host || host->layer == layer) return;
    host->layer = layer;
    host->layerTurn = ++layerTurns;
    frameLayerHost(surface, host);
    restackHosts(containerOf(surface));
}

void sp_surface_raise(void *surface) {
    surfaceHost *host = hostOf(surface, "the raise");
    if (!host) return;
    host->layerTurn = ++layerTurns;
    restackHosts(containerOf(surface));
}

void sp_surface_set_clip(void *surface, bool clipped, double x, double y, double width, double height) {
    surfaceHost *host = hostOf(surface, "the clip");
    if (!host) return;
    if (clipped && !(isfinite(x) && isfinite(y) && isfinite(width) && isfinite(height) && width >= 0 && height >= 0)) {
        sp_log_error("surface", "the clip of a surface host is no rectangle");
        return;
    }
    host->clipped = clipped;
    if (clipped) {
        long left = lround(x), top = lround(y);
        host->clip = (cairo_rectangle_int_t){(int)left, (int)top, (int)(lround(x + width) - left), (int)(lround(y + height) - top)};
    }
    applyHostClip(surface, host);
}

void sp_surface_close(void *surface) {
    surfaceHost *host = hostOf(surface, "the close");
    if (!host) return;
    // The first key over the limit recorded itself, so the counts of these events add up to the keys dropped.
    unsigned dropped = host->keptKeys.length + (host->droppedKeys ? host->droppedKeys - 1 : 0);
    if (dropped) recordKeys("native.surface.keys_dropped", SP_EVENT_WARN, dropped, "closed");
    sp_window_surface_closing(surface);
    if (host->shadow) gtk_widget_destroy(host->shadow);
    host->shadow = NULL;
    gtk_widget_destroy(surface);
}

void sp_surface_focus(void *surface) {
    if (hostOf(surface, "the keyboard move")) sp_window_focus_surface(surface, false);
}

void sp_surface_focus_for_region(void *surface) {
    if (hostOf(surface, "the keyboard move for a region")) sp_window_focus_surface(surface, true);
}

// Gives the keyboard of the window of the surface host widget to target and writes a refusal of GTK to the application log.
static void grabKeyboard(GtkWidget *widget, GtkWidget *target) {
    GtkWindow *window = GTK_WINDOW(gtk_widget_get_toplevel(widget));
    sp_widget_take_focus(target);
    if (gtk_window_get_focus(window) != target) {
        char text[128];
        snprintf(text, sizeof text, "%s refused the keyboard", G_OBJECT_TYPE_NAME(target));
        sp_log_error("surface keyboard", text);
    }
}

// Whether the image region region of a host shows: it and every widget above it are visible, which the region is only while its
// place showed it.
static bool regionShows(GtkWidget *region) { return sp_region_is(region) && gtk_widget_is_visible(region); }

// The region of host that takes the keyboard: the region that last held it while it shows, then the first shown region.
static GtkWidget *keyboardRegion(surfaceHost *host) {
    if (host->lastRegion && regionShows(host->lastRegion)) return host->lastRegion;
    for (guint index = 0; index < host->regions->len; index++) {
        GtkWidget *region = g_ptr_array_index(host->regions, index);
        if (regionShows(region)) return region;
    }
    return NULL;
}

// The host stops holding the keyboard for its region, so the focus chain of the window passes it again.
static void endAwait(GtkWidget *surface, surfaceHost *host) {
    host->awaitsRegion = false;
    gtk_widget_set_can_focus(surface, FALSE);
}

// The web view of the view of a surface host (sp_surface_place_view), the only web view that is a child of the host, or NULL.
static GtkWidget *surfaceView(GtkWidget *surface) {
    GList *children = gtk_container_get_children(GTK_CONTAINER(surface));
    GtkWidget *view = NULL;
    for (GList *child = children; child && !view; child = child->next)
        if (WEBKIT_IS_WEB_VIEW(child->data)) view = child->data;
    g_list_free(children);
    return view;
}

void sp_surface_give_keyboard(GtkWidget *surface, bool awaitsRegion) {
    surfaceHost *host = hostOf(surface, "the keyboard");
    if (!host) return;
    GtkWindow *window = GTK_WINDOW(gtk_widget_get_toplevel(surface));
    // A region of the surface that holds the keyboard keeps it.
    GtkWidget *focus = gtk_window_get_focus(window);
    if (focus && focus != surface && gtk_widget_is_ancestor(focus, surface)) {
        endAwait(surface, host);
        return;
    }
    GtkWidget *region = keyboardRegion(host);
    if (region) {
        endAwait(surface, host);
        grabKeyboard(surface, region);
        return;
    }
    host->awaitsRegion = awaitsRegion;
    // The host takes the keyboard only for its region, so the focus chain of the window passes it otherwise.
    gtk_widget_set_can_focus(surface, awaitsRegion);
    // A surface without a view has the main web view as its page, whose surface module draws the surface.
    GtkWidget *view = surfaceView(surface);
    GtkWidget *target = awaitsRegion ? surface : view ? view : GTK_WIDGET(sp_window_main_webview(window));
    if (!target) {
        sp_log_error("surface keyboard", "the surface has no widget that takes the keyboard");
        return;
    }
    grabKeyboard(surface, target);
}

// The surface host of the image region region: the parent of its native plane.
static GtkWidget *hostOfRegion(GtkWidget *region) {
    GtkWidget *plane = gtk_widget_get_parent(region);
    GtkWidget *widget = plane ? gtk_widget_get_parent(plane) : NULL;
    return widget && g_object_get_data(G_OBJECT(widget), hostKey) ? widget : NULL;
}

// The region took the keyboard of its window, so a later move of the keyboard to its surface gives the keyboard to it again.
static gboolean regionFocused(GtkWidget *region, GdkEvent *event, gpointer data) {
    (void)event;
    surfaceHost *host = data;
    host->lastRegion = region;
    return FALSE;
}

bool sp_surface_add_region(void *surface, GtkWidget *region) {
    surfaceHost *host = hostOf(surface, "the image region");
    if (!host) return false;
    gtk_fixed_put(GTK_FIXED(host->plane), region, 0, 0);
    g_ptr_array_add(host->regions, region);
    g_signal_connect(region, "focus-in-event", G_CALLBACK(regionFocused), host);
    return true;
}

GtkWidget *sp_region_surface_host(GtkWidget *region) { return hostOfRegion(region); }

void sp_surface_give_region_keyboard(GtkWidget *region) {
    GtkWidget *surface = hostOfRegion(region);
    surfaceHost *host = surface ? hostOf(surface, "the keyboard of a region") : NULL;
    if (!host) return;
    endAwait(surface, host);
    grabKeyboard(surface, region);
}

void sp_surface_region_shown(GtkWidget *region) {
    GtkWidget *surface = hostOfRegion(region);
    surfaceHost *host = surface ? hostOf(surface, "the shown region") : NULL;
    if (!host) return;
    GtkWindow *window = GTK_WINDOW(gtk_widget_get_toplevel(surface));
    bool holds = host->awaitsRegion && gtk_window_get_focus(window) == surface;
    if (host->awaitsRegion) endAwait(surface, host);
    if (holds) grabKeyboard(surface, region);
    // The keys that the host kept go to the region in their order, also when the keyboard left the surface meanwhile.
    for (GdkEvent *event; (event = g_queue_pop_head(&host->keptKeys)); gdk_event_free(event)) {
        g_object_ref(region);
        if (sp_region_is(region)) gtk_widget_event(region, event);
        g_object_unref(region);
    }
}

void sp_surface_region_removing(GtkWidget *surface, GtkWidget *region) {
    surfaceHost *host = g_object_get_data(G_OBJECT(surface), hostKey);
    if (!host) return;
    g_ptr_array_remove(host->regions, region);
    if (host->lastRegion == region) host->lastRegion = NULL;
    GtkWidget *top = gtk_widget_get_toplevel(surface);
    // silent: a region that does not hold the keyboard of a window moves no keyboard when it leaves.
    if (!GTK_IS_WINDOW(top) || gtk_window_get_focus(GTK_WINDOW(top)) != region) return;
    // The keyboard of a region that closes goes on inside its surface, to another shown region or to the page of the surface, after
    // the release of an open left press.
    gtk_window_set_focus(GTK_WINDOW(top), NULL);
    sp_window_focus_surface_after_close(surface);
}

// The GdkWindow of the native plane stands above that of the view of its host: GDK puts a window on top of its siblings when it
// makes the window, at the realize of the view, and when it shows the window, at each map of the view, so the plane is raised
// again after each of them. GDK gives the pointer to the windows in their order and passes it through the plane where no region
// of the plane takes it, so the view takes the pointer there.
static void raisePlane(GtkWidget *view, gpointer plane) {
    (void)view;
    if (gtk_widget_get_realized(plane)) gdk_window_raise(gtk_widget_get_window(plane));
}

void sp_surface_place_view(void *surface, GtkWidget *view) {
    surfaceHost *host = hostOf(surface, "the view placement");
    if (!host) return;
    g_signal_connect_object(view, "realize", G_CALLBACK(raisePlane), host->plane, G_CONNECT_AFTER);
    g_signal_connect_object(view, "map", G_CALLBACK(raisePlane), host->plane, G_CONNECT_AFTER);
    gtk_fixed_put(GTK_FIXED(surface), view, 0, 0);
}

GtkWidget *sp_surface_native_plane(void *surface) {
    surfaceHost *host = hostOf(surface, "the native plane");
    return host ? host->plane : NULL;
}

void sp_surface_set_window_overlays(GtkWindow *window, const double *rects, size_t count) {
    composition *record = compositionOf(sp_window_composition(window));
    if (!record) {
        sp_log_error("surface", "the window overlays name a window without a composition");
        return;
    }
    g_array_set_size(record->overlays, 0);
    for (size_t index = 0; index < count; index++) {
        const double *rect = rects + index * 5;
        if (!(isfinite(rect[0]) && isfinite(rect[1]) && isfinite(rect[2]) && isfinite(rect[3]))) {
            sp_log_error("surface", "a window overlay is no rectangle");
            continue;
        }
        windowOverlay overlay = {rect[0], rect[1], rect[2], rect[3], rect[4] != 0};
        g_array_append_val(record->overlays, overlay);
    }
    applyWindowOverlays(record);
}

void webviewSetFrame(void *surface, double x, double y, double width, double height) {
    surfaceHost *host = hostOf(surface, "the frame");
    if (!host) return;
    if (!(isfinite(x) && isfinite(y) && isfinite(width) && isfinite(height) && width >= 0 && height >= 0)) {
        sp_log_error("surface", "the frame of a surface host is no rectangle");
        return;
    }
    long left = lround(x), top = lround(y);
    host->frame = (GdkRectangle){(int)left, (int)top, (int)(lround(x + width) - left), (int)(lround(y + height) - top)};
    gtk_fixed_move(GTK_FIXED(containerOf(surface)), surface, host->frame.x, host->frame.y);
    gtk_widget_set_size_request(surface, host->frame.width, host->frame.height);
    gtk_widget_set_size_request(host->plane, host->frame.width, host->frame.height);
    applyPlaneMask(host);
    if (host->layer == layerSeat) applyHostClip(surface, host);
    placeShadow(surface, host);
    for (guint index = 0; index < host->regions->len; index++) sp_region_surface_resized(g_ptr_array_index(host->regions, index));
}

void webviewGetFrame(void *surface, double *out) {
    surfaceHost *host = hostOf(surface, "the frame read");
    if (!host) return;
    out[0] = host->frame.x;
    out[1] = host->frame.y;
    out[2] = host->frame.width;
    out[3] = host->frame.height;
}

void webviewSetSurfaceHidden(void *surface, bool hidden) {
    surfaceHost *host = hostOf(surface, "the visibility");
    if (!host) return;
    gtk_widget_set_visible(surface, !hidden);
    placeShadow(surface, host);
}

void webviewSetSurfaceAlpha(void *surface, double alpha) {
    surfaceHost *host = hostOf(surface, "the opacity");
    if (!host) return;
    if (!(alpha >= 0 && alpha <= 1)) {
        sp_log_error("surface", "the opacity of a surface host is outside 0 to 1");
        return;
    }
    host->alpha = alpha;
    gtk_widget_set_opacity(surface, alpha);
    applyHostClip(surface, host);
    placeShadow(surface, host);
}

void webviewSetSurfaceOverlays(void *surface, const double *values, size_t count) {
    surfaceHost *host = hostOf(surface, "the DOM overlays");
    if (!host) return;
    g_array_set_size(host->overlays, 0);
    for (size_t index = 0; index < count; index++) {
        const double *item = values + index * 5;
        if (!(isfinite(item[0]) && isfinite(item[1]) && isfinite(item[2]) && isfinite(item[3]))) {
            sp_log_error("surface", "a DOM overlay of a surface has no finite insets");
            continue;
        }
        domOverlay overlay = {item[0], item[1], item[2], item[3], item[4] != 0};
        g_array_append_val(host->overlays, overlay);
    }
    applyPlaneMask(host);
}

void sp_window_surface_hosts(GtkWindow *window, GPtrArray *found) {
    composition *record = compositionOf(sp_window_composition(window));
    if (!record) return;
    GList *children = gtk_container_get_children(GTK_CONTAINER(record->container));
    for (GList *child = children; child; child = child->next) g_ptr_array_add(found, child->data);
    g_list_free(children);
}

GtkWidget *sp_surface_host_of(GtkWidget *widget) {
    for (; widget; widget = gtk_widget_get_parent(widget)) {
        if (hosts && g_hash_table_contains(hosts, widget)) return widget;
    }
    return NULL;
}

// The native web views of the host that exist, so a call with a handle of a closed view is refused instead of reading freed memory.
static GHashTable *views;

static const char *const viewFrameKey = "soksak-view-frame";
static const char *const viewRadiusKey = "soksak-view-radius";

// GtkOverlay places an overlay child by its alignment and its natural size; a native web view of the host takes its frame instead.
// The minimum size is asked first, because GTK allocates no widget whose size it did not ask.
static gboolean childPosition(GtkOverlay *overlay, GtkWidget *child, GdkRectangle *allocation, gpointer data) {
    (void)overlay;
    (void)data;
    GdkRectangle *frame = g_object_get_data(G_OBJECT(child), viewFrameKey);
    if (!frame) return FALSE;
    GtkRequisition minimum;
    gtk_widget_get_preferred_size(child, &minimum, NULL);
    *allocation = *frame;
    return TRUE;
}

// The GdkWindows that GtkOverlay makes for its overlay children stand in the order of its list of overlay children: GDK puts a
// window on top of its siblings when it makes the window and when it shows the window, so the order is set again after each.
static void restackViews(GtkWidget *composition) {
    // gtk_container_forall of a GtkOverlay lists its main child and then its overlay children in the order of their list.
    GList *children = gtk_container_get_children(GTK_CONTAINER(composition));
    for (GList *child = children; child; child = child->next) {
        if (child->data == gtk_bin_get_child(GTK_BIN(composition))) continue;
        GdkWindow *window = layerWindow(child->data);
        if (window && window != gtk_widget_get_window(composition)) gdk_window_raise(window);
    }
    g_list_free(children);
}

static void viewShown(GtkWidget *view, gpointer data) {
    (void)data;
    GtkWidget *composition = gtk_widget_get_parent(view);
    if (compositionOf(composition)) restackViews(composition);
}

static void viewDestroyed(GtkWidget *view, gpointer data) {
    (void)data;
    g_hash_table_remove(views, view);
}

// A web view with a corner radius draws inside the rounded rectangle of its allocation. GTK 3 saves and restores the cairo context
// around each handler of draw (gtk_widget_draw_marshaller), so a clip that one handler sets does not apply to the handler of the
// class; this handler sets the clip, draws the view through the handler of its class and ends the emission, as the blur of a
// document region does. WebKitGTK draws an accelerated page with gdk_cairo_draw_from_gl, which in a window that GDK paints with GL
// keeps only a clip that cairo lists as rectangles (gdk_cairo_region_from_clip) and draws the whole texture for any other clip, so
// the clip is one rectangle for each row of logical pixels, as wide as the rounded rectangle at the center of the row.
static gboolean viewDraw(GtkWidget *view, cairo_t *cr, gpointer data) {
    (void)data;
    double radius = *(double *)g_object_get_data(G_OBJECT(view), viewRadiusKey);
    int width = gtk_widget_get_allocated_width(view), height = gtk_widget_get_allocated_height(view);
    radius = fmin(radius, fmin(width, height) / 2.0);
    if (radius <= 0) return FALSE;
    int rows = (int)ceil(radius);
    for (int row = 0; row < rows; row++) {
        double above = radius - (row + 0.5);
        int inset = above > 0 ? (int)lround(radius - sqrt(radius * radius - above * above)) : 0;
        cairo_rectangle(cr, inset, row, width - 2 * inset, 1);
        cairo_rectangle(cr, inset, height - 1 - row, width - 2 * inset, 1);
    }
    if (height > 2 * rows) cairo_rectangle(cr, 0, rows, width, height - 2 * rows);
    cairo_clip(cr);
    GTK_WIDGET_GET_CLASS(view)->draw(view, cr);
    return TRUE;
}

// Gives the GdkWindow of the web view view, and each GdkWindow between it and the GdkWindow of the parent widget of view, such as
// the child window of an overlay child of a GtkOverlay, a transparent background. GDK leaves out of the clip of a window the
// siblings above it that have an opaque background, so the views below a view with round corners draw under its corners only
// when the windows of the view have an alpha background. GTK 3 deprecates gdk_window_set_background_rgba and names no other
// interface that marks a window as transparent.
static void viewRealized(GtkWidget *view, gpointer data) {
    (void)data;
    GtkWidget *parent = gtk_widget_get_parent(view);
    if (!parent) return;
    GdkWindow *stop = gtk_widget_get_window(parent);
    static const GdkRGBA transparent = {0, 0, 0, 0};
    G_GNUC_BEGIN_IGNORE_DEPRECATIONS
    for (GdkWindow *window = gtk_widget_get_window(view); window && window != stop; window = gdk_window_get_parent(window))
        gdk_window_set_background_rgba(window, &transparent);
    G_GNUC_END_IGNORE_DEPRECATIONS
}

// Sets the corner radius of the web view view, which the first call gives the clip of viewDraw and the transparent windows of
// viewRealized.
static void setRadius(GtkWidget *view, double radius) {
    double *held = g_object_get_data(G_OBJECT(view), viewRadiusKey);
    if (!held) {
        held = g_new0(double, 1);
        g_object_set_data_full(G_OBJECT(view), viewRadiusKey, held, g_free);
        g_signal_connect(view, "draw", G_CALLBACK(viewDraw), NULL);
        g_signal_connect_after(view, "realize", G_CALLBACK(viewRealized), NULL);
        if (gtk_widget_get_realized(view)) viewRealized(view, NULL);
    }
    *held = radius;
    // The views below draw again under the corners that the radius uncovers or covers.
    GtkWidget *parent = gtk_widget_get_parent(view);
    gtk_widget_queue_draw(parent ? parent : view);
}

bool sp_composition_add_view(GtkWidget *view, WebKitWebView *webview, const char **failure) {
    if (!compositionOf(view)) {
        *failure = "the view that holds the native web view is no composition";
        return false;
    }
    if (!views) views = g_hash_table_new(NULL, NULL);
    GtkWidget *widget = GTK_WIDGET(webview);
    g_object_set_data_full(G_OBJECT(widget), viewFrameKey, g_new0(GdkRectangle, 1), g_free);
    g_signal_connect_after(widget, "map", G_CALLBACK(viewShown), NULL);
    g_signal_connect(widget, "destroy", G_CALLBACK(viewDestroyed), NULL);
    gtk_overlay_add_overlay(GTK_OVERLAY(view), widget);
    // The container of the surface hosts and the layer of shapes are the first two overlay children, so a new view stands above
    // them and below the native web views that the composition holds already.
    gtk_overlay_reorder_overlay(GTK_OVERLAY(view), widget, 2);
    restackViews(view);
    g_hash_table_add(views, widget);
    return true;
}

bool sp_composition_view_is(void *view) { return views && g_hash_table_contains(views, view); }

static bool viewOf(void *view, const char *operation) {
    if (sp_composition_view_is(view)) return true;
    char text[160];
    snprintf(text, sizeof text, "%s names no native web view", operation);
    sp_log_error("native webview", text);
    return false;
}

void sp_composition_view_frame(void *view, double x, double y, double width, double height) {
    if (!viewOf(view, "the frame")) return;
    if (!(isfinite(x) && isfinite(y) && isfinite(width) && isfinite(height) && width >= 0 && height >= 0)) {
        sp_log_error("native webview", "the frame of a native web view is no rectangle");
        return;
    }
    long left = lround(x), top = lround(y);
    GdkRectangle *frame = g_object_get_data(G_OBJECT(view), viewFrameKey);
    *frame = (GdkRectangle){(int)left, (int)top, (int)(lround(x + width) - left), (int)(lround(y + height) - top)};
    gtk_widget_queue_resize(view);
}

void sp_composition_view_raise(void *view) {
    if (!viewOf(view, "the raise")) return;
    GtkWidget *composition = gtk_widget_get_parent(view);
    gtk_overlay_reorder_overlay(GTK_OVERLAY(composition), view, -1);
    restackViews(composition);
}

void sp_composition_view_radius(void *view, double radius) {
    if (!viewOf(view, "the corner radius")) return;
    if (!(isfinite(radius) && radius >= 0)) {
        sp_log_error("native webview", "the corner radius of a native web view is not a finite number of at least 0");
        return;
    }
    setRadius(view, radius);
}

// The web views of a framework (webview_geometry.h).

static bool refuse(char **error, const char *reason) {
    *error = strdup(reason);
    return false;
}

bool sp_webview_place(void *view, double x, double y, double width, double height, char **error) {
    if (!WEBKIT_IS_WEB_VIEW(view)) return refuse(error, "the placement names no web view");
    if (!(isfinite(x) && isfinite(y) && isfinite(width) && isfinite(height) && width >= 0 && height >= 0))
        return refuse(error, "the frame of the web view is no rectangle");
    long left = lround(x), top = lround(y);
    int frameWidth = (int)(lround(x + width) - left), frameHeight = (int)(lround(y + height) - top);
    GtkWidget *widget = view;
    GtkWidget *parent = gtk_widget_get_parent(widget);
    if (GTK_IS_FIXED(parent)) {
        GtkWidget *toplevel = gtk_widget_get_toplevel(widget);
        GtkWidget *page = GTK_IS_WINDOW(toplevel) ? sp_window_composition(GTK_WINDOW(toplevel)) : NULL;
        int originX = 0, originY = 0;
        if (page && gtk_widget_get_parent(page) == parent)
            gtk_container_child_get(GTK_CONTAINER(parent), page, "x", &originX, "y", &originY, NULL);
        gtk_fixed_move(GTK_FIXED(parent), widget, originX + (int)left, originY + (int)top);
        gtk_widget_set_size_request(widget, frameWidth, frameHeight);
        return true;
    }
    return refuse(error, "the web view is not in a GtkFixed");
}

bool sp_webview_raise(void *view, char **error) {
    if (!WEBKIT_IS_WEB_VIEW(view)) return refuse(error, "the raise names no web view");
    GtkWidget *widget = view;
    if (!GTK_IS_FIXED(gtk_widget_get_parent(widget))) return refuse(error, "the web view is not in a GtkFixed");
    if (gtk_widget_get_realized(widget)) gdk_window_raise(gtk_widget_get_window(widget));
    return true;
}

bool sp_webview_render_occluded(void *view, bool render, char **error) {
    (void)render;
    if (!WEBKIT_IS_WEB_VIEW(view)) return refuse(error, "the rendering while occluded names no web view");
    return true;
}

bool sp_webview_round_corners(void *view, double radius, char **error) {
    if (!WEBKIT_IS_WEB_VIEW(view)) return refuse(error, "the corner radius names no web view");
    if (!(isfinite(radius) && radius >= 0)) return refuse(error, "the corner radius is not a finite number of at least 0");
    setRadius(view, radius);
    return true;
}

// The script of sp_webview_count_objects: the elements of the main document with the elements of every open shadow root in it,
// nested ones too, because a surface draws in the open shadow root of its host; and the documents of the page, which are the
// document and its frames.
static const char countObjectsScript[] =
    "[(() => { const count = (root) => { let total = 0; for (const element of root.querySelectorAll('*')) "
    "total += 1 + (element.shadowRoot ? count(element.shadowRoot) : 0); return total; }; return count(document); })(), "
    "1 + window.frames.length]";

typedef struct {
    sp_page_objects_done done;
    void *context;
} objectCount;

// Reads the element of index of the array value as a whole number.
static bool countAt(JSCValue *value, guint index, long *count) {
    JSCValue *item = jsc_value_object_get_property_at_index(value, index);
    bool number = jsc_value_is_number(item);
    if (number) *count = (long)jsc_value_to_double(item);
    g_object_unref(item);
    return number;
}

static void objectsCounted(GObject *source, GAsyncResult *result, gpointer data) {
    objectCount *call = data;
    GError *error = NULL;
    JSCValue *value = webkit_web_view_evaluate_javascript_finish(WEBKIT_WEB_VIEW(source), result, &error);
    long elements = 0, documents = 0;
    if (!value) {
        call->done(call->context, 0, 0, error->message);
        g_error_free(error);
    } else if (!jsc_value_is_array(value) || !countAt(value, 0, &elements) || !countAt(value, 1, &documents)) {
        call->done(call->context, 0, 0, "the page did not return the element and document counts");
    } else {
        call->done(call->context, elements, documents, NULL);
    }
    if (value) g_object_unref(value);
    g_free(call);
}

void sp_webview_count_objects(void *view, bool document, sp_page_objects_done done, void *context) {
    if (!view || !WEBKIT_IS_WEB_VIEW(view)) {
        char *failure = g_strdup_printf("the view %p is no web view", view);
        done(context, 0, 0, failure);
        g_free(failure);
        return;
    }
    objectCount *call = g_new(objectCount, 1);
    *call = (objectCount){done, context};
    webkit_web_view_evaluate_javascript(WEBKIT_WEB_VIEW(view), countObjectsScript, -1, document ? "soksak-document" : NULL, NULL,
        NULL, objectsCounted, call);
}
