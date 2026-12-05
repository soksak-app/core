// Reports the pressed mouse button mask that the X server reports (mouse_buttons.h).
//
// A person's button changes the button state of the X server also while another application has the focus, and
// input_inject.c rejects a synthetic press and release when that mask is not 0 in an application that is really active. The
// raw button events of XInput2, which the root window receives for every master device whatever window has the pointer or a
// grab, tell each press and release of a person; the mask is read from the X server in the turn that handles the event, not
// from the event. Input that the library makes in the process never reaches the X server, so it is not reported.
#define _GNU_SOURCE
#include "mouse_buttons.h"

#include <X11/extensions/XInput2.h>
#include <gdk/gdkx.h>
#include <gtk/gtk.h>
#include <unistd.h>

#include "application_log.h"
#include "input_inject.h"
#include "raw_events_linux.h"

static sp_mouse_buttons_changed reported;
static void *reportedContext;
static int inputOpcode;

// Buttons 4 to 7 of X are the steps of a scroll wheel, which press and release at once and are no held button.
static bool heldButton(int detail) { return detail < 4 || detail > 7; }

static GdkFilterReturn rawButton(GdkXEvent *native, GdkEvent *event, gpointer data) {
    (void)event;
    (void)data;
    XEvent *xevent = native;
    if (xevent->type != GenericEvent || xevent->xcookie.extension != inputOpcode) return GDK_FILTER_CONTINUE;
    int type = xevent->xcookie.evtype;
    if (type != XI_RawButtonPress && type != XI_RawButtonRelease) return GDK_FILTER_CONTINUE;
    // GDK reads the data of a generic event before it runs the filters.
    XIRawEvent *raw = xevent->xcookie.data;
    if (raw && heldButton(raw->detail)) reported(reportedContext, sp_input_physical_buttons());
    return GDK_FILTER_CONTINUE;
}

bool sp_mouse_buttons_watch(sp_mouse_buttons_changed changed, void *context) {
    if (!changed || gettid() != getpid() || reported) return false;
    // An X server without raw events refuses the selection.
    static const int types[] = {XI_RawButtonPress, XI_RawButtonRelease};
    char *failure = NULL;
    if (!sp_raw_events_select(types, G_N_ELEMENTS(types), &inputOpcode, &failure)) {
        sp_log_error("mouse buttons", failure);
        g_free(failure);
        return false;
    }
    reported = changed;
    reportedContext = context;
    gdk_window_add_filter(NULL, rawButton, NULL);
    changed(context, sp_input_physical_buttons());
    return true;
}
