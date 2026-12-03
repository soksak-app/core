// The title bar and the window buttons of a window on Linux (window_controls.h).
#include "window_controls.h"

#include "application_log.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

void windowControls(GtkWindow *window, double *out) {
    (void)window;
    out[0] = 0;
    out[1] = 0;
    out[2] = 0;
    out[3] = 0;
}

double windowTitlebarHeight(GtkWindow *window) {
    if (!window || !GTK_IS_WINDOW(window)) return -1;
    return 0;
}

bool windowSetTitlebarHeight(GtkWindow *window, double height, char **failure) {
    *failure = NULL;
    if (!isfinite(height) || height <= 0) {
        *failure = strdup("title bar height must be a positive finite number");
        sp_log_error("window controls", *failure);
        return false;
    }
    if (!window || !GTK_IS_WINDOW(window)) {
        *failure = strdup("the handle is not a GtkWindow, so it has no title bar");
        sp_log_error("window controls", *failure);
        return false;
    }
    return true;
}
