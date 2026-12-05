// The presses of the workbench of a composition window (workbench_presses_linux.h, docs/spec/hosts.md#gpuikit-decisions): the
// check makes the structure of K2 under Xvfb. A client of its own stands for GPUI: it creates the GPUI window and selects its
// presses and releases on its own connection. The composition window is a GtkWindow of the check whose X window it reparents into
// the GPUI window, with the native view of the window as its content and one surface host, and whose input region holds the right
// half of the window, where the surface hosts would take the pointer. XTEST stands for the person. A press in the left half goes
// to GPUI, which still receives the press and its release, and the library ends the open layout transaction, counts the press,
// and opens the wait of the keys for the decision of the workbench at the release of the left button; a later press ends that
// wait. A press in the right half and a press over a window that covers the GPUI window, which do not go to GPUI, a step of the
// wheel, which goes to GPUI, and a press outside the GPUI window count no press of the workbench. The client also owns the focus
// proxy of V2, a 1 x 1 InputOnly child of the GPUI window that selects its keys: a key down while the focus lies on the proxy goes
// to GPUI, and the library ends the open layout transaction and counts the key down; a key up and a key down while the focus
// lies elsewhere count no key down of the workbench.
#include "host_api_webview.h"
#include "observe.h"
#include "surface_layout_linux.h"
#include "support/event_wait.h"
#include "support/main_window.h"
#include "webview_geometry.h"
#include "window_keyboard.h"
#include "workbench_presses_linux.h"

#include <X11/Xlib.h>
#include <X11/extensions/XTest.h>
#include <X11/keysym.h>
#include <gdk/gdkx.h>
#include <gtk/gtk.h>
#include <stdio.h>
#include <stdlib.h>

enum { WIDTH = 400, HEIGHT = 300 };

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// The client that stands for GPUI: its connection, its window, its focus proxy and the presses, releases and key downs that it
// received.
static Display *gpui;
static Window gpuiWindow, gpuiProxy;
static int gpuiPresses, gpuiReleases, gpuiKeys;

static void readGpui(void) {
    XSync(gpui, False);
    while (XPending(gpui)) {
        XEvent event;
        XNextEvent(gpui, &event);
        if (event.type == ButtonPress) gpuiPresses++;
        if (event.type == ButtonRelease) gpuiReleases++;
        if (event.type == KeyPress) gpuiKeys++;
    }
}

typedef struct {
    const char *counter;
    unsigned long long count;
    int presses, releases;
} pressWait;
// The X server sends the raw event to the connection of GDK and the button event to GPUI in one turn of its own, so the wait for
// the raw event, which wakes the main context, reads GPUI after a round trip of its connection.
static bool pressCounted(void *context) {
    pressWait *wait = context;
    readGpui();
    return sp_observe_count(wait->counter) >= wait->count && gpuiPresses >= wait->presses && gpuiReleases >= wait->releases;
}

typedef struct {
    unsigned long long count;
    int keys;
} keyWait;
static bool keyCounted(void *context) {
    keyWait *wait = context;
    readGpui();
    return sp_observe_count("workbench_presses.key") >= wait->count && gpuiKeys >= wait->keys;
}
static bool gpuiKeyed(void *context) {
    readGpui();
    return gpuiKeys >= *(int *)context;
}

// Moves the pointer of the person to x, y of the root window, and presses or releases button there through XTEST.
static void person(Display *display, int x, int y, unsigned button, bool down) {
    XTestFakeMotionEvent(display, -1, x, y, CurrentTime);
    XTestFakeButtonEvent(display, button, down, CurrentTime);
    XSync(display, False);
}

// Waits until the X server has handled every request of the check and GDK has read every event that they caused.
static bool settled(void *context) {
    (void)context;
    return !g_main_context_pending(NULL);
}
static void settle(Display *display) {
    XSync(display, False);
    readGpui();
    eventWait("the events of the requests of the check", settled, NULL);
}

static bool mapped(void *window) { return gtk_widget_get_mapped(window); }

static bool readyCalled;
static void layoutReady(bool allowed, void *context) {
    (void)allowed;
    (void)context;
    readyCalled = true;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    Display *display = gdk_x11_display_get_xdisplay(gdk_display_get_default());
    gpui = XOpenDisplay(NULL);
    if (gpui == NULL) {
        fprintf(stderr, "FAIL: the check opens no connection for the GPUI window\n");
        return 1;
    }
    gpuiWindow = XCreateSimpleWindow(gpui, DefaultRootWindow(gpui), 0, 0, WIDTH, HEIGHT, 0, 0, 0);
    XSelectInput(gpui, gpuiWindow, ButtonPressMask | ButtonReleaseMask);
    XMapWindow(gpui, gpuiWindow);
    XSetWindowAttributes proxyAttributes = {0};
    gpuiProxy = XCreateWindow(gpui, gpuiWindow, -1, -1, 1, 1, 0, 0, InputOnly, CopyFromParent, 0, &proxyAttributes);
    XSelectInput(gpui, gpuiProxy, KeyPressMask | KeyReleaseMask);
    XMapWindow(gpui, gpuiProxy);
    XSync(gpui, False);

    // The composition window: a GtkWindow whose X window lies in the GPUI window at its origin with its size, as the library places
    // it, holding the native view and one surface host. Its input region holds the right half.
    GtkWindow *composition = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    gtk_window_set_default_size(composition, WIDTH, HEIGHT);
    gtk_container_add(GTK_CONTAINER(composition), sp_window_native_view(composition));
    gtk_widget_realize(GTK_WIDGET(composition));
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(composition));
    XReparentWindow(display, gdk_x11_window_get_xid(surface), gpuiWindow, 0, 0);
    XSync(display, False);
    gtk_widget_show_all(GTK_WIDGET(composition));
    eventWait("the composition window is mapped", mapped, composition);
    check(main_sp_surface_create((uintptr_t)composition) != NULL, "the composition window holds a surface host");
    cairo_rectangle_int_t right = {WIDTH / 2, 0, WIDTH / 2, HEIGHT};
    cairo_region_t *input = cairo_region_create_rectangle(&right);
    gdk_window_input_shape_combine_region(surface, input, 0, 0);
    cairo_region_destroy(input);
    settle(display);

    char *failure = NULL;
    check(sp_workbench_presses_watch(composition, gpuiProxy, &failure), "the watch of the presses of the workbench starts");
    if (failure) fprintf(stderr, "watch failure: %s\n", failure);
    g_free(failure);
    const char *counter = "workbench_presses.press";

    // A press of the left button on the workbench, the left half, ends the open transaction and goes to GPUI.
    sp_surface_layout_begin(composition, 7, layoutReady, NULL);
    check(readyCalled, "the layout transaction of the composition window opens");
    unsigned long long inputEnds = sp_observe_count("surface_layout.input_end");
    pressWait pressed = {counter, sp_observe_count(counter) + 1, gpuiPresses + 1, gpuiReleases};
    person(display, 50, 50, 1, true);
    eventWait("the press of the workbench", pressCounted, &pressed);
    check(sp_observe_count("surface_layout.input_end") == inputEnds + 1,
          "a press of the workbench ends the open layout transaction of the composition window");
    check(gpuiPresses == pressed.presses, "GPUI receives the press of the workbench");
    bool decision = false, modal = false;
    check(!sp_window_keys_wait_state(composition, &decision, &modal), "the keys wait for no decision while the press is open");
    pressWait released = {counter, pressed.count, gpuiPresses, gpuiReleases + 1};
    person(display, 50, 50, 1, false);
    eventWait("the release of the press of the workbench", pressCounted, &released);
    settle(display);
    check(gpuiReleases == released.releases, "GPUI receives the release of the press of the workbench");
    check(sp_window_keys_wait_state(composition, &decision, &modal) && decision,
          "the release of a left press of the workbench opens the wait of the keys for the decision of the workbench");

    // A press of another button on the workbench ends the wait for the decision.
    pressWait other = {counter, sp_observe_count(counter) + 1, gpuiPresses + 1, gpuiReleases};
    person(display, 60, 60, 3, true);
    eventWait("the press of the right button on the workbench", pressCounted, &other);
    check(!sp_window_keys_wait_state(composition, &decision, &modal), "a press of the workbench ends the wait for the decision");
    person(display, 60, 60, 3, false);
    settle(display);

    // A press in the input region of the composition window goes to the composition window and is no press of the workbench.
    unsigned long long before = sp_observe_count(counter);
    int gpuiBefore = gpuiPresses;
    person(display, 300, 50, 1, true);
    person(display, 300, 50, 1, false);
    settle(display);
    check(gpuiPresses == gpuiBefore, "a press in the input region of the composition window does not go to GPUI");
    check(sp_observe_count(counter) == before, "a press in the input region of the composition window is no press of the workbench");

    // A step of the wheel ends nothing.
    gpuiBefore = gpuiPresses;
    person(display, 50, 50, 4, true);
    person(display, 50, 50, 4, false);
    settle(display);
    check(gpuiPresses == gpuiBefore + 1, "GPUI receives the step of the wheel over the workbench");
    check(sp_observe_count(counter) == before, "a step of the wheel over the workbench is no press of the workbench");

    // A press over a window of another client that covers the GPUI window is no press of the workbench.
    Window cover = XCreateSimpleWindow(gpui, DefaultRootWindow(gpui), 0, 0, 100, 100, 0, 0, 0);
    XMapRaised(gpui, cover);
    XSync(gpui, False);
    gpuiBefore = gpuiPresses;
    person(display, 50, 50, 1, true);
    person(display, 50, 50, 1, false);
    settle(display);
    check(gpuiPresses == gpuiBefore, "a press over a window that covers the GPUI window does not go to GPUI");
    check(sp_observe_count(counter) == before, "a press over a window that covers the GPUI window is no press of the workbench");
    XDestroyWindow(gpui, cover);

    // A press outside the GPUI window is no press of the workbench.
    person(display, WIDTH + 100, HEIGHT + 100, 1, true);
    person(display, WIDTH + 100, HEIGHT + 100, 1, false);
    settle(display);
    check(sp_observe_count(counter) == before, "a press outside the GPUI window is no press of the workbench");

    // A key down while the focus lies on the focus proxy goes to GPUI, ends the open transaction and counts a key down of the
    // workbench; its key up counts nothing.
    const char *keys = "workbench_presses.key";
    KeyCode code = XKeysymToKeycode(display, XK_a);
    XSetInputFocus(gpui, gpuiProxy, RevertToParent, CurrentTime);
    settle(display);
    readyCalled = false;
    sp_surface_layout_begin(composition, 8, layoutReady, NULL);
    check(readyCalled, "a second layout transaction of the composition window opens");
    inputEnds = sp_observe_count("surface_layout.input_end");
    keyWait keyed = {sp_observe_count(keys) + 1, gpuiKeys + 1};
    XTestFakeKeyEvent(display, code, True, CurrentTime);
    XSync(display, False);
    eventWait("the key down of the workbench", keyCounted, &keyed);
    check(gpuiKeys == keyed.keys, "GPUI receives the key down while the focus lies on its focus proxy");
    check(sp_observe_count(keys) == keyed.count,
          "a key down while the focus lies on the focus proxy is a key down of the workbench");
    check(sp_observe_count("surface_layout.input_end") == inputEnds + 1,
          "a key down of the workbench ends the open layout transaction of the composition window");
    XTestFakeKeyEvent(display, code, False, CurrentTime);
    settle(display);
    check(sp_observe_count(keys) == keyed.count, "a key up of the workbench counts no key down of the workbench");

    // A key down while the focus lies on another window of GPUI is no key down of the workbench.
    XSetInputFocus(gpui, gpuiWindow, RevertToParent, CurrentTime);
    XSelectInput(gpui, gpuiWindow, ButtonPressMask | ButtonReleaseMask | KeyPressMask);
    settle(display);
    int gpuiKeysBefore = gpuiKeys + 1;
    XTestFakeKeyEvent(display, code, True, CurrentTime);
    XTestFakeKeyEvent(display, code, False, CurrentTime);
    XSync(display, False);
    eventWait("the key down of the GPUI window", gpuiKeyed, &gpuiKeysBefore);
    settle(display);
    check(sp_observe_count(keys) == keyed.count,
          "a key down while the focus lies outside the focus proxy is no key down of the workbench");

    gtk_widget_destroy(GTK_WIDGET(composition));
    settle(display);
    XDestroyWindow(gpui, gpuiWindow);
    XCloseDisplay(gpui);
    return failures ? 1 : 0;
}
