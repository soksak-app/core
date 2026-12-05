// The shapes that a page draws over its surfaces (host_api_shapes.h): a shape stands on the logical pixels inside the rectangle that
// the page declared, in the coordinates of the main web view; it fills a rounded rectangle and draws its line inside its edge,
// composited over what lies below; it stands above the surface hosts, takes no pointer, rises above the other shapes, moves with
// its frame and ends with its destruction; a call with a destroyed shape and a window without a composition are refused with an
// error record.
#include "host_api_shapes.h"
#include "host_api_webview.h"
#include "host_api_window.h"
#include "webview_geometry.h"
#include "support/main_window.h"
#include "support/records.h"

#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <stdio.h>
#include <stdlib.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "");
    if (!passed) failures++;
}

static const unsigned long page = 0xffffff;
static const unsigned long red = 0xff0000;
static const unsigned long blue = 0x0000ff;
static const unsigned long green = 0x00ff00;

static gboolean paint(GtkWidget *widget, cairo_t *cr, gpointer data) {
    (void)widget;
    unsigned long rgb = GPOINTER_TO_SIZE(data);
    cairo_set_source_rgb(cr, ((rgb >> 16) & 0xff) / 255.0, ((rgb >> 8) & 0xff) / 255.0, (rgb & 0xff) / 255.0);
    cairo_paint(cr);
    return TRUE;
}

// The widget whose GdkWindow GDK gives a pointer at (x, y) of the window: the X server moves the pointer there, and GDK finds the
// window under it through the input regions of its windows.
static GtkWidget *widgetAt(GtkWindow *window, int x, int y) {
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window));
    Display *display = GDK_WINDOW_XDISPLAY(surface);
    XWarpPointer(display, None, GDK_WINDOW_XID(surface), 0, 0, 0, 0, x, y);
    XSync(display, False);
    GdkDevice *pointer = gdk_seat_get_pointer(gdk_display_get_default_seat(gdk_display_get_default()));
    GdkWindow *under = gdk_device_get_window_at_position(pointer, NULL, NULL);
    gpointer data = NULL;
    if (under) gdk_window_get_user_data(under, &data);
    return data;
}

static void style(void *shape, double radius, double lineWidth, unsigned long fill, double fillAlpha, unsigned long line) {
    shapeSetStyle(shape, radius, lineWidth, ((fill >> 16) & 0xff) / 255.0, ((fill >> 8) & 0xff) / 255.0, (fill & 0xff) / 255.0,
        fillAlpha, ((line >> 16) & 0xff) / 255.0, ((line >> 8) & 0xff) / 255.0, (line & 0xff) / 255.0, 1);
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    testRecordsStoreEverything();

    mainWindow window = mainWindowCreate(0, 0, 320, 240,
        "<!doctype html><html><body style='margin:0;background:#ffffff'></body></html>");
    char *failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    check(failure == NULL, "the main web view is registered", failure);
    free(failure);
    gtk_widget_show(GTK_WIDGET(window.window));
    mainWindowWaitLoaded(window);
    mainWindowWaitPixel(window.window, 50, 50, page, "the page shows");
    GtkWidget *main = GTK_WIDGET(window.webview);

    // The shape stands on the pixels inside the declared rectangle (20.5, 30.5, 60, 40): from (21, 31) to (80, 70).
    void *shape = shapeCreate((uintptr_t)window.window, 20.5, 30.5, 60, 40);
    check(shape != NULL, "a window with a main web view creates a shape", NULL);
    style(shape, 0, 4, red, 1, blue);
    mainWindowWaitPixel(window.window, 50, 50, red, "the shape fills its rectangle");
    check(mainWindowPixel(window.window, 22, 50) == blue, "the line stands inside the left edge", NULL);
    check(mainWindowPixel(window.window, 79, 50) == blue, "the line stands inside the right edge", NULL);
    check(mainWindowPixel(window.window, 20, 50) == page, "the shape does not cover the pixel that the rectangle half covers",
          NULL);
    check(mainWindowPixel(window.window, 80, 50) == page, "the shape ends inside the right edge of the rectangle", NULL);
    check(mainWindowPixel(window.window, 50, 70) == page, "the shape ends inside the bottom edge of the rectangle", NULL);
    GtkWidget *under = widgetAt(window.window, 50, 50);
    check(under && (under == main || gtk_widget_is_ancestor(under, main)), "the shape takes no pointer",
          under ? G_OBJECT_TYPE_NAME(under) : "no widget");

    // The corner radius rounds the fill and the line; the fill composites its alpha over the page.
    style(shape, 12, 0, red, 0.5, blue);
    mainWindowWaitPixel(window.window, 21, 31, page, "the corner radius leaves the corner out");
    unsigned long blend = mainWindowPixel(window.window, 50, 50);
    char detail[32];
    snprintf(detail, sizeof detail, "%06lx", blend);
    // Half of red over white is 0xff8080 within the rounding of the 8-bit channels.
    check((blend >> 16) == 0xff && labs((long)((blend >> 8) & 0xff) - 0x80) <= 1 && labs((long)(blend & 0xff) - 0x80) <= 1,
          "a fill of alpha 0.5 composites over the page", detail);

    // A shape stands above the surface hosts.
    void *surface = main_sp_surface_create((uintptr_t)window.window);
    GtkWidget *region = gtk_drawing_area_new();
    gtk_widget_set_size_request(region, 100, 100);
    g_signal_connect(region, "draw", G_CALLBACK(paint), GSIZE_TO_POINTER(green));
    gtk_fixed_put(GTK_FIXED(sp_surface_native_plane(surface)), region, 0, 0);
    gtk_widget_show(region);
    main_webviewSetFrame(surface, 0, 0, 100, 100);
    main_webviewSetSurfaceHidden(surface, false);
    style(shape, 0, 0, red, 1, blue);
    mainWindowWaitPixel(window.window, 10, 10, green, "the surface host shows");
    check(mainWindowPixel(window.window, 50, 50) == red, "the shape stands above the surface host", NULL);

    // A later shape stands above an earlier one, and the raise puts the earlier one on top.
    void *later = shapeCreate((uintptr_t)window.window, 40, 40, 20, 20);
    style(later, 0, 0, blue, 1, blue);
    mainWindowWaitPixel(window.window, 50, 50, blue, "a later shape stands above an earlier one");
    surfaceRaise(shape);
    mainWindowWaitPixel(window.window, 50, 50, red, "the raise puts the shape above the others");

    // The frame moves the shape; the destruction removes it.
    shapeSetFrame(shape, 200, 150, 40, 40);
    mainWindowWaitPixel(window.window, 220, 170, red, "the shape moves to its new frame");
    check(mainWindowPixel(window.window, 30, 40) == green, "the shape leaves its old frame", NULL);
    shapeDestroy(shape);
    mainWindowWaitPixel(window.window, 220, 170, page, "the destruction removes the shape");
    testRecordsClear();
    shapeSetFrame(shape, 0, 0, 10, 10);
    check(testRecordFind("native.record.error", "where", "shape") != NULL, "a destroyed shape is refused with an error record",
          NULL);
    shapeDestroy(later);

    // A window without a main web view and without its native view holds no shape.
    GtkWindow *plain = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    testRecordsClear();
    check(shapeCreate((uintptr_t)plain, 0, 0, 10, 10) == NULL && testRecordFind("native.record.error", "where", "shape") != NULL,
          "a window without a composition creates no shape", NULL);
    gtk_widget_destroy(GTK_WIDGET(plain));

    mainWindowEnd();
    return failures ? 1 : 0;
}
