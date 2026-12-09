// The surface hosts of a window (docs/spec/native-surfaces.md#surface-host-container): the registration of the main web view makes
// the window composition, a surface host is created hidden in its container, takes a frame in the coordinates of the main web view,
// shows, hides, dims and clips its content, lets the main web view take the pointer in the window overlays and shows the main web
// view through each overlay that cuts, masks its native plane under the visible DOM overlays of its page, stays below a dialog host
// made before it, is listed in the window facts and ends with its close; a window without a main web view holds its surface hosts in
// its native view, whose window overlays pass the pointer below the hosts; the host keeps a view alive between its retain and its
// release.
#include "host_api_webview.h"
#include "host_api_window.h"
#include "webview_geometry.h"
#include "window_facts.h"
#include "support/main_window.h"
#include "support/records.h"

#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <json-glib/json-glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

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

// Puts a widget of the colour rgb that takes presses into the native plane of surface at its origin, as a region would stand there.
static GtkWidget *putRegion(void *surface, unsigned long rgb, int width, int height) {
    GtkWidget *region = gtk_drawing_area_new();
    gtk_widget_add_events(region, GDK_BUTTON_PRESS_MASK);
    gtk_widget_set_size_request(region, width, height);
    g_signal_connect(region, "draw", G_CALLBACK(paint), GSIZE_TO_POINTER(rgb));
    gtk_fixed_put(GTK_FIXED(sp_surface_native_plane(surface)), region, 0, 0);
    gtk_widget_show(region);
    return region;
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

static bool inWidget(GtkWidget *widget, GtkWidget *ancestor) {
    return widget && (widget == ancestor || gtk_widget_is_ancestor(widget, ancestor));
}

// Waits until the GTK work of the last change ran and the window painted it.
static void settle(GtkWindow *window, int x, int y, unsigned long rgb, const char *what) { mainWindowWaitPixel(window, x, y, rgb, what); }

// The number of native surfaces that the facts of window list.
static int factSurfaces(GtkWindow *window) {
    long order = 0;
    char *error = NULL;
    void *read = main_sp_window_facts_begin((uintptr_t)window, &order, &error);
    if (!read) {
        fprintf(stderr, "FAIL: the facts of the window are not read: %s\n", error);
        exit(1);
    }
    char *text = sp_window_facts_finish(read, order, &error);
    if (!text) {
        fprintf(stderr, "FAIL: the facts of the window are not read: %s\n", error);
        exit(1);
    }
    JsonParser *parser = json_parser_new();
    if (!json_parser_load_from_data(parser, text, -1, NULL)) {
        fprintf(stderr, "FAIL: the facts are no JSON: %s\n", text);
        exit(1);
    }
    JsonArray *surfaces = json_object_get_array_member(json_node_get_object(json_parser_get_root(parser)), "nativeSurfaces");
    int count = (int)json_array_get_length(surfaces);
    g_object_unref(parser);
    sp_facts_free(text);
    return count;
}

static bool finalized;
static void viewFinalized(gpointer data, GObject *object) {
    (void)data;
    (void)object;
    finalized = true;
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
    settle(window.window, 40, 50, page, "the page shows");
    GtkWidget *main = GTK_WIDGET(window.webview);

    void *surface = main_sp_surface_create((uintptr_t)window.window);
    main_sp_surface_set_layer(surface, 10);
    check(surface != NULL, "a window with a main web view creates a surface host", NULL);
    GtkWidget *region = putRegion(surface, red, 100, 60);
    main_webviewSetFrame(surface, 20.4, 30.6, 100, 60);
    double frame[4] = {0};
    main_webviewGetFrame(surface, frame);
    check(frame[0] == 20 && frame[1] == 31 && frame[2] == 100 && frame[3] == 60,
          "the frame of the host is the declared frame on the pixels of the window", NULL);
    check(mainWindowPixel(window.window, 40, 50) == page && inWidget(widgetAt(window.window, 40, 50), main),
          "a new surface host is hidden", NULL);
    check(factSurfaces(window.window) == 1, "the facts list the surface host", NULL);

    main_webviewSetSurfaceHidden(surface, false);
    settle(window.window, 40, 50, red, "the host shows its region");
    check(mainWindowPixel(window.window, 10, 10) == page, "the host draws nothing outside its content", NULL);
    check(widgetAt(window.window, 40, 50) == region, "the region of a shown host takes the pointer", NULL);
    check(sp_window_input_holds(gtk_widget_get_window(surface), 20, 20),
          "the input region of a host without a clip, which the library routes by, holds every point as GDK does", NULL);
    check(inWidget(widgetAt(window.window, 200, 150), main), "the main web view takes the pointer outside the hosts", NULL);
    check(inWidget(widgetAt(window.window, 21, 32), region), "the frame starts at the rounded origin", NULL);

    // A window overlay gives the pointer to the main web view; one that cuts also shows the main web view through the hosts.
    const double overlay[] = {30, 40, 20, 20, 0};
    main_sp_surface_set_window_overlays((uintptr_t)window.window, overlay, 1);
    check(inWidget(widgetAt(window.window, 40, 50), main), "the main web view takes the pointer in a window overlay", NULL);
    check(widgetAt(window.window, 60, 50) == region, "the region takes the pointer outside the window overlay", NULL);
    const double cut[] = {30, 40, 20, 20, 1};
    main_sp_surface_set_window_overlays((uintptr_t)window.window, cut, 1);
    settle(window.window, 40, 50, page, "the cut of a window overlay shows the main web view");
    check(mainWindowPixel(window.window, 60, 50) == red, "the host draws outside the cut", NULL);
    main_sp_surface_set_window_overlays((uintptr_t)window.window, NULL, 0);
    settle(window.window, 40, 50, red, "the end of the window overlays shows the host again");
    check(widgetAt(window.window, 40, 50) == region, "the region takes the pointer after the overlays end", NULL);
    testRecordsClear();
    main_sp_surface_set_window_overlays((uintptr_t)main, overlay, 1);
    check(testRecordFind("native.record.error", "where", "surface") != NULL && widgetAt(window.window, 40, 50) == region,
          "the window overlays of a handle that is no window are refused with an error record", NULL);

    // The clip of a host limits its drawing and its input.
    main_sp_surface_set_clip(surface, true, 0, 0, 50, 60);
    settle(window.window, 80, 50, page, "the clip hides the host outside the rectangle");
    check(mainWindowPixel(window.window, 40, 50) == red, "the host draws inside the clip", NULL);
    check(inWidget(widgetAt(window.window, 80, 50), main), "the main web view takes the pointer outside the clip", NULL);
    main_sp_surface_set_clip(surface, false, 0, 0, 0, 0);
    settle(window.window, 80, 50, red, "the end of the clip shows the whole host");

    // A visible DOM overlay of the page of the surface masks the native plane; an invisible one masks nothing.
    const double shown[] = {0, 0, 50, 0, 1};
    main_webviewSetSurfaceOverlays(surface, shown, 1);
    settle(window.window, 40, 50, page, "a visible DOM overlay masks the native plane");
    check(mainWindowPixel(window.window, 100, 50) == red, "the plane draws outside the DOM overlay", NULL);
    check(inWidget(widgetAt(window.window, 40, 50), main), "a region takes no pointer under a DOM overlay", NULL);
    const double unseen[] = {0, 0, 50, 0, 0};
    main_webviewSetSurfaceOverlays(surface, unseen, 1);
    settle(window.window, 40, 50, red, "an invisible DOM overlay masks nothing");

    // A host of alpha 0 draws nothing and takes no pointer.
    main_webviewSetSurfaceAlpha(surface, 0);
    settle(window.window, 40, 50, page, "a host of alpha 0 draws nothing");
    check(inWidget(widgetAt(window.window, 40, 50), main), "a host of alpha 0 takes no pointer", NULL);
    main_webviewSetSurfaceAlpha(surface, 1);
    settle(window.window, 40, 50, red, "a host of alpha 1 draws again");

    // The hosts stand in the order of their layers (docs/spec/native-surfaces.md#surface-host-container): a host made while a host of
    // a higher layer is in the container stands below it, and a host that takes a higher layer stands above it.
    void *dialog = main_sp_surface_create((uintptr_t)window.window);
    main_sp_surface_set_layer(dialog, 30);
    putRegion(dialog, blue, 60, 60);
    main_webviewSetFrame(dialog, 30, 40, 60, 60);
    main_webviewSetSurfaceHidden(dialog, false);
    settle(window.window, 40, 50, blue, "the host of layer 30 stands above the host of layer 10 made before it");
    void *later = main_sp_surface_create((uintptr_t)window.window);
    main_sp_surface_set_layer(later, 20);
    putRegion(later, green, 100, 100);
    main_webviewSetFrame(later, 0, 0, 100, 100);
    main_webviewSetSurfaceHidden(later, false);
    settle(window.window, 10, 10, green, "the later host shows");
    check(mainWindowPixel(window.window, 40, 50) == blue, "a host of layer 20 made after the host of layer 30 stands below it", NULL);
    main_sp_surface_set_layer(later, 30);
    settle(window.window, 40, 50, green, "a host that takes the layer 30 stands at the top of that layer");
    check(factSurfaces(window.window) == 3, "the facts list every surface host", NULL);

    // A raise puts a host at the top of its layer (contract surface-host.a-raise-puts-a-host-at-the-top-of-its-layer), and a host of
    // layer 20 cuts its corners and has a shadow host below it that takes no pointer
    // (contract surface-host.a-layer-host-has-rounded-corners-and-a-shadow-host, docs/spec/native-surfaces.md#surface-host-container).
    void *lower = main_sp_surface_create((uintptr_t)window.window);
    main_sp_surface_set_layer(lower, 20);
    putRegion(lower, red, 100, 80);
    main_webviewSetFrame(lower, 150, 40, 100, 80);
    main_webviewSetSurfaceHidden(lower, false);
    void *upper = main_sp_surface_create((uintptr_t)window.window);
    main_sp_surface_set_layer(upper, 20);
    GtkWidget *upperRegion = putRegion(upper, blue, 100, 80);
    main_webviewSetFrame(upper, 170, 60, 100, 80);
    main_webviewSetSurfaceHidden(upper, false);
    settle(window.window, 200, 90, blue, "the later layer host stands above the earlier one");
    main_sp_surface_raise(lower);
    settle(window.window, 200, 90, red, "a raised layer host stands at the top of its layer");
    check(widgetAt(window.window, 200, 90) != upperRegion, "the raised host takes the pointer where it covers the other", NULL);
    check(mainWindowPixel(window.window, 150, 40) != red, "the host of layer 20 cuts its corners", NULL);
    check(mainWindowPixel(window.window, 220, 148) != page, "the shadow host draws the shadow below the layer host", NULL);
    check(inWidget(widgetAt(window.window, 220, 148), main), "the shadow host takes no pointer", NULL);
    main_webviewSetSurfaceHidden(lower, true);
    main_webviewSetSurfaceHidden(upper, true);
    settle(window.window, 220, 148, page, "the shadow host hides with its layer host");
    main_sp_surface_close(lower);
    main_sp_surface_close(upper);

    main_sp_surface_close(later);
    settle(window.window, 10, 10, page, "the close removes the host");
    check(factSurfaces(window.window) == 2, "the facts no longer list a closed host", NULL);
    testRecordsClear();
    main_sp_surface_close(later);
    check(testRecordFind("native.record.error", "where", "surface") != NULL, "a closed host is refused with an error record",
          NULL);

    // A window without a main web view holds its surface hosts in its native view, once the framework put the view in the window.
    GtkWindow *plain = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    gtk_window_set_default_size(plain, 200, 150);
    void *native = main_sp_window_native_view((uintptr_t)plain);
    check(native != NULL && main_sp_window_native_view((uintptr_t)plain) == native, "the native view of a window is made once",
          NULL);
    testRecordsClear();
    check(main_sp_surface_create((uintptr_t)plain) == NULL && testRecordFind("native.record.error", "where", "surface") != NULL,
          "a native view outside its window holds no surface host", NULL);
    gtk_container_add(GTK_CONTAINER(plain), native);
    gtk_widget_show_all(GTK_WIDGET(plain));
    void *placed = main_sp_surface_create((uintptr_t)plain);
    check(placed != NULL, "the native view in its window holds a surface host", NULL);
    putRegion(placed, red, 50, 50);
    main_webviewSetFrame(placed, 10, 10, 50, 50);
    main_webviewSetSurfaceHidden(placed, false);
    settle(plain, 20, 20, red, "the host of the native view shows");
    GtkWidget *placedRegion = widgetAt(plain, 20, 20);
    check(inWidget(placedRegion, sp_surface_native_plane(placed)), "the region of the native view takes the pointer", NULL);

    // The window overlays of a window without a main web view apply to its native view: the pointer passes the hosts in an
    // overlay to the view below the composition, where the framework draws the workbench.
    const double plainOverlay[] = {10, 10, 30, 30, 0};
    testRecordsClear();
    main_sp_surface_set_window_overlays((uintptr_t)plain, plainOverlay, 1);
    check(testRecordFind("native.record.error", "where", "surface") == NULL,
          "the window overlays of a window without a main web view are taken", NULL);
    check(!inWidget(widgetAt(plain, 20, 20), placedRegion), "a host takes no pointer in a window overlay of the native view",
          NULL);
    check(widgetAt(plain, 50, 50) == placedRegion, "the region takes the pointer outside the window overlay", NULL);
    main_sp_surface_set_window_overlays((uintptr_t)plain, NULL, 0);
    check(widgetAt(plain, 20, 20) == placedRegion, "the region takes the pointer after the overlays of the native view end",
          NULL);

    // A retained view outlives the release of its other references until the host releases it.
    GtkWidget *view = g_object_ref_sink(gtk_label_new("view"));
    g_object_weak_ref(G_OBJECT(view), viewFinalized, NULL);
    main_view_retain(view);
    g_object_unref(view);
    check(!finalized, "a retained view stays alive", NULL);
    main_view_release(view);
    check(finalized, "the release of a retained view ends it", NULL);

    mainWindowEnd();
    return failures ? 1 : 0;
}
