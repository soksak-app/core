// The preparation of a window leaves the main web view filling the content area of the window
// (packages/native/src/platform/linux/webview.c).
#include "host_api_webview.h"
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

static bool fills(void *context) {
    mainWindow *window = context;
    GtkWidget *view = GTK_WIDGET(window->webview), *top = GTK_WIDGET(window->window);
    return gtk_widget_get_mapped(view) && gtk_widget_get_allocated_width(view) == gtk_widget_get_allocated_width(top)
        && gtk_widget_get_allocated_height(view) == gtk_widget_get_allocated_height(top)
        && gtk_widget_get_allocated_width(top) == 360 && gtk_widget_get_allocated_height(top) == 280;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    mainWindow window = mainWindowCreate(0, 0, 360, 280, "<!doctype html><html><body></body></html>");
    // A window without a registered main web view is left as it is.
    nativeWindowPrepare((uintptr_t)window.window);
    char *failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    if (failure) {
        fprintf(stderr, "FAIL: the main web view is not registered: %s\n", failure);
        return 1;
    }
    gtk_widget_show(GTK_WIDGET(window.window));
    nativeWindowPrepare((uintptr_t)window.window);
    eventWait("the main web view is allocated the content area of the window", fills, &window);
    check(fills(&window), "the prepared main web view fills the content area of its window");
    mainWindowEnd();
    return failures ? 1 : 0;
}
