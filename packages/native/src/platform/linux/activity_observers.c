// The activity of the application and of its windows on GTK (activity_observers.h, docs/spec/hosts.md#linux-state).
#include "activity_observers.h"

#include <gdk/gdkx.h>
#include <gtk/gtk.h>
#include <json-glib/json-glib.h>
#include <stdatomic.h>
#include <stdbool.h>

#include "application_log.h"
#include "event_ring.h"
#include "input_virtual.h"
#include "observe_glib.h"

static void emit(uint8_t eventClass, const char *name, JsonBuilder *builder) {
    JsonNode *root = json_builder_get_root(builder);
    char *fields = json_to_string(root, FALSE);
    // events: forwarded
    sp_event(eventClass, SP_EVENT_INFO, name, fields);
    g_free(fields);
    json_node_unref(root);
}

static void emitEmpty(uint8_t eventClass, const char *name) {
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_end_object(builder);
    emit(eventClass, name, builder);
    g_object_unref(builder);
}

// The fields of a window event: the X window number and the type of the focus widget, the first responder of the facts.
static void emitWindow(const char *name, GtkWindow *window) {
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window));
    GtkWidget *focus = gtk_window_get_focus(window);
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "window");
    json_builder_add_int_value(builder, surface && GDK_IS_X11_WINDOW(surface) ? (gint64)gdk_x11_window_get_xid(surface) : 0);
    json_builder_set_member_name(builder, "first_responder");
    json_builder_add_string_value(builder, focus ? G_OBJECT_TYPE_NAME(focus) : "");
    json_builder_end_object(builder);
    emit(SP_CLASS_LIFECYCLE, name, builder);
    g_object_unref(builder);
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
    bool active = sp_input_virtual_real_active();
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
    g_object_unref(builder);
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
    emitWindow(event->in ? "native.window.key" : "native.window.resign_key", GTK_WINDOW(widget));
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

static gboolean windowStateChanged(GSignalInvocationHint *hint, guint count, const GValue *values, gpointer data) {
    (void)hint;
    (void)data;
    GtkWidget *widget = count >= 2 ? g_value_get_object(&values[0]) : NULL;
    GdkEventWindowState *event = count >= 2 ? g_value_get_boxed(&values[1]) : NULL;
    if (!GTK_IS_WINDOW(widget) || !event || !(event->changed_mask & GDK_WINDOW_STATE_ICONIFIED)) return TRUE;
    // events: native.window.miniaturized, native.window.deminiaturized
    emitWindow(event->new_window_state & GDK_WINDOW_STATE_ICONIFIED ? "native.window.miniaturized" : "native.window.deminiaturized",
        GTK_WINDOW(widget));
    return TRUE;
}

static void screenChanged(GdkScreen *screen, gpointer data) {
    (void)screen;
    (void)data;
    // events: native.screen.changed
    emitEmpty(SP_CLASS_LIFECYCLE, "native.screen.changed");
}

static void keysChanged(GdkKeymap *keymap, gpointer data) {
    (void)keymap;
    (void)data;
    // events: native.input.source_changed
    emitEmpty(SP_CLASS_INPUT, "native.input.source_changed");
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
    applicationActive = sp_input_virtual_real_active();
    // Each registration that the entrance refuses stores native.observe.failed, and the others still record their activity.
    bool focusIn =
        sp_observe_emission_hook("activity.window_focus", SP_OBSERVE_STORED, GTK_TYPE_WIDGET, "focus-in-event", focusChanged, NULL);
    bool focusOut =
        sp_observe_emission_hook("activity.window_focus", SP_OBSERVE_STORED, GTK_TYPE_WIDGET, "focus-out-event", focusChanged, NULL);
    bool unmap = sp_observe_emission_hook("activity.window_unmap", SP_OBSERVE_COUNT, GTK_TYPE_WIDGET, "unmap", windowUnmapped, NULL);
    // The judgment of the active state counts each activation; the count exists only when the hooks that start a judgment exist.
    bool counted = sp_observe_counter(activationSource, SP_OBSERVE_STORED, "the activation of the application");
    if (focusIn && focusOut && unmap && counted) atomic_store_explicit(&activationRegistered, true, memory_order_release);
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
