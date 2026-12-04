// The draw of a web view whose clip covers part of its height (webview_paint.h): a region of the window that is drawn again shows the
// page in its place and not its vertical mirror or the background of the window, and the registration of the main web view installs
// the draw.
#include "host_api_webview.h"
#include "webview_paint.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <stdio.h>
#include <stdlib.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "");
    if (!passed) failures++;
}

// The top half of the page is blue and the bottom half white, so the mirror of a clip in the top half lies in the white half.
static const char *const page = "<!doctype html><html><body style='margin:0;background:#ffffff'>"
                                "<div style='height:120px;background:#0000ff'></div></body></html>";
static const unsigned long blue = 0x0000ff;
static const unsigned long white = 0xffffff;

typedef struct {
    bool drawn, painted;
} frameWait;

static gboolean windowDrawn(GtkWidget *widget, cairo_t *cr, gpointer data) {
    (void)widget;
    (void)cr;
    ((frameWait *)data)->drawn = true;
    return FALSE;
}

static void afterPaint(GdkFrameClock *clock, gpointer data) {
    (void)clock;
    frameWait *wait = data;
    if (wait->drawn) wait->painted = true;
}

static bool painted(void *context) { return ((frameWait *)context)->painted; }

// Draws the rectangle of the window again and waits for the end of the paint of the frame that drew it.
static void drawAgain(GtkWindow *window, int x, int y, int width, int height) {
    frameWait wait = {false, false};
    GdkFrameClock *clock = gdk_window_get_frame_clock(gtk_widget_get_window(GTK_WIDGET(window)));
    gulong drawn = g_signal_connect_after(window, "draw", G_CALLBACK(windowDrawn), &wait);
    gulong paint = g_signal_connect(clock, "after-paint", G_CALLBACK(afterPaint), &wait);
    gtk_widget_queue_draw_area(GTK_WIDGET(window), x, y, width, height);
    eventWait("the window draws the rectangle again", painted, &wait);
    g_signal_handler_disconnect(window, drawn);
    g_signal_handler_disconnect(clock, paint);
}

static void checkPixel(GtkWindow *window, int x, int y, unsigned long rgb, const char *name) {
    unsigned long pixel = mainWindowPixel(window, x, y);
    char detail[64];
    snprintf(detail, sizeof detail, "the pixel at (%d, %d) is %06lx, not %06lx", x, y, pixel, rgb);
    check(pixel == rgb, name, detail);
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);

    mainWindow plain = mainWindowCreate(0, 0, 320, 240, page);
    sp_webview_paint_install(plain.webview);
    sp_webview_paint_install(plain.webview);
    gtk_widget_show(GTK_WIDGET(plain.window));
    mainWindowWaitLoaded(plain);
    mainWindowWaitPixel(plain.window, 50, 50, blue, "the page shows");
    mainWindowWaitPixel(plain.window, 50, 200, white, "the bottom of the page shows");
    drawAgain(plain.window, 40, 30, 40, 20);
    checkPixel(plain.window, 50, 40, blue, "a clip in the top half shows the page in its place");
    drawAgain(plain.window, 40, 190, 40, 20);
    checkPixel(plain.window, 50, 200, white, "a clip in the bottom half shows the page in its place");
    drawAgain(plain.window, 0, 0, 320, 240);
    checkPixel(plain.window, 50, 40, blue, "a clip of the full height shows the page");
    checkPixel(plain.window, 50, 200, white, "a clip of the full height shows the bottom of the page");
    gtk_widget_destroy(GTK_WIDGET(plain.window));

    // The registration of the main web view installs the draw, so a region of a registered window shows the page.
    mainWindow registered = mainWindowCreate(0, 0, 320, 240, page);
    char *failure = nativeWindowSetMainWebview((uintptr_t)registered.window);
    check(failure == NULL, "the main web view is registered", failure);
    free(failure);
    gtk_widget_show(GTK_WIDGET(registered.window));
    mainWindowWaitLoaded(registered);
    mainWindowWaitPixel(registered.window, 50, 50, blue, "the registered page shows");
    drawAgain(registered.window, 40, 30, 40, 20);
    checkPixel(registered.window, 50, 40, blue, "a clip of the registered main web view shows the page in its place");

    mainWindowEnd();
    return failures ? 1 : 0;
}
