// The activity of the application and of its windows is recorded as events of the ring (docs/spec/logging.md#entrances): the X
// server focuses the windows of the check, and the check gives GTK the state event and the signals of the screen and the keymap
// that GDK makes from the events of the X server, which the X server of a check without a window manager does not send. The check
// installs the observers before GTK opens the display, as the Go host does in Prepare before Wails runs its application. A
// top-level window that a client of its own creates holds a container of the application, as GPUI holds the containers that wry
// makes (support/foreign_window.h).
#include "activity_observers.h"
#include "host_api_events.h"
#include "host_api_system.h"
#include "main_thread_linux.h"
#include "observe.h"
#include "window_facts.h"
#include "support/event_wait.h"
#include "support/foreign_window.h"
#include "support/main_window.h"
#include "support/records.h"

#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "(no detail)");
    if (!passed) failures++;
}

static bool recorded(void *name) { return testRecordFind(name, NULL, NULL) != NULL; }

static bool active(void *window) { return gtk_window_is_active(window); }

// The number of records named name in the list of the check.
static int countOf(const char *name) {
    testRecordsDrain();
    int count = 0;
    for (guint index = 0; index < testRecords->len; index++) {
        const test_record *record = g_ptr_array_index(testRecords, index);
        if (strcmp(record->name, name) == 0) count++;
    }
    return count;
}

// The names of the records in the list of the check, in their order, as the detail of a failed check; g_free frees it.
static char *recordOrder(void) {
    testRecordsDrain();
    GString *order = g_string_new(NULL);
    for (guint index = 0; index < testRecords->len; index++) {
        const test_record *record = g_ptr_array_index(testRecords, index);
        if (!g_str_has_prefix(record->name, "native.app.") && !g_str_has_prefix(record->name, "native.window.")) continue;
        g_string_append_printf(order, "%s%s %s", order->len ? ", " : "", record->name, record->fields);
    }
    return g_string_free(order, FALSE);
}

// Asks the X server to focus window, as a window manager does, so GDK reads the focus change from the X server.
static void focusByServer(GtkWindow *window) {
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window));
    XSetInputFocus(GDK_WINDOW_XDISPLAY(surface), GDK_WINDOW_XID(surface), RevertToNone, CurrentTime);
    eventWait("the focus of the window by the X server", active, window);
}

// The activationObservation member of the window facts of window: whether the activation observer is installed and the count of
// the activations as a canonical decimal string.
static bool observationOf(GtkWindow *window, bool *registered, char **count) {
    char *text = sp_window_facts(window, gtk_bin_get_child(GTK_BIN(window)));
    if (!text) return false;
    JsonParser *parser = json_parser_new();
    bool parsed = json_parser_load_from_data(parser, text, -1, NULL) && JSON_NODE_HOLDS_OBJECT(json_parser_get_root(parser));
    JsonObject *facts = parsed ? json_node_get_object(json_parser_get_root(parser)) : NULL;
    JsonNode *member = facts && json_object_has_member(facts, "activationObservation")
        ? json_object_get_member(facts, "activationObservation") : NULL;
    JsonObject *observation = member && JSON_NODE_HOLDS_OBJECT(member) ? json_node_get_object(member) : NULL;
    JsonNode *flag = observation && json_object_has_member(observation, "registered")
        ? json_object_get_member(observation, "registered") : NULL;
    JsonNode *number = observation && json_object_has_member(observation, "count")
        ? json_object_get_member(observation, "count") : NULL;
    bool found = flag && JSON_NODE_HOLDS_VALUE(flag) && json_node_get_value_type(flag) == G_TYPE_BOOLEAN && number &&
                 JSON_NODE_HOLDS_VALUE(number) && json_node_get_value_type(number) == G_TYPE_STRING;
    if (found) {
        *registered = json_node_get_boolean(flag);
        *count = g_strdup(json_node_get_string(number));
    }
    g_object_unref(parser);
    sp_facts_free(text);
    return found;
}

static void direct(sp_main_thread_task task, void *context) { task(context); }

static gint64 windowNumber(GtkWindow *window) { return (gint64)GDK_WINDOW_XID(gtk_widget_get_window(GTK_WIDGET(window))); }

// Waits until a turn of the default main context ran every source that was ready, so the judgment of the active state ran.
static bool idleRan(void *flag) { return *(bool *)flag; }
static gboolean markIdle(gpointer flag) {
    *(bool *)flag = true;
    return G_SOURCE_REMOVE;
}
static void settle(void) {
    bool ran = false;
    g_idle_add_full(G_PRIORITY_LOW, markIdle, &ran, NULL);
    eventWait("a turn of the main context after the judgment", idleRan, &ran);
}

// Opens a connection of another client of the X server.
static Display *openClient(const char *who) {
    Display *client = XOpenDisplay(NULL);
    if (!client) {
        fprintf(stderr, "FAIL: %s opens no connection to the X server\n", who);
        exit(1);
    }
    return client;
}

// Asks the X server, through the connection of client, to focus window, and waits until the judgment of the active state that the
// focus change starts ran. The server sent the focus events of the request before its reply to the round trip of client, and GDK
// reads them at the round trip of its own connection.
static void focusByClient(Display *client, Window window) {
    XSetInputFocus(client, window, RevertToNone, CurrentTime);
    XSync(client, False);
    XSync(GDK_DISPLAY_XDISPLAY(gdk_display_get_default()), False);
    settle();
}

int main(int argc, char **argv) {
    check(testRecordsStoreEverything(), "the policy that stores every level of every class is accepted", NULL);
    check(!sp_activity_activation_registered(), "the activation observer is not registered before the installation", NULL);
    hostInstallMainThread(direct, direct);
    gdk_set_allowed_backends("x11");
    main_sp_observe_activity();
    main_sp_observe_activity();
    check(sp_activity_activation_registered(), "the installation before GTK opens the display registers the activation observer",
        NULL);
    check(!testRecordFind("native.observe.registered", "source", "activity.screen") &&
              !testRecordFind("native.record.error", NULL, NULL),
        "the observers of the screen wait for the display without an error", NULL);
    mainWindowStart(&argc, &argv);
    check(testRecordFind("native.observe.registered", "source", "activity.screen") &&
              testRecordFind("native.observe.registered", "source", "activity.input_source"),
        "the observers of the screen and of the keymap register once GTK opened the display", NULL);
    mainWindow first = mainWindowCreate(0, 0, 200, 150, "<body></body>");
    mainWindow second = mainWindowCreate(300, 0, 200, 150, "<body></body>");
    gtk_widget_show(GTK_WIDGET(first.window));
    gtk_widget_show(GTK_WIDGET(second.window));
    mainWindowWaitLoaded(first);
    mainWindowWaitLoaded(second);
    check(!main_sp_application_active(), "an application whose windows the X server does not focus is not active", NULL);
    bool registered = false;
    char *before = NULL;
    check(observationOf(first.window, &registered, &before) && registered &&
              strcmp(before, "0") == 0 && sp_observe_count("activity.app.activated") == 0,
        "the window facts give the registered activation observer and the count 0 before an activation", before);
    testRecordsClear();

    focusByServer(first.window);
    eventWait("the activation of the application", recorded, "native.app.activated");
    check(main_sp_application_active(), "the application is active while the X server focuses a window of it", NULL);
    const test_record *activated = testRecordFind("native.app.activated", NULL, NULL);
    check(json_object_get_int_member(activated->object, "previous_pid") == 0 &&
              strcmp(testRecordString(activated, "previous_bundle"), "") == 0,
        "the activation names the process 0 and the empty bundle, because the X server names no application before it",
        activated->fields);
    const test_record *key = testRecordFind("native.window.key", NULL, NULL);
    check(key && json_object_get_int_member(key->object, "window") == windowNumber(first.window) &&
              testRecordString(key, "first_responder") != NULL,
        "the focus of a window records native.window.key with the X window and its first responder", key ? key->fields : NULL);
    char *after = NULL;
    check(observationOf(first.window, &registered, &after) && registered && strcmp(after, "1") == 0 &&
              sp_observe_count("activity.app.activated") == 1,
        "an activation counts once in the activation observation of the window facts", after);
    g_free(before);
    g_free(after);

    testRecordsClear();
    focusByServer(second.window);
    settle();
    char *moved = recordOrder();
    check(countOf("native.window.resign_key") == 1 && countOf("native.window.key") == 1,
        "a focus move between two windows records the resign of one and the key of the other", moved);
    check(countOf("native.app.deactivated") == 0 && countOf("native.app.activated") == 0,
        "a focus move between two windows of the application leaves the application active", moved);
    g_free(moved);

    testRecordsClear();
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(second.window));
    XSetInputFocus(GDK_WINDOW_XDISPLAY(surface), PointerRoot, RevertToNone, CurrentTime);
    eventWait("the deactivation of the application", recorded, "native.app.deactivated");
    const test_record *deactivated = testRecordFind("native.app.deactivated", NULL, NULL);
    check(JSON_NODE_HOLDS_NULL(json_object_get_member(deactivated->object, "frontmost_pid")) &&
              JSON_NODE_HOLDS_NULL(json_object_get_member(deactivated->object, "frontmost_bundle")),
        "the deactivation names no frontmost process, because the X server names none", deactivated->fields);
    check(!main_sp_application_active(), "the application is not active once the X server focuses no window of it", NULL);

    // The top-level window of a framework, which a client of its own creates and maps, as GPUI does, holds a container of the
    // application, and another client is another application.
    Display *framework = openClient("the client of the framework");
    Window top = XCreateSimpleWindow(framework, DefaultRootWindow(framework), 600, 0, 300, 200, 0, 0, 0);
    XMapWindow(framework, top);
    XSync(framework, False);
    mainWindow contained = mainWindowCreate(0, 0, 300, 200, "<body></body>");
    foreignContainer(contained.window, top, 0, 0, 300, 200);
    Display *application = openClient("the client of another application");
    Window foreign = XCreateSimpleWindow(application, DefaultRootWindow(application), 0, 400, 200, 150, 0, 0, 0);
    XMapWindow(application, foreign);
    XSync(application, False);
    settle();

    testRecordsClear();
    focusByClient(framework, top);
    char *order = recordOrder();
    check(countOf("native.app.activated") == 1 && countOf("native.app.deactivated") == 0,
        "the input focus that moves to the foreign top-level window records the activation", order);
    g_free(order);
    check(main_sp_application_active(), "the application is active while the X server focuses its foreign top-level window", NULL);

    testRecordsClear();
    focusByClient(application, foreign);
    order = recordOrder();
    check(countOf("native.app.deactivated") == 1 && countOf("native.app.activated") == 0,
        "the input focus that moves from the foreign top-level window to another application records the deactivation", order);
    g_free(order);

    testRecordsClear();
    focusByClient(framework, top);
    order = recordOrder();
    check(countOf("native.app.activated") == 1 && countOf("native.app.deactivated") == 0,
        "the input focus that moves from another application to the foreign top-level window records the activation", order);
    g_free(order);

    testRecordsClear();
    focusByServer(first.window);
    settle();
    order = recordOrder();
    check(countOf("native.app.activated") == 0 && countOf("native.app.deactivated") == 0,
        "the input focus that moves from the foreign top-level window to a window of the application leaves it active", order);
    g_free(order);

    testRecordsClear();
    focusByClient(application, foreign);
    order = recordOrder();
    check(countOf("native.app.deactivated") == 1, "the input focus that moves to another application records the deactivation", order);
    g_free(order);
    foreignContainerEnd(contained.window);
    XDestroyWindow(application, foreign);
    XCloseDisplay(application);
    XDestroyWindow(framework, top);
    XCloseDisplay(framework);

    testRecordsClear();
    GdkEvent *state = gdk_event_new(GDK_WINDOW_STATE);
    state->window_state.window = g_object_ref(gtk_widget_get_window(GTK_WIDGET(first.window)));
    state->window_state.changed_mask = GDK_WINDOW_STATE_ICONIFIED;
    state->window_state.new_window_state = GDK_WINDOW_STATE_ICONIFIED;
    gtk_main_do_event(state);
    state->window_state.new_window_state = 0;
    gtk_main_do_event(state);
    gdk_event_free(state);
    const test_record *miniaturized = testRecordFind("native.window.miniaturized", NULL, NULL);
    check(miniaturized && json_object_get_int_member(miniaturized->object, "window") == windowNumber(first.window) &&
              testRecordFind("native.window.deminiaturized", NULL, NULL),
        "the iconified state of a window records native.window.miniaturized and native.window.deminiaturized", NULL);

    testRecordsClear();
    GdkScreen *screen = gdk_screen_get_default();
    g_signal_emit_by_name(screen, "size-changed");
    g_signal_emit_by_name(screen, "monitors-changed");
    g_signal_emit_by_name(gdk_keymap_get_for_display(gdk_screen_get_display(screen)), "keys-changed");
    check(countOf("native.screen.changed") == 2 && countOf("native.input.source_changed") == 1,
        "a change of the screen records native.screen.changed and a change of the keymap native.input.source_changed", NULL);
    check(sp_observe_count("activity.window_focus") >= 4, "the focus changes count as deliveries of their source", NULL);

    mainWindowEnd();
    return failures ? 1 : 0;
}
