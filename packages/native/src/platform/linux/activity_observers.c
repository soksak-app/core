// The activity of the application and of its windows on GTK (activity_observers.h, docs/spec/hosts.md#linux-state).
#include "activity_observers.h"

#include <X11/extensions/XInput2.h>
#include <gdk/gdkx.h>
#include <gtk/gtk.h>
#include <json-glib/json-glib.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>

#include "application_log.h"
#include "event_ring.h"
#include "observe_glib.h"
#include "window_facts.h"
#include "window_facts_linux.h"

// Stores the event with the fields that the builder holds, and releases the builder.
static void emit(uint8_t eventClass, const char *name, JsonBuilder *builder) {
    JsonNode *root = json_builder_get_root(builder);
    char *fields = json_to_string(root, FALSE);
    // events: forwarded
    sp_event(eventClass, SP_EVENT_INFO, name, fields);
    g_free(fields);
    json_node_unref(root);
    g_object_unref(builder);
}

// The fields of an event that has none.
static JsonBuilder *emptyFields(void) {
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_end_object(builder);
    return builder;
}

// The fields of a window event: the X window number and the type of the focus widget, the first responder of the facts.
static JsonBuilder *windowFields(GtkWindow *window) {
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window));
    GtkWidget *focus = gtk_window_get_focus(window);
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "window");
    json_builder_add_int_value(builder, surface && GDK_IS_X11_WINDOW(surface) ? (gint64)gdk_x11_window_get_xid(surface) : 0);
    json_builder_set_member_name(builder, "first_responder");
    json_builder_add_string_value(builder, focus ? G_OBJECT_TYPE_NAME(focus) : "");
    json_builder_end_object(builder);
    return builder;
}

// The active state of the application that the last judgment recorded, and the pending judgment.
static bool applicationActive;
static guint judgeSource;

// The source that counts each activation of the application, which the window facts report (window_facts.h).
static const char *const activationSource = "activity.app.activated";
static _Atomic bool activationRegistered;

bool sp_activity_activation_registered(void) { return atomic_load_explicit(&activationRegistered, memory_order_acquire); }

// Records the change of the active state of the application. The X server names no application that it focuses, so the
// activation names the process 0 and the empty bundle, and the deactivation names no frontmost process.
static gboolean judgeActive(gpointer data) {
    (void)data;
    // The X server makes the focus out of one toplevel and the focus in of the next in one request, yet GDK can dispatch the focus
    // out before it read the focus in, and a judgment between them would record a deactivation and an activation. The server
    // sends every event of the requests before a round trip ahead of its reply, so the judgment waits until GDK dispatched them.
    GdkDisplay *display = gdk_display_get_default();
    if (display) {
        gdk_display_sync(display);
        if (gdk_display_has_pending(display)) return G_SOURCE_CONTINUE;
    }
    judgeSource = 0;
    bool active = sp_application_active();
    if (active == applicationActive) return G_SOURCE_REMOVE;
    applicationActive = active;
    if (active) sp_observe_delivered(activationSource);
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    if (active) {
        json_builder_set_member_name(builder, "previous_pid");
        json_builder_add_int_value(builder, 0);
        json_builder_set_member_name(builder, "previous_bundle");
        json_builder_add_string_value(builder, "");
    } else {
        json_builder_set_member_name(builder, "frontmost_pid");
        json_builder_add_null_value(builder);
        json_builder_set_member_name(builder, "frontmost_bundle");
        json_builder_add_null_value(builder);
    }
    json_builder_end_object(builder);
    // events: native.app.activated, native.app.deactivated
    emit(SP_CLASS_LIFECYCLE, active ? "native.app.activated" : "native.app.deactivated", builder);
    return G_SOURCE_REMOVE;
}

// The X server moves the focus from one toplevel to another with a focus out and a focus in, so the active state of the
// application is judged once after GDK dispatched the events that the server sent, and a move between two windows of the
// application changes nothing.
static void scheduleJudge(void) {
    if (!judgeSource) judgeSource = g_idle_add(judgeActive, NULL);
}

// The focus change of a toplevel: GTK makes the toplevel active at a focus in and inactive at a focus out, in the default handler
// that runs after this hook.
static gboolean focusChanged(GSignalInvocationHint *hint, guint count, const GValue *values, gpointer data) {
    (void)hint;
    (void)data;
    GtkWidget *widget = count >= 2 ? g_value_get_object(&values[0]) : NULL;
    GdkEventFocus *event = count >= 2 ? g_value_get_boxed(&values[1]) : NULL;
    if (!GTK_IS_WINDOW(widget) || !event) return TRUE;
    // events: native.window.key, native.window.resign_key
    emit(SP_CLASS_LIFECYCLE, event->in ? "native.window.key" : "native.window.resign_key", windowFields(GTK_WINDOW(widget)));
    scheduleJudge();
    return TRUE;
}

// A toplevel that is unmapped while it is active hears no focus out of the X server.
static gboolean windowUnmapped(GSignalInvocationHint *hint, guint count, const GValue *values, gpointer data) {
    (void)hint;
    (void)data;
    GtkWidget *widget = count >= 1 ? g_value_get_object(&values[0]) : NULL;
    if (GTK_IS_WINDOW(widget)) scheduleJudge();
    return TRUE;
}

// The source of the focus changes of the foreign top-level windows and of the hook that selects them.
static const char *const topFocusSource = "activity.top_focus";

// The major opcode of the X Input extension, whose focus events GDK selects for GDK_FOCUS_CHANGE_MASK.
static int inputOpcode;

// A focus change of a foreign top-level window, which the X server sends to the client that selected it on that window. GTK hears
// none, because no GtkWindow of the application is that window. GDK selects GDK_FOCUS_CHANGE_MASK of gdk_window_set_events as
// XI_FocusIn and XI_FocusOut of XInput2, and the core FocusIn and FocusOut only for a toplevel of its own.
static GdkFilterReturn topFocusChanged(GdkXEvent *xevent, GdkEvent *event, gpointer data) {
    (void)event;
    (void)data;
    const XEvent *x = xevent;
    if (x->type == GenericEvent && x->xcookie.extension == inputOpcode &&
        (x->xcookie.evtype == XI_FocusIn || x->xcookie.evtype == XI_FocusOut))
        scheduleJudge();
    return GDK_FILTER_CONTINUE;
}

// The data key that marks a GdkWindow of a foreign top-level window whose focus changes the observers select.
static const char *const topFocusKey = "sp-activity-top-focus";

// Selects the focus changes of the foreign top-level window of window, a GtkWindow around a foreign GdkWindow such as a container
// in the window of GPUI, on the connection of GDK, and judges the active state once, because the focus could change before the
// selection. The X server sends the focus changes of a window only to the clients that selected them on it, and the input focus of
// an application without a window manager moves without a change of _NET_ACTIVE_WINDOW. GDK keeps the GdkWindow of an X window in
// its table and returns it again, so each top-level window is selected once; the structure events make GDK forget the GdkWindow at
// the destroy of the X window, so a later window with the same number is selected again.
static void watchTopFocus(GtkWindow *window) {
    GdkWindow *native = gtk_widget_get_window(GTK_WIDGET(window));
    if (native == NULL || gdk_window_get_window_type(native) != GDK_WINDOW_FOREIGN) return;
    uint32_t top = 0;
    char *failure = NULL;
    if (!sp_window_foreign_top(window, &top, &failure)) {
        sp_log_error("activity", failure);
        free(failure);
        return;
    }
    GdkDisplay *display = gdk_window_get_display(native);
    int event = 0, error = 0;
    if (inputOpcode == 0 && !XQueryExtension(GDK_DISPLAY_XDISPLAY(display), "XInputExtension", &inputOpcode, &event, &error)) {
        sp_log_error("activity", "the X server has no X Input extension, whose focus events GDK selects");
        return;
    }
    GdkWindow *surface = gdk_x11_window_foreign_new_for_display(display, top);
    if (surface == NULL) {
        char text[96];
        snprintf(text, sizeof text, "GDK made no window for the top-level window 0x%x", top);
        sp_log_error("activity", text);
        return;
    }
    if (g_object_get_data(G_OBJECT(surface), topFocusKey) == NULL) {
        // The event mask of a connection belongs to that connection, so the selection changes no mask of the framework.
        gdk_window_set_events(surface, gdk_window_get_events(surface) | GDK_FOCUS_CHANGE_MASK | GDK_STRUCTURE_MASK);
        if (sp_observe_gdk_filter(topFocusSource, SP_OBSERVE_COUNT, surface, "the focus changes of a foreign top-level window",
                topFocusChanged, NULL))
            g_object_set_data(G_OBJECT(surface), topFocusKey, GINT_TO_POINTER(1));
        scheduleJudge();
    }
    g_object_unref(surface);
}

// A GtkWindow that is mapped is realized, so the GdkWindow of a GtkWindow around a foreign window exists then.
static gboolean windowMapped(GSignalInvocationHint *hint, guint count, const GValue *values, gpointer data) {
    (void)hint;
    (void)data;
    GtkWidget *widget = count >= 1 ? g_value_get_object(&values[0]) : NULL;
    if (GTK_IS_WINDOW(widget)) watchTopFocus(GTK_WINDOW(widget));
    return TRUE;
}

static gboolean windowStateChanged(GSignalInvocationHint *hint, guint count, const GValue *values, gpointer data) {
    (void)hint;
    (void)data;
    GtkWidget *widget = count >= 2 ? g_value_get_object(&values[0]) : NULL;
    GdkEventWindowState *event = count >= 2 ? g_value_get_boxed(&values[1]) : NULL;
    if (!GTK_IS_WINDOW(widget) || !event || !(event->changed_mask & GDK_WINDOW_STATE_ICONIFIED)) return TRUE;
    // events: native.window.miniaturized, native.window.deminiaturized
    emit(SP_CLASS_LIFECYCLE, event->new_window_state & GDK_WINDOW_STATE_ICONIFIED ? "native.window.miniaturized" : "native.window.deminiaturized",
        windowFields(GTK_WINDOW(widget)));
    return TRUE;
}

static void screenChanged(GdkScreen *screen, gpointer data) {
    (void)screen;
    (void)data;
    emit(SP_CLASS_LIFECYCLE, "native.screen.changed", emptyFields());
}

static void keysChanged(GdkKeymap *keymap, gpointer data) {
    (void)keymap;
    (void)data;
    emit(SP_CLASS_INPUT, "native.input.source_changed", emptyFields());
}

// Observes the changes of the screen and of the keymap of its display.
static void observeScreen(GdkScreen *screen) {
    sp_observe_signal("activity.screen", SP_OBSERVE_STORED, screen, "monitors-changed", G_CALLBACK(screenChanged), NULL, 0);
    sp_observe_signal("activity.screen", SP_OBSERVE_STORED, screen, "size-changed", G_CALLBACK(screenChanged), NULL, 0);
    // GDK announces a new keyboard layout or a new keymap of the X server with `keys-changed`.
    sp_observe_signal("activity.input_source", SP_OBSERVE_STORED, gdk_keymap_get_for_display(gdk_screen_get_display(screen)),
        "keys-changed", G_CALLBACK(keysChanged), NULL, 0);
}

// The handler that waits for the default display, while no display is open at the installation.
static gulong displayHandler;

static void defaultDisplayChanged(GdkDisplayManager *manager, GParamSpec *spec, gpointer data) {
    (void)spec;
    (void)data;
    GdkScreen *screen = gdk_screen_get_default();
    if (!screen) return;
    g_signal_handler_disconnect(manager, displayHandler);
    displayHandler = 0;
    observeScreen(screen);
}

void sp_observe_activity(void) {
    static bool installed;
    if (installed) return;
    installed = true;
    applicationActive = sp_application_active();
    // Each registration that the entrance refuses stores native.observe.failed, and the others still record their activity.
    bool focusIn =
        sp_observe_emission_hook("activity.window_focus", SP_OBSERVE_STORED, GTK_TYPE_WIDGET, "focus-in-event", focusChanged, NULL);
    bool focusOut =
        sp_observe_emission_hook("activity.window_focus", SP_OBSERVE_STORED, GTK_TYPE_WIDGET, "focus-out-event", focusChanged, NULL);
    bool unmap = sp_observe_emission_hook("activity.window_unmap", SP_OBSERVE_COUNT, GTK_TYPE_WIDGET, "unmap", windowUnmapped, NULL);
    bool map = sp_observe_emission_hook(topFocusSource, SP_OBSERVE_COUNT, GTK_TYPE_WIDGET, "map", windowMapped, NULL);
    // The judgment of the active state counts each activation; the count exists only when the hooks that start a judgment exist.
    bool counted = sp_observe_counter(activationSource, SP_OBSERVE_STORED, "the activation of the application");
    if (focusIn && focusOut && unmap && map && counted) atomic_store_explicit(&activationRegistered, true, memory_order_release);
    // A GtkWindow that was mapped before the installation is observed now.
    GList *toplevels = gtk_window_list_toplevels();
    for (GList *item = toplevels; item != NULL; item = item->next) {
        if (gtk_widget_get_mapped(item->data)) watchTopFocus(item->data);
    }
    g_list_free(toplevels);
    sp_observe_emission_hook("activity.window_state", SP_OBSERVE_STORED, GTK_TYPE_WIDGET, "window-state-event", windowStateChanged,
        NULL);
    GdkScreen *screen = gdk_screen_get_default();
    if (screen) {
        observeScreen(screen);
        return;
    }
    // A host installs the observers after its first policy, which can come before its framework opens the display; GDK announces the
    // display that GTK opens as the default display of its display manager.
    GdkDisplayManager *manager = gdk_display_manager_get();
    displayHandler = sp_observe_signal("activity.display", SP_OBSERVE_RECORD, manager, "notify::default-display",
        G_CALLBACK(defaultDisplayChanged), NULL, 0);
}
