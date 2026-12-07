// A window moves its frame to a position of the screen, and raises or lowers itself among the windows of the screen without the
// input focus (window_facts.h, docs/spec/hosts.md#linux-state). The composition window of a GPUI window (support/gpui_window.h)
// moves, raises and lowers the GPUI window and keeps its place in it. Xvfb runs no window manager, so the stacking order of the
// children of the root window and their positions are the ones that the library requests.
#include "host_api_window.h"
#include "support/event_wait.h"
#include "support/gpui_window.h"
#include "support/main_window.h"

#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static Display *display(void) { return GDK_DISPLAY_XDISPLAY(gdk_display_get_default()); }
static Window xid(GtkWindow *window) { return GDK_WINDOW_XID(gtk_widget_get_window(GTK_WIDGET(window))); }

// The place of window among the children of parent, from the bottom, or -1.
static long childIndex(Window parent, Window window) {
    XSync(display(), False);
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
static long topIndex(void) {
    Window root, above, *children = NULL;
    unsigned int count = 0;
    XQueryTree(display(), DefaultRootWindow(display()), &root, &above, &children, &count);
    if (children) XFree(children);
    return (long)count - 1;
}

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

static Window focused(void) {
    Window focus = None;
    int revert = 0;
    XGetInputFocus(display(), &focus, &revert);
    return focus;
}

static bool mapped(void *window) { return gtk_widget_get_mapped(window); }

typedef struct {
    Window window;
    int x, y;
} positionWait;
static bool positionIs(void *context) {
    positionWait *wait = context;
    int x = 0, y = 0;
    positionOf(wait->window, &x, &y);
    return x == wait->x && y == wait->y;
}

static bool active(void *window) { return gtk_window_is_active(window); }
static bool noneActive(void *pair) {
    GtkWindow **windows = pair;
    return !gtk_window_is_active(windows[0]) && !gtk_window_is_active(windows[1]);
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    mainWindow first = mainWindowCreate(0, 0, 320, 240, "<body style=\"margin:0;background:#ff0000\"></body>");
    mainWindow second = mainWindowCreate(100, 100, 320, 240, "<body style=\"margin:0;background:#00ff00\"></body>");
    mainWindow hidden = mainWindowCreate(0, 0, 200, 200, "<body></body>");

    // The move of a window that is not realized takes effect when GTK realizes it.
    check(main_sp_window_move((uintptr_t)first.window, 50, 60), "the move of a window that is not realized succeeds");
    gtk_widget_show(GTK_WIDGET(first.window));
    gtk_widget_show(GTK_WIDGET(second.window));
    eventWait("the first window is mapped", mapped, first.window);
    eventWait("the second window is mapped", mapped, second.window);
    positionWait moved = {xid(first.window), 50, 60};
    eventWait("the first window lies at the position of its move", positionIs, &moved);
    check(true, "a window that is realized after its move lies at that position");
    check(main_sp_window_move((uintptr_t)first.window, 200.4, 150.6), "the move of a shown window succeeds");
    moved = (positionWait){xid(first.window), 200, 151};
    eventWait("the first window lies at the rounded position of its move", positionIs, &moved);
    check(true, "a shown window moves its top left to the rounded position");
    check(!main_sp_window_move((uintptr_t)first.window, NAN, 0), "a position that is not finite moves no window");
    check(!main_sp_window_move((uintptr_t)first.window, 0, 40000), "a position outside the coordinates of X moves no window");

    // Another application holds the input focus with a window above the windows of the application.
    Display *client = XOpenDisplay(NULL);
    Window other = XCreateSimpleWindow(client, DefaultRootWindow(client), 400, 300, 100, 100, 0, 0, 0);
    XMapWindow(client, other);
    XSync(client, False);
    XSetInputFocus(client, other, RevertToNone, CurrentTime);
    XSync(client, False);
    GtkWindow *own[2] = {first.window, second.window};
    eventWait("the application loses the input focus to the other client", noneActive, own);
    check(stackIndex(other) > stackIndex(xid(first.window)) && stackIndex(other) > stackIndex(xid(second.window)),
          "the window of the other application lies above the windows of the application");

    check(main_sp_window_raise((uintptr_t)first.window), "the raise of a shown window succeeds");
    check(stackIndex(xid(first.window)) == topIndex(), "the raised window lies above every window of the screen");
    check(focused() == other && !gtk_window_is_active(first.window),
          "the raise leaves the input focus with the other application");
    check(main_sp_window_lower((uintptr_t)first.window), "the lower of a shown window succeeds");
    check(stackIndex(xid(first.window)) == 0, "the lowered window lies below every window of the screen");
    check(focused() == other && !gtk_window_is_active(first.window),
          "the lower leaves the input focus with the other application");

    // An active application keeps its active window through the raise of another window.
    gtk_window_present(second.window);
    eventWait("the second window takes the input focus", active, second.window);
    check(main_sp_window_raise((uintptr_t)first.window), "the raise of a window of an active application succeeds");
    check(stackIndex(xid(first.window)) == topIndex() && focused() == xid(second.window),
          "the raise of a window of an active application leaves the input focus with its active window");

    check(!main_sp_window_raise((uintptr_t)hidden.window) && !main_sp_window_lower((uintptr_t)hidden.window),
          "a window that was never shown is neither raised nor lowered");
    gtk_widget_hide(GTK_WIDGET(second.window));
    check(!main_sp_window_raise((uintptr_t)second.window) && !main_sp_window_lower((uintptr_t)second.window),
          "a hidden window is neither raised nor lowered");
    check(!main_sp_window_raise(0) && !main_sp_window_lower(0) && !main_sp_window_move(0, 0, 0),
          "a missing window is neither raised, lowered nor moved");

    // A composition window acts on its GPUI window and keeps its place at the top left of it.
    gpuiWindow gpui = gpuiWindowOpen(10, 20, 640, 480);
    long compositionPlace = childIndex(gpui.top, xid(gpui.window));
    XRaiseWindow(client, other);
    XSync(client, False);
    check(main_sp_window_raise((uintptr_t)gpui.window), "the raise of a composition window succeeds");
    check(stackIndex(gpui.top) == topIndex(), "the raise of a composition window raises its GPUI window above every window");
    check(main_sp_window_lower((uintptr_t)gpui.window), "the lower of a composition window succeeds");
    check(stackIndex(gpui.top) == 0, "the lower of a composition window lowers its GPUI window below every window");
    check(compositionPlace >= 0 && childIndex(gpui.top, xid(gpui.window)) == compositionPlace,
          "the raise and the lower leave the composition window at its place among the children of the GPUI window");
    check(main_sp_window_move((uintptr_t)gpui.window, 300, 200), "the move of a composition window succeeds");
    int x = 0, y = 0;
    positionOf(gpui.top, &x, &y);
    check(x == 300 && y == 200, "the move of a composition window moves its GPUI window");
    positionOf(xid(gpui.window), &x, &y);
    check(x == 0 && y == 0, "the move of a composition window leaves it at the top left of its GPUI window");
    XUnmapWindow(gpui.client, gpui.top);
    XSync(gpui.client, False);
    check(!main_sp_window_raise((uintptr_t)gpui.window) && !main_sp_window_lower((uintptr_t)gpui.window),
          "a composition window in an unmapped GPUI window is neither raised nor lowered");

    XDestroyWindow(client, other);
    XCloseDisplay(client);
    gpuiWindowClose(&gpui);
    mainWindowEnd();
    return failures ? 1 : 0;
}
