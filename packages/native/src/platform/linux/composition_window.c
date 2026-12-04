// The composition window of a gpuikit window on Linux (composition_window.h).
//
// The X server delivers a key to the focus window, and to the window under the pointer or its nearest ancestor that selects the key
// only when that window lies inside the focus window; otherwise the key goes to the focus window alone (DeliverFocusedEvent of
// dix/events.c). The X input focus therefore lies on windows that hold no window under the pointer: the focus proxy of GPUI for
// the workbench, as XEmbed keeps the focus on a focus proxy of the topmost toolkit and GDK on the focus window of each top-level
// window, and the composition window for a view, which holds only windows of GDK. GPUI owns the proxy and reads its keys on its own
// connection; the library moves the focus between the proxy and the composition window.
#include "composition_window.h"

#include <X11/Xlib.h>
#include <X11/extensions/XInput2.h>
#include <gdk/gdkx.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "application_log.h"
#include "observe_glib.h"
#include "webview_geometry.h"
#include "workbench_presses_linux.h"

// The record of one composition window: the GtkWindow, the X window of GPUI, the X window of the GtkWindow, the focus proxy of
// GPUI, and the time of the last FocusIn of the proxy or the composition window, which a move of the focus takes.
typedef struct {
    GtkWindow *window;
    Window gpui;
    Window own;
    Window proxy;
    Time focusTime;
} compositionWindow;

static const char *const recordKey = "sp-composition-window";
// The data key that marks the GdkWindow of a GPUI window whose size the library follows.
static const char *const gpuiWatchKey = "sp-composition-gpui";
// The data key that marks the GdkWindow of a focus proxy whose focus changes the library reads.
static const char *const proxyWatchKey = "sp-composition-proxy";

// The records by the X window of GPUI, by the focus proxy and by the X window of the GtkWindow. A filter of GDK finds its record
// here by the window of its event, so a filter that outlives a record finds none.
static GHashTable *byWindow;

// The major opcode of the X Input extension, whose focus events GDK selects for GDK_FOCUS_CHANGE_MASK.
static int inputOpcode;

static Display *xdisplay(void) { return GDK_DISPLAY_XDISPLAY(gdk_display_get_default()); }

static char *failureText(const char *format, unsigned long window) {
    char text[160];
    snprintf(text, sizeof text, format, window);
    return strdup(text);
}

static compositionWindow *recordOf(Window window) {
    return byWindow ? g_hash_table_lookup(byWindow, GSIZE_TO_POINTER(window)) : NULL;
}

// Gives the X input focus to target with time. The X server ignores the request when time is earlier than the time of the last
// focus change, so a move that a later focus change of another client made stale takes no focus.
static void moveFocus(Window target, Time time) {
    GdkDisplay *display = gdk_display_get_default();
    gdk_x11_display_error_trap_push(display);
    XSetInputFocus(xdisplay(), target, RevertToParent, time);
    int code = gdk_x11_display_error_trap_pop(display);
    if (code != 0) {
        char text[128];
        snprintf(text, sizeof text, "the X server refused the input focus for window 0x%lx with error %d", target, code);
        sp_log_error("composition keyboard", text);
    }
}

// Moves the X input focus to target, the proxy or the composition window of record, while it lies on the other of the two, so the
// library takes no focus from the GPUI window itself or from another window.
static void moveInside(const compositionWindow *record, Window target) {
    Window focus = None;
    int revert = 0;
    XGetInputFocus(xdisplay(), &focus, &revert);
    // silent: a focus that lies elsewhere or on target already needs no move.
    if (focus == target || (focus != record->proxy && focus != record->own)) return;
    moveFocus(target, record->focusTime);
}

// The GtkWindow follows the size of its GPUI window, in the units of GDK, the X pixels divided by the scale of the display.
static void followSize(const compositionWindow *record, int width, int height) {
    int scale = gdk_window_get_scale_factor(gtk_widget_get_window(GTK_WIDGET(record->window)));
    gtk_window_resize(record->window, MAX(width / scale, 1), MAX(height / scale, 1));
}

static GdkFilterReturn gpuiChanged(GdkXEvent *xevent, GdkEvent *event, gpointer data) {
    (void)event;
    (void)data;
    XEvent *x = xevent;
    if (x->type != ConfigureNotify) return GDK_FILTER_CONTINUE;
    const compositionWindow *record = recordOf(x->xconfigure.window);
    if (record && record->gpui == x->xconfigure.window) followSize(record, x->xconfigure.width, x->xconfigure.height);
    return GDK_FILTER_CONTINUE;
}

// A FocusIn of the proxy or of the composition window: its time is the time of the last focus change of the window, which a later
// move takes. GPUI moves the focus to the proxy when the window manager activates the GPUI window, and the library then moves it to
// the composition window while that window has a focus widget; a focus that arrives at the composition window while it has none
// moves to the proxy. Each move takes the time of the FocusIn and reads no focus, so the X server alone judges whether a later focus
// change made the move stale. GDK selects GDK_FOCUS_CHANGE_MASK as XI_FocusIn and XI_FocusOut of XInput 2.
static GdkFilterReturn focusArrived(GdkXEvent *xevent, GdkEvent *event, gpointer data) {
    (void)event;
    (void)data;
    XEvent *x = xevent;
    if (x->type != GenericEvent || x->xcookie.extension != inputOpcode || x->xcookie.evtype != XI_FocusIn || !x->xcookie.data)
        return GDK_FILTER_CONTINUE;
    const XIFocusInEvent *focus = x->xcookie.data;
    compositionWindow *record = recordOf(focus->event);
    // silent: a focus change of a grab moves no focus, and a FocusIn of a pointer focus leaves the focus on PointerRoot.
    if (!record || focus->event == record->gpui || (focus->mode != XINotifyNormal && focus->mode != XINotifyWhileGrabbed) ||
        focus->detail == XINotifyPointer || focus->detail == XINotifyPointerRoot || focus->detail == XINotifyDetailNone)
        return GDK_FILTER_CONTINUE;
    record->focusTime = focus->time;
    bool focusWidget = gtk_window_get_focus(record->window) != NULL;
    if (focus->event == record->proxy && focusWidget) moveFocus(record->own, focus->time);
    if (focus->event == record->own && !focusWidget) moveFocus(record->proxy, focus->time);
    return GDK_FILTER_CONTINUE;
}

// A focus widget of the composition window takes the keyboard to GTK: the X input focus moves from the proxy to the composition
// window.
static void focusWidgetSet(GtkWindow *window, GtkWidget *widget, gpointer data) {
    (void)data;
    const compositionWindow *record = g_object_get_data(G_OBJECT(window), recordKey);
    // silent: the removal of the focus widget moves no focus; focusWorkbenchNow moves it to the proxy.
    if (!record || !widget) return;
    moveInside(record, record->own);
}

static void windowDestroyed(GtkWidget *widget, gpointer data) {
    (void)data;
    compositionWindow *record = g_object_steal_data(G_OBJECT(widget), recordKey);
    if (!record) return;
    g_hash_table_remove(byWindow, GSIZE_TO_POINTER(record->gpui));
    g_hash_table_remove(byWindow, GSIZE_TO_POINTER(record->proxy));
    g_hash_table_remove(byWindow, GSIZE_TO_POINTER(record->own));
    g_free(record);
}

// Selects the events of the foreign window xid with mask on the connection of GDK and adds filter, once for each GdkWindow, marked
// with key. The event mask of a connection belongs to that connection, so the selection changes no mask of GPUI. GDK keeps the
// GdkWindow of an X window in its table, and the structure events that gdk_window_set_events selects make GDK forget it at the
// destroy of the X window.
static bool watchForeign(GdkDisplay *display, Window xid, GdkEventMask mask, const char *key, const char *source, const char *target,
    GdkFilterFunc filter) {
    GdkWindow *surface = gdk_x11_window_foreign_new_for_display(display, xid);
    if (!surface) return false;
    bool watched = g_object_get_data(G_OBJECT(surface), key) != NULL;
    if (!watched) {
        gdk_window_set_events(surface, gdk_window_get_events(surface) | mask);
        watched = sp_observe_gdk_filter(source, SP_OBSERVE_COUNT, surface, target, filter, NULL);
        if (watched) g_object_set_data(G_OBJECT(surface), key, GINT_TO_POINTER(1));
    }
    g_object_unref(surface);
    return watched;
}

// Whether the X server knows window, with its parent in *parent and its size in *attributes.
static bool readWindow(GdkDisplay *display, Window window, Window *parent, XWindowAttributes *attributes) {
    if (window == None) return false;
    Window root = None, *children = NULL;
    unsigned int count = 0;
    gdk_x11_display_error_trap_push(display);
    Status read = XGetWindowAttributes(xdisplay(), window, attributes) &&
                  XQueryTree(xdisplay(), window, &root, parent, &children, &count);
    // The trap catches the BadWindow of a window that does not exist, which the status of the read reports.
    gdk_x11_display_error_trap_pop_ignored(display);
    if (children) XFree(children);
    return read;
}

GtkWindow *sp_composition_window_create(unsigned long gpui, unsigned long focusProxy, char **error) {
    *error = NULL;
    GdkDisplay *display = gdk_display_get_default();
    if (!display || !GDK_IS_X11_DISPLAY(display)) {
        *error = strdup("GDK has no X11 display");
        return NULL;
    }
    int event = 0, failure = 0;
    if (inputOpcode == 0 && !XQueryExtension(xdisplay(), "XInputExtension", &inputOpcode, &event, &failure)) {
        *error = strdup("the X server has no X Input extension, whose focus events GDK selects");
        return NULL;
    }
    if (recordOf(gpui)) {
        *error = failureText("the GPUI window 0x%lx has a composition window already", gpui);
        return NULL;
    }
    XWindowAttributes attributes, proxyAttributes;
    Window gpuiParent = None, proxyParent = None;
    if (!readWindow(display, gpui, &gpuiParent, &attributes)) {
        *error = failureText("the X window 0x%lx does not exist on the X display of GDK", gpui);
        return NULL;
    }
    if (!readWindow(display, focusProxy, &proxyParent, &proxyAttributes) || proxyParent != gpui) {
        *error = failureText("the focus proxy 0x%lx is no child window of the GPUI window", focusProxy);
        return NULL;
    }
    if (!watchForeign(display, gpui, GDK_STRUCTURE_MASK, gpuiWatchKey, "composition.gpui_window",
            "the size of the GPUI window of a composition window", gpuiChanged)) {
        *error = failureText("GDK reads no size of the GPUI window 0x%lx", gpui);
        return NULL;
    }
    // The selection precedes the read of the server time below, so every later FocusIn of the proxy reaches the library.
    if (!watchForeign(display, focusProxy, GDK_FOCUS_CHANGE_MASK, proxyWatchKey, "composition.proxy_focus",
            "the focus changes of the focus proxy of a composition window", focusArrived)) {
        *error = failureText("GDK reads no focus change of the focus proxy 0x%lx", focusProxy);
        return NULL;
    }
    GdkWindow *parent = gdk_x11_window_foreign_new_for_display(display, gpui);
    if (!parent) {
        *error = failureText("GDK made no window for the GPUI window 0x%lx", gpui);
        return NULL;
    }

    int scale = gdk_window_get_scale_factor(parent);
    GtkWindow *window = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    gtk_window_set_default_size(window, MAX(attributes.width / scale, 1), MAX(attributes.height / scale, 1));
    gtk_window_move(window, 0, 0);
    // GDK creates the GdkWindow of a top-level GtkWindow as a child of the root window, with a frame clock, and GTK registers the
    // GtkWindow as its widget, which receives its events.
    gtk_widget_realize(GTK_WIDGET(window));
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window));
    // No window manager manages a window inside the GPUI window, so none answers the frame synchronization of GDK, which would
    // hold the frame clock after the first frame.
    gdk_x11_window_set_frame_sync_enabled(surface, FALSE);
    // A GdkWindow that GDK created keeps its type and its frame clock in a window that GDK did not create.
    gdk_window_reparent(surface, parent, 0, 0);
    g_object_unref(parent);

    compositionWindow *record = g_new0(compositionWindow, 1);
    *record = (compositionWindow){window, gpui, GDK_WINDOW_XID(surface), focusProxy, CurrentTime};
    if (!byWindow) byWindow = g_hash_table_new(NULL, NULL);
    g_hash_table_insert(byWindow, GSIZE_TO_POINTER(gpui), record);
    g_hash_table_insert(byWindow, GSIZE_TO_POINTER(focusProxy), record);
    g_hash_table_insert(byWindow, GSIZE_TO_POINTER(record->own), record);
    g_object_set_data(G_OBJECT(window), recordKey, record);
    g_signal_connect(window, "destroy", G_CALLBACK(windowDestroyed), NULL);
    // GDK selects the focus changes of its top-level window itself.
    if (!sp_observe_gdk_filter("composition.window_focus", SP_OBSERVE_COUNT, surface, "the focus changes of a composition window",
            focusArrived, NULL)) {
        gtk_widget_destroy(GTK_WIDGET(window));
        *error = strdup("GDK reads no focus change of the composition window");
        return NULL;
    }
    sp_observe_signal("composition.focus_widget", SP_OBSERVE_COUNT, window, "set-focus", G_CALLBACK(focusWidgetSet), NULL,
                      G_CONNECT_AFTER);
    // The time of the X server now is no earlier than the last focus change, which a FocusIn of the proxy or of the composition
    // window replaces later; without it the first move would take the current time of the server.
    record->focusTime = gdk_x11_get_server_time(surface);

    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_container_add(GTK_CONTAINER(window), box);
    gtk_box_pack_start(GTK_BOX(box), sp_window_native_view(window), TRUE, TRUE, 0);
    gtk_widget_show_all(GTK_WIDGET(window));
    char *presses = NULL;
    if (!sp_workbench_presses_watch(window, &presses)) {
        *error = strdup(presses ? presses : "the presses of the workbench are not observed");
        g_free(presses);
        gtk_widget_destroy(GTK_WIDGET(window));
        return NULL;
    }
    return window;
}

bool sp_composition_window_is(GtkWindow *window) { return window && g_object_get_data(G_OBJECT(window), recordKey) != NULL; }

void sp_composition_window_focus_workbench(GtkWindow *window) {
    const compositionWindow *record = g_object_get_data(G_OBJECT(window), recordKey);
    if (!record) {
        sp_log_error("composition keyboard", "the move of the keyboard names no composition window");
        return;
    }
    gtk_window_set_focus(window, NULL);
    moveInside(record, record->proxy);
}
