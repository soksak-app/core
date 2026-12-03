// A private session bus of a check and a service on it (docs/spec/verification.md). testSessionBusUp starts a dbus-daemon of its own
// and points DBUS_SESSION_BUS_ADDRESS at it, so the library reaches no session bus of the person; testSessionBusDown
// ends that daemon. A service is a fixture of a check: it owns a well-known name and exports objects on a connection of its own, which
// a thread of its own runs with its own main context, so a synchronous call of the library on the main thread reaches the service
// while the main thread waits for the answer. The handlers of a service run on its thread; a handler that changes a condition of a
// wait of the main thread calls eventWake after the change.
#pragma once

#include <gio/gio.h>
#include <glib/gstdio.h>
#include <signal.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>

typedef struct {
    const char *name;
    // The objects of the service: each path with the introspection of its interface and the table of its methods. A NULL path ends
    // the list.
    struct {
        const char *path;
        const char *introspection;
        const GDBusInterfaceVTable *vtable;
    } objects[4];
    gpointer data;
    GDBusConnection *connection;
    GMainContext *context;
    GMainLoop *loop;
    GThread *thread;
    GMutex lock;
    GCond ready;
    bool started;
} test_service;

// The dbus-daemon of the check, the address of its bus, and the temporary folder of its configuration and socket.
static GSubprocess *testSessionBus;
static char *testSessionBusAddress;
static char *testSessionBusFolder;
static char *testSessionBusConfiguration;

static inline void testServiceFail(const char *what, GError *error);

// Starts the private session bus: a dbus-daemon that the check starts as its own child with a configuration of its own, which
// listens in a temporary folder, lets each connection own any name and names no service folder, so no call of the library
// activates a service of the system. The check starts it itself rather than through GTestDBus, whose watcher process outlives
// the check for a moment after the check ends, so the runner finds a process left behind.
static inline void testSessionBusUp(void) {
    GError *error = NULL;
    testSessionBusFolder = g_dir_make_tmp("session-bus-XXXXXX", &error);
    if (!testSessionBusFolder) testServiceFail("cannot create the folder of dbus-daemon", error);
    testSessionBusConfiguration = g_build_filename(testSessionBusFolder, "session.conf", NULL);
    char *configuration = g_strdup_printf("<busconfig><type>session</type><listen>unix:dir=%s</listen>"
                                          "<policy context=\"default\"><allow send_destination=\"*\" eavesdrop=\"true\"/>"
                                          "<allow eavesdrop=\"true\"/><allow own=\"*\"/></policy></busconfig>",
        testSessionBusFolder);
    if (!g_file_set_contents(testSessionBusConfiguration, configuration, -1, &error)) {
        testServiceFail("cannot write the configuration of dbus-daemon", error);
    }
    g_free(configuration);
    char *option = g_strdup_printf("--config-file=%s", testSessionBusConfiguration);
    testSessionBus = g_subprocess_new(G_SUBPROCESS_FLAGS_STDOUT_PIPE, &error, "dbus-daemon", option, "--nofork", "--print-address=1",
        NULL);
    g_free(option);
    if (!testSessionBus) testServiceFail("cannot start dbus-daemon", error);
    GDataInputStream *output = g_data_input_stream_new(g_subprocess_get_stdout_pipe(testSessionBus));
    testSessionBusAddress = g_data_input_stream_read_line(output, NULL, NULL, &error);
    if (!testSessionBusAddress) {
        if (!error) error = g_error_new_literal(G_IO_ERROR, G_IO_ERROR_FAILED, "dbus-daemon ended without an address");
        testServiceFail("has no address of dbus-daemon", error);
    }
    g_object_unref(output);
    g_setenv("DBUS_SESSION_BUS_ADDRESS", testSessionBusAddress, TRUE);
}

// Ends the daemon of the private session bus, waits until it exits and removes its folder. The shared connection of the library
// loses its bus, which the library keeps for the life of the process.
static inline void testSessionBusDown(void) {
    GError *error = NULL;
    g_subprocess_send_signal(testSessionBus, SIGTERM);
    if (!g_subprocess_wait(testSessionBus, NULL, &error)) testServiceFail("cannot wait for dbus-daemon", error);
    g_clear_object(&testSessionBus);
    g_clear_pointer(&testSessionBusAddress, g_free);
    GDir *folder = g_dir_open(testSessionBusFolder, 0, &error);
    if (!folder) testServiceFail("cannot read the folder of dbus-daemon", error);
    for (const char *name; (name = g_dir_read_name(folder));) {
        char *path = g_build_filename(testSessionBusFolder, name, NULL);
        if (g_remove(path) != 0) {
            fprintf(stderr, "FAIL: %s cannot be removed\n", path);
            exit(1);
        }
        g_free(path);
    }
    g_dir_close(folder);
    if (g_rmdir(testSessionBusFolder) != 0) {
        fprintf(stderr, "FAIL: %s cannot be removed\n", testSessionBusFolder);
        exit(1);
    }
    g_clear_pointer(&testSessionBusFolder, g_free);
    g_clear_pointer(&testSessionBusConfiguration, g_free);
}

static inline void testServiceFail(const char *what, GError *error) {
    fprintf(stderr, "FAIL: the test service %s: %s\n", what, error->message);
    exit(1);
}

static inline gpointer testServiceRun(gpointer data) {
    test_service *service = data;
    g_main_context_push_thread_default(service->context);
    GError *error = NULL;
    service->connection = g_dbus_connection_new_for_address_sync(testSessionBusAddress,
        G_DBUS_CONNECTION_FLAGS_AUTHENTICATION_CLIENT | G_DBUS_CONNECTION_FLAGS_MESSAGE_BUS_CONNECTION, NULL, NULL, &error);
    if (!service->connection) testServiceFail("cannot connect", error);
    for (int index = 0; index < 4 && service->objects[index].path; index++) {
        GDBusNodeInfo *node = g_dbus_node_info_new_for_xml(service->objects[index].introspection, &error);
        if (!node) testServiceFail("has an invalid introspection", error);
        if (!g_dbus_connection_register_object(service->connection, service->objects[index].path, node->interfaces[0],
                service->objects[index].vtable, service->data, NULL, &error)) {
            testServiceFail("cannot export an object", error);
        }
        g_dbus_node_info_unref(node);
    }
    GVariant *owned = g_dbus_connection_call_sync(service->connection, "org.freedesktop.DBus", "/org/freedesktop/DBus",
        "org.freedesktop.DBus", "RequestName", g_variant_new("(su)", service->name, 4u), G_VARIANT_TYPE("(u)"),
        G_DBUS_CALL_FLAGS_NONE, -1, NULL, &error);
    if (!owned) testServiceFail("cannot own its name", error);
    g_variant_unref(owned);
    g_mutex_lock(&service->lock);
    service->started = true;
    g_cond_signal(&service->ready);
    g_mutex_unlock(&service->lock);
    g_main_loop_run(service->loop);
    g_main_context_pop_thread_default(service->context);
    return NULL;
}

// Starts the service on its thread and returns when it owns its name.
static inline void testServiceStart(test_service *service) {
    service->context = g_main_context_new();
    service->loop = g_main_loop_new(service->context, FALSE);
    g_mutex_init(&service->lock);
    g_cond_init(&service->ready);
    service->thread = g_thread_new("test-service", testServiceRun, service);
    g_mutex_lock(&service->lock);
    while (!service->started) g_cond_wait(&service->ready, &service->lock);
    g_mutex_unlock(&service->lock);
}

// Ends the service: its connection closes, which releases its name, and its thread ends.
static inline void testServiceStop(test_service *service) {
    g_dbus_connection_close_sync(service->connection, NULL, NULL);
    g_main_loop_quit(service->loop);
    g_thread_join(service->thread);
    g_object_unref(service->connection);
    g_main_loop_unref(service->loop);
    g_main_context_unref(service->context);
}

// Emits a signal of the service from its connection. Any thread may call it.
static inline void testServiceEmit(test_service *service, const char *destination, const char *path, const char *interface,
    const char *member, GVariant *parameters) {
    GError *error = NULL;
    if (!g_dbus_connection_emit_signal(service->connection, destination, path, interface, member, parameters, &error)) {
        testServiceFail("cannot emit a signal", error);
    }
    if (!g_dbus_connection_flush_sync(service->connection, NULL, &error)) testServiceFail("cannot flush its connection", error);
}
