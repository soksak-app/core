// The window operations of a GtkWindow whose GdkWindow is a foreign child window act on the top-level window that holds it
// (packages/native/src/platform/linux/window_reveal.h, docs/spec/hosts.md#linux-state). wry 0.58 makes each child web view of an X
// window this way (create_container_x11_window and create_gtk_window in src/webkitgtk/mod.rs): it creates a container X window as a
// child of the window of the application, wraps it with gdk_x11_window_foreign_new_for_display, sets that GdkWindow as the window
// of a new GtkWindow at its realize, adds a box with the web view, shows the GtkWindow and places it in its parent with
// gtk_window_move and gdk_window_resize. The check makes that structure in a top-level window that a client of its own creates,
// as GPUI creates its window through a connection of its own. Xvfb runs no window manager, so the top-level window is a child of
// the root window and the stacking order, the position and the input focus are the ones that the library requests.
#include "capture.h"
#include "host_api_capture.h"
#include "host_api_system.h"
#include "host_api_webview.h"
#include "host_api_window.h"
#include "observe.h"
#include "support/event_wait.h"
#include "support/foreign_window.h"
#include "support/main_window.h"
#include "surface_layout_linux.h"
#include "window_facts.h"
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
    // The height of a bar above the main web view in its container, as the gpuikit host puts its menu bar there.
    BAR_HEIGHT = 24,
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

typedef struct {
    bool answered;
    bool revealed;
} revealWait;
static void answered(void *context, bool revealed) {
    revealWait *wait = context;
    wait->answered = true;
    wait->revealed = revealed;
}
static bool waitAnswered(void *context) { return ((revealWait *)context)->answered; }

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
    bool done;
    char *error;
    bool written;
} stillCall;
static gpointer takeStill(gpointer data) {
    stillCall *call = data;
    call->written = sp_capture_still(call->number, call->path, &call->error);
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

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);

    // The top-level window of the framework, which a client of its own creates and maps, as GPUI does.
    Display *framework = openClient("the client of the framework");
    Window top = XCreateSimpleWindow(framework, DefaultRootWindow(framework), 10, 20, TOP_WIDTH, TOP_HEIGHT, 0, 0, 0);
    XMapWindow(framework, top);
    XSync(framework, False);

    // The container of the main web view and a second container in the same top-level window above it, as wry makes one for each
    // child web view.
    mainWindow main = mainWindowCreate(MAIN_X, MAIN_Y, MAIN_WIDTH, MAIN_HEIGHT, page("#00ff00"));
    GtkWidget *bar = gtk_drawing_area_new();
    gtk_widget_set_size_request(bar, -1, BAR_HEIGHT);
    GtkWidget *box = gtk_bin_get_child(GTK_BIN(main.window));
    gtk_box_pack_start(GTK_BOX(box), bar, FALSE, FALSE, 0);
    gtk_box_reorder_child(GTK_BOX(box), bar, 0);
    foreignContainer(main.window, top, MAIN_X, MAIN_Y, MAIN_WIDTH, MAIN_HEIGHT);
    mainWindow side = mainWindowCreate(SIDE_X, MAIN_Y, 200, 200, page("#0000ff"));
    foreignContainer(side.window, top, SIDE_X, MAIN_Y, 200, 200);
    check(gdk_window_get_window_type(gtk_widget_get_window(GTK_WIDGET(main.window))) == GDK_WINDOW_FOREIGN,
          "the GdkWindow of the container is a foreign window");
    long mainPlace = childIndex(top, xid(main.window));
    check(mainPlace >= 0 && childIndex(top, xid(side.window)) == mainPlace + 1,
          "the second container lies directly above the container of the main web view in the top-level window");
    char *failure = nativeWindowSetMainWebview((uintptr_t)main.window);
    if (failure) {
        fprintf(stderr, "FAIL: the main web view is not registered: %s\n", failure);
        return 1;
    }

    // The reveal makes the top-level window transparent until the page is drawn.
    char *error = NULL;
    check(main_sp_window_reveal_after_load((uintptr_t)main.window, &error) && error == NULL,
          "the reveal of a window in a foreign top-level window starts");
    free(error);
    error = NULL;
    revealWait reveal = {false, false};
    sp_window_after_reveal(main.window, answered, &reveal);
    check(requestedOpacity(top) == 0, "the top-level window asks for opacity 0 while the reveal is pending");
    check(requestedOpacity(xid(main.window)) == -1, "the container asks for no opacity");

    // A new window of an application without another top-level window goes to the center of the primary monitor; the containers
    // of the same top-level window are no other window.
    check(main_sp_window_place_new((uintptr_t)main.window, &error) && error == NULL,
          "the placement of a window in a foreign top-level window succeeds");
    free(error);
    error = NULL;
    int x = 0, y = 0;
    positionOf(top, &x, &y);
    printf("top-level window at %d,%d\n", x, y);
    check(x == (SCREEN_WIDTH - TOP_WIDTH) / 2 && y == (SCREEN_HEIGHT - TOP_HEIGHT) / 2,
          "the placement centers the top-level window on the primary monitor");
    positionOf(xid(main.window), &x, &y);
    printf("container at %d,%d\n", x, y);
    check(x == MAIN_X && y == MAIN_Y, "the placement leaves the container at its position in the top-level window");

    // An active application: a GTK window of the application has the input focus and lies above the top-level window.
    mainWindow other = mainWindowCreate(0, 0, 320, 240, page("#ff0000"));
    gtk_widget_show(GTK_WIDGET(other.window));
    gtk_window_present(other.window);
    eventWait("the other window takes the input focus", active, other.window);
    check(stackIndex(xid(other.window)) > stackIndex(top), "the other window of the application lies above the top-level window");
    main_sp_window_show((uintptr_t)main.window);
    XSync(display(), False);
    Window focus;
    int revert;
    XGetInputFocus(display(), &focus, &revert);
    check(stackIndex(top) > stackIndex(xid(other.window)),
          "an active application shows the top-level window in front of its other windows");
    check(focus == top, "an active application gives the input focus to the top-level window");
    check(childIndex(top, xid(side.window)) == childIndex(top, xid(main.window)) + 1,
          "the show of an active application leaves the order of the containers in the top-level window");
    positionOf(xid(main.window), &x, &y);
    check(x == MAIN_X && y == MAIN_Y, "the show leaves the container at its position in the top-level window");

    // The top-level window, which no GtkWindow of the application is, holds the input focus, so GTK reports no active window.
    eventWait("the GTK windows lose the input focus to the top-level window", noneActive, NULL);
    // The window state is the state of the top-level window: it is the key window of an active application while it holds the
    // input focus.
    check(factOf(main.window, box, "key"), "a window whose top-level window holds the input focus is the key window");
    check(factOf(main.window, box, "active"), "the application whose top-level window holds the input focus is active");
    check(!factOf(main.window, box, "zoomed"), "a window whose top-level window has no maximized state is not zoomed");
    const char *const maximized[] = {"_NET_WM_STATE_MAXIMIZED_VERT", "_NET_WM_STATE_MAXIMIZED_HORZ"};
    setWindowStates(framework, top, maximized, 2);
    check(factOf(main.window, box, "zoomed"), "a window whose top-level window has the maximized state is zoomed");
    setWindowStates(framework, top, maximized, 1);
    check(!factOf(main.window, box, "zoomed"), "a window whose top-level window is maximized only vertically is not zoomed");
    setWindowStates(framework, top, NULL, 0);
    // The application is really active while the X server focuses its top-level window, so the show of another window of it gives
    // that window the input focus.
    check(main_sp_application_active(), "the application whose top-level window holds the input focus is really active");
    gtk_widget_hide(GTK_WIDGET(other.window));
    main_sp_window_show((uintptr_t)other.window);
    XSync(display(), False);
    XGetInputFocus(display(), &focus, &revert);
    check(focus == xid(other.window),
          "the show of a window of an application whose top-level window holds the input focus gives it the input focus");

    // Another application takes the input focus, and the other window of the application lies in front of the top-level window.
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
          "the other window of the application lies above the top-level window and below the other application");
    main_sp_window_show((uintptr_t)main.window);
    XSync(display(), False);
    XGetInputFocus(display(), &focus, &revert);
    long topPlace = stackIndex(top);
    check(topPlace == stackIndex(xid(other.window)) + 1 && topPlace < stackIndex(foreign),
          "an application that is not active orders the top-level window directly above its own frontmost window, below the "
          "other application");
    check(focus == foreign, "an application that is not active leaves the input focus with the other application");
    check(childIndex(top, xid(side.window)) == childIndex(top, xid(main.window)) + 1,
          "the show of an application that is not active leaves the order of the containers in the top-level window");

    // The reveal ends after the load and a paint of the container and makes the top-level window opaque.
    eventWait("the reveal of the window in a foreign top-level window answers its wait", waitAnswered, &reveal);
    check(reveal.revealed, "the window in a foreign top-level window is revealed");
    check(requestedOpacity(top) == -1, "the revealed top-level window asks for no opacity, which is opaque");
    check(requestedOpacity(xid(main.window)) == -1, "the revealed container asks for no opacity");
    mainWindowWaitPixel(main.window, 100, 100, 0x00ff00, "the container of the revealed window shows its page");

    // GDK gives the foreign GdkWindow of the container no frame clock, so the presentation waits of the layout transactions and the
    // still of the window wait for the paints of the frame clock that paints the main web view.
    layoutAnswer presented = {0};
    sp_surface_layout_after_presentation(main.webview, layoutDone, &presented);
    eventWait("the presentation wait of the main web view in a foreign top-level window", layoutAnswered, &presented);
    check(presented.failure == NULL, "the presentation wait of the main web view in a foreign top-level window ends at its paint");
    if (presented.failure) fprintf(stderr, "presentation failure: %s\n", presented.failure);
    g_free(presented.failure);
    unsigned long long settledFrames = sp_observe_count("surface_layout.settled_frame");
    layoutAnswer settled = {0};
    sp_surface_layout_after_settled(main.window, sp_surface_layout_main_presentation(main.webview), layoutTimed, &settled);
    eventWait("the settled wait of a window in a foreign top-level window", layoutAnswered, &settled);
    check(settled.failure == NULL && sp_observe_count("surface_layout.settled_frame") == settledFrames + 1,
          "the settled wait of a window in a foreign top-level window ends at the paint of the next frame");
    g_free(settled.failure);
    // Xvfb reports no refresh rate of its monitor, so the refresh wait ends at the frame with the failure that names the monitor
    // that holds the top-level window.
    unsigned long long refreshFrames = sp_observe_count("surface_layout.refresh_frame");
    layoutAnswer refreshed = {0};
    sp_surface_layout_after_refresh(main.window, layoutTimed, &refreshed);
    eventWait("the refresh wait of a window in a foreign top-level window", layoutAnswered, &refreshed);
    check(refreshed.failure != NULL && strstr(refreshed.failure, "no refresh rate of monitor 0") != NULL &&
              sp_observe_count("surface_layout.refresh_frame") == refreshFrames + 1,
          "the refresh wait of a window in a foreign top-level window ends at a frame and reads the monitor of the window");
    if (refreshed.failure) printf("refresh failure: %s\n", refreshed.failure);
    g_free(refreshed.failure);
    surfaceLayoutTraceStart();
    layoutAnswer begun = {0};
    sp_surface_layout_begin(main.window, 70, layoutReady, &begun);
    eventWait("the traced transaction of a window in a foreign top-level window starts", layoutAnswered, &begun);
    size_t tracePaints = sp_surface_layout_trace_paints();
    unsigned long long tracePainted = sp_observe_count("surface_layout.trace_paint");
    check(begun.failure == NULL && surfaceLayoutCommit(main.window, 70), "the traced transaction of a window in a foreign top-level window commits");
    bool traceWaits = sp_surface_layout_trace_paints() == tracePaints + 1;
    check(traceWaits, "the traced commit of a window in a foreign top-level window waits for the paint that shows it");
    if (traceWaits) {
        countWait painted = {"surface_layout.trace_paint", tracePainted + 1};
        eventWait("the paint that shows the traced commit of a window in a foreign top-level window", counted, &painted);
    }
    double records[SURFACE_LAYOUT_TRACE_STAGES];
    check(surfaceLayoutTraceStop(records, 1) == 1 && records[0] == 70 && records[8] > 0 && records[9] > 0,
          "the trace of a window in a foreign top-level window records the paint that shows its commit");
    char *folder = g_dir_make_tmp("window-foreign-toplevel-XXXXXX", NULL);
    char *path = g_build_filename(folder, "still.png", NULL);
    long numbers[2] = {0};
    check(windowNumbers((uintptr_t)main.window, numbers, 2) == 1 && numbers[0] == (long)top,
          "the window number of a window in a foreign top-level window is the top-level window");
    stillCall still = {numbers[0], path, false, NULL, false};
    GThread *stillThread = g_thread_new("still", takeStill, &still);
    eventWait("the still of a window in a foreign top-level window", stillDone, &still);
    g_thread_join(stillThread);
    check(still.written, "the still of a window in a foreign top-level window is written");
    if (!still.written) fprintf(stderr, "still error: %s\n", still.error ? still.error : "(none)");
    free(still.error);
    int width = 0, height = 0;
    check(imagePixel(path, MAIN_X + 100, MAIN_Y + 100, &width, &height) == 0x00ff00,
          "the still of a window in a foreign top-level window shows its page");
    check(width == TOP_WIDTH && height == TOP_HEIGHT, "the still of a window in a foreign top-level window is the top-level window");
    check(imagePixel(path, SIDE_X + 100, MAIN_Y + 100, &width, &height) == 0x0000ff,
          "the still of a window in a foreign top-level window shows the other container of the top-level window");
    g_remove(path);
    g_rmdir(folder);
    g_free(path);
    g_free(folder);

    // The facts of the window are those of the top-level window.
    char *text = sp_window_facts(main.window, gtk_bin_get_child(GTK_BIN(main.window)));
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
          "the frame of the facts is the frame of the top-level window");
    check(memberIs(content, "width", TOP_WIDTH) && memberIs(content, "height", TOP_HEIGHT),
          "the content of the facts is the size of the top-level window");
    JsonNode *order = json_object_get_member(facts, "order");
    // The window of the other application, which lies in front of the top-level window, is a window of this process too, so the
    // order counts it in front without otherInFront.
    check(order != NULL && JSON_NODE_HOLDS_OBJECT(order) && memberIs(json_node_get_object(order), "index", 1),
          "the order of the facts places the top-level window behind the window of the other application");
    check(!json_object_get_boolean_member(facts, "occluded"), "the top-level window that a part of shows is not occluded");
    // GDK makes the GdkWindow of the web view a child of the root window, because its parent is a foreign window, so the position of
    // the web view comes from its windows up to the container and the place of the container in the top-level window.
    JsonArray *webviews = json_object_get_array_member(facts, "webviews");
    JsonObject *view = webviews != NULL && json_array_get_length(webviews) == 1 ? json_array_get_object_element(webviews, 0) : NULL;
    check(view != NULL && memberIs(view, "x", MAIN_X) && memberIs(view, "y", MAIN_Y + BAR_HEIGHT) &&
              memberIs(view, "width", MAIN_WIDTH) && memberIs(view, "height", MAIN_HEIGHT - BAR_HEIGHT),
          "the web view of the facts lies below the bar of its container at its place in the top-level window");
    g_object_unref(parser);
    // GTK realizes a widget that is added to a realized container, so the check unrealizes the hidden main web view: a web view
    // that is not realized has no position in the window, and the read fails and names it.
    gtk_widget_hide(GTK_WIDGET(main.webview));
    gtk_widget_unrealize(GTK_WIDGET(main.webview));
    long orderWindow = 0;
    char *readError = NULL;
    void *read = sp_window_facts_begin(main.window, box, &orderWindow, &readError);
    char *expected =
        g_strdup_printf("the position of the WebKitWebView %p cannot be read: it is not realized", (void *)main.webview);
    check(read == NULL && g_strcmp0(readError, expected) == 0, "a read of the facts fails with the web view that is not realized");
    if (read != NULL || g_strcmp0(readError, expected) != 0) fprintf(stderr, "read error: %s\n", readError ? readError : "(none)");
    g_free(expected);
    free(readError);
    gtk_widget_show(GTK_WIDGET(main.webview));
    // A window of the other application over the whole top-level window covers it, also where no container lies.
    XMoveResizeWindow(client, foreign, 0, 0, SCREEN_WIDTH, SCREEN_HEIGHT);
    XSync(client, False);
    check(!main_sp_window_on_screen((uintptr_t)main.window), "a top-level window that another window covers is not on screen");

    XDestroyWindow(client, foreign);
    XCloseDisplay(client);
    foreignContainerEnd(main.window);
    foreignContainerEnd(side.window);
    mainWindowEnd();
    XDestroyWindow(framework, top);
    XCloseDisplay(framework);
    return failures ? 1 : 0;
}
