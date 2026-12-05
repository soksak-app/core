#include "x11_display.h"

#include <gdk/gdk.h>
#include <gdk/gdkx.h>

void sp_x11_display_select(void) { gdk_set_allowed_backends("x11"); }

// A GTK 3 application in a Wayland session opens the Wayland display of GDK unless it selects the X11 backend, and every X11
// call of the library would then act on a display that is not X11, so a display of another type is an error at start.
// g_strdup_printf ends the process when memory runs out, so a NULL result always means an X11 display; since GLib 2.46 its
// memory comes from malloc, so the caller frees it with free.
char *sp_x11_display_check(void) {
    GdkDisplay *display = gdk_display_get_default();
    if (display == NULL) {
        return g_strdup("no GDK display is open: the Linux host runs on an X11 display, which the application selects "
                        "before its framework initializes GTK");
    }
    if (GDK_IS_X11_DISPLAY(display)) return NULL;
    return g_strdup_printf("the GDK display is %s, not GdkX11Display: the Linux host runs on an X11 display, which the "
                           "application selects before its framework initializes GTK", G_OBJECT_TYPE_NAME(display));
}
