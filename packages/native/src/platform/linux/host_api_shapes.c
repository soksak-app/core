// The shapes that a page draws over its surfaces on Linux (host_api_shapes.h). A shape is a widget of the layer of shapes of the
// window composition (webview_geometry.h), above the container of the surface hosts, that fills a rounded rectangle and draws a line
// inside its edge with cairo, composited over what lies below it, as the layer-backed view of a shape on macOS. A web view cannot
// draw it, because WebKit draws an opaque background. The layer takes no pointer, so a shape takes none. A window handle is the
// GtkWindow of the framework, and the coordinates are those of the composition, which are the coordinates of the page of the main
// web view.
#include "host_api_shapes.h"

#include <gtk/gtk.h>
#include <math.h>
#include <stdio.h>

#include "application_log.h"
#include "main_thread_linux.h"
#include "webview_geometry.h"

typedef struct {
    double radius, lineWidth;
    double fill[4], line[4];
} shapeStyle;

static const char *const styleKey = "soksak-shape-style";

// The shapes that exist, so a call with a handle of a destroyed shape is refused instead of reading freed memory.
static GHashTable *shapes;

static GtkWidget *shapeOf(void *handle, const char *operation) {
    if (shapes && g_hash_table_contains(shapes, handle)) return handle;
    char text[160];
    snprintf(text, sizeof text, "%s names no shape", operation);
    sp_log_error("shape", text);
    return NULL;
}

// Adds the path of a rectangle whose corners are arcs of radius, limited to half of its shorter side.
static void roundedRectangle(cairo_t *cr, double x, double y, double width, double height, double radius) {
    double r = fmin(fmax(radius, 0), fmin(width, height) / 2);
    cairo_new_sub_path(cr);
    cairo_arc(cr, x + width - r, y + r, r, -G_PI / 2, 0);
    cairo_arc(cr, x + width - r, y + height - r, r, 0, G_PI / 2);
    cairo_arc(cr, x + r, y + height - r, r, G_PI / 2, G_PI);
    cairo_arc(cr, x + r, y + r, r, G_PI, 3 * G_PI / 2);
    cairo_close_path(cr);
}

// Fills the rounded rectangle of the widget and draws the line inside its edge, as the border of a CALayer stands inside its bounds.
static gboolean shapeDraw(GtkWidget *widget, cairo_t *cr, gpointer data) {
    (void)data;
    shapeStyle *style = g_object_get_data(G_OBJECT(widget), styleKey);
    double width = gtk_widget_get_allocated_width(widget), height = gtk_widget_get_allocated_height(widget);
    roundedRectangle(cr, 0, 0, width, height, style->radius);
    cairo_set_source_rgba(cr, style->fill[0], style->fill[1], style->fill[2], style->fill[3]);
    cairo_fill(cr);
    if (style->lineWidth > 0) {
        double half = style->lineWidth / 2;
        roundedRectangle(cr, half, half, width - style->lineWidth, height - style->lineWidth, style->radius - half);
        cairo_set_line_width(cr, style->lineWidth);
        cairo_set_source_rgba(cr, style->line[0], style->line[1], style->line[2], style->line[3]);
        cairo_stroke(cr);
    }
    return TRUE;
}

// Places the shape on the logical pixels inside the rectangle, because GTK places a widget only at a whole logical pixel: a shape
// that covered the pixels that the rectangle covers in part would cover a line of the page between two cards, which the page keeps
// visible between them, as macOS aligns the view of a shape inward.
static bool placeShape(GtkWidget *shape, double x, double y, double width, double height) {
    if (!(isfinite(x) && isfinite(y) && isfinite(width) && isfinite(height) && width >= 0 && height >= 0)) {
        sp_log_error("shape", "the frame of a shape is no rectangle");
        return false;
    }
    double left = ceil(x), top = ceil(y);
    int alignedWidth = (int)fmax(floor(x + width) - left, 0), alignedHeight = (int)fmax(floor(y + height) - top, 0);
    GtkWidget *layer = gtk_widget_get_parent(shape);
    if (layer) gtk_fixed_move(GTK_FIXED(layer), shape, (int)left, (int)top);
    gtk_widget_set_size_request(shape, alignedWidth, alignedHeight);
    return true;
}

typedef struct {
    uintptr_t window;
    double x, y, width, height;
    void *shape;
} createCall;

static void shapeCreateOnMain(void *context) {
    createCall *call = context;
    GtkWidget *composition = GTK_IS_WINDOW(call->window) ? sp_window_composition((GtkWindow *)call->window) : NULL;
    if (!composition) {
        sp_log_error("shape", "the window of the shape has no registered main web view and no native view in it");
        return;
    }
    GtkWidget *shape = gtk_drawing_area_new();
    // A shape draws in the GdkWindow of its layer: a GdkWindow of its own would take the pointer that the layer passes through.
    gtk_widget_set_has_window(shape, FALSE);
    g_object_set_data_full(G_OBJECT(shape), styleKey, g_new0(shapeStyle, 1), g_free);
    g_signal_connect(shape, "draw", G_CALLBACK(shapeDraw), NULL);
    gtk_fixed_put(GTK_FIXED(sp_composition_shapes(composition)), shape, 0, 0);
    if (!placeShape(shape, call->x, call->y, call->width, call->height)) {
        gtk_widget_destroy(shape);
        return;
    }
    gtk_widget_show(shape);
    if (!shapes) shapes = g_hash_table_new(NULL, NULL);
    g_hash_table_add(shapes, shape);
    call->shape = shape;
}

void *shapeCreate(uintptr_t nsWindow, double x, double y, double w, double h) {
    createCall call = {nsWindow, x, y, w, h, NULL};
    hostRunOnMain(shapeCreateOnMain, &call);
    return call.shape;
}

typedef struct {
    void *shape;
    double values[10];
} shapeCall;

static void shapeSetFrameOnMain(void *context) {
    shapeCall *call = context;
    GtkWidget *shape = shapeOf(call->shape, "the frame");
    if (shape) placeShape(shape, call->values[0], call->values[1], call->values[2], call->values[3]);
}

void shapeSetFrame(void *handle, double x, double y, double w, double h) {
    shapeCall call = {handle, {x, y, w, h}};
    hostRunOnMain(shapeSetFrameOnMain, &call);
}

static void shapeSetStyleOnMain(void *context) {
    shapeCall *call = context;
    GtkWidget *shape = shapeOf(call->shape, "the style");
    if (!shape) return;
    for (int index = 0; index < 10; index++) {
        if (!isfinite(call->values[index])) {
            sp_log_error("shape", "the style of a shape holds a value that is not finite");
            return;
        }
    }
    shapeStyle *style = g_object_get_data(G_OBJECT(shape), styleKey);
    style->radius = call->values[0];
    style->lineWidth = call->values[1];
    for (int index = 0; index < 4; index++) {
        style->fill[index] = call->values[2 + index];
        style->line[index] = call->values[6 + index];
    }
    gtk_widget_queue_draw(shape);
}

void shapeSetStyle(void *handle, double radius, double lineWidth, double fr, double fg, double fb, double fa, double lr,
    double lg, double lb, double la) {
    shapeCall call = {handle, {radius, lineWidth, fr, fg, fb, fa, lr, lg, lb, la}};
    hostRunOnMain(shapeSetStyleOnMain, &call);
}

// GtkFixed draws its children, which have no GdkWindow, in the order of its list, so the shape that the layer holds last stands on
// top.
static void surfaceRaiseOnMain(void *handle) {
    GtkWidget *shape = shapeOf(handle, "the raise");
    if (!shape) return;
    GtkWidget *layer = gtk_widget_get_parent(shape);
    int x = 0, y = 0;
    gtk_container_child_get(GTK_CONTAINER(layer), shape, "x", &x, "y", &y, NULL);
    g_object_ref(shape);
    gtk_container_remove(GTK_CONTAINER(layer), shape);
    gtk_fixed_put(GTK_FIXED(layer), shape, x, y);
    g_object_unref(shape);
}

void surfaceRaise(void *handle) { hostRunOnMain(surfaceRaiseOnMain, handle); }

static void shapeDestroyOnMain(void *handle) {
    GtkWidget *shape = shapeOf(handle, "the destruction");
    if (!shape) return;
    g_hash_table_remove(shapes, shape);
    gtk_widget_destroy(shape);
}

void shapeDestroy(void *handle) { hostRunOnMain(shapeDestroyOnMain, handle); }
