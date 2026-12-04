// The watch of the left button over the surface hosts of a window (host_api_input.h surfaceWatchMouse): a press over a surface host
// reports the host with surface_pressed and the point of the press with surface_point phase 0 in the coordinates of the page of the
// main web view, and the drag that the press started reports its moves with phase 1 and its release with phase 2; a press over the
// page reports nothing, and surfaceUnwatchMouse ends the watch. XTEST stands for the person here: it makes the press in the X server
// that a person's mouse makes, and the library itself uses no XTEST.
#include "host_api_input.h"
#include "host_api_webview.h"
#include "host_callbacks.h"
#include "support/event_wait.h"
#include "support/main_window.h"
#include "support/records.h"
#include "webview_geometry.h"

#include <X11/extensions/XTest.h>
#include <gdk/gdkx.h>
#include <stdio.h>
#include <stdlib.h>

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "");
    if (!passed) failures++;
}

typedef struct {
    uintptr_t owner;
    int phase;
    double x, y;
} pointStep;

static int presses;
static uintptr_t pressOwner;
static void *pressView;
static pointStep steps[16];
static int stepCount;

static void pressed(uintptr_t owner, void *view) {
    presses++;
    pressOwner = owner;
    pressView = view;
}

static void pointed(uintptr_t owner, int phase, double x, double y) {
    if (stepCount < 16) steps[stepCount] = (pointStep){owner, phase, x, y};
    stepCount++;
}

static bool reachedSteps(void *count) { return stepCount >= *(int *)count; }

static gboolean paint(GtkWidget *widget, cairo_t *cr, gpointer data) {
    (void)widget;
    (void)data;
    cairo_set_source_rgb(cr, 1, 0, 0);
    cairo_paint(cr);
    return TRUE;
}

static bool regionShown(void *pixel) {
    GtkWindow *window = pixel;
    return gtk_widget_get_mapped(GTK_WIDGET(window)) && mainWindowPixel(window, 140, 90) == 0xff0000;
}

static Display *display;
static int originX, originY;

static void moveTo(int x, int y) {
    XTestFakeMotionEvent(display, -1, originX + x, originY + y, CurrentTime);
    XFlush(display);
}

static void button(bool down) {
    XTestFakeButtonEvent(display, 1, down, CurrentTime);
    XFlush(display);
}

static char detail[256];
static const char *describe(int index) {
    if (index >= stepCount) return "no step";
    snprintf(detail, sizeof detail, "owner %lu phase %d at %.1f, %.1f", (unsigned long)steps[index].owner, steps[index].phase,
        steps[index].x, steps[index].y);
    return detail;
}

static bool stepIs(int index, uintptr_t owner, int phase, double x, double y) {
    return index < stepCount && steps[index].owner == owner && steps[index].phase == phase && steps[index].x == x &&
        steps[index].y == y;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    testRecordsStoreEverything();
#define FIELD(mode, result, name, parameters, arguments) .name = unused_##name,
    sp_host_callbacks table = {SP_HOST_CALLBACKS(FIELD)};
#undef FIELD
    table.surface_pressed = pressed;
    table.surface_point = pointed;
    const char *installed = sp_host_callbacks_install(&table);
    check(installed == NULL, "the callback table installs", installed);

    mainWindow window = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body style='margin:0;background:#fff'></body></html>");
    char *failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    check(failure == NULL, "the main web view is registered", failure);
    free(failure);
    gtk_widget_show(GTK_WIDGET(window.window));
    mainWindowWaitLoaded(window);
    void *surface = main_sp_surface_create((uintptr_t)window.window);
    check(surface != NULL, "a surface host is created", NULL);
    // The region covers the left half of the host and takes the left button as a widget that takes presses does; the right half of
    // the host holds no widget.
    GtkWidget *region = gtk_drawing_area_new();
    gtk_widget_add_events(region, GDK_BUTTON_PRESS_MASK | GDK_BUTTON_RELEASE_MASK | GDK_BUTTON1_MOTION_MASK);
    gtk_widget_set_size_request(region, 60, 80);
    g_signal_connect(region, "draw", G_CALLBACK(paint), NULL);
    gtk_fixed_put(GTK_FIXED(sp_surface_native_plane(surface)), region, 0, 0);
    gtk_widget_show(region);
    main_webviewSetFrame(surface, 100, 60, 120, 80);
    main_webviewSetSurfaceHidden(surface, false);
    eventWait("the region of the surface host shows", regionShown, window.window);

    // The page of the main web view fills the composition, so the coordinates of the page are those of the main web view.
    gdk_window_get_origin(gtk_widget_get_window(GTK_WIDGET(window.webview)), &originX, &originY);
    display = gdk_x11_display_get_xdisplay(gdk_display_get_default());

    uintptr_t monitor = surfaceWatchMouse((uintptr_t)window.window, 77);
    check(monitor != 0, "the watch of the window starts", NULL);
    check(testRecordFind("native.observe.registered", "source", "host_input.surface") != NULL,
        "the watch registers its source through the entrance", NULL);

    // A press, a move and a release over the page report nothing; the press over the host that follows is the first report.
    moveTo(20, 20);
    button(true);
    moveTo(30, 25);
    button(false);
    moveTo(130, 90);
    button(true);
    int one = 1;
    eventWait("the press over the surface host", reachedSteps, &one);
    check(presses == 1 && pressOwner == 77 && pressView == surface, "a press over a surface host reports the host to the owner",
        NULL);
    check(stepCount == 1 && stepIs(0, 77, 0, 130, 90),
        "the press over the page reported nothing, and the press over the host reports its point in page coordinates",
        describe(0));
    moveTo(150, 100);
    int two = 2;
    eventWait("the move of the drag", reachedSteps, &two);
    check(stepIs(1, 77, 1, 150, 100), "a move of the drag reports its point with phase 1", describe(1));
    // The drag leaves the host: the press holds the pointer, so the move and the release still belong to the drag.
    moveTo(10, 10);
    button(false);
    int four = 4;
    eventWait("the release of the drag", reachedSteps, &four);
    check(stepIs(2, 77, 1, 10, 10) && stepIs(3, 77, 2, 10, 10),
        "a move outside the host and the release end the drag with phase 1 and phase 2", describe(3));

    // The windows of a host pass the pointer through, so a press on the part of the host that holds no widget reaches the page and
    // reports nothing; the press on the region that follows is the next report.
    moveTo(200, 120);
    button(true);
    button(false);
    moveTo(130, 90);
    button(true);
    int five = 5;
    eventWait("the press on the region after the press on the empty part of the host", reachedSteps, &five);
    button(false);
    int six = 6;
    eventWait("the release on the region", reachedSteps, &six);
    check(presses == 2 && pressView == surface && stepIs(4, 77, 0, 130, 90) && stepIs(5, 77, 2, 130, 90),
        "a press on the empty part of a host reaches the page and reports nothing", describe(4));

    // A second watch reports to its owner, and the first one reports nothing once it ended.
    uintptr_t second = surfaceWatchMouse((uintptr_t)window.window, 78);
    surfaceUnwatchMouse(monitor);
    moveTo(130, 90);
    button(true);
    int seven = 7;
    eventWait("the press for the second watch", reachedSteps, &seven);
    button(false);
    int eight = 8;
    eventWait("the release for the second watch", reachedSteps, &eight);
    check(presses == 3 && pressOwner == 78 && stepIs(6, 78, 0, 130, 90) && stepIs(7, 78, 2, 130, 90),
        "an ended watch reports nothing and the other watch reports the press and its release", describe(6));
    surfaceUnwatchMouse(second);
    moveTo(1000, 700);

    mainWindowEnd();
    return failures ? 1 : 0;
}
