// The secret store of Linux through the host API: the library keeps a secret as an item of the Secret Service of the session bus,
// with the attributes service and account, in the default collection. The check starts a private session bus and gnome-keyring-daemon
// on it, whose login keyring the daemon creates and unlocks with a password of the check, so the store of the person is never read or
// changed. A session bus without a Secret Service fails a read with the account and without the value; with the service, a value is
// written, read back with its bytes unchanged, replaced, deleted, and a delete of a missing item succeeds.
#define _GNU_SOURCE
#include <glib/gstdio.h>
#include <json-glib/json-glib.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include "secret.h"
#include "support/event_wait.h"
#include "support/session_bus.h"

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static void stop(const char *what, GError *error) {
    fprintf(stderr, "FAIL: %s: %s\n", what, error ? error->message : "no reason");
    exit(1);
}

// Whether the reply has status and, when member is not NULL, the string value of member; the reply is printed when it differs.
// contains judges whether the value holds the text instead of whether it equals it.
static bool replyIs(char *reply, const char *status, const char *member, const char *value, bool contains) {
    JsonParser *parser = json_parser_new();
    GError *error = NULL;
    if (!reply || !json_parser_load_from_data(parser, reply, -1, &error)) stop("the reply is not JSON", error);
    JsonObject *object = json_node_get_object(json_parser_get_root(parser));
    const char *found = member ? json_object_get_string_member_with_default(object, member, NULL) : NULL;
    bool same = g_strcmp0(json_object_get_string_member_with_default(object, "status", NULL), status) == 0
                && (!member || (found && (contains ? strstr(found, value) != NULL : strcmp(found, value) == 0)));
    if (!same) fprintf(stderr, "the reply is %s\n", reply);
    g_object_unref(parser);
    free(reply);
    return same;
}

// The folder of the keyring daemon: its data folder, which holds the login keyring, and its runtime folder, which holds its control
// socket.
static char *keyringFolder;
static GSubprocess *keyringDaemon;
static bool secretsOwned;

static void secretsAppeared(GDBusConnection *connection, const char *name, const char *owner, gpointer unused) {
    (void)connection;
    (void)name;
    (void)owner;
    (void)unused;
    secretsOwned = true;
}

static bool secretsReady(void *unused) {
    (void)unused;
    return secretsOwned;
}

// Starts gnome-keyring-daemon on the private session bus with the secrets component. --unlock reads the password of the login
// keyring from its standard input and creates that keyring when it does not exist, so the login keyring is the default collection
// and is unlocked, and a store asks the person for nothing.
static void keyringStart(void) {
    GError *error = NULL;
    keyringFolder = g_dir_make_tmp("secret-check-XXXXXX", &error);
    if (!keyringFolder) stop("the folder of the keyring daemon cannot be created", error);
    char *data = g_build_filename(keyringFolder, "data", NULL);
    char *runtime = g_build_filename(keyringFolder, "runtime", NULL);
    if (g_mkdir(data, 0700) != 0 || g_mkdir(runtime, 0700) != 0) stop("the folders of the keyring daemon cannot be created", NULL);
    GSubprocessLauncher *launcher = g_subprocess_launcher_new(G_SUBPROCESS_FLAGS_STDIN_PIPE);
    g_subprocess_launcher_setenv(launcher, "XDG_DATA_HOME", data, TRUE);
    g_subprocess_launcher_setenv(launcher, "XDG_RUNTIME_DIR", runtime, TRUE);
    g_subprocess_launcher_setenv(launcher, "DBUS_SESSION_BUS_ADDRESS", testSessionBusAddress, TRUE);
    keyringDaemon = g_subprocess_launcher_spawn(launcher, &error, "gnome-keyring-daemon", "--foreground", "--components=secrets",
        "--unlock", NULL);
    if (!keyringDaemon) stop("gnome-keyring-daemon, the Secret Service of the check, cannot start", error);
    g_object_unref(launcher);
    g_free(data);
    g_free(runtime);
    GOutputStream *input = g_subprocess_get_stdin_pipe(keyringDaemon);
    static const char password[] = "check";
    if (!g_output_stream_write_all(input, password, sizeof password - 1, NULL, NULL, &error)
        || !g_output_stream_close(input, NULL, &error)) {
        stop("the password of the login keyring cannot be written to gnome-keyring-daemon", error);
    }
    guint watch = g_bus_watch_name(G_BUS_TYPE_SESSION, "org.freedesktop.secrets", G_BUS_NAME_WATCHER_FLAGS_NONE, secretsAppeared,
        NULL, NULL, NULL);
    eventWait("gnome-keyring-daemon owns org.freedesktop.secrets", secretsReady, NULL);
    g_bus_unwatch_name(watch);
    GDBusConnection *bus = g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, &error);
    if (!bus) stop("the private session bus is not reachable", error);
    GVariant *alias = g_dbus_connection_call_sync(bus, "org.freedesktop.secrets", "/org/freedesktop/secrets",
        "org.freedesktop.Secret.Service", "ReadAlias", g_variant_new("(s)", "default"), G_VARIANT_TYPE("(o)"),
        G_DBUS_CALL_FLAGS_NONE, -1, NULL, &error);
    if (!alias) stop("the Secret Service does not read its default alias", error);
    const char *collection = NULL;
    g_variant_get(alias, "(&o)", &collection);
    if (strcmp(collection, "/") == 0) stop("the Secret Service of the check has no default collection", NULL);
    g_variant_unref(alias);
    g_object_unref(bus);
}

static void removeTree(const char *path) {
    if (g_file_test(path, G_FILE_TEST_IS_DIR) && !g_file_test(path, G_FILE_TEST_IS_SYMLINK)) {
        GError *error = NULL;
        GDir *folder = g_dir_open(path, 0, &error);
        if (!folder) stop("a folder of the keyring daemon cannot be read", error);
        for (const char *name; (name = g_dir_read_name(folder));) {
            char *child = g_build_filename(path, name, NULL);
            removeTree(child);
            g_free(child);
        }
        g_dir_close(folder);
    }
    if (g_remove(path) != 0) {
        fprintf(stderr, "FAIL: %s cannot be removed\n", path);
        exit(1);
    }
}

// Ends gnome-keyring-daemon, waits until it exits and removes its folder.
static void keyringStop(void) {
    GError *error = NULL;
    g_subprocess_send_signal(keyringDaemon, SIGTERM);
    if (!g_subprocess_wait(keyringDaemon, NULL, &error)) stop("the check cannot wait for gnome-keyring-daemon", error);
    g_clear_object(&keyringDaemon);
    removeTree(keyringFolder);
    g_clear_pointer(&keyringFolder, g_free);
}

int main(void) {
    testSessionBusUp();
    char *service = g_strdup_printf("app.soksak.plugin-secret.check-%d", (int)getpid());
    const char account[] = "check-plugin/token";

    check(replyIs(sp_secret_get(service, account), "error", "error", "secret service account check-plugin/token: ", true),
        "a session bus without a Secret Service fails a read with the account");

    keyringStart();
    check(replyIs(sp_secret_get(service, account), "absent", NULL, NULL, false), "no item exists before the write");
    const unsigned char first[] = {0xff, 0x00, 'a'};
    check(replyIs(sp_secret_set(service, account, first, sizeof first), "ok", NULL, NULL, false), "a value is written");
    check(replyIs(sp_secret_get(service, account), "ok", "value", "/wBh", false), "the bytes of the value are read back unchanged");
    check(replyIs(sp_secret_set(service, account, (const unsigned char *)"second", 6), "ok", NULL, NULL, false),
        "a second value is written");
    check(replyIs(sp_secret_get(service, account), "ok", "value", "c2Vjb25k", false), "a write replaces the value");
    check(replyIs(sp_secret_get(service, "check-plugin/other"), "absent", NULL, NULL, false),
        "an item of another account of the service is absent");
    check(replyIs(sp_secret_delete(service, account), "ok", NULL, NULL, false), "the item is deleted");
    check(replyIs(sp_secret_get(service, account), "absent", NULL, NULL, false), "no item exists after the delete");
    check(replyIs(sp_secret_delete(service, account), "ok", NULL, NULL, false), "a delete of a missing item succeeds");
    check(replyIs(sp_secret_set(service, NULL, first, sizeof first), "error", "error", "the secret service or account is missing", false),
        "a write without an account is refused");
    check(replyIs(sp_secret_set(service, account, NULL, 3), "error", "error", "secret service account check-plugin/token: the value is missing", false),
        "a write without a value is refused");
    keyringStop();
    g_free(service);
    testSessionBusDown();
    return failures ? 1 : 0;
}
