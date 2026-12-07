// The virtual key window on Linux (input_virtual.h).
#include "input_virtual.h"

#include <string.h>

static GtkWindow *virtualWindow;
static gulong virtualDestroyHandler;
static char *endReason;
static int delivering;
static bool observing;

void sp_input_virtual_deliver(GdkEvent *event) {
    delivering++;
    gtk_main_do_event(event);
    delivering--;
}

bool sp_input_virtual_delivering(void) { return delivering > 0; }

// Gives window a focus change made in the process.
static void sendFocus(GtkWindow *window, bool in) {
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window));
    if (!surface) return;
    GdkEvent *event = gdk_event_new(GDK_FOCUS_CHANGE);
    event->focus_change.window = g_object_ref(surface);
    event->focus_change.send_event = FALSE;
    event->focus_change.in = in;
    GdkSeat *seat = gdk_display_get_default_seat(gdk_window_get_display(surface));
    GdkDevice *keyboard = seat ? gdk_seat_get_keyboard(seat) : NULL;
    if (keyboard) gdk_event_set_device(event, keyboard);
    sp_input_virtual_deliver(event);
    gdk_event_free(event);
}

static void forget(const char *reason) {
    if (virtualDestroyHandler) g_signal_handler_disconnect(virtualWindow, virtualDestroyHandler);
    virtualDestroyHandler = 0;
    virtualWindow = NULL;
    g_free(endReason);
    endReason = g_strdup(reason);
}

static void virtualDestroyed(GtkWidget *widget, gpointer data) {
    (void)widget;
    (void)data;
    virtualDestroyHandler = 0;
    forget("the virtual key window closed");
}

// A focus change that GDK read from the X server is real state: it ends the virtual key window. A toplevel that the X server
// focuses becomes active through the event itself, and the virtual key window, when it is another toplevel, receives the focus
// change out that it would receive from the X server.
static gboolean realFocusChanged(GSignalInvocationHint *hint, guint count, const GValue *values, gpointer data) {
    (void)hint;
    (void)data;
    if (delivering || count < 2 || !virtualWindow) return TRUE;
    GtkWidget *widget = g_value_get_object(&values[0]);
    GdkEventFocus *event = g_value_get_boxed(&values[1]);
    if (!GTK_IS_WINDOW(widget) || !event || !event->in) return TRUE;
    sp_input_virtual_end_by_focus(GTK_WINDOW(widget));
    return TRUE;
}

void sp_input_virtual_end_by_focus(GtkWindow *window) {
    if (!virtualWindow) return;
    GtkWindow *previous = virtualWindow;
    forget("the X server focused a window of the application");
    if (previous != window) sendFocus(previous, false);
}

void sp_input_virtual_focus(GtkWindow *window, bool in) { sendFocus(window, in); }

static void observeRealFocus(void) {
    if (observing) return;
    observing = true;
    g_type_class_unref(g_type_class_ref(GTK_TYPE_WIDGET));
    g_signal_add_emission_hook(g_signal_lookup("focus-in-event", GTK_TYPE_WIDGET), 0, realFocusChanged, NULL, NULL);
}

bool sp_input_virtual_real_active(void) {
    bool active = false;
    GList *toplevels = gtk_window_list_toplevels();
    for (GList *item = toplevels; item; item = item->next) {
        GtkWindow *window = item->data;
        if (window != virtualWindow && gtk_window_is_active(window)) active = true;
    }
    g_list_free(toplevels);
    return active;
}

bool sp_input_virtual_enter(GtkWindow *window) {
    if (!window || !gtk_widget_get_visible(GTK_WIDGET(window)) || !gtk_widget_get_realized(GTK_WIDGET(window))) return false;
    if (gtk_window_is_active(window)) return true;
    if (sp_input_virtual_real_active()) return false;
    observeRealFocus();
    if (virtualWindow) sp_input_virtual_end("another window became the virtual key window");
    virtualWindow = window;
    virtualDestroyHandler = g_signal_connect(window, "destroy", G_CALLBACK(virtualDestroyed), NULL);
    sendFocus(window, true);
    if (gtk_window_is_active(window)) return true;
    forget("GTK did not make the window active");
    return false;
}

void sp_input_virtual_end(const char *reason) {
    if (!virtualWindow) return;
    GtkWindow *window = virtualWindow;
    forget(reason);
    sendFocus(window, false);
}

bool sp_input_virtual_is(GtkWindow *window) { return window && window == virtualWindow; }

bool sp_input_virtual_any(void) { return virtualWindow != NULL; }

const char *sp_input_virtual_end_reason(void) { return endReason; }
