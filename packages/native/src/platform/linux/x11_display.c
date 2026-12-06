#define _GNU_SOURCE
#include "x11_display.h"

#include <gdk/gdk.h>
#include <gdk/gdkx.h>
#include <gtk/gtk.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

void sp_x11_display_select(void) { gdk_set_allowed_backends("x11"); }

// Returns a new text that the caller frees with free. The process ends when memory runs out, so a text of the check is never NULL.
static char *errorText(const char *format, ...) G_GNUC_PRINTF(1, 2);
static char *errorText(const char *format, ...) {
    va_list arguments;
    va_start(arguments, format);
    char *text = NULL;
    if (vasprintf(&text, format, arguments) < 0) {
        fprintf(stderr, "error: X11 display: no memory for an error text\n");
        abort();
    }
    va_end(arguments);
    return text;
}

// A GTK 3 application in a Wayland session opens the Wayland display of GDK unless it selects the X11 backend, and every X11
// call of the library would then act on a display that is not X11, so a display of another type is an error at start. A NULL
// result always means an X11 display.
char *sp_x11_display_check(void) {
    GdkDisplay *display = gdk_display_get_default();
    if (display == NULL) {
        return errorText("no GDK display is open: the Linux host runs on an X11 display, which the application selects before its "
                         "framework initializes GTK");
    }
    if (GDK_IS_X11_DISPLAY(display)) return NULL;
    return errorText("the GDK display is %s, not GdkX11Display: the Linux host runs on an X11 display, which the application selects "
                     "before its framework initializes GTK", G_OBJECT_TYPE_NAME(display));
}

// gtk_init_check reports only whether GDK opened a display, so the error names the display that GDK was asked to open.
bool sp_x11_display_start(char **error) {
    *error = NULL;
    sp_x11_display_select();
    if (!gtk_init_check(NULL, NULL)) {
        const char *name = gdk_get_display_arg_name();
        if (!name) name = g_getenv("DISPLAY");
        *error = errorText("GTK opened no X11 display %s", name ? name : "(DISPLAY names none)");
        return false;
    }
    *error = sp_x11_display_check();
    return *error == NULL;
}
