// The activity of the application and of its windows is recorded as events of the ring (docs/spec/logging.md#entrances): the X
// server focuses the windows of the check, and the check gives GTK the state event and the signals of the screen and the keymap
// that GDK makes from the events of the X server, which the X server of a check without a window manager does not send.
#include "host_api_events.h"
#include "host_api_system.h"
#include "observe.h"
#include "support/event_wait.h"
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

// Asks the X server to focus window, as a window manager does, so GDK reads the focus change from the X server.
static void focusByServer(GtkWindow *window) {
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window));
    XSetInputFocus(GDK_WINDOW_XDISPLAY(surface), GDK_WINDOW_XID(surface), RevertToNone, CurrentTime);
    eventWait("the focus of the window by the X server", active, window);
}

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

int main(int argc, char **argv) {
    check(testRecordsStoreEverything(), "the policy that stores every level of every class is accepted", NULL);
    mainWindowStart(&argc, &argv);
    mainWindow first = mainWindowCreate(0, 0, 200, 150, "<body></body>");
    mainWindow second = mainWindowCreate(300, 0, 200, 150, "<body></body>");
    gtk_widget_show(GTK_WIDGET(first.window));
    gtk_widget_show(GTK_WIDGET(second.window));
    mainWindowWaitLoaded(first);
    mainWindowWaitLoaded(second);
    check(!main_sp_application_active(), "an application whose windows the X server does not focus is not active", NULL);

    main_sp_observe_activity();
    main_sp_observe_activity();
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

    testRecordsClear();
    focusByServer(second.window);
    settle();
    check(countOf("native.window.resign_key") == 1 && countOf("native.window.key") == 1,
        "a focus move between two windows records the resign of one and the key of the other", NULL);
    check(countOf("native.app.deactivated") == 0 && countOf("native.app.activated") == 0,
        "a focus move between two windows of the application leaves the application active", NULL);

    testRecordsClear();
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(second.window));
    XSetInputFocus(GDK_WINDOW_XDISPLAY(surface), PointerRoot, RevertToNone, CurrentTime);
    eventWait("the deactivation of the application", recorded, "native.app.deactivated");
    const test_record *deactivated = testRecordFind("native.app.deactivated", NULL, NULL);
    check(JSON_NODE_HOLDS_NULL(json_object_get_member(deactivated->object, "frontmost_pid")) &&
              JSON_NODE_HOLDS_NULL(json_object_get_member(deactivated->object, "frontmost_bundle")),
        "the deactivation names no frontmost process, because the X server names none", deactivated->fields);
    check(!main_sp_application_active(), "the application is not active once the X server focuses no window of it", NULL);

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
