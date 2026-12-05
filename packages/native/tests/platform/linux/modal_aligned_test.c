// The fit of a rectangle of the content of a window inward to the device pixels of the window, with the scale factor of the window
// (modalAligned of host_api_webview.h, packages/native/src/platform/linux/host_api_webview.c). The check runs GTK with the scale
// factor 2, so a device pixel is half a coordinate.
#include "host_api_webview.h"
#include "support/main_window.h"

#include <glib.h>
#include <stdio.h>
#include <stdlib.h>

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

int main(int argc, char **argv) {
    g_setenv("GDK_SCALE", "2", TRUE);
    mainWindowStart(&argc, &argv);
    mainWindow window = mainWindowCreate(0, 0, 360, 280, "<!doctype html><html><body></body></html>");
    gtk_widget_show(GTK_WIDGET(window.window));

    double out[5] = {-1, -1, -1, -1, -1};
    modalAligned((uintptr_t)window.window, 10.4, 20.6, 100.2, 50.7, out);
    check(out[4] == 2, "the fit names the scale factor of the window");
    check(out[0] == 10.5 && out[1] == 21 && out[2] == 100 && out[3] == 50,
          "each edge of the rectangle moves inward to the nearest device pixel of the window");
    modalAligned((uintptr_t)window.window, 10.5, 21, 100, 50, out);
    check(out[0] == 10.5 && out[1] == 21 && out[2] == 100 && out[3] == 50 && out[4] == 2,
          "a rectangle on the device pixels of the window stays as it is");
    modalAligned((uintptr_t)window.window, 10.1, 10.1, 0.2, 0.2, out);
    check(out[2] == 0 && out[3] == 0, "a rectangle that covers no whole device pixel fits to an empty rectangle");
    double none[5] = {-1, -1, -1, -1, -1};
    modalAligned((uintptr_t)window.webview, 10, 20, 30, 40, none);
    check(none[0] == 0 && none[1] == 0 && none[2] == 0 && none[3] == 0 && none[4] == 0,
          "a handle that names no window writes the scale 0, which no window has");

    mainWindowEnd();
    return failures ? 1 : 0;
}
