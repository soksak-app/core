// The web views of a framework on Linux (webview_geometry.h): a web view that Tauri puts in a GtkFixed with a GdkWindow of its own
// and a web view that wry puts in a container window take a frame in the coordinates of the page of the main web view, rise above
// the web views beside them, draw with round corners and render while a window covers their window, and a handle that is no web
// view, a frame that is no rectangle, a radius that is no finite number of at least 0 and a web view in another container are refused
// with their reason.
#include "host_api_webview.h"
#include "webview_geometry.h"
#include "support/event_wait.h"
#include "support/foreign_window.h"
#include "support/main_window.h"

#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "");
    if (!passed) failures++;
}

static const unsigned long blue = 0x0000ff;
static const unsigned long red = 0xff0000;
static const unsigned long green = 0x00ff00;

static const char bluePage[] = "<!doctype html><html><body style='margin:0;background:#0000ff'></body></html>";
static const char redPage[] = "<!doctype html><html><body style='margin:0;background:#ff0000'></body></html>";
static const char greenPage[] = "<!doctype html><html><body style='margin:0;background:#00ff00'></body></html>";

// Whether the call answered false with reason, which it frees.
static bool refusedWith(bool answered, char *error, const char *reason) {
    bool refused = !answered && error && strcmp(error, reason) == 0;
    if (!refused) fprintf(stderr, "the call answered %d with %s\n", answered, error ? error : "no reason");
    free(error);
    return refused;
}

// The number that the page of the web view writes to its title at each of its animation frames, or -1 before the first.
static long frameCount(WebKitWebView *view) {
    const char *title = webkit_web_view_get_title(view);
    return title && title[0] != '\0' ? strtol(title, NULL, 10) : -1;
}

typedef struct {
    WebKitWebView *view;
    long after;
} framesWait;

// Whether the page drew 3 animation frames after the count of the wait, a count that only a page that renders reaches.
static bool framesDrawn(void *context) {
    framesWait *wait = context;
    return frameCount(wait->view) >= wait->after + 3;
}

static bool mapped(void *widget) { return gtk_widget_get_mapped(widget); }

static bool loaded(void *view) { return !webkit_web_view_is_loading(view) && webkit_web_view_get_uri(view) != NULL; }

// A web view of the web context of main that shows html, as a framework creates a modal web view in the window of main.
static GtkWidget *frameworkView(WebKitWebView *main, const char *html) {
    GtkWidget *view = webkit_web_view_new_with_context(webkit_web_view_get_context(main));
    webkit_web_view_load_html(WEBKIT_WEB_VIEW(view), html, NULL);
    return view;
}

// The window of the Tauri host: a GtkFixed with a GdkWindow of its own fills the window and holds the main web view at (10, 20).
static GtkWidget *tauriWindow(mainWindow window) {
    GtkWidget *box = gtk_bin_get_child(GTK_BIN(window.window));
    GtkWidget *main = g_object_ref(GTK_WIDGET(window.webview));
    gtk_container_remove(GTK_CONTAINER(box), main);
    GtkWidget *fixed = gtk_fixed_new();
    gtk_widget_set_has_window(fixed, TRUE);
    gtk_box_pack_start(GTK_BOX(box), fixed, TRUE, TRUE, 0);
    gtk_widget_set_size_request(main, 300, 200);
    gtk_fixed_put(GTK_FIXED(fixed), main, 10, 20);
    g_object_unref(main);
    gtk_widget_show(fixed);
    return fixed;
}

// The index of the X window of the realized widget among the children of its parent X window, from the bottom.
static long stackIndex(GtkWidget *widget) {
    GdkWindow *window = gtk_widget_get_window(widget);
    Display *display = GDK_WINDOW_XDISPLAY(window);
    XSync(display, False);
    Window root, parent, *children = NULL, *above = NULL;
    unsigned int count = 0;
    XQueryTree(display, GDK_WINDOW_XID(window), &root, &parent, &above, &count);
    if (above) XFree(above);
    XQueryTree(display, parent, &root, &parent, &children, &count);
    long index = -1;
    for (unsigned int at = 0; at < count; at++)
        if (children[at] == GDK_WINDOW_XID(window)) index = at;
    if (children) XFree(children);
    return index;
}

// The place and the size of the X window of the realized widget in its parent.
static XWindowAttributes placeOf(GtkWidget *widget) {
    GdkWindow *window = gtk_widget_get_window(widget);
    XSync(GDK_WINDOW_XDISPLAY(window), False);
    XWindowAttributes attributes;
    if (!XGetWindowAttributes(GDK_WINDOW_XDISPLAY(window), GDK_WINDOW_XID(window), &attributes)) {
        fprintf(stderr, "FAIL: the X server gives no attributes of the container window\n");
        exit(1);
    }
    return attributes;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);

    mainWindow window = mainWindowCreate(0, 0, 340, 260, bluePage);
    GtkWidget *fixed = tauriWindow(window);
    char *failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    check(failure == NULL, "the main web view is registered", failure);
    free(failure);
    GtkWidget *view = frameworkView(window.webview, redPage);
    gtk_fixed_put(GTK_FIXED(fixed), view, 0, 0);
    gtk_widget_show(view);
    gtk_widget_show(GTK_WIDGET(window.window));
    mainWindowWaitLoaded(window);
    eventWait("the page of the framework web view loads", loaded, view);

    // The frame of a web view in the GtkFixed starts at the place of the page of the main web view.
    char *error = NULL;
    check(sp_webview_place(view, 30, 40.4, 100, 60.2, &error), "the web view in a GtkFixed is placed", error);
    free(error);
    int x = 0, y = 0, width = 0, height = 0;
    gtk_container_child_get(GTK_CONTAINER(fixed), view, "x", &x, "y", &y, NULL);
    gtk_widget_get_size_request(view, &width, &height);
    check(x == 40 && y == 60 && width == 100 && height == 61,
          "the web view takes the frame on the logical pixels in the coordinates of the main page", NULL);
    mainWindowWaitPixel(window.window, 45, 65, red, "the placed web view shows at its frame");
    mainWindowWaitPixel(window.window, 38, 58, blue, "the main page shows outside the frame of the web view");

    // A web view of the framework made later stands above the earlier one, until the raise of the earlier one.
    GtkWidget *later = frameworkView(window.webview, greenPage);
    gtk_fixed_put(GTK_FIXED(fixed), later, 0, 0);
    gtk_widget_show(later);
    eventWait("the page of the later framework web view loads", loaded, later);
    error = NULL;
    check(sp_webview_place(later, 60, 70, 100, 60, &error), "the later web view is placed", error);
    free(error);
    mainWindowWaitPixel(window.window, 75, 95, green, "the later web view stands above the earlier one");
    error = NULL;
    check(sp_webview_raise(view, &error), "the earlier web view is raised", error);
    free(error);
    mainWindowWaitPixel(window.window, 75, 95, red, "the raised web view stands above the later one");
    check(mainWindowPixel(window.window, 160, 120) == green, "the later web view shows outside the raised one", NULL);

    // A corner radius clips the drawing of the web view to its rounded rectangle; 0 draws square corners again.
    error = NULL;
    check(sp_webview_round_corners(view, 20, &error), "the corner radius of the web view is set", error);
    free(error);
    mainWindowWaitPixel(window.window, 41, 61, blue, "the round corner shows the main page");
    check(mainWindowPixel(window.window, 60, 80) == red, "the web view draws inside its round corners", NULL);
    error = NULL;
    check(sp_webview_round_corners(view, 0, &error), "the corner radius 0 is set", error);
    free(error);
    mainWindowWaitPixel(window.window, 41, 61, red, "the radius 0 draws square corners");

    // WebKitGTK renders a mapped web view of a window that another window covers, so the request to render while occluded holds
    // without a change, and the request to end it changes nothing either.
    error = NULL;
    check(sp_webview_render_occluded(view, true, &error), "the web view renders while its window is occluded", error);
    free(error);
    webkit_web_view_evaluate_javascript(WEBKIT_WEB_VIEW(view),
        "(function frame(count) { document.title = String(count); requestAnimationFrame(() => frame(count + 1)); })(0); 0", -1, NULL,
        NULL, NULL, NULL, NULL);
    framesWait started = {WEBKIT_WEB_VIEW(view), -1};
    eventWait("the page draws animation frames", framesDrawn, &started);
    GtkWidget *cover = gtk_window_new(GTK_WINDOW_TOPLEVEL);
    gtk_window_set_default_size(GTK_WINDOW(cover), 400, 320);
    gtk_window_move(GTK_WINDOW(cover), 0, 0);
    gtk_widget_show(cover);
    eventWait("the cover window is mapped", mapped, cover);
    XSync(GDK_WINDOW_XDISPLAY(gtk_widget_get_window(cover)), False);
    check(mainWindowPixel(window.window, 45, 65) != red, "the cover window covers the web view", NULL);
    framesWait covered = {WEBKIT_WEB_VIEW(view), frameCount(WEBKIT_WEB_VIEW(view))};
    eventWait("the covered page draws animation frames", framesDrawn, &covered);
    check(true, "the page of a covered web view draws its animation frames", NULL);
    gtk_widget_destroy(cover);
    error = NULL;
    check(sp_webview_render_occluded(view, false, &error), "the end of the rendering while occluded is taken", error);
    free(error);

    error = NULL;
    bool answered = sp_webview_place(view, 0, 0, NAN, 10, &error);
    check(refusedWith(answered, error, "the frame of the web view is no rectangle"), "a frame that is no rectangle is refused", NULL);
    error = NULL;
    GtkWidget *label = g_object_ref_sink(gtk_label_new("view"));
    answered = sp_webview_place(label, 0, 0, 10, 10, &error);
    check(refusedWith(answered, error, "the placement names no web view"), "a handle that is no web view is refused", NULL);
    error = NULL;
    answered = sp_webview_raise(label, &error);
    check(refusedWith(answered, error, "the raise names no web view"), "a raise of a handle that is no web view is refused", NULL);
    error = NULL;
    answered = sp_webview_round_corners(label, 4, &error);
    check(refusedWith(answered, error, "the corner radius names no web view"), "a radius of a handle that is no web view is refused",
          NULL);
    error = NULL;
    answered = sp_webview_round_corners(view, -1, &error);
    check(refusedWith(answered, error, "the corner radius is not a finite number of at least 0"), "a negative radius is refused",
          NULL);
    error = NULL;
    answered = sp_webview_render_occluded(label, true, &error);
    check(refusedWith(answered, error, "the rendering while occluded names no web view"),
          "a rendering while occluded of a handle that is no web view is refused", NULL);
    g_object_unref(label);

    // A web view in another container, here the box of a window, is refused.
    mainWindow boxed = mainWindowCreate(0, 0, 200, 150, bluePage);
    error = NULL;
    answered = sp_webview_place(boxed.webview, 0, 0, 10, 10, &error);
    check(refusedWith(answered, error, "the web view is neither in a GtkFixed nor in a container window"),
          "a web view in a box is refused", NULL);
    error = NULL;
    answered = sp_webview_raise(boxed.webview, &error);
    check(refusedWith(answered, error, "the web view is neither in a GtkFixed nor in a container window"),
          "a raise of a web view in a box is refused", NULL);

    // A web view in a container window that wry made in an X window places its container in that X window.
    Display *display = GDK_DISPLAY_XDISPLAY(gdk_display_get_default());
    Window top = XCreateSimpleWindow(display, DefaultRootWindow(display), 0, 0, 400, 300, 0, 0, 0);
    XMapWindow(display, top);
    mainWindow contained = mainWindowCreate(0, 0, 50, 50, redPage);
    foreignContainer(contained.window, top, 0, 0, 50, 50);
    error = NULL;
    check(sp_webview_place(contained.webview, 30, 40, 100, 60, &error), "the web view in a container window is placed", error);
    free(error);
    XWindowAttributes place = placeOf(GTK_WIDGET(contained.window));
    check(place.x == 30 && place.y == 40 && place.width == 100 && place.height == 60,
          "the container window takes the frame in its parent window", NULL);
    error = NULL;
    check(sp_webview_place(contained.webview, 5, 6, 0, 0, &error), "an empty frame is placed", error);
    free(error);
    place = placeOf(GTK_WIDGET(contained.window));
    check(place.x == 5 && place.y == 6 && place.width == 1 && place.height == 1, "an empty frame makes a container of 1 pixel",
          NULL);
    // The raise of a web view in a container window raises the container among the children of its parent X window.
    mainWindow beside = mainWindowCreate(0, 0, 50, 50, greenPage);
    foreignContainer(beside.window, top, 0, 0, 50, 50);
    check(stackIndex(GTK_WIDGET(beside.window)) > stackIndex(GTK_WIDGET(contained.window)),
          "a container made later stands above the earlier one", NULL);
    error = NULL;
    check(sp_webview_raise(contained.webview, &error), "the web view in a container window is raised", error);
    free(error);
    check(stackIndex(GTK_WIDGET(contained.window)) > stackIndex(GTK_WIDGET(beside.window)),
          "the raise puts the container above the other container", NULL);
    foreignContainerEnd(beside.window);
    foreignContainerEnd(contained.window);

    mainWindowEnd();
    XDestroyWindow(display, top);
    XSync(display, False);
    return failures ? 1 : 0;
}
