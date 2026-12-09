// A still of a window that another window covers holds the pixels of the window, not those of the screen: the still reads the
// Composite pixmaps of the window and its transient windows (docs/spec/hosts.md#linux-state). The end of the token of a still
// (sp_capture_end_wait) ends its wait for the frame of a window that it redirected for the first time. The top layer of a window,
// a window of another client that draws only when the X server exposes it, is in the first still of the window with its drawing.
#define _GNU_SOURCE
#include "capture.h"
#include "foreign_top.h"
#include "host_api_capture.h"
#include "window_facts.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <cairo.h>
#include <gdk/gdkx.h>
#include <glib-unix.h>
#include <glib/gstdio.h>
#include <gtk/gtk.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <webkit2/webkit2.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "(no detail)");
    if (!passed) failures++;
}

enum { pageWidth = 320, pageHeight = 240 };
static const char *page =
    "<!doctype html><html><body style=\"margin:0;overflow:hidden;background:rgb(20,120,200)\">"
    "<div style=\"position:absolute;left:0;top:0;width:100px;height:50px;background:rgb(240,200,10)\"></div>"
    "<div style=\"position:absolute;left:200px;top:160px;width:120px;height:80px;background:rgb(200,30,90)\"></div>"
    "</body></html>";

static cairo_surface_t *newImage(int width, int height) { return cairo_image_surface_create(CAIRO_FORMAT_ARGB32, width, height); }

static cairo_surface_t *snapshot;
static char *snapshotError;
static void snapshotTaken(GObject *view, GAsyncResult *result, gpointer unused) {
    (void)unused;
    GError *error = NULL;
    cairo_surface_t *taken = webkit_web_view_get_snapshot_finish(WEBKIT_WEB_VIEW(view), result, &error);
    if (taken == NULL) {
        snapshotError = g_strdup(error->message);
        g_error_free(error);
        return;
    }
    // The page pixels in the layout of a still: CAIRO_FORMAT_ARGB32.
    snapshot = newImage(cairo_image_surface_get_width(taken), cairo_image_surface_get_height(taken));
    cairo_t *cr = cairo_create(snapshot);
    cairo_set_source_surface(cr, taken, 0, 0);
    cairo_set_operator(cr, CAIRO_OPERATOR_SOURCE);
    cairo_paint(cr);
    cairo_destroy(cr);
    cairo_surface_destroy(taken);
}
static bool snapshotDone(void *unused) { (void)unused; return snapshot != NULL || snapshotError != NULL; }

// The number of pixels of image that differ from expected, or -1 when the sizes differ; first describes the first difference.
static long differences(cairo_surface_t *image, cairo_surface_t *expected, char *first, size_t size) {
    snprintf(first, size, "none");
    int width = cairo_image_surface_get_width(image), height = cairo_image_surface_get_height(image);
    if (width != cairo_image_surface_get_width(expected) || height != cairo_image_surface_get_height(expected)) {
        snprintf(first, size, "the image is %dx%d and the expected image %dx%d", width, height,
            cairo_image_surface_get_width(expected), cairo_image_surface_get_height(expected));
        return -1;
    }
    cairo_surface_flush(image);
    cairo_surface_flush(expected);
    long count = 0;
    for (int y = 0; y < height; y++) {
        const uint32_t *row = (const uint32_t *)(cairo_image_surface_get_data(image) + y * cairo_image_surface_get_stride(image));
        const uint32_t *want =
            (const uint32_t *)(cairo_image_surface_get_data(expected) + y * cairo_image_surface_get_stride(expected));
        for (int x = 0; x < width; x++) {
            if (row[x] == want[x]) continue;
            if (count++ == 0) snprintf(first, size, "(%d, %d) is %08x instead of %08x", x, y, row[x], want[x]);
        }
    }
    return count;
}

// The pixels that XGetImage gives of an X window, opaque, as CAIRO_FORMAT_ARGB32. Of the root window they are the screen.
static cairo_surface_t *xImage(Window window, int x, int y, int width, int height) {
    Display *display = GDK_DISPLAY_XDISPLAY(gdk_display_get_default());
    XImage *pixels = XGetImage(display, window, x, y, (unsigned)width, (unsigned)height, AllPlanes, ZPixmap);
    if (pixels == NULL) {
        fprintf(stderr, "FAIL: the X server gives no image of window %lu\n", window);
        exit(1);
    }
    cairo_surface_t *image = newImage(width, height);
    cairo_surface_flush(image);
    for (int row = 0; row < height; row++) {
        uint32_t *to = (uint32_t *)(cairo_image_surface_get_data(image) + row * cairo_image_surface_get_stride(image));
        for (int column = 0; column < width; column++) to[column] = 0xff000000u | (XGetPixel(pixels, column, row) & 0xffffff);
    }
    cairo_surface_mark_dirty(image);
    XDestroyImage(pixels);
    return image;
}

static cairo_surface_t *windowPixels(GtkWindow *window) {
    GdkWindow *native = gtk_widget_get_window(GTK_WIDGET(window));
    return xImage(GDK_WINDOW_XID(native), 0, 0, gdk_window_get_width(native), gdk_window_get_height(native));
}

static cairo_surface_t *filled(int width, int height, double red, double green, double blue) {
    cairo_surface_t *image = newImage(width, height);
    cairo_t *cr = cairo_create(image);
    cairo_set_source_rgb(cr, red, green, blue);
    cairo_paint(cr);
    cairo_destroy(cr);
    return image;
}

// The wait for a condition of the X server's pixels judges it after each frame of the window that draws and asks that window for
// the next frame, so it follows the frames of the display whatever their rate.
typedef struct {
    GtkWidget *drawn;
    bool (*shown)(void *context);
    void *context;
    bool met;
} frameWait;
static void judgeFrame(GdkFrameClock *clock, gpointer data) {
    frameWait *wait = data;
    gdk_display_sync(gdk_display_get_default());
    wait->met = wait->shown(wait->context);
    if (!wait->met) gdk_frame_clock_request_phase(clock, GDK_FRAME_CLOCK_PHASE_PAINT);
}
static bool frameMet(void *data) { return ((frameWait *)data)->met; }
static void waitFrames(const char *what, GtkWidget *drawn, bool (*shown)(void *), void *context) {
    frameWait wait = { drawn, shown, context, false };
    GdkFrameClock *clock = gdk_window_get_frame_clock(gtk_widget_get_window(drawn));
    gulong handler = g_signal_connect(clock, "after-paint", G_CALLBACK(judgeFrame), &wait);
    gtk_widget_queue_draw(drawn);
    eventWait(what, frameMet, &wait);
    g_signal_handler_disconnect(clock, handler);
}

typedef struct {
    GtkWindow *window;
    cairo_surface_t *expected;
} windowShows;
static bool windowEquals(void *context) {
    windowShows *shows = context;
    char first[160];
    cairo_surface_t *image = windowPixels(shows->window);
    long count = differences(image, shows->expected, first, sizeof first);
    cairo_surface_destroy(image);
    return count == 0;
}

// The screen shows the cover, red, over the whole rectangle of the window.
static bool screenCovered(void *context) {
    GtkWindow *window = context;
    GdkWindow *native = gtk_widget_get_window(GTK_WIDGET(window));
    int x = 0, y = 0;
    gdk_window_get_origin(native, &x, &y);
    int width = gdk_window_get_width(native), height = gdk_window_get_height(native);
    cairo_surface_t *screen = xImage(GDK_ROOT_WINDOW(), x, y, width, height);
    cairo_surface_t *red = filled(width, height, 1, 0, 0);
    char first[160];
    long count = differences(screen, red, first, sizeof first);
    cairo_surface_destroy(screen);
    cairo_surface_destroy(red);
    return count == 0;
}

static gboolean drawCover(GtkWidget *area, cairo_t *cr, gpointer unused) {
    (void)area, (void)unused;
    cairo_set_source_rgb(cr, 1, 0, 0);
    cairo_paint(cr);
    return TRUE;
}

// The drawing of a GTK window without a web view: green with a blue rectangle, in colours that cairo writes exactly.
static void drawPattern(cairo_t *cr) {
    cairo_set_source_rgb(cr, 0, 1, 0);
    cairo_paint(cr);
    cairo_set_source_rgb(cr, 0, 0, 1);
    cairo_rectangle(cr, 40, 30, 90, 60);
    cairo_fill(cr);
}
static gboolean drawPatternArea(GtkWidget *area, cairo_t *cr, gpointer unused) {
    (void)area, (void)unused;
    drawPattern(cr);
    return TRUE;
}

static GtkWindow *drawnWindow(int x, int y, int width, int height, GCallback draw) {
    GtkWindow *window = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    gtk_window_move(window, x, y);
    gtk_window_set_default_size(window, width, height);
    GtkWidget *area = gtk_drawing_area_new();
    g_signal_connect(area, "draw", draw, NULL);
    gtk_container_add(GTK_CONTAINER(window), area);
    gtk_widget_show_all(GTK_WIDGET(window));
    return window;
}

typedef struct {
    long number;
    const char *path;
    uint64_t token;
    bool written;
    char *error;
    bool done;
} stillCall;
static gpointer takeStill(gpointer data) {
    stillCall *call = data;
    call->written = sp_capture_still(call->number, call->path, call->token, &call->error);
    call->done = true;
    eventWake();
    return NULL;
}
static bool stillDone(void *data) { return ((stillCall *)data)->done; }
// The token of each still, larger than the token of every earlier still, as the hosts give them.
static uint64_t stillTokens;
static stillCall still(long number, const char *path) {
    stillCall call = { number, path, ++stillTokens, false, NULL, false };
    GThread *thread = g_thread_new("still", takeStill, &call);
    eventWait("the still of the window", stillDone, &call);
    g_thread_join(thread);
    return call;
}

static void checkStill(long number, const char *path, cairo_surface_t *expected, const char *name) {
    stillCall call = still(number, path);
    char first[160];
    long count = -1;
    char *detail = NULL;
    if (call.written) {
        cairo_surface_t *image = cairo_image_surface_create_from_png(path);
        if (cairo_surface_status(image) != CAIRO_STATUS_SUCCESS) {
            detail = g_strdup_printf("the PNG does not load: %s", cairo_status_to_string(cairo_surface_status(image)));
        } else {
            count = differences(image, expected, first, sizeof first);
            detail = g_strdup_printf("%ld pixels differ, first %s", count, first);
        }
        cairo_surface_destroy(image);
    } else {
        detail = g_strdup_printf("the still failed: %s", call.error);
    }
    check(call.written && count == 0, name, detail);
    g_free(detail);
    free(call.error);
}

static void checkStillFails(long number, const char *path, const char *expected, const char *name) {
    stillCall call = still(number, path);
    check(!call.written && call.error != NULL && strcmp(call.error, expected) == 0, name, call.error);
    free(call.error);
}

// The top layer of a window as GPUI makes it: an override-redirect window of a client with a connection of its own, which draws its
// colour only in answer to an Expose, so its Composite pixmap holds its drawing only after a frame that it drew after the redirect.
typedef struct {
    Display *display;
    Window window;
    unsigned long colour;
    int frames;
} layerClient;
static gboolean layerEvents(gint fd, GIOCondition condition, gpointer data) {
    (void)fd, (void)condition;
    layerClient *client = data;
    while (XPending(client->display) > 0) {
        XEvent event;
        XNextEvent(client->display, &event);
        if (event.type != Expose || event.xexpose.count != 0) continue;
        GC gc = XCreateGC(client->display, client->window, 0, NULL);
        XSetForeground(client->display, gc, client->colour);
        XFillRectangle(client->display, client->window, gc, 0, 0, 40, 30);
        XFreeGC(client->display, gc);
        XFlush(client->display);
        client->frames++;
    }
    return G_SOURCE_CONTINUE;
}
static bool layerDrew(void *data) { return ((layerClient *)data)->frames > 0; }

static long numberOf(GtkWindow *window) { return (long)GDK_WINDOW_XID(gtk_widget_get_window(GTK_WIDGET(window))); }

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    char *folder = g_dir_make_tmp("capture-test-XXXXXX", NULL);
    if (folder == NULL) {
        fprintf(stderr, "FAIL: no temporary folder for the stills\n");
        return 1;
    }
    char *path = g_build_filename(folder, "still.png", NULL);

    mainWindow paged = mainWindowCreate(0, 0, pageWidth, pageHeight, page);
    gtk_widget_show(GTK_WIDGET(paged.window));
    mainWindowWaitLoaded(paged);
    webkit_web_view_get_snapshot(paged.webview, WEBKIT_SNAPSHOT_REGION_VISIBLE, WEBKIT_SNAPSHOT_OPTIONS_NONE, NULL,
        snapshotTaken, NULL);
    eventWait("the snapshot of the page", snapshotDone, NULL);
    if (snapshot == NULL) {
        fprintf(stderr, "FAIL: WebKit gives no snapshot of the page: %s\n", snapshotError);
        return 1;
    }
    windowShows pageShown = { paged.window, snapshot };
    waitFrames("the window shows the page", GTK_WIDGET(paged.window), windowEquals, &pageShown);

    // A window of GTK alone, beside the page window, which the X server stores no covered pixel of.
    GtkWindow *drawn = drawnWindow(400, 0, 200, 150, G_CALLBACK(drawPatternArea));
    cairo_surface_t *pattern = newImage(200, 150);
    cairo_t *cr = cairo_create(pattern);
    drawPattern(cr);
    cairo_destroy(cr);
    windowShows patternShown = { drawn, pattern };
    waitFrames("the GTK window shows its drawing", GTK_WIDGET(drawn), windowEquals, &patternShown);

    long numbers[4] = { 0 };
    int count = windowNumbers((uintptr_t)paged.window, numbers, 4);
    check(count == 1 && numbers[0] == numberOf(paged.window),
        "the window numbers of a window without transient windows are its X window", NULL);

    // The covers are windows of their own over the whole of each window, drawn red.
    GtkWindow *cover = drawnWindow(0, 0, pageWidth + 40, pageHeight + 40, G_CALLBACK(drawCover));
    GtkWindow *drawnCover = drawnWindow(380, 0, 260, 200, G_CALLBACK(drawCover));
    waitFrames("the cover hides the page window on the screen", GTK_WIDGET(cover), screenCovered, paged.window);
    waitFrames("the cover hides the GTK window on the screen", GTK_WIDGET(drawnCover), screenCovered, drawn);
    cairo_surface_t *read = windowPixels(drawn);
    char first[160];
    long lost = differences(read, pattern, first, sizeof first);
    cairo_surface_destroy(read);
    check(lost > 0, "a read of the covered GTK window through the screen does not hold its drawing", first);

    checkStill(numberOf(paged.window), path, snapshot, "the first still of the covered page window equals the page pixels");
    checkStill(numberOf(paged.window), path, snapshot, "a later still of the covered page window equals the page pixels");
    checkStill(numberOf(drawn), path, pattern, "the still of the covered GTK window equals its drawing");
    check(!sp_window_on_screen(paged.window) && !sp_window_on_screen(drawn),
        "a covered window that a still redirected is still not on screen", NULL);

    // A transient window over the page window is a part of its still, at its place over the page.
    GtkWindow *transient = drawnWindow(20, 20, 60, 40, G_CALLBACK(drawPatternArea));
    gtk_window_set_transient_for(transient, paged.window);
    cairo_surface_t *transientPattern = newImage(60, 40);
    cr = cairo_create(transientPattern);
    drawPattern(cr);
    cairo_destroy(cr);
    windowShows transientShown = { transient, transientPattern };
    waitFrames("the transient window shows its drawing", GTK_WIDGET(transient), windowEquals, &transientShown);
    count = windowNumbers((uintptr_t)paged.window, numbers, 4);
    check(count == 2 && numbers[0] == numberOf(paged.window) && numbers[1] == numberOf(transient),
        "the window numbers of a window are its X window and then those of its transient windows", NULL);
    cairo_surface_t *composed = newImage(pageWidth, pageHeight);
    cr = cairo_create(composed);
    cairo_set_source_surface(cr, snapshot, 0, 0);
    cairo_paint(cr);
    cairo_set_source_surface(cr, transientPattern, 20, 20);
    cairo_paint(cr);
    cairo_destroy(cr);
    checkStill(numberOf(paged.window), path, composed, "the still of a window holds its transient window over its page");

    checkStillFails(1, path, "window 1 is not on screen", "a still of a number that names no window of the application fails");
    checkStillFails(numberOf(paged.window), NULL, "still capture needs a path", "a still without a path fails");
    char *unwritable = g_build_filename(folder, "missing", "still.png", NULL);
    char *expected = g_strdup_printf("cannot write %s: error while writing to output stream", unwritable);
    checkStillFails(numberOf(drawn), unwritable, expected, "a still that cannot write its file fails and names the file");
    char *onMain = NULL;
    bool written = sp_capture_still(numberOf(drawn), path, ++stillTokens, &onMain);
    check(!written && onMain != NULL && strcmp(onMain, "a still is taken off the main thread") == 0,
        "a still on the main thread fails instead of waiting for itself", onMain);
    free(onMain);

    // A still of a window that it redirects for the first time waits for the frame that draws the window again; the end of its
    // token ends that wait, also an end that came before the still waited, and a later still of the window takes its drawing.
    GtkWindow *fresh = drawnWindow(0, 300, 120, 90, G_CALLBACK(drawPatternArea));
    cairo_surface_t *freshPattern = newImage(120, 90);
    cr = cairo_create(freshPattern);
    drawPattern(cr);
    cairo_destroy(cr);
    windowShows freshShown = { fresh, freshPattern };
    waitFrames("the window that no still took shows its drawing", GTK_WIDGET(fresh), windowEquals, &freshShown);
    sp_capture_begin_wait(stillTokens + 1);
    sp_capture_end_wait(stillTokens + 1, "the end of the check");
    checkStillFails(numberOf(fresh), path, "still capture did not answer before the end of the check",
        "the end of its token ends the wait of a still for the frame of a window that it redirected");
    checkStill(numberOf(fresh), path, freshPattern, "a still after an ended still of the window equals its drawing");
    cairo_surface_destroy(freshPattern);

    // The top layer over a window that a cover hides: the X server copies the screen, the cover, into the pixmap of the layer at its
    // redirect, so the still holds the drawing of the layer only after the frame that the layer draws after the redirect.
    GtkWindow *layered = drawnWindow(0, 420, 120, 90, G_CALLBACK(drawPatternArea));
    cairo_surface_t *layeredPattern = newImage(120, 90);
    cr = cairo_create(layeredPattern);
    drawPattern(cr);
    cairo_destroy(cr);
    windowShows layeredShown = { layered, layeredPattern };
    waitFrames("the layered window shows its drawing", GTK_WIDGET(layered), windowEquals, &layeredShown);
    int layeredX = 0, layeredY = 0;
    gdk_window_get_origin(gtk_widget_get_window(GTK_WIDGET(layered)), &layeredX, &layeredY);
    layerClient client = { XOpenDisplay(NULL), 0, 0xffc800u, 0 };
    XSetWindowAttributes attributes = { .override_redirect = True, .event_mask = ExposureMask };
    client.window = XCreateWindow(client.display, DefaultRootWindow(client.display), layeredX + 10, layeredY + 10, 40, 30, 0,
        CopyFromParent, InputOutput, CopyFromParent, CWOverrideRedirect | CWEventMask, &attributes);
    guint layerSource = g_unix_fd_add_full(G_PRIORITY_LOW, ConnectionNumber(client.display), G_IO_IN, layerEvents, &client, NULL);
    XMapRaised(client.display, client.window);
    XFlush(client.display);
    eventWait("the layer draws its first frame", layerDrew, &client);
    GtkWindow *layerCover = drawnWindow(layeredX, layeredY, 120, 90, G_CALLBACK(drawCover));
    waitFrames("the cover hides the layered window on the screen", GTK_WIDGET(layerCover), screenCovered, layered);
    sp_foreign_top_set_layer((uint32_t)numberOf(layered), (uint32_t)client.window);
    cairo_t *layeredCr = cairo_create(layeredPattern);
    cairo_set_source_rgb(layeredCr, 1, 200.0 / 255.0, 0);
    cairo_rectangle(layeredCr, 10, 10, 40, 30);
    cairo_fill(layeredCr);
    cairo_destroy(layeredCr);
    checkStill(numberOf(layered), path, layeredPattern,
        "the first still of a window holds the frame that its top layer drew after the redirect");
    sp_foreign_top_set_layer((uint32_t)numberOf(layered), 0);
    g_source_remove(layerSource);
    XCloseDisplay(client.display);
    cairo_surface_destroy(layeredPattern);

    cairo_surface_destroy(composed);
    cairo_surface_destroy(transientPattern);
    cairo_surface_destroy(pattern);
    cairo_surface_destroy(snapshot);
    g_free(expected);
    g_free(unwritable);
    g_unlink(path);
    g_rmdir(folder);
    g_free(path);
    g_free(folder);
    mainWindowEnd();
    return failures ? 1 : 0;
}
