// The window operations of the composition window of a GPUI window, a GtkWindow whose GdkWindow GDK created and the library
// reparented into the X window of GPUI (composition_window.h), act on the GPUI window, its top-level window
// (packages/native/src/platform/linux/window_reveal.h, docs/spec/hosts.md#linux-state). The check makes the composition window in
// a GPUI window that a client of its own creates with its focus proxy (support/gpui_window.h), and puts two web views in it as
// native web views of its composition. A GtkWindow that another client reparented into a foreign X window is no composition window
// and stays its own top-level window. Xvfb runs no window manager, so the GPUI window is a child of the root window and the stacking
// order, the position and the input focus are the ones that the library requests.
#include "capture.h"
#include "host_api_capture.h"
#include "host_api_system.h"
#include "host_api_webview.h"
#include "host_api_window.h"
#include "observe.h"
#include "support/event_wait.h"
#include "support/gpui_window.h"
#include "support/main_window.h"
#include "surface_layout_linux.h"
#include "window_facts.h"
#include "window_facts_linux.h"
#include "window_reveal.h"

#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <cairo.h>
#include <gdk/gdkx.h>
#include <glib/gstdio.h>
#include <json-glib/json-glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum {
    SCREEN_WIDTH = 1280,
    SCREEN_HEIGHT = 800,
    TOP_WIDTH = 640,
    TOP_HEIGHT = 480,
    MAIN_X = 40,
    MAIN_Y = 30,
    MAIN_WIDTH = 320,
    MAIN_HEIGHT = 240,
    SIDE_X = 400,
};

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static Display *display(void) { return GDK_DISPLAY_XDISPLAY(gdk_display_get_default()); }
static Window xid(GtkWindow *window) { return GDK_WINDOW_XID(gtk_widget_get_window(GTK_WIDGET(window))); }

// Opens a connection of another client of the X server.
static Display *openClient(const char *who) {
    Display *client = XOpenDisplay(NULL);
    if (!client) {
        fprintf(stderr, "FAIL: %s opens no connection to the X server\n", who);
        exit(1);
    }
    return client;
}

// The place of window among the children of parent, from the bottom, or -1.
static long childIndex(Window parent, Window window) {
    Window root, above, *children = NULL;
    unsigned int count = 0;
    if (!XQueryTree(display(), parent, &root, &above, &children, &count)) return -1;
    long found = -1;
    for (unsigned int index = 0; index < count; index++) {
        if (children[index] == window) found = index;
    }
    if (children) XFree(children);
    return found;
}
static long stackIndex(Window window) { return childIndex(DefaultRootWindow(display()), window); }

// The position of window in its parent.
static void positionOf(Window window, int *x, int *y) {
    XSync(display(), False);
    XWindowAttributes attributes;
    if (!XGetWindowAttributes(display(), window, &attributes)) {
        fprintf(stderr, "FAIL: the X server gives no attributes of window 0x%lx\n", window);
        exit(1);
    }
    *x = attributes.x;
    *y = attributes.y;
}

// The opacity that window asks the compositing manager for: 0xffffffff × opacity, or -1 when it has no _NET_WM_WINDOW_OPACITY.
static long requestedOpacity(Window window) {
    XSync(display(), False);
    Atom type = None;
    int format = 0;
    unsigned long count = 0, after = 0;
    unsigned char *data = NULL;
    Atom property = XInternAtom(display(), "_NET_WM_WINDOW_OPACITY", False);
    if (XGetWindowProperty(display(), window, property, 0, 1, False, XA_CARDINAL, &type, &format, &count, &after, &data) !=
        Success) {
        fprintf(stderr, "FAIL: the X server gives no property of window 0x%lx\n", window);
        exit(1);
    }
    long opacity = type == XA_CARDINAL && count == 1 ? (long)*(unsigned long *)data : -1;
    if (data) XFree(data);
    return opacity;
}

static bool active(void *window) { return gtk_window_is_active(window); }
static bool anyActive(void) {
    GList *toplevels = gtk_window_list_toplevels();
    bool any = false;
    for (GList *item = toplevels; item; item = item->next) any = any || gtk_window_is_active(item->data);
    g_list_free(toplevels);
    return any;
}
static bool noneActive(void *unused) {
    (void)unused;
    return !anyActive();
}

static const char *page(const char *color) {
    static char html[256];
    snprintf(html, sizeof html, "<!doctype html><html><body style='margin:0;background:%s'></body></html>", color);
    return html;
}

static bool memberIs(JsonObject *object, const char *name, gint64 value) {
    return json_object_has_member(object, name) && json_object_get_int_member(object, name) == value;
}

// The answer of a presentation wait or a timed wait of the layout transactions.
typedef struct {
    bool answered;
    double time;
    char *failure;
} layoutAnswer;
static void layoutDone(const char *failure, void *context) {
    layoutAnswer *answer = context;
    answer->answered = true;
    answer->failure = g_strdup(failure);
}
static void layoutTimed(double time, const char *failure, void *context) {
    layoutAnswer *answer = context;
    answer->time = time;
    layoutDone(failure, context);
}
static bool layoutAnswered(void *context) { return ((layoutAnswer *)context)->answered; }
static void layoutReady(bool allowed, void *context) { layoutDone(allowed ? NULL : "refused", context); }

typedef struct {
    const char *source;
    unsigned long long count;
} countWait;
static bool counted(void *context) {
    countWait *wait = context;
    return sp_observe_count(wait->source) >= wait->count;
}

// The boolean fact name of the facts of window, whose surfaces view holds; ends the check when the facts are no JSON object.
static bool factOf(GtkWindow *window, GtkWidget *view, const char *name) {
    char *text = sp_window_facts(window, view);
    JsonParser *parser = json_parser_new();
    if (text == NULL || !json_parser_load_from_data(parser, text, -1, NULL)) {
        fprintf(stderr, "FAIL: the window facts are no JSON object: %s\n", text ? text : "(null)");
        exit(1);
    }
    sp_facts_free(text);
    JsonObject *facts = json_node_get_object(json_parser_get_root(parser));
    bool fact = json_object_get_boolean_member(facts, name);
    g_object_unref(parser);
    return fact;
}

// Sets _NET_WM_STATE of window to the states named in states, as a window manager sets it on a client window that it manages.
static void setWindowStates(Display *client, Window window, const char *const *states, int count) {
    Atom atoms[4];
    for (int at = 0; at < count; at++) atoms[at] = XInternAtom(client, states[at], False);
    XChangeProperty(client, window, XInternAtom(client, "_NET_WM_STATE", False), XA_ATOM, 32, PropModeReplace,
                    (unsigned char *)atoms, count);
    XSync(client, False);
}

// A still of window number, which the library takes off the main thread.
typedef struct {
    long number;
    const char *path;
    uint64_t token;
    bool done;
    char *error;
    bool written;
} stillCall;
static gpointer takeStill(gpointer data) {
    stillCall *call = data;
    call->written = sp_capture_still(call->number, call->path, call->token, &call->error);
    call->done = true;
    eventWake();
    return NULL;
}
static bool stillDone(void *data) { return ((stillCall *)data)->done; }

// The pixel of the PNG image at path at (x, y) as 0xRRGGBB, or -1 when the image cannot be read or is smaller; *width and *height
// are the size of the image.
static long imagePixel(const char *path, int x, int y, int *width, int *height) {
    cairo_surface_t *image = cairo_image_surface_create_from_png(path);
    *width = cairo_image_surface_get_width(image);
    *height = cairo_image_surface_get_height(image);
    long pixel = -1;
    if (cairo_surface_status(image) == CAIRO_STATUS_SUCCESS && x < cairo_image_surface_get_width(image) &&
        y < cairo_image_surface_get_height(image)) {
        cairo_surface_flush(image);
        const uint8_t *row = cairo_image_surface_get_data(image) + y * cairo_image_surface_get_stride(image);
        pixel = (long)(*(const uint32_t *)(row + x * 4) & 0xffffff);
    }
    cairo_surface_destroy(image);
    return pixel;
}

// Whether every GtkWindow of the check but the composition window is inactive while the composition window is active.
static bool onlyCompositionActive(void *window) {
    GList *toplevels = gtk_window_list_toplevels();
    bool only = gtk_window_is_active(window);
    for (GList *item = toplevels; item; item = item->next)
        if (item->data != window) only = only && !gtk_window_is_active(item->data);
    g_list_free(toplevels);
    return only;
}

static bool viewMapped(void *view) { return gtk_widget_get_mapped(view); }

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);

    // A GtkWindow whose GdkWindow another client reparented into a foreign X window is no composition window: it is its own
    // top-level window, and its number is its own X window.
    Display *stranger = openClient("the client of a foreign X window");
    Window strangerTop = XCreateSimpleWindow(stranger, DefaultRootWindow(stranger), 0, 0, 200, 200, 0, 0, 0);
    XMapWindow(stranger, strangerTop);
    XSync(stranger, False);
    GtkWindow *reparented = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    gtk_widget_realize(GTK_WIDGET(reparented));
    GdkWindow *strangerParent = gdk_x11_window_foreign_new_for_display(gdk_display_get_default(), strangerTop);
    gdk_window_reparent(gtk_widget_get_window(GTK_WIDGET(reparented)), strangerParent, 10, 10);
    g_object_unref(strangerParent);
    XSync(display(), False);
    uint32_t reparentedTop = 1, reparentedNumber = 0;
    char *topFailure = NULL;
    check(sp_window_foreign_top(reparented, &reparentedTop, &topFailure) && topFailure == NULL && reparentedTop == 0,
          "a GtkWindow in a foreign X window that is no composition window has no foreign top-level window");
    free(topFailure);
    topFailure = NULL;
    check(sp_window_number(reparented, &reparentedNumber, &topFailure) && reparentedNumber == xid(reparented),
          "the window number of a GtkWindow in a foreign X window that is no composition window is its own X window");
    free(topFailure);
    gtk_widget_destroy(GTK_WIDGET(reparented));
    XSync(display(), False);
    XDestroyWindow(stranger, strangerTop);
    XCloseDisplay(stranger);

    // The composition window in the GPUI window, with the main page and a second page in its composition.
    gpuiWindow gpui = gpuiWindowOpen(10, 20, TOP_WIDTH, TOP_HEIGHT);
    Window top = gpui.top;
    mainWindow main = mainWindowCreate(0, 0, MAIN_WIDTH, MAIN_HEIGHT, page("#00ff00"));
    gpuiWindowTakeView(&gpui, main.window, main.webview, MAIN_X, MAIN_Y, MAIN_WIDTH, MAIN_HEIGHT);
    main.window = gpui.window;
    mainWindow side = mainWindowCreate(0, 0, 200, 200, page("#0000ff"));
    gpuiWindowTakeView(&gpui, side.window, side.webview, SIDE_X, MAIN_Y, 200, 200);
    side.window = gpui.window;
    GtkWidget *box = gtk_bin_get_child(GTK_BIN(gpui.window));
    check(gdk_window_get_window_type(gtk_widget_get_window(GTK_WIDGET(gpui.window))) == GDK_WINDOW_TOPLEVEL,
          "the GdkWindow of the composition window is a top-level window of GDK");
    int x = 0, y = 0;
    positionOf(xid(gpui.window), &x, &y);
    check(childIndex(top, xid(gpui.window)) >= 0 && x == 0 && y == 0,
          "the composition window lies at the top left of the GPUI window");

    // The composition window has no main web view, so it shows without a reveal after a load.
    char *error = NULL;
    check(!main_sp_window_reveal_after_load((uintptr_t)gpui.window, &error) && error != NULL &&
              strcmp(error, "window reveal needs a registered main webview") == 0,
          "the reveal of a composition window, which has no main web view, is refused");
    free(error);
    error = NULL;
    check(requestedOpacity(top) == -1, "the refused reveal leaves the GPUI window opaque");

    // A new window of an application without another top-level window goes to the center of the primary monitor.
    check(main_sp_window_place_new((uintptr_t)gpui.window, &error) && error == NULL,
          "the placement of a composition window succeeds");
    free(error);
    error = NULL;
    positionOf(top, &x, &y);
    printf("GPUI window at %d,%d\n", x, y);
    check(x == (SCREEN_WIDTH - TOP_WIDTH) / 2 && y == (SCREEN_HEIGHT - TOP_HEIGHT) / 2,
          "the placement centers the GPUI window on the primary monitor");
    positionOf(xid(gpui.window), &x, &y);
    check(x == 0 && y == 0, "the placement leaves the composition window at the top left of the GPUI window");

    // An active application: a GTK window of the application has the input focus and lies above the GPUI window.
    mainWindow other = mainWindowCreate(0, 0, 320, 240, page("#ff0000"));
    gtk_widget_show(GTK_WIDGET(other.window));
    gtk_window_present(other.window);
    eventWait("the other window takes the input focus", active, other.window);
    check(stackIndex(xid(other.window)) > stackIndex(top), "the other window of the application lies above the GPUI window");
    main_sp_window_show((uintptr_t)gpui.window);
    XSync(display(), False);
    Window focus;
    int revert;
    XGetInputFocus(display(), &focus, &revert);
    check(stackIndex(top) > stackIndex(xid(other.window)),
          "an active application shows the GPUI window in front of its other windows");
    check(focus == top, "an active application gives the input focus to the GPUI window");
    positionOf(xid(gpui.window), &x, &y);
    check(x == 0 && y == 0, "the show leaves the composition window at the top left of the GPUI window");

    // The GPUI window, which no GtkWindow of the application is, holds the input focus, so GTK makes only the composition window
    // active, which follows the focus of its GPUI window.
    eventWait("the composition window alone is active while its GPUI window holds the input focus", onlyCompositionActive,
              gpui.window);
    // The window state is the state of the GPUI window: it is the key window of an active application while it holds the input
    // focus.
    check(factOf(gpui.window, box, "key"), "a composition window whose GPUI window holds the input focus is the key window");
    check(factOf(gpui.window, box, "active"), "the application whose GPUI window holds the input focus is active");
    check(!factOf(gpui.window, box, "zoomed"), "a composition window whose GPUI window has no maximized state is not zoomed");
    const char *const maximized[] = {"_NET_WM_STATE_MAXIMIZED_VERT", "_NET_WM_STATE_MAXIMIZED_HORZ"};
    setWindowStates(gpui.client, top, maximized, 2);
    check(factOf(gpui.window, box, "zoomed"), "a composition window whose GPUI window has the maximized state is zoomed");
    setWindowStates(gpui.client, top, maximized, 1);
    check(!factOf(gpui.window, box, "zoomed"), "a composition window whose GPUI window is maximized only vertically is not zoomed");
    setWindowStates(gpui.client, top, NULL, 0);
    // The application is really active while the X server focuses the GPUI window, so the show of another window of it gives that
    // window the input focus.
    check(main_sp_application_active(), "the application whose GPUI window holds the input focus is really active");
    gtk_widget_hide(GTK_WIDGET(other.window));
    main_sp_window_show((uintptr_t)other.window);
    XSync(display(), False);
    XGetInputFocus(display(), &focus, &revert);
    check(focus == xid(other.window),
          "the show of a window of an application whose GPUI window holds the input focus gives it the input focus");

    // Another application takes the input focus, and the other window of the application lies in front of the GPUI window.
    gtk_window_present(other.window);
    XSync(display(), False);
    eventWait("the other window takes the input focus again", active, other.window);
    Display *client = openClient("the other application");
    Window foreign = XCreateSimpleWindow(client, DefaultRootWindow(client), 900, 500, 100, 100, 0, 0, 0);
    XMapWindow(client, foreign);
    XSync(client, False);
    XSetInputFocus(client, foreign, RevertToNone, CurrentTime);
    XSync(client, False);
    eventWait("the application loses the input focus to the other client", noneActive, NULL);
    check(stackIndex(xid(other.window)) > stackIndex(top) && stackIndex(foreign) > stackIndex(xid(other.window)),
          "the other window of the application lies above the GPUI window and below the other application");
    main_sp_window_show((uintptr_t)gpui.window);
    XSync(display(), False);
    XGetInputFocus(display(), &focus, &revert);
    long topPlace = stackIndex(top);
    check(topPlace == stackIndex(xid(other.window)) + 1 && topPlace < stackIndex(foreign),
          "an application that is not active orders the GPUI window directly above its own frontmost window, below the other "
          "application");
    check(focus == foreign, "an application that is not active leaves the input focus with the other application");
    positionOf(xid(gpui.window), &x, &y);
    check(x == 0 && y == 0,
          "the show of an application that is not active leaves the composition window at the top left of the GPUI window");

    eventWait("the main page shows in the composition window", viewMapped, main.webview);
    mainWindowWaitLoaded(main);
    mainWindowWaitLoaded(side);
    mainWindowWaitPixel(gpui.window, MAIN_X + 100, MAIN_Y + 100, 0x00ff00, "the composition window shows its main page");

    // The presentation waits of the layout transactions and the still of the window wait for the paints of the frame clock of the
    // GdkWindow of the composition window, which GDK created.
    layoutAnswer presented = {0};
    sp_surface_layout_after_presentation(main.webview, layoutDone, &presented);
    eventWait("the presentation wait of a web view of a composition window", layoutAnswered, &presented);
    check(presented.failure == NULL, "the presentation wait of a web view of a composition window ends at its paint");
    if (presented.failure) fprintf(stderr, "presentation failure: %s\n", presented.failure);
    g_free(presented.failure);
    unsigned long long settledFrames = sp_observe_count("surface_layout.settled_frame");
    layoutAnswer settled = {0};
    sp_surface_layout_after_settled(gpui.window, sp_surface_layout_main_presentation(main.webview), layoutTimed, &settled);
    eventWait("the settled wait of a composition window", layoutAnswered, &settled);
    check(settled.failure == NULL && sp_observe_count("surface_layout.settled_frame") == settledFrames + 1,
          "the settled wait of a composition window ends at the paint of the next frame");
    g_free(settled.failure);
    // Xvfb reports no refresh rate of its monitor, so the refresh wait ends at the frame with the failure that names the monitor
    // that holds the GPUI window.
    unsigned long long refreshFrames = sp_observe_count("surface_layout.refresh_frame");
    layoutAnswer refreshed = {0};
    sp_surface_layout_after_refresh(gpui.window, layoutTimed, &refreshed);
    eventWait("the refresh wait of a composition window", layoutAnswered, &refreshed);
    check(refreshed.failure != NULL && strstr(refreshed.failure, "no refresh rate of monitor 0") != NULL &&
              sp_observe_count("surface_layout.refresh_frame") == refreshFrames + 1,
          "the refresh wait of a composition window ends at a frame and reads the monitor of its GPUI window");
    if (refreshed.failure) printf("refresh failure: %s\n", refreshed.failure);
    g_free(refreshed.failure);
    surfaceLayoutTraceStart();
    layoutAnswer begun = {0};
    sp_surface_layout_begin(gpui.window, 70, layoutReady, &begun);
    eventWait("the traced transaction of a composition window starts", layoutAnswered, &begun);
    size_t tracePaints = sp_surface_layout_trace_paints();
    unsigned long long tracePainted = sp_observe_count("surface_layout.trace_paint");
    check(begun.failure == NULL && surfaceLayoutCommit(gpui.window, 70), "the traced transaction of a composition window commits");
    bool traceWaits = sp_surface_layout_trace_paints() == tracePaints + 1;
    check(traceWaits, "the traced commit of a composition window waits for the paint that shows it");
    if (traceWaits) {
        countWait painted = {"surface_layout.trace_paint", tracePainted + 1};
        eventWait("the paint that shows the traced commit of a composition window", counted, &painted);
    }
    double records[SURFACE_LAYOUT_TRACE_STAGES];
    check(surfaceLayoutTraceStop(records, 1) == 1 && records[0] == 70 && records[8] > 0 && records[9] > 0,
          "the trace of a composition window records the paint that shows its commit");
    char *folder = g_dir_make_tmp("window-foreign-toplevel-XXXXXX", NULL);
    char *path = g_build_filename(folder, "still.png", NULL);
    long numbers[2] = {0};
    check(windowNumbers((uintptr_t)gpui.window, numbers, 2) == 1 && numbers[0] == (long)top,
          "the window number of a composition window is its GPUI window");
    stillCall still = {numbers[0], path, 1, false, NULL, false};
    GThread *stillThread = g_thread_new("still", takeStill, &still);
    eventWait("the still of a composition window", stillDone, &still);
    g_thread_join(stillThread);
    check(still.written, "the still of a composition window is written");
    if (!still.written) fprintf(stderr, "still error: %s\n", still.error ? still.error : "(none)");
    free(still.error);
    int width = 0, height = 0;
    check(imagePixel(path, MAIN_X + 100, MAIN_Y + 100, &width, &height) == 0x00ff00,
          "the still of a composition window shows its main page");
    check(width == TOP_WIDTH && height == TOP_HEIGHT, "the still of a composition window is its GPUI window");
    check(imagePixel(path, SIDE_X + 100, MAIN_Y + 100, &width, &height) == 0x0000ff,
          "the still of a composition window shows its second page");
    g_remove(path);
    g_rmdir(folder);
    g_free(path);
    g_free(folder);

    // The facts of the window are those of the GPUI window.
    char *text = sp_window_facts(gpui.window, box);
    JsonParser *parser = json_parser_new();
    if (text == NULL || !json_parser_load_from_data(parser, text, -1, NULL)) {
        fprintf(stderr, "FAIL: the window facts are no JSON object: %s\n", text ? text : "(null)");
        return 1;
    }
    printf("facts: %s\n", text);
    sp_facts_free(text);
    JsonObject *facts = json_node_get_object(json_parser_get_root(parser));
    JsonObject *frame = json_object_get_object_member(facts, "frame");
    JsonObject *content = json_object_get_object_member(facts, "content");
    check(memberIs(frame, "x", (SCREEN_WIDTH - TOP_WIDTH) / 2) && memberIs(frame, "y", (SCREEN_HEIGHT - TOP_HEIGHT) / 2) &&
              memberIs(frame, "width", TOP_WIDTH) && memberIs(frame, "height", TOP_HEIGHT),
          "the frame of the facts is the frame of the GPUI window");
    check(memberIs(content, "width", TOP_WIDTH) && memberIs(content, "height", TOP_HEIGHT),
          "the content of the facts is the size of the GPUI window");
    JsonNode *order = json_object_get_member(facts, "order");
    // The window of the other application, which lies in front of the GPUI window, is a window of this process too, so the order
    // counts it in front without otherInFront.
    check(order != NULL && JSON_NODE_HOLDS_OBJECT(order) && memberIs(json_node_get_object(order), "index", 1),
          "the order of the facts places the GPUI window behind the window of the other application");
    check(!json_object_get_boolean_member(facts, "occluded"), "the GPUI window that a part of shows is not occluded");
    // The position of a web view is its place in the composition window, which lies at the top left of the GPUI window.
    JsonArray *webviews = json_object_get_array_member(facts, "webviews");
    JsonObject *view = NULL;
    for (guint at = 0; webviews != NULL && at < json_array_get_length(webviews); at++) {
        JsonObject *row = json_array_get_object_element(webviews, at);
        if (memberIs(row, "x", MAIN_X)) view = row;
    }
    check(webviews != NULL && json_array_get_length(webviews) == 2 && view != NULL && memberIs(view, "y", MAIN_Y) &&
              memberIs(view, "width", MAIN_WIDTH) && memberIs(view, "height", MAIN_HEIGHT),
          "the web views of the facts lie at their place in the composition window and the GPUI window");
    g_object_unref(parser);
    // GTK realizes a widget that is added to a realized container, so the check unrealizes the hidden main web view: a web view
    // that is not realized has no position in the window, and the read fails and names it.
    gtk_widget_hide(GTK_WIDGET(main.webview));
    gtk_widget_unrealize(GTK_WIDGET(main.webview));
    long orderWindow = 0;
    char *readError = NULL;
    void *read = sp_window_facts_begin(gpui.window, box, &orderWindow, &readError);
    char *expected =
        g_strdup_printf("the position of the WebKitWebView %p cannot be read: it is not realized", (void *)main.webview);
    check(read == NULL && g_strcmp0(readError, expected) == 0, "a read of the facts fails with the web view that is not realized");
    if (read != NULL || g_strcmp0(readError, expected) != 0) fprintf(stderr, "read error: %s\n", readError ? readError : "(none)");
    g_free(expected);
    free(readError);
    gtk_widget_show(GTK_WIDGET(main.webview));
    // A window of the other application over the whole GPUI window covers it.
    XMoveResizeWindow(client, foreign, 0, 0, SCREEN_WIDTH, SCREEN_HEIGHT);
    XSync(client, False);
    check(!main_sp_window_on_screen((uintptr_t)gpui.window), "a GPUI window that another window covers is not on screen");

    XDestroyWindow(client, foreign);
    XCloseDisplay(client);
    gpuiWindowClose(&gpui);
    mainWindowEnd();
    return failures ? 1 : 0;
}
