// The selection of the raw events of XInput 2 on the root window (raw_events_linux.h).
#include "raw_events_linux.h"

#include <X11/extensions/XInput2.h>
#include <gdk/gdkx.h>
#include <string.h>

// The raw events that the modules of the library selected.
static unsigned char selected[XIMaskLen(XI_LASTEVENT)];

bool sp_raw_events_select(const int *types, int count, int *opcode, char **failure) {
    *failure = NULL;
    GdkDisplay *display = gdk_display_get_default();
    if (!display || !GDK_IS_X11_DISPLAY(display)) {
        *failure = g_strdup("the display of GDK is no X11 display");
        return false;
    }
    Display *xdisplay = gdk_x11_display_get_xdisplay(display);
    int event, error;
    if (!XQueryExtension(xdisplay, "XInputExtension", opcode, &event, &error)) {
        *failure = g_strdup("the X server has no XInput extension");
        return false;
    }
    unsigned char bits[sizeof selected];
    memcpy(bits, selected, sizeof bits);
    for (int index = 0; index < count; index++) XISetMask(bits, types[index]);
    XIEventMask mask = {.deviceid = XIAllMasterDevices, .mask_len = sizeof bits, .mask = bits};
    gdk_x11_display_error_trap_push(display);
    XISelectEvents(xdisplay, DefaultRootWindow(xdisplay), &mask, 1);
    int refused = gdk_x11_display_error_trap_pop(display);
    if (refused != 0) {
        *failure = g_strdup_printf("the X server refused the selection of raw events with error %d", refused);
        return false;
    }
    memcpy(selected, bits, sizeof selected);
    return true;
}
