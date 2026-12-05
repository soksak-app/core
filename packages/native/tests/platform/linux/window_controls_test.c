// The page of a Linux window holds no title bar and no window button: the title bar height of the content is 0, a valid height
// is accepted without a change of the window, an invalid height is refused with its reason, and the button area is empty
// (packages/native/src/platform/linux/window_controls.h).
#include "host_api_window.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static bool mapped(void *window) { return gtk_widget_get_mapped(window); }

// The size of the X window of the window and the allocation of its main web view, which a title bar inside the content would
// change.
typedef struct {
    int width, height;
    GtkAllocation webview;
} contentSize;

static contentSize sizeOf(mainWindow window) {
    contentSize size;
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window.window));
    size.width = gdk_window_get_width(surface);
    size.height = gdk_window_get_height(surface);
    gtk_widget_get_allocation(GTK_WIDGET(window.webview), &size.webview);
    return size;
}

static bool sameSize(contentSize a, contentSize b) {
    return a.width == b.width && a.height == b.height && a.webview.x == b.webview.x && a.webview.y == b.webview.y
        && a.webview.width == b.webview.width && a.webview.height == b.webview.height;
}

static bool refused(GtkWindow *window, double height, const char *reason) {
    char *failure = NULL;
    bool set = main_windowSetTitlebarHeight((uintptr_t)window, height, &failure);
    bool named = failure && strcmp(failure, reason) == 0;
    free(failure);
    return !set && named;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    mainWindow window = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body></body></html>");
    gtk_widget_show(GTK_WIDGET(window.window));
    eventWait("the window is mapped", mapped, window.window);
    mainWindowWaitLoaded(window);
    contentSize before = sizeOf(window);

    check(main_windowTitlebarHeight((uintptr_t)window.window) == 0, "the content of a window holds no title bar");
    char *failure = NULL;
    check(main_windowSetTitlebarHeight((uintptr_t)window.window, 52, &failure) && failure == NULL,
          "a positive finite title bar height is accepted");
    free(failure);
    check(main_windowTitlebarHeight((uintptr_t)window.window) == 0, "an accepted height adds no title bar to the content");
    check(sameSize(before, sizeOf(window)), "an accepted height changes neither the window nor its main web view");

    check(refused(window.window, 0, "title bar height must be a positive finite number"), "a height of 0 is refused");
    check(refused(window.window, -40, "title bar height must be a positive finite number"), "a negative height is refused");
    check(refused(window.window, NAN, "title bar height must be a positive finite number"), "a height that is not a number is refused");
    check(refused(window.window, INFINITY, "title bar height must be a positive finite number"), "an infinite height is refused");
    check(refused(NULL, 52, "the handle is not a GtkWindow, so it has no title bar"), "a missing window is refused");
    check(main_windowTitlebarHeight(0) == -1, "a missing window has no title bar height");

    double controls[4] = {-1, -1, -1, -1};
    main_windowControls((uintptr_t)window.window, controls);
    check(controls[0] == 0 && controls[1] == 0 && controls[2] == 0 && controls[3] == 0,
          "the window buttons occupy no area of the page");

    mainWindowEnd();
    return failures ? 1 : 0;
}
