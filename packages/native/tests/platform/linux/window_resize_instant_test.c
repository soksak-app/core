// After the host asks for instant window resizes, a resize of the window reaches the main web view with the configure of the
// window, with no animation between them (packages/native/src/platform/linux/host_api_window.c).
#include "host_api_window.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <stdio.h>
#include <stdlib.h>

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

typedef struct {
    int width, height;
    int configures;
    int webviewWidth, webviewHeight;
} resizeRecord;

// The size of the web view at the configure of the window that carries the size, before the next configure.
static gboolean configured(GtkWidget *widget, GdkEventConfigure *event, gpointer data) {
    (void)widget;
    resizeRecord *record = data;
    if (event->width == record->width && event->height == record->height) record->configures++;
    return FALSE;
}
static void allocated(GtkWidget *widget, GdkRectangle *allocation, gpointer data) {
    (void)widget;
    resizeRecord *record = data;
    record->webviewWidth = allocation->width;
    record->webviewHeight = allocation->height;
}
static bool resized(void *context) {
    resizeRecord *record = context;
    return record->configures > 0 && record->webviewWidth == record->width && record->webviewHeight == record->height;
}
static bool mapped(void *window) { return gtk_widget_get_mapped(window); }

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    main_windowResizeInstant();
    mainWindow window = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body></body></html>");
    gtk_widget_show(GTK_WIDGET(window.window));
    eventWait("the window is mapped", mapped, window.window);
    resizeRecord record = {.width = 640, .height = 400};
    g_signal_connect(window.window, "configure-event", G_CALLBACK(configured), &record);
    g_signal_connect(window.webview, "size-allocate", G_CALLBACK(allocated), &record);
    gtk_window_resize(window.window, record.width, record.height);
    eventWait("the resize reaches the main web view", resized, &record);
    check(record.configures == 1, "the window reaches its new size in one configure, with no intermediate sizes");
    check(resized(&record), "the main web view takes the new size of the window");
    mainWindowEnd();
    return failures ? 1 : 0;
}
