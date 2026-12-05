// The quit request of Linux through the host API: installQuitRequest creates a session monitor of the Inhibit portal, which the check
// serves on a private session bus, and each Query End of the session takes the inhibitor of the flag logout, answers the portal with
// QueryEndResponse and calls the host. The answer of the host releases the inhibitor; a cancel keeps it until the session runs
// again. A session bus without the portal refuses the installation with an error record.
#define _GNU_SOURCE
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>
#include "host_api_termination.h"
#include "host_api_ui_queue.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "observe.h"
#include "support/event_wait.h"
#include "support/records.h"
#include "support/session_bus.h"

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static void directly(sp_main_thread_task task, void *context) { task(context); }

static const char portalPath[] = "/org/freedesktop/portal/desktop";
static const char inhibitInterface[] = "org.freedesktop.portal.Inhibit";
// The request handle that the portal of the check gives each inhibitor, where it serves Close.
static const char inhibitPath[] = "/org/freedesktop/portal/desktop/request/check/inhibit";
static const char inhibitIntrospection[] =
    "<node><interface name='org.freedesktop.portal.Inhibit'>"
    "<method name='CreateMonitor'><arg type='s' direction='in'/><arg type='a{sv}' direction='in'/>"
    "<arg type='o' direction='out'/></method>"
    "<method name='Inhibit'><arg type='s' direction='in'/><arg type='u' direction='in'/><arg type='a{sv}' direction='in'/>"
    "<arg type='o' direction='out'/></method>"
    "<method name='QueryEndResponse'><arg type='o' direction='in'/></method>"
    "<signal name='StateChanged'><arg type='o'/><arg type='a{sv}'/></signal>"
    "</interface></node>";
static const char requestIntrospection[] =
    "<node><interface name='org.freedesktop.portal.Request'><method name='Close'/>"
    "<signal name='Response'><arg type='u'/><arg type='a{sv}'/></signal></interface></node>";

// What the portal of the check received.
static atomic_int monitors;
static atomic_int inhibits;
static atomic_int queryEndResponses;
static atomic_int closes;
static _Atomic guint32 inhibitFlags;
static char monitorHandleToken[64];
static char sessionHandleToken[64];
static char inhibitReason[128];
static char respondedSession[256];

static void inhibitCall(GDBusConnection *connection, const char *sender, const char *path, const char *interface, const char *method,
    GVariant *parameters, GDBusMethodInvocation *invocation, gpointer data) {
    (void)path;
    (void)interface;
    (void)data;
    if (strcmp(method, "CreateMonitor") == 0) {
        GVariant *options = NULL;
        g_variant_get(parameters, "(&s@a{sv})", NULL, &options);
        const char *handleToken = NULL;
        const char *sessionToken = NULL;
        g_variant_lookup(options, "handle_token", "&s", &handleToken);
        g_variant_lookup(options, "session_handle_token", "&s", &sessionToken);
        g_strlcpy(monitorHandleToken, handleToken ? handleToken : "", sizeof monitorHandleToken);
        g_strlcpy(sessionHandleToken, sessionToken ? sessionToken : "", sizeof sessionHandleToken);
        g_variant_unref(options);
        char *unique = g_strdup(sender + 1);
        g_strdelimit(unique, ".", '_');
        char *requestPath = g_strdup_printf("%s/request/%s/%s", portalPath, unique, monitorHandleToken);
        char *sessionPath = g_strdup_printf("%s/session/%s/%s", portalPath, unique, sessionHandleToken);
        g_dbus_method_invocation_return_value(invocation, g_variant_new("(o)", requestPath));
        GVariantBuilder results;
        g_variant_builder_init(&results, G_VARIANT_TYPE_VARDICT);
        g_variant_builder_add(&results, "{sv}", "session_handle", g_variant_new_object_path(sessionPath));
        GError *error = NULL;
        if (!g_dbus_connection_emit_signal(connection, sender, requestPath, "org.freedesktop.portal.Request", "Response",
                g_variant_new("(ua{sv})", 0u, &results), &error)) {
            testServiceFail("cannot answer the monitor request", error);
        }
        g_free(unique);
        g_free(requestPath);
        g_free(sessionPath);
        monitors++;
    } else if (strcmp(method, "Inhibit") == 0) {
        guint32 flags = 0;
        GVariant *options = NULL;
        g_variant_get(parameters, "(&su@a{sv})", NULL, &flags, &options);
        const char *reason = NULL;
        g_variant_lookup(options, "reason", "&s", &reason);
        g_strlcpy(inhibitReason, reason ? reason : "", sizeof inhibitReason);
        g_variant_unref(options);
        inhibitFlags = flags;
        g_dbus_method_invocation_return_value(invocation, g_variant_new("(o)", inhibitPath));
        inhibits++;
    } else {
        const char *session = NULL;
        g_variant_get(parameters, "(&o)", &session);
        g_strlcpy(respondedSession, session, sizeof respondedSession);
        g_dbus_method_invocation_return_value(invocation, NULL);
        queryEndResponses++;
    }
    eventWake();
}

static void requestCall(GDBusConnection *connection, const char *sender, const char *path, const char *interface, const char *method,
    GVariant *parameters, GDBusMethodInvocation *invocation, gpointer data) {
    (void)connection;
    (void)sender;
    (void)path;
    (void)interface;
    (void)method;
    (void)parameters;
    (void)data;
    g_dbus_method_invocation_return_value(invocation, NULL);
    closes++;
    eventWake();
}

static const GDBusInterfaceVTable inhibitTable = {inhibitCall, NULL, NULL, {0}};
static const GDBusInterfaceVTable requestTable = {requestCall, NULL, NULL, {0}};

static int requests;
static int lastPid = -2;
static bool lastSenderMissing;
static void quitRequested(int senderPid, char *sender) {
    requests++;
    lastPid = senderPid;
    lastSenderMissing = sender == NULL;
}

typedef struct {
    atomic_int *counter;
    int count;
} counterTarget;

static bool counterReached(void *data) {
    counterTarget *target = data;
    return *target->counter >= target->count;
}

static bool requestsReached(void *count) { return requests >= *(int *)count; }

static void waitCounter(const char *what, atomic_int *counter, int count) {
    counterTarget target = {counter, count};
    eventWait(what, counterReached, &target);
}

static void emitState(test_service *portal, const char *session, guint32 state) {
    GVariantBuilder options;
    g_variant_builder_init(&options, G_VARIANT_TYPE_VARDICT);
    g_variant_builder_add(&options, "{sv}", "session-state", g_variant_new_uint32(state));
    testServiceEmit(portal, NULL, portalPath, inhibitInterface, "StateChanged", g_variant_new("(oa{sv})", session, &options));
}

int main(void) {
    check(testRecordsStoreEverything(), "the policy that stores every level of every class is accepted");
    installMainThread((uintptr_t)directly, (uintptr_t)directly);
    sp_host_callbacks callbacks = {
#define UNUSED_ENTRY(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_CALLBACKS(UNUSED_ENTRY)
    };
    callbacks.quit_request = quitRequested;
    check(sp_host_callbacks_install(&callbacks) == NULL, "the callback table installs");
    testSessionBusUp();

    testRecordsClear();
    check(!installQuitRequest() && testRecordFind("native.record.error", "where", "quit request"),
        "a session bus without the Inhibit portal refuses the installation with an error record");

    test_service portal = {.name = "org.freedesktop.portal.Desktop",
        .objects = {{portalPath, inhibitIntrospection, &inhibitTable}, {inhibitPath, requestIntrospection, &requestTable}}};
    testServiceStart(&portal);
    check(installQuitRequest() && monitors == 1, "the installation creates the session monitor of the Inhibit portal");
    check(strcmp(monitorHandleToken, "soksak_quit_monitor") == 0 && strcmp(sessionHandleToken, "soksak_quit_session") == 0,
        "the monitor names its request and its session with the tokens of the application");
    check(testRecordFind("native.observe.registered", "source", "quit_request") != NULL
            && testRecordFind("native.observe.registered", "source", "quit_request.monitor") != NULL,
        "the signals of the portal register through the entrance");
    check(!installQuitRequest(), "a second installation is refused");
    check(main_sp_quit_request_event_type() == -1, "no event of GTK reads as the event type -1");

    GError *error = NULL;
    GDBusConnection *bus = g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, &error);
    if (!bus) testServiceFail("has no session bus of the library", error);
    char *unique = g_strdup(g_dbus_connection_get_unique_name(bus) + 1);
    g_strdelimit(unique, ".", '_');
    char *session = g_strdup_printf("%s/session/%s/soksak_quit_session", portalPath, unique);

    emitState(&portal, session, 2);
    int one = 1;
    eventWait("the first Query End", requestsReached, &one);
    check(requests == 1 && lastPid == 0 && lastSenderMissing, "a Query End calls the host with the sender pid 0 and no sender name");
    waitCounter("the answer of the first Query End", &queryEndResponses, 1);
    check(inhibits == 1 && inhibitFlags == 1 && strcmp(inhibitReason, "the application saves its open windows") == 0,
        "a Query End takes the inhibitor of the flag logout with its reason");
    check(queryEndResponses == 1 && strcmp(respondedSession, session) == 0, "a Query End is answered with the session of the monitor");
    main_sp_quit_request_answer();
    waitCounter("the release of the first inhibitor", &closes, 1);
    check(closes == 1 && testRecordFind("native.record.info", "where", "quit request"),
        "the answer of the host releases the inhibitor and is recorded");

    emitState(&portal, session, 2);
    int two = 2;
    eventWait("the second Query End", requestsReached, &two);
    waitCounter("the answer of the second Query End", &queryEndResponses, 2);
    main_sp_quit_request_cancel();
    check(inhibits == 2 && closes == 1, "a cancel keeps the inhibitor of the second Query End");
    emitState(&portal, session, 1);
    waitCounter("the release after the session runs again", &closes, 2);
    check(closes == 2, "the session running again releases the inhibitor that a cancel kept");

    // A signal of another type and a Query End of another session reach the host before the Query End of the monitor, which is the
    // third request.
    testRecordsClear();
    testServiceEmit(&portal, NULL, portalPath, inhibitInterface, "StateChanged", g_variant_new("(s)", "wrong"));
    emitState(&portal, "/org/freedesktop/portal/desktop/session/other/session", 2);
    emitState(&portal, session, 2);
    int three = 3;
    eventWait("the third Query End", requestsReached, &three);
    check(requests == 3 && testRecordFind("native.record.error", "where", "quit request"),
        "a signal of another type is an error record and a Query End of another session calls nothing");
    waitCounter("the answer of the third Query End", &queryEndResponses, 3);
    main_sp_quit_request_answer();
    waitCounter("the release of the third inhibitor", &closes, 3);
    check(closes == 3 && sp_observe_count("quit_request") == 6, "each signal of the portal is a delivery of the observer");

    g_free(unique);
    g_free(session);
    testServiceStop(&portal);
    testSessionBusDown();
    return failures ? 1 : 0;
}
