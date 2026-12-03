// A new window goes, before it shows, to the center of the work area of the monitor of the frontmost window of the application,
// and to the center of the primary monitor when the application maps no other window
// (packages/native/src/platform/linux/window_reveal.h). Xvfb has one output, so the check divides the screen into two RandR monitors
// before GTK opens the display, the left one on the output and the right one primary, and restores the monitors of the output at
// its end. Xvfb runs no window manager, so the work area of a monitor is the monitor and a window is where the library moves it.
#include "host_api_window.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <X11/Xlib.h>
#include <X11/extensions/Xrandr.h>
#include <gdk/gdkx.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { SCREEN_WIDTH = 1280, SCREEN_HEIGHT = 800, WIDTH = 320, HEIGHT = 240 };

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static Atom monitorName(Display *display, const char *name) { return XInternAtom(display, name, False); }

// Sets the monitor name of width × height at (x, y) on output (None for a monitor without an output).
static void setMonitor(Display *display, const char *name, RROutput output, int x, int y, bool primary) {
    XRRMonitorInfo *monitor = XRRAllocateMonitor(display, output != None ? 1 : 0);
    monitor->name = monitorName(display, name);
    monitor->primary = primary;
    monitor->automatic = False;
    monitor->x = x;
    monitor->y = y;
    monitor->width = SCREEN_WIDTH / 2;
    monitor->height = SCREEN_HEIGHT;
    // The physical size only has to be positive; the check reads no resolution.
    monitor->mwidth = 169;
    monitor->mheight = 211;
    if (output != None) monitor->outputs[0] = output;
    XRRSetMonitor(display, DefaultRootWindow(display), monitor);
    XRRFreeMonitors(monitor);
}

// The connection that sets the two monitors. The X server deletes the monitors of a connection when the connection closes, so it
// stays open until the end of the check.
static Display *monitors;

// Divides the screen into the monitors left (on the output of Xvfb) and right (primary), so a window on either has a monitor of
// its own.
static void divideScreen(void) {
    Display *display = XOpenDisplay(NULL);
    monitors = display;
    if (!display) {
        fprintf(stderr, "FAIL: the check opens no connection to the X server\n");
        exit(1);
    }
    XRRScreenResources *resources = XRRGetScreenResources(display, DefaultRootWindow(display));
    if (!resources || resources->noutput < 1) {
        fprintf(stderr, "FAIL: the X server has no RandR output\n");
        exit(1);
    }
    setMonitor(display, "SOKSAK-LEFT", resources->outputs[0], 0, 0, false);
    setMonitor(display, "SOKSAK-RIGHT", None, SCREEN_WIDTH / 2, 0, true);
    XRRFreeScreenResources(resources);
    XSync(display, False);
}

// Deletes the two monitors, so the X server lists the monitor of its output again, and closes the connection.
static void restoreScreen(void) {
    XRRDeleteMonitor(monitors, DefaultRootWindow(monitors), monitorName(monitors, "SOKSAK-LEFT"));
    XRRDeleteMonitor(monitors, DefaultRootWindow(monitors), monitorName(monitors, "SOKSAK-RIGHT"));
    XSync(monitors, False);
    XCloseDisplay(monitors);
}

static bool mapped(void *window) { return gtk_widget_get_mapped(window); }

// Shows window and reads the position of its X window on the screen.
static void shownAt(GtkWindow *window, int *x, int *y) {
    gtk_widget_show(GTK_WIDGET(window));
    eventWait("the window is mapped", mapped, window);
    gdk_window_get_origin(gtk_widget_get_window(GTK_WIDGET(window)), x, y);
}

typedef struct {
    GtkWindow *window;
    int x, y;
} moveWait;

static bool movedThere(void *context) {
    moveWait *wait = context;
    int x = 0, y = 0;
    gdk_window_get_origin(gtk_widget_get_window(GTK_WIDGET(wait->window)), &x, &y);
    return x == wait->x && y == wait->y;
}

// Moves a mapped window and waits until GDK reports the new position, which the monitor of the window is read from.
static void moveTo(GtkWindow *window, int x, int y) {
    gtk_window_move(window, x, y);
    moveWait wait = {window, x, y};
    eventWait("the window is moved", movedThere, &wait);
}

static void place(GtkWindow *window) {
    char *error = NULL;
    bool placed = main_sp_window_place_new((uintptr_t)window, &error);
    check(placed && error == NULL, "the placement of a new window succeeds");
    if (error) fprintf(stderr, "placement error: %s\n", error);
    free(error);
}

int main(int argc, char **argv) {
    divideScreen();
    mainWindowStart(&argc, &argv);
    GdkDisplay *display = gdk_display_get_default();
    check(gdk_display_get_n_monitors(display) == 2, "GDK lists the two monitors of the check");

    const char *html = "<!doctype html><html><body></body></html>";
    mainWindow first = mainWindowCreate(0, 0, WIDTH, HEIGHT, html);
    place(first.window);
    int x = 0, y = 0;
    shownAt(first.window, &x, &y);
    check(x == SCREEN_WIDTH / 2 + (SCREEN_WIDTH / 2 - WIDTH) / 2 && y == (SCREEN_HEIGHT - HEIGHT) / 2,
          "a new window of an application without another window is centered on the primary monitor");
    printf("first window at %d,%d\n", x, y);

    // The frontmost window of the application is on the left monitor.
    moveTo(first.window, 20, 30);
    mainWindow second = mainWindowCreate(SCREEN_WIDTH - WIDTH, 0, WIDTH, HEIGHT, html);
    gtk_window_set_default_size(second.window, WIDTH + 100, HEIGHT + 60);
    place(second.window);
    shownAt(second.window, &x, &y);
    check(x == (SCREEN_WIDTH / 2 - (WIDTH + 100)) / 2 && y == (SCREEN_HEIGHT - (HEIGHT + 60)) / 2,
          "a new window is centered on the monitor of the frontmost window of the application");
    printf("second window at %d,%d\n", x, y);

    // The second window is now the frontmost window, and it is moved to the right monitor.
    moveTo(second.window, SCREEN_WIDTH - WIDTH - 100, SCREEN_HEIGHT - HEIGHT - 60);
    mainWindow third = mainWindowCreate(0, 0, WIDTH, HEIGHT, html);
    place(third.window);
    shownAt(third.window, &x, &y);
    check(x == SCREEN_WIDTH / 2 + (SCREEN_WIDTH / 2 - WIDTH) / 2 && y == (SCREEN_HEIGHT - HEIGHT) / 2,
          "the frontmost window of the application decides the monitor, not an earlier window");
    printf("third window at %d,%d\n", x, y);

    mainWindowEnd();
    restoreScreen();
    return failures ? 1 : 0;
}
