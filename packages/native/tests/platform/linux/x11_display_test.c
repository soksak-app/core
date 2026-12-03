// The start of the host refuses a display that is not X11 and names what it found (docs/spec/hosts.md#x11-display).
#include "x11_display.h"
#include <gtk/gtk.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "(no error)");
    if (!passed) failures++;
}

int main(int argc, char **argv) {
    char *before = sp_x11_display_check();
    check(before != NULL && strstr(before, "no GDK display is open") != NULL,
          "the check before the framework opened a display fails and states that no display is open", before);
    free(before);
    // The application selects the X11 backend before GTK initializes, as the frameworks call gtk_init themselves.
    gdk_set_allowed_backends("x11");
    if (!gtk_init_check(&argc, &argv)) {
        fprintf(stderr, "FAIL: GTK opens no X11 display; the Linux checks run under xvfb-run, which sets DISPLAY\n");
        return 1;
    }
    char *opened = sp_x11_display_check();
    check(opened == NULL, "the check accepts the X11 display that the application selected", opened);
    free(opened);
    return failures ? 1 : 0;
}
