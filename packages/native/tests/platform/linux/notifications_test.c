// The system notifications of Linux through the host API: the module posts to the notification server org.freedesktop.Notifications,
// which the check serves on a private session bus. The start reports the state authorized, a post reports posted and replaces the
// earlier notification of its identifier, the default action reports activated, a removal closes the notification, and a refused
// post reports the state with its failure.
#define _GNU_SOURCE
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>
#include "host_api_capture.h"
#include "host_api_notifications.h"
#include "host_api_ui_queue.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "notifications.h"
#include "observe.h"
#include "support/event_wait.h"
#include "support/records.h"
#include "support/session_bus.h"

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)
SP_HOST_DIAGNOSTIC_CALLBACKS(UNUSED)

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static void directly(sp_main_thread_task task, void *context) { task(context); }

static const char serverPath[] = "/org/freedesktop/Notifications";
static const char serverInterface[] = "org.freedesktop.Notifications";
static const char serverIntrospection[] =
    "<node><interface name='org.freedesktop.Notifications'>"
    "<method name='Notify'><arg type='s' direction='in'/><arg type='u' direction='in'/><arg type='s' direction='in'/>"
    "<arg type='s' direction='in'/><arg type='s' direction='in'/><arg type='as' direction='in'/><arg type='a{sv}' direction='in'/>"
    "<arg type='i' direction='in'/><arg type='u' direction='out'/></method>"
    "<method name='CloseNotification'><arg type='u' direction='in'/></method>"
    "<signal name='ActionInvoked'><arg type='u'/><arg type='s'/></signal>"
    "<signal name='NotificationClosed'><arg type='u'/><arg type='u'/></signal>"
    "</interface></node>";

// What the notification server of the check received, and whether it refuses the next Notify.
static atomic_int notifies;
static atomic_int closes;
static _Atomic guint32 lastReplaces;
static _Atomic guint32 lastClosed;
static atomic_bool refuseNotify;
static guint32 nextId = 1;
static char lastSummary[64];
static char lastBody[64];
static char lastActions[64];

static void serverCall(GDBusConnection *connection, const char *sender, const char *path, const char *interface, const char *method,
    GVariant *parameters, GDBusMethodInvocation *invocation, gpointer data) {
    (void)sender;
    (void)path;
    (void)interface;
    (void)data;
    if (strcmp(method, "Notify") == 0) {
        guint32 replaces = 0;
        const char *summary = NULL;
        const char *body = NULL;
        const char **actions = NULL;
        g_variant_get(parameters, "(&su&s&s&s^a&s@a{sv}i)", NULL, &replaces, NULL, &summary, &body, &actions, NULL, NULL);
        g_strlcpy(lastSummary, summary, sizeof lastSummary);
        g_strlcpy(lastBody, body, sizeof lastBody);
        char *joined = g_strjoinv(",", (char **)actions);
        g_strlcpy(lastActions, joined, sizeof lastActions);
        g_free(joined);
        g_free(actions);
        lastReplaces = replaces;
        if (refuseNotify) {
            g_dbus_method_invocation_return_dbus_error(invocation, "org.freedesktop.Notifications.Error.Refused", "the check refuses it");
        } else {
            g_dbus_method_invocation_return_value(invocation, g_variant_new("(u)", replaces ? replaces : nextId++));
        }
        notifies++;
    } else {
        guint32 id = 0;
        g_variant_get(parameters, "(u)", &id);
        lastClosed = id;
        g_dbus_method_invocation_return_value(invocation, NULL);
        GError *error = NULL;
        if (!g_dbus_connection_emit_signal(connection, NULL, serverPath, serverInterface, "NotificationClosed",
                g_variant_new("(uu)", id, 3u), &error)) {
            testServiceFail("cannot announce a closed notification", error);
        }
        closes++;
    }
    eventWake();
}

static const GDBusInterfaceVTable serverTable = {serverCall, NULL, NULL, {0}};

// The events of the module, as JSON text, in their order.
static GPtrArray *events;
static void notificationEvent(uintptr_t context, char *json) {
    (void)context;
    g_ptr_array_add(events, g_strdup(json));
}

static bool eventsReached(void *count) { return events->len >= *(guint *)count; }

static void waitEvents(const char *what, guint count) { eventWait(what, eventsReached, &count); }

static const char *event(guint index) { return index < events->len ? g_ptr_array_index(events, index) : ""; }

typedef struct {
    atomic_int *counter;
    int count;
} counterTarget;

static bool counterReached(void *data) {
    counterTarget *target = data;
    return *target->counter >= target->count;
}

static void waitCounter(const char *what, atomic_int *counter, int count) {
    counterTarget target = {counter, count};
    eventWait(what, counterReached, &target);
}

static char *delivered;
static void deliveredDone(void *context, const char *json) {
    (void)context;
    g_free(delivered);
    delivered = g_strdup(json);
}

static bool deliveredReady(void *unused) {
    (void)unused;
    return delivered != NULL;
}

// The notifications that the module lists, after the module processed what the server sent before.
static const char *readDelivered(void) {
    g_clear_pointer(&delivered, g_free);
    sp_notifications_delivered(deliveredDone, NULL);
    eventWait("the delivered notifications", deliveredReady, NULL);
    return delivered;
}

// The answers of listDeliveredNotifications of the host API: the context of the last answer and the list of each answer, in
// their order.
static GPtrArray *listed;
static uintptr_t listedContext = UINTPTR_MAX;
static void deliveredNotifications(uintptr_t context, char *json) {
    listedContext = context;
    g_ptr_array_add(listed, g_strdup(json));
}

static bool listedReady(void *count) { return listed->len >= GPOINTER_TO_UINT(count); }

// The signal NotificationClosed of the removal and of the dismissal were delivered.
static bool closedSignalsReached(void *unused) {
    (void)unused;
    return sp_observe_count("notifications.closed") >= 2;
}

int main(void) {
    check(testRecordsStoreEverything(), "the policy that stores every level of every class is accepted");
    events = g_ptr_array_new_with_free_func(g_free);
    installMainThread((uintptr_t)directly, (uintptr_t)directly);
    sp_host_callbacks callbacks = {
#define UNUSED_ENTRY(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_CALLBACKS(UNUSED_ENTRY)
    };
    callbacks.notification_event = notificationEvent;
    check(sp_host_callbacks_install(&callbacks) == NULL, "the callback table installs");
    sp_host_diagnostic_callbacks diagnostics = {
        SP_HOST_DIAGNOSTIC_CALLBACKS(UNUSED_ENTRY)
    };
    diagnostics.delivered_notifications = deliveredNotifications;
    check(sp_host_diagnostic_callbacks_install(&diagnostics) == NULL, "the diagnostic callback table installs");
    listed = g_ptr_array_new_with_free_func(g_free);
    testSessionBusUp();
    test_service server = {.name = "org.freedesktop.Notifications", .objects = {{serverPath, serverIntrospection, &serverTable}}};
    testServiceStart(&server);

    check(startNotifications() == NULL, "the notifications start");
    check(startNotifications() != NULL, "a second start is refused");
    check(testRecordFind("native.observe.registered", "source", "notifications.action") != NULL
            && testRecordFind("native.observe.registered", "source", "notifications.closed") != NULL,
        "the signals of the notification server register through the entrance");
    waitEvents("the state of the start", 1);
    check(strcmp(event(0), "{\"type\":\"state\",\"authorization\":\"authorized\",\"error\":null}") == 0,
        "the start reports the state authorized without an error");

    main_sp_notifications_post("tab-1", "Build", "The build ended");
    waitEvents("the first post", 2);
    check(strcmp(event(1), "{\"type\":\"posted\",\"identifier\":\"tab-1\"}") == 0, "an accepted post reports posted");
    check(lastReplaces == 0 && strcmp(lastSummary, "Build") == 0 && strcmp(lastBody, "The build ended") == 0
            && strcmp(lastActions, "default,") == 0,
        "the first post sends the title, the body and the default action and replaces nothing");
    main_sp_notifications_post("tab-1", "Build", "The build ended again");
    waitEvents("the second post", 3);
    check(lastReplaces == 1 && strcmp(lastBody, "The build ended again") == 0,
        "a post of the same identifier replaces the notification that the server named");
    check(strcmp(readDelivered(), "[{\"identifier\":\"tab-1\",\"title\":\"Build\",\"body\":\"The build ended again\"}]") == 0,
        "the delivered notifications list the shown notification");
    listDeliveredNotifications();
    listDeliveredNotifications();
    eventWait("the delivered notifications of the host API", listedReady, GUINT_TO_POINTER(2));
    check(listed->len == 2 && listedContext == 0
            && strcmp(g_ptr_array_index(listed, 0),
                   "[{\"identifier\":\"tab-1\",\"title\":\"Build\",\"body\":\"The build ended again\"}]") == 0
            && strcmp(g_ptr_array_index(listed, 0), g_ptr_array_index(listed, 1)) == 0,
        "listDeliveredNotifications answers each call with the list through the diagnostic callback without a context");

    testRecordsClear();
    testServiceEmit(&server, NULL, serverPath, serverInterface, "ActionInvoked", g_variant_new("(s)", "wrong"));
    testServiceEmit(&server, NULL, serverPath, serverInterface, "ActionInvoked", g_variant_new("(us)", 1u, "other"));
    testServiceEmit(&server, NULL, serverPath, serverInterface, "ActionInvoked", g_variant_new("(us)", 99u, "default"));
    testServiceEmit(&server, NULL, serverPath, serverInterface, "ActionInvoked", g_variant_new("(us)", 1u, "default"));
    waitEvents("the activation", 4);
    check(events->len == 4 && strcmp(event(3), "{\"type\":\"activated\",\"identifier\":\"tab-1\"}") == 0,
        "the default action of a shown notification reports activated, and another action or notification reports nothing");
    check(testRecordFind("native.record.error", "where", "notifications") != NULL, "a signal of another type is an error record");

    main_sp_notifications_remove("tab-1");
    waitCounter("the removal", &closes, 1);
    check(lastClosed == 1 && strcmp(readDelivered(), "[]") == 0, "a removal closes the notification and drops it");

    main_sp_notifications_post("tab-2", "Test", "The tests passed");
    waitEvents("the post of the second tab", 5);
    testServiceEmit(&server, NULL, serverPath, serverInterface, "NotificationClosed", g_variant_new("(uu)", 2u, 2u));
    eventWait("the dismissal", closedSignalsReached, NULL);
    check(strcmp(readDelivered(), "[]") == 0, "a notification that the person dismissed is dropped");

    refuseNotify = true;
    main_sp_notifications_post("tab-3", "Test", "Refused");
    waitEvents("the refused post", 6);
    JsonParser *parser = json_parser_new();
    check(json_parser_load_from_data(parser, event(5), -1, NULL), "the state of the refused post is JSON");
    JsonObject *state = json_node_get_object(json_parser_get_root(parser));
    const char *failure = json_object_get_string_member(state, "error");
    check(strcmp(json_object_get_string_member(state, "type"), "state") == 0 && failure && g_str_has_prefix(failure, "post: ")
            && strstr(failure, "the check refuses it"),
        "a refused post reports the state with the failure of the server");
    g_object_unref(parser);
    check(notifies == 4 && sp_observe_count("notifications.action") == 4 && sp_observe_count("notifications.closed") == 2,
        "each signal of the server is a delivery of the observer");

    testServiceStop(&server);
    testSessionBusDown();
    return failures ? 1 : 0;
}
