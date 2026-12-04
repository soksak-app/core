// The diagnostic action of a person on Linux (input_person.h). Each event is the event that GDK gives the application for that
// action, and it goes through the event function of GDK as GDK dispatches such an event (window_keyboard.h).
#define _GNU_SOURCE
#include "input_person.h"

#include <gtk/gtk.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "input_inject_linux.h"
#include "window_keyboard.h"

static bool refuse(char **error, const char *message) {
    *error = strdup(message);
    return false;
}

static void dispatch(GdkEvent *event) {
    sp_window_dispatch_event(event);
    gdk_event_free(event);
}

bool sp_input_person(void *handle, const char *action, double x, double y, char **error) {
    *error = NULL;
    if (!handle || !GTK_IS_WINDOW(handle) || gettid() != getpid()) return refuse(error, "no window or not the main thread");
    GtkWindow *window = GTK_WINDOW(handle);
    bool press = action && strcmp(action, "press") == 0, move = action && strcmp(action, "move") == 0;
    bool wheel = action && strcmp(action, "scroll") == 0;
    if (!press && !move && !wheel) return refuse(error, "action must be press, move or scroll");
    GdkWindow *top = gtk_widget_get_window(GTK_WIDGET(window));
    if (!top || !sp_input_window_shown(window)) return refuse(error, "the window is not shown");
    // A person's press gives the focus to the window that it presses through the window manager, which an event made in the
    // process does not ask; the active window, the virtual key window or the window that the X server focused, takes a press
    // without that change.
    if (press && !gtk_window_is_active(window)) return refuse(error, "a press of a person reaches only the key window");
    int originX = 0, originY = 0;
    if (!sp_input_content_origin(window, &originX, &originY, error)) return false;
    double localX, localY;
    GdkWindow *target = sp_input_window_at(top, originX + x, originY + y, &localX, &localY);
    gpointer widget = NULL;
    gdk_window_get_user_data(target, &widget);
    if (!GTK_IS_WIDGET(widget)) return refuse(error, "no widget at the point");
    // The release goes to the GdkWindow of the press, as the implicit grab of the X server routes the release of a person; GTK
    // gives an event of a GdkWindow that the press destroyed to no widget.
    g_object_ref(target);
    if (press) {
        dispatch(sp_input_button_event(GDK_BUTTON_PRESS, target, localX, localY, 0, 0));
        dispatch(sp_input_button_event(GDK_BUTTON_RELEASE, target, localX, localY, 0, 1));
    } else if (move) {
        dispatch(sp_input_motion_event(target, localX, localY, 0));
    } else {
        dispatch(sp_input_scroll_event(target, localX, localY, 0, 4));
    }
    g_object_unref(target);
    return true;
}
