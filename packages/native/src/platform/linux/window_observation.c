// The observations of a window on Linux (window_observation_linux.h): the first responder, the sheets, the cursor, the occlusion
// and the scale factor (docs/spec/hosts.md#linux-state).
#include "window_observation_linux.h"
#include "window_facts.h"

#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <stdio.h>
#include <webkit2/webkit2.h>

#include "application_log.h"
#include "event_ring.h"
#include "input_virtual.h"
#include "observe_glib.h"

// An observation of the first responder, the sheets or the cursor of one window. It refers to the window through a weak pointer,
// which GObject clears when the window is disposed, so an end after the destruction of the window touches no window.
typedef struct {
    GtkWindow *window;
    gulong handler;
    sp_window_changed changed;
    void *context;
} windowObservation;

static windowObservation *newObservation(GtkWindow *window, sp_window_changed changed, void *context) {
    windowObservation *observation = g_new0(windowObservation, 1);
    observation->window = window;
    observation->changed = changed;
    observation->context = context;
    g_object_add_weak_pointer(G_OBJECT(window), (gpointer *)&observation->window);
    return observation;
}

// Stops the observation: its handler and its weak pointer leave a window that still exists. The caller frees it.
static void stopObservation(windowObservation *observation) {
    if (!observation->window) return;
    if (observation->handler) g_signal_handler_disconnect(observation->window, observation->handler);
    observation->handler = 0;
    g_object_remove_weak_pointer(G_OBJECT(observation->window), (gpointer *)&observation->window);
    observation->window = NULL;
}

static const char *const responderKey = "soksak-responder-observation";

static void focusSet(GtkWindow *window, GtkWidget *focus, gpointer data) {
    (void)window;
    (void)focus;
    windowObservation *observation = data;
    observation->changed(observation->context);
}

void *sp_window_observe_responder(GtkWindow *window, sp_window_changed changed, void *context) {
    if (!GTK_IS_WINDOW(window) || !changed) {
        sp_log_error("window facts", "the window or the change of the first responder observation is missing");
        return NULL;
    }
    windowObservation *existing = g_object_get_data(G_OBJECT(window), responderKey);
    if (existing) stopObservation(existing);
    windowObservation *observation = newObservation(window, changed, context);
    // The handler runs after the default handler of `set-focus`, which sets the focus widget.
    observation->handler = sp_observe_signal("window_observation.responder", SP_OBSERVE_RECORD, window, "set-focus",
        G_CALLBACK(focusSet), observation, G_CONNECT_AFTER);
    if (!observation->handler) {
        stopObservation(observation);
        g_free(observation);
        return NULL;
    }
    g_object_set_data(G_OBJECT(window), responderKey, observation);
    return observation;
}

void sp_window_end_responder_observation(void *handle) {
    windowObservation *observation = handle;
    if (!observation) return;
    if (observation->window && g_object_get_data(G_OBJECT(observation->window), responderKey) == observation)
        g_object_set_data(G_OBJECT(observation->window), responderKey, NULL);
    stopObservation(observation);
    g_free(observation);
}

void *sp_window_observe_sheet(GtkWindow *window, sp_window_changed changed, void *context) {
    if (!GTK_IS_WINDOW(window) || !changed) {
        sp_log_error("window facts", "the window or the change of the sheet observation is missing");
        return NULL;
    }
    return newObservation(window, changed, context);
}

void sp_window_end_sheet_observation(void *handle) {
    windowObservation *observation = handle;
    if (!observation) return;
    stopObservation(observation);
    g_free(observation);
}

// The cursor observations that have not ended. The handlers of the cursor belong to the GdkWindow values of the web views, which
// every observation shares, so an observation holds no handler of its own.
static GPtrArray *cursorObservations;
static const char *const cursorWatchKey = "soksak-cursor-watch";

static void cursorChanged(GdkWindow *surface, GParamSpec *property, gpointer data) {
    (void)property;
    (void)data;
    // The window of the change is the GtkWindow that holds the web view in the widget tree.
    GtkWidget *webview = NULL;
    gdk_window_get_user_data(surface, (gpointer *)&webview);
    GtkWidget *toplevel = webview ? gtk_widget_get_toplevel(webview) : NULL;
    if (!GTK_IS_WINDOW(toplevel) || !sp_input_virtual_is(GTK_WINDOW(toplevel))) return;
    // A change may end an observation, so the changes of this window are collected before the first runs.
    GPtrArray *due = g_ptr_array_new();
    for (guint index = 0; index < cursorObservations->len; index++) {
        windowObservation *observation = g_ptr_array_index(cursorObservations, index);
        if (observation->window == GTK_WINDOW(toplevel)) g_ptr_array_add(due, observation);
    }
    for (guint index = 0; index < due->len; index++) {
        windowObservation *observation = g_ptr_array_index(due, index);
        if (g_ptr_array_find(cursorObservations, observation, NULL)) observation->changed(observation->context);
    }
    g_ptr_array_unref(due);
}

// Watches the cursor of the GdkWindow of a realized web view once: WebKitGTK sets the cursor of the page on the GdkWindow of the
// web view (gdk_window_set_cursor), which notifies its property `cursor`.
static void watchCursor(GtkWidget *webview) {
    GdkWindow *surface = gtk_widget_get_window(webview);
    if (!surface || g_object_get_data(G_OBJECT(surface), cursorWatchKey)) return;
    if (sp_observe_signal("window_observation.cursor", SP_OBSERVE_RECORD, surface, "notify::cursor", G_CALLBACK(cursorChanged), NULL,
            0))
        g_object_set_data(G_OBJECT(surface), cursorWatchKey, GINT_TO_POINTER(1));
}

static gboolean webviewRealized(GSignalInvocationHint *hint, guint count, const GValue *values, gpointer data) {
    (void)hint;
    (void)data;
    GtkWidget *widget = count > 0 ? g_value_get_object(&values[0]) : NULL;
    if (WEBKIT_IS_WEB_VIEW(widget)) watchCursor(widget);
    return TRUE;
}

static void watchRealizedWebviews(GtkWidget *widget, gpointer data) {
    (void)data;
    if (WEBKIT_IS_WEB_VIEW(widget) && gtk_widget_get_realized(widget)) watchCursor(widget);
    if (GTK_IS_CONTAINER(widget)) gtk_container_forall(GTK_CONTAINER(widget), watchRealizedWebviews, NULL);
}

void *sp_window_observe_cursor(GtkWindow *window, sp_window_changed changed, void *context) {
    if (!GTK_IS_WINDOW(window) || !changed) {
        sp_log_error("window facts", "the window or the change of the cursor observation is missing");
        return NULL;
    }
    if (!cursorObservations) {
        // The hook sees each web view that is realized later, in any window; a web view realized before is watched below.
        if (!sp_observe_emission_hook("window_observation.webview_realized", SP_OBSERVE_COUNT, WEBKIT_TYPE_WEB_VIEW, "realize",
                webviewRealized, NULL))
            return NULL;
        cursorObservations = g_ptr_array_new();
    }
    watchRealizedWebviews(GTK_WIDGET(window), NULL);
    windowObservation *observation = newObservation(window, changed, context);
    g_ptr_array_add(cursorObservations, observation);
    return observation;
}

void sp_window_end_cursor_observation(void *handle) {
    windowObservation *observation = handle;
    if (!observation) return;
    if (!cursorObservations || !g_ptr_array_remove(cursorObservations, observation)) {
        sp_log_error("window facts", "the end of a cursor observation found no such observation");
        return;
    }
    stopObservation(observation);
    g_free(observation);
}

// An occlusion observation of one window, which the window ends at its destruction.
typedef struct {
    GtkWindow *window;
    gulong destroyed;
    gulong stateChanged;
    bool onScreen;
    sp_window_on_screen_changed changed;
    sp_window_context_release release;
    void *context;
} occlusionObservation;

static GPtrArray *occlusions;
static guint judgeSource;
static const char *const occlusionKey = "soksak-occlusion-observation";

// The X window number of a realized window, 0 for a window without one.
static unsigned long windowNumber(GtkWindow *window) {
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window));
    return surface && GDK_IS_X11_WINDOW(surface) ? gdk_x11_window_get_xid(surface) : 0;
}

// Judges each observed window again and calls the change of each window whose state changed. The record of a change is the event
// native.window.occlusion, which the activity of macOS stores for each window (docs/spec/logging.md#entrances).
static gboolean judge(gpointer data) {
    (void)data;
    judgeSource = 0;
    GPtrArray *due = g_ptr_array_new();
    for (guint index = 0; index < occlusions->len; index++) {
        occlusionObservation *observation = g_ptr_array_index(occlusions, index);
        bool onScreen = sp_window_on_screen(observation->window);
        if (onScreen == observation->onScreen) continue;
        observation->onScreen = onScreen;
        g_ptr_array_add(due, observation);
        char fields[96];
        snprintf(fields, sizeof fields, "{\"window\":%lu,\"visible\":%s}", windowNumber(observation->window),
            onScreen ? "true" : "false");
        sp_event(SP_CLASS_LIFECYCLE, SP_EVENT_INFO, "native.window.occlusion", fields);
    }
    // A change may destroy a window, which ends its observation, so each change runs only while its observation exists.
    for (guint index = 0; index < due->len; index++) {
        occlusionObservation *observation = g_ptr_array_index(due, index);
        if (g_ptr_array_find(occlusions, observation, NULL)) observation->changed(observation->context, observation->onScreen);
    }
    g_ptr_array_unref(due);
    return G_SOURCE_REMOVE;
}

// The changes of one turn of the main context are judged once, after the events of that turn.
static void scheduleJudge(void) {
    if (!judgeSource && occlusions && occlusions->len > 0) judgeSource = g_idle_add(judge, NULL);
}

// The events of the children of the root window: a map, an unmap, a move, a resize, a restack, a reparent or a destruction of a
// window changes what covers the observed windows.
static GdkFilterReturn rootEvent(GdkXEvent *xevent, GdkEvent *event, gpointer data) {
    (void)event;
    (void)data;
    switch (((XEvent *)xevent)->type) {
        case ConfigureNotify:
        case MapNotify:
        case UnmapNotify:
        case DestroyNotify:
        case CirculateNotify:
        case ReparentNotify:
        case GravityNotify:
            scheduleJudge();
            break;
        default:
            break;
    }
    return GDK_FILTER_CONTINUE;
}

static void screenSizeChanged(GdkScreen *screen, gpointer data) {
    (void)screen;
    (void)data;
    scheduleJudge();
}

// Selects the structure events of the children of the root window for this client, keeping the events that GDK already
// selected on it, and filters them. GDK selects no SubstructureNotify on the root window itself, and gdk_window_set_events on the
// root window replaces the mask of X events that GDK selected there, so the mask is read and extended with Xlib.
static bool watchStacking(GtkWindow *window) {
    static bool watched;
    if (watched) return true;
    GdkScreen *screen = gtk_window_get_screen(window);
    GdkWindow *root = gdk_screen_get_root_window(screen);
    if (!GDK_IS_X11_WINDOW(root)) {
        sp_log_error("window occlusion", "the root window is no X11 window");
        return false;
    }
    Display *display = GDK_WINDOW_XDISPLAY(root);
    Window rootNumber = GDK_WINDOW_XID(root);
    XWindowAttributes attributes;
    gdk_x11_display_error_trap_push(gdk_window_get_display(root));
    Status read = XGetWindowAttributes(display, rootNumber, &attributes);
    if (read) XSelectInput(display, rootNumber, attributes.your_event_mask | SubstructureNotifyMask);
    int error = gdk_x11_display_error_trap_pop(gdk_window_get_display(root));
    if (!read || error) {
        char text[96];
        snprintf(text, sizeof text, "the events of the root window cannot be selected: X error %d", error);
        sp_log_error("window occlusion", text);
        return false;
    }
    if (!sp_observe_gdk_filter("window_observation.stacking", SP_OBSERVE_COUNT, root,
            "the structure events of the children of the root window", rootEvent, NULL))
        return false;
    if (!sp_observe_signal("window_observation.screen_size", SP_OBSERVE_RECORD, screen, "size-changed",
            G_CALLBACK(screenSizeChanged), NULL, 0))
        return false;
    watched = true;
    return true;
}

static void endOcclusion(occlusionObservation *observation) {
    g_ptr_array_remove(occlusions, observation);
    if (observation->window) {
        g_signal_handler_disconnect(observation->window, observation->destroyed);
        g_signal_handler_disconnect(observation->window, observation->stateChanged);
        g_object_set_data(G_OBJECT(observation->window), occlusionKey, NULL);
    }
    observation->release(observation->context);
    g_free(observation);
}

static void occlusionWindowDestroyed(GtkWidget *widget, gpointer data) {
    (void)widget;
    occlusionObservation *observation = data;
    endOcclusion(observation);
}

static gboolean windowStateChanged(GtkWidget *widget, GdkEventWindowState *event, gpointer data) {
    (void)widget;
    (void)event;
    (void)data;
    scheduleJudge();
    return FALSE;
}

bool sp_window_observe_occlusion(GtkWindow *window, sp_window_on_screen_changed changed, sp_window_context_release release,
    void *context) {
    if (!GTK_IS_WINDOW(window) || !changed || !release) {
        sp_log_error("window occlusion", "the window, the change or the release of the occlusion observation is missing");
        return false;
    }
    if (!watchStacking(window)) return false;
    if (!occlusions) occlusions = g_ptr_array_new();
    occlusionObservation *existing = g_object_get_data(G_OBJECT(window), occlusionKey);
    if (existing) endOcclusion(existing);
    occlusionObservation *observation = g_new0(occlusionObservation, 1);
    observation->window = window;
    observation->changed = changed;
    observation->release = release;
    observation->context = context;
    observation->onScreen = sp_window_on_screen(window);
    // The destruction ends the observation, so the observation never outlives the window and needs no weak pointer.
    observation->destroyed = sp_observe_signal("window_observation.occlusion_destroy", SP_OBSERVE_RECORD, window, "destroy",
        G_CALLBACK(occlusionWindowDestroyed), observation, 0);
    observation->stateChanged = observation->destroyed ? sp_observe_signal("window_observation.window_state", SP_OBSERVE_RECORD,
        window, "window-state-event", G_CALLBACK(windowStateChanged), observation, G_CONNECT_AFTER) : 0;
    if (!observation->stateChanged) {
        if (observation->destroyed) g_signal_handler_disconnect(window, observation->destroyed);
        g_free(observation);
        return false;
    }
    g_object_set_data(G_OBJECT(window), occlusionKey, observation);
    g_ptr_array_add(occlusions, observation);
    return true;
}

// A scale observation of one window, which the window ends at its destruction.
typedef struct {
    GtkWindow *window;
    gulong destroyed;
    gulong scaleChanged;
    sp_window_scale_changed changed;
    sp_window_context_release release;
    void *context;
} scaleObservation;

static void scaleNotified(GObject *object, GParamSpec *property, gpointer data) {
    (void)object;
    (void)property;
    scaleObservation *observation = data;
    observation->changed(observation->context, gtk_widget_get_scale_factor(GTK_WIDGET(observation->window)));
}

static void scaleWindowDestroyed(GtkWidget *widget, gpointer data) {
    (void)widget;
    scaleObservation *observation = data;
    g_signal_handler_disconnect(observation->window, observation->destroyed);
    g_signal_handler_disconnect(observation->window, observation->scaleChanged);
    observation->release(observation->context);
    g_free(observation);
}

bool sp_window_observe_scale(GtkWindow *window, sp_window_scale_changed changed, sp_window_context_release release, void *context) {
    if (!GTK_IS_WINDOW(window) || !changed || !release) {
        sp_log_error("window scale", "the window, the change or the release of the scale observation is missing");
        return false;
    }
    scaleObservation *observation = g_new0(scaleObservation, 1);
    observation->window = window;
    observation->changed = changed;
    observation->release = release;
    observation->context = context;
    // The destruction ends the observation, so the observation never outlives the window and needs no weak pointer.
    observation->destroyed = sp_observe_signal("window_observation.scale_destroy", SP_OBSERVE_RECORD, window, "destroy",
        G_CALLBACK(scaleWindowDestroyed), observation, 0);
    observation->scaleChanged = observation->destroyed ? sp_observe_signal("window_observation.scale", SP_OBSERVE_RECORD, window,
        "notify::scale-factor", G_CALLBACK(scaleNotified), observation, 0) : 0;
    if (!observation->scaleChanged) {
        if (observation->destroyed) g_signal_handler_disconnect(window, observation->destroyed);
        g_free(observation);
        return false;
    }
    return true;
}
