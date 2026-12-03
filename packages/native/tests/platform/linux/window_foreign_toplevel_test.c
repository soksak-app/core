// The window operations of a GtkWindow whose GdkWindow is a foreign child window act on the top-level window that holds it
// (packages/native/src/platform/linux/window_reveal.h, docs/spec/hosts.md#linux-state). wry 0.58 makes each child web view of an X
// window this way (create_container_x11_window and create_gtk_window in src/webkitgtk/mod.rs): it creates a container X window as a
// child of the window of the application, wraps it with gdk_x11_window_foreign_new_for_display, sets that GdkWindow as the window
// of a new GtkWindow at its realize, adds a box with the web view, shows the GtkWindow and places it in its parent with
// gtk_window_move and gdk_window_resize. The check makes that structure in a top-level window that a client of its own creates,
// as GPUI creates its window through a connection of its own. Xvfb runs no window manager, so the top-level window is a child of
// the root window and the stacking order, the position and the input focus are the ones that the library requests.
#include "host_api_webview.h"
#include "host_api_window.h"
#include "support/event_wait.h"
#include "support/main_window.h"
#include "window_facts.h"
#include "window_reveal.h"

#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <gdk/gdkx.h>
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

// Sets the foreign GdkWindow of the container as the window of the GtkWindow at its realize, as wry does.
static void realizeForeign(GtkWidget *widget, gpointer data) { gtk_widget_set_window(widget, g_object_ref(data)); }

// Wraps the container X window, a child of top, in a GtkWindow the way wry does and gives the GtkWindow its content after the
// realize, as wry adds its box after it: the box and the web view of window, which mainWindowCreate made. A box that is added
// before the realize would be realized in the GdkWindow that GtkWindow made for itself, which no one maps.
static void makeContainer(GtkWindow *window, Window top, int x, int y, int width, int height) {
    Window container = XCreateSimpleWindow(display(), top, x, y, width, height, 0, 0, 0);
    XMapWindow(display(), container);
    GdkWindow *foreign = gdk_x11_window_foreign_new_for_display(gdk_display_get_default(), container);
    g_signal_connect_data(window, "realize", G_CALLBACK(realizeForeign), foreign, (GClosureNotify)g_object_unref, 0);
    GtkWidget *box = g_object_ref(gtk_bin_get_child(GTK_BIN(window)));
    gtk_container_remove(GTK_CONTAINER(window), box);
    gtk_widget_set_has_window(GTK_WIDGET(window), TRUE);
    gtk_widget_realize(GTK_WIDGET(window));
    gtk_container_add(GTK_CONTAINER(window), box);
    g_object_unref(box);
    gtk_widget_show_all(GTK_WIDGET(window));
    gtk_window_move(window, x, y);
    gdk_window_resize(gtk_widget_get_window(GTK_WIDGET(window)), width, height);
    GtkAllocation allocation = {0, 0, width, height};
    gtk_widget_size_allocate(GTK_WIDGET(window), &allocation);
    XSync(display(), False);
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
    makeContainer(main.window, top, MAIN_X, MAIN_Y, MAIN_WIDTH, MAIN_HEIGHT);
    mainWindow side = mainWindowCreate(SIDE_X, MAIN_Y, 200, 200, page("#0000ff"));
    makeContainer(side.window, top, SIDE_X, MAIN_Y, 200, 200);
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
    g_object_unref(parser);
    // A window of the other application over the whole top-level window covers it, also where no container lies.
    XMoveResizeWindow(client, foreign, 0, 0, SCREEN_WIDTH, SCREEN_HEIGHT);
    XSync(client, False);
    check(!main_sp_window_on_screen((uintptr_t)main.window), "a top-level window that another window covers is not on screen");

    XDestroyWindow(client, foreign);
    XCloseDisplay(client);
    // wry sets the foreign GdkWindow without naming the GtkWindow as its widget, which the unrealize of a destroyed GtkWindow
    // asserts, so the check names it before mainWindowEnd destroys the containers. GDK sends the foreign window of a destroyed
    // GtkWindow WM_DELETE_WINDOW, as a window manager would, and warns that it receives that event for a window that is no
    // top-level window of its own. The top-level window outlives the containers, because a GtkWindow whose foreign window the X
    // server destroyed ends the process with an X error at its destroy.
    gdk_window_set_user_data(gtk_widget_get_window(GTK_WIDGET(main.window)), main.window);
    gdk_window_set_user_data(gtk_widget_get_window(GTK_WIDGET(side.window)), side.window);
    mainWindowEnd();
    XDestroyWindow(framework, top);
    XCloseDisplay(framework);
    return failures ? 1 : 0;
}
