// The full screen state of a window through the window manager (window_fullscreen.h).
#define _GNU_SOURCE
#include "window_fullscreen.h"
#include "application_log.h"
#include "window_facts_linux.h"

#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <stdio.h>
#include <stdlib.h>

// The full screen requests of one window, held as data of the GtkWindow from its first request until its destroy. surface is the
// GdkWindow of top, whose filter reads the property changes and the destroy of top: the window of the GtkWindow for a window of
// GDK, and a GdkWindow that GDK makes for the GPUI window of a composition window.
typedef struct {
    GtkWindow *window;
    Window top;
    GdkWindow *surface;
    bool want;
    sp_window_fullscreen_done done;
    void *context;
    gulong destroyHandler;
} fullscreenState;

static const char *const fullscreenKey = "sp-window-fullscreen";

// Answers the waiting request once with result and message.
static void answer(fullscreenState *state, int result, const char *message) {
    sp_window_fullscreen_done done = state->done;
    void *context = state->context;
    state->done = NULL;
    state->context = NULL;
    if (done != NULL) done(context, result, message);
}

// Sets *fullscreen to whether the _NET_WM_STATE property of top holds _NET_WM_STATE_FULLSCREEN; a window without the property is
// in no state. Returns false and writes the error to the application log when the X server answers the read with an error.
static bool readState(GdkDisplay *display, Window top, bool *fullscreen) {
    Display *xdisplay = GDK_DISPLAY_XDISPLAY(display);
    Atom property = gdk_x11_get_xatom_by_name_for_display(display, "_NET_WM_STATE");
    Atom wanted = gdk_x11_get_xatom_by_name_for_display(display, "_NET_WM_STATE_FULLSCREEN");
    Atom type = None;
    int format = 0;
    unsigned long count = 0, after = 0;
    unsigned char *data = NULL;
    gdk_x11_display_error_trap_push(display);
    int status = XGetWindowProperty(xdisplay, top, property, 0, 1024, False, XA_ATOM, &type, &format, &count, &after, &data);
    int code = gdk_x11_display_error_trap_pop(display);
    if (code != 0 || status != Success) {
        char text[128];
        snprintf(text, sizeof text, "the X server gave no _NET_WM_STATE of window 0x%lx (error %d)", top, code);
        sp_log_error("window full screen", text);
        return false;
    }
    *fullscreen = false;
    if (type == XA_ATOM && format == 32) {
        Atom *atoms = (Atom *)data;
        for (unsigned long index = 0; index < count; index++) *fullscreen = *fullscreen || atoms[index] == wanted;
    }
    if (data != NULL) XFree(data);
    return true;
}

// Reads the property changes of _NET_WM_STATE and the destroy of the top-level window, which GDK reports to the filters of the
// GdkWindow before it translates the event.
static GdkFilterReturn stateChanged(GdkXEvent *xevent, GdkEvent *event, gpointer data) {
    (void)event;
    XEvent *x = xevent;
    fullscreenState *state = data;
    GdkDisplay *display = gdk_window_get_display(state->surface);
    if (x->type == DestroyNotify && x->xdestroywindow.window == state->top) {
        answer(state, SP_FULLSCREEN_CLOSED, "the window closed during the full screen request");
    } else if (x->type == PropertyNotify && x->xproperty.window == state->top && state->done != NULL &&
               x->xproperty.atom == gdk_x11_get_xatom_by_name_for_display(display, "_NET_WM_STATE")) {
        bool fullscreen = false;
        if (!readState(display, state->top, &fullscreen))
            answer(state, SP_FULLSCREEN_FAILED, "the X server gave no full screen state of the window");
        else if (fullscreen == state->want)
            answer(state, SP_FULLSCREEN_DONE, NULL);
    }
    return GDK_FILTER_CONTINUE;
}

static void stateFree(gpointer data) {
    fullscreenState *state = data;
    if (state->destroyHandler != 0) g_signal_handler_disconnect(state->window, state->destroyHandler);
    gdk_window_remove_filter(state->surface, stateChanged, state);
    g_object_unref(state->surface);
    g_free(state);
}

static void windowDestroyed(GtkWidget *widget, gpointer data) {
    (void)widget;
    fullscreenState *state = data;
    g_signal_handler_disconnect(state->window, state->destroyHandler);
    state->destroyHandler = 0;
    answer(state, SP_FULLSCREEN_CLOSED, "the window closed during the full screen request");
    g_object_set_data(G_OBJECT(state->window), fullscreenKey, NULL);
}

// The full screen state of window for its top-level window top, made at the first request.
static fullscreenState *stateOf(GtkWindow *window, Window top, bool foreign) {
    fullscreenState *state = g_object_get_data(G_OBJECT(window), fullscreenKey);
    if (state != NULL && state->top == top) return state;
    // A GtkWindow that GTK realized again holds another top-level window; the wait of its earlier one ends.
    if (state != NULL) answer(state, SP_FULLSCREEN_REFUSED, "a later full screen request replaced the request");
    GdkDisplay *display = gtk_widget_get_display(GTK_WIDGET(window));
    GdkWindow *surface = NULL;
    if (foreign) {
        // GDK keeps the GdkWindow of an X window in its table and returns it again for the next request. The event mask of a
        // connection belongs to that connection, so the property changes that GDK selects change no mask of the framework.
        surface = gdk_x11_window_foreign_new_for_display(display, top);
        if (surface == NULL) return NULL;
        gdk_window_set_events(surface, gdk_window_get_events(surface) | GDK_PROPERTY_CHANGE_MASK | GDK_STRUCTURE_MASK);
    } else {
        surface = g_object_ref(gtk_widget_get_window(GTK_WIDGET(window)));
    }
    state = g_new0(fullscreenState, 1);
    state->window = window;
    state->top = top;
    state->surface = surface;
    gdk_window_add_filter(surface, stateChanged, state);
    g_object_set_data_full(G_OBJECT(window), fullscreenKey, state, stateFree);
    state->destroyHandler = g_signal_connect(window, "destroy", G_CALLBACK(windowDestroyed), state);
    return state;
}

// The cause for which the request of window is refused, or NULL, with *top set to the top-level window and *foreign to whether it
// is the GPUI window of a composition window. *failed is true when the X server answered a read with an error, which the application log holds.
static const char *refusal(GtkWindow *window, Window *top, bool *foreign, bool *failed) {
    *top = None;
    *foreign = false;
    *failed = false;
    GtkWidget *widget = GTK_WIDGET(window);
    if (!gtk_widget_get_realized(widget)) return "the window is not shown";
    GdkDisplay *display = gtk_widget_get_display(widget);
    uint32_t foreignTop = 0;
    char *failure = NULL;
    if (!sp_window_foreign_top(window, &foreignTop, &failure)) {
        sp_log_error("window full screen", failure);
        free(failure);
        *failed = true;
        return "the X server gave no top-level window of the window";
    }
    *foreign = foreignTop != 0;
    *top = *foreign ? foreignTop : GDK_WINDOW_XID(gtk_widget_get_window(widget));
    if (*foreign) {
        // GDK does not follow the map state of a top-level window of another client; a window manager unmaps an iconified client
        // window.
        XWindowAttributes attributes;
        gdk_x11_display_error_trap_push(display);
        Status read = XGetWindowAttributes(GDK_DISPLAY_XDISPLAY(display), *top, &attributes);
        int code = gdk_x11_display_error_trap_pop(display);
        if (code != 0 || !read) {
            char text[128];
            snprintf(text, sizeof text, "the X server gave no attributes of window 0x%lx (error %d)", *top, code);
            sp_log_error("window full screen", text);
            *failed = true;
            return "the X server gave no map state of the window";
        }
        if (attributes.map_state != IsViewable) return "the window is not shown";
    } else {
        if (!gtk_widget_get_mapped(widget)) return "the window is not shown";
        if (gdk_window_get_state(gtk_widget_get_window(widget)) & GDK_WINDOW_STATE_ICONIFIED) return "the window is minimized";
    }
    if (!gdk_x11_screen_supports_net_wm_hint(gtk_widget_get_screen(widget),
            gdk_atom_intern_static_string("_NET_WM_STATE_FULLSCREEN")))
        return "no window manager supports _NET_WM_STATE_FULLSCREEN";
    return NULL;
}

// Sends the _NET_WM_STATE request for the top-level window to the root window, as gdk_window_fullscreen does for a mapped window
// of GDK (Extended Window Manager Hints, _NET_WM_STATE): action 1 adds and 0 removes the state, and the source 1 is an application.
static bool sendRequest(GtkWindow *window, Window top, bool on) {
    GdkDisplay *display = gtk_widget_get_display(GTK_WIDGET(window));
    Display *xdisplay = GDK_DISPLAY_XDISPLAY(display);
    XClientMessageEvent message = {
        .type = ClientMessage,
        .window = top,
        .message_type = gdk_x11_get_xatom_by_name_for_display(display, "_NET_WM_STATE"),
        .format = 32,
        .data.l = {on ? 1 : 0, gdk_x11_get_xatom_by_name_for_display(display, "_NET_WM_STATE_FULLSCREEN"), 0, 1, 0},
    };
    Window root = GDK_WINDOW_XID(gdk_screen_get_root_window(gtk_widget_get_screen(GTK_WIDGET(window))));
    gdk_x11_display_error_trap_push(display);
    Status sent = XSendEvent(xdisplay, root, False, SubstructureRedirectMask | SubstructureNotifyMask, (XEvent *)&message);
    XFlush(xdisplay);
    int code = gdk_x11_display_error_trap_pop(display);
    if (code != 0 || !sent) {
        char text[128];
        snprintf(text, sizeof text, "the X server took no _NET_WM_STATE request for window 0x%lx (error %d)", top, code);
        sp_log_error("window full screen", text);
        return false;
    }
    return true;
}

bool sp_window_fullscreen(GtkWindow *window, bool on, sp_window_fullscreen_done done, void *context) {
    if (window == NULL || !GTK_IS_WINDOW(window)) return false;
    Window top = None;
    bool foreign = false, failed = false;
    const char *refused = refusal(window, &top, &foreign, &failed);
    if (refused != NULL) {
        done(context, failed ? SP_FULLSCREEN_FAILED : SP_FULLSCREEN_REFUSED, refused);
        return true;
    }
    fullscreenState *state = stateOf(window, top, foreign);
    if (state == NULL) {
        sp_log_error("window full screen", "GDK made no window for the top-level window");
        done(context, SP_FULLSCREEN_FAILED, "GDK made no window for the top-level window");
        return true;
    }
    // The wait of an earlier request ends. The state of the last request is the target.
    answer(state, SP_FULLSCREEN_REFUSED, "a later full screen request replaced the request");
    state->want = on;
    state->done = done;
    state->context = context;
    bool fullscreen = false;
    if (!readState(gtk_widget_get_display(GTK_WIDGET(window)), top, &fullscreen)) {
        answer(state, SP_FULLSCREEN_FAILED, "the X server gave no full screen state of the window");
        return true;
    }
    if (fullscreen == on) {
        answer(state, SP_FULLSCREEN_DONE, NULL);
        return true;
    }
    if (!sendRequest(window, top, on)) answer(state, SP_FULLSCREEN_FAILED, "the X server took no full screen request");
    return true;
}
