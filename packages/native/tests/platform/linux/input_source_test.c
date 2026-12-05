// The keyboard input source on Linux through the host API (docs/spec/hosts.md#linux-state): the role table names the IBus engine of
// each role, a selection of each role makes its engine the global engine of the IBus daemon of the display session and completes
// after IBus reported it, a selection of the selected engine completes at once, an engine that IBus does not know and the end of a
// pending selection fail with their reasons, a selection that starts while the call of an ended selection is outstanding leaves its
// engine selected, and a process without a reachable IBus daemon gets errors that name IBus. The check
// reads the global engine also through a connection of its own to the daemon, so the result of a selection is the state of IBus.
// The display run gives the check the daemon in IBUS_ADDRESS (scripts/platform/linux/session.mjs).
#define _GNU_SOURCE
#include <gio/gio.h>
#include <glib/gstdio.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "host_api_input_source.h"
#include "host_api_ui_queue.h"
#include "host_callbacks.h"
#include "input_source.h"
#include "main_thread_linux.h"
#include "support/event_wait.h"

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)
SP_HOST_DIAGNOSTIC_CALLBACKS(UNUSED)

static int failures;

static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "");
    if (!passed) failures++;
}

static void stop(const char *what, const char *detail) {
    fprintf(stderr, "FAIL: %s: %s\n", what, detail ? detail : "no reason");
    exit(1);
}

static void directly(sp_main_thread_task task, void *context) { task(context); }

// The adoptions of the selections of the check, by the callback value of their selection.
typedef struct {
    int count;
    char *error;
} adoption;

static adoption adoptions[16];
static uintptr_t nextSelection = 1;

static void adopted(uintptr_t callback, char *error) {
    adoption *answer = &adoptions[callback];
    answer->count++;
    g_free(answer->error);
    answer->error = g_strdup(error);
    eventWake();
}

static bool answered(void *context) { return ((adoption *)context)->count > 0; }

static adoption *selectEngine(const char *identifier) {
    uintptr_t callback = nextSelection++;
    if (callback >= G_N_ELEMENTS(adoptions)) stop("the check makes more selections than it keeps", NULL);
    inputSourceSelectAndAwait(identifier, callback);
    return &adoptions[callback];
}

// The connection of the check to the IBus daemon of the display session, apart from the connection of the library.
static GDBusConnection *checkBus;

static char *daemonGlobalEngine(void) {
    GError *error = NULL;
    GVariant *reply = g_dbus_connection_call_sync(checkBus, "org.freedesktop.IBus", "/org/freedesktop/IBus",
        "org.freedesktop.DBus.Properties", "Get", g_variant_new("(ss)", "org.freedesktop.IBus", "GlobalEngine"),
        G_VARIANT_TYPE("(v)"), G_DBUS_CALL_FLAGS_NONE, -1, NULL, &error);
    if (!reply) {
        char *text = g_strdup_printf("no global engine: %s", error->message);
        g_error_free(error);
        return text;
    }
    GVariant *value = NULL;
    g_variant_get(reply, "(v)", &value);
    while (g_variant_is_of_type(value, G_VARIANT_TYPE_VARIANT)) {
        GVariant *inner = g_variant_get_variant(value);
        g_variant_unref(value);
        value = inner;
    }
    GVariant *name = g_variant_get_child_value(value, 2);
    char *engine = g_variant_dup_string(name, NULL);
    g_variant_unref(name);
    g_variant_unref(value);
    g_variant_unref(reply);
    return engine;
}

// Selects the engine of role, waits for its adoption and checks that the library and the daemon report the engine.
static void selectRole(const char *role) {
    const char *identifier = inputSourceRoleIdentifier(role);
    adoption *answer = selectEngine(identifier);
    eventWait("the adoption of a role", answered, answer);
    char *name = g_strdup_printf("the selection of the role %s completes once without an error", role);
    check(answer->count == 1 && answer->error == NULL, name, answer->error);
    g_free(name);
    char *current = main_sp_input_source_current();
    char *held = daemonGlobalEngine();
    name = g_strdup_printf("after the selection of %s the library and IBus report the engine %s", role, identifier);
    char *detail = g_strdup_printf("library %s, IBus %s", current ? current : "(null)", held);
    check(current && strcmp(current, identifier) == 0 && strcmp(held, identifier) == 0, name, detail);
    check(current && g_strcmp0(inputSourceIdentifierRole(current), role) == 0, "the current engine maps back to its role", current);
    g_free(detail);
    g_free(name);
    g_free(held);
    free(current);
}

// The reason of a read of the current input source in this process, or NULL when the read succeeds.
static char *readFailure(void) {
    char *error = NULL;
    char *current = sp_input_source_current(&error);
    free(current);
    return error;
}

int main(void) {
    const char *address = g_getenv("IBUS_ADDRESS");
    if (!address || address[0] == '\0') stop("the check runs without the IBus daemon of a display session in IBUS_ADDRESS", NULL);
    char *daemonAddress = g_strdup(address);
    installMainThread((uintptr_t)directly, (uintptr_t)directly);
    sp_host_callbacks callbacks = {
#define UNUSED_ENTRY(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_CALLBACKS(UNUSED_ENTRY)
    };
    check(sp_host_callbacks_install(&callbacks) == NULL, "the callback table installs", NULL);
    sp_host_diagnostic_callbacks diagnostics = {
        SP_HOST_DIAGNOSTIC_CALLBACKS(UNUSED_ENTRY)
    };
    diagnostics.native_input_source_adopted = adopted;
    check(sp_host_diagnostic_callbacks_install(&diagnostics) == NULL, "the diagnostic callback table installs", NULL);

    check(strcmp(inputSourceRoleIdentifier("latin"), "xkb:us::eng") == 0 && strcmp(inputSourceRoleIdentifier("korean"), "hangul") == 0
            && strcmp(inputSourceRoleIdentifier("japanese"), "mozc-jp") == 0 && inputSourceRoleIdentifier("greek") == NULL
            && inputSourceRoleIdentifier(NULL) == NULL,
        "the role table names the IBus engine of each role and of no other name", NULL);
    check(strcmp(inputSourceIdentifierRole("hangul"), "korean") == 0 && inputSourceIdentifierRole("xkb:de::ger") == NULL,
        "an engine of a role maps to its role and another engine to none", NULL);

    // Without a reachable daemon, before the library connects: the address file of the display that no daemon wrote, an address
    // file without an address, and an address where no daemon listens. The user config folder of the process is a folder of the
    // check, which the address file of the display names: <folder>/ibus/bus/<machine id>-unix-<display number> for DISPLAY :<n>.
    char *folder = g_dir_make_tmp("input-source-XXXXXX", NULL);
    if (!folder) stop("cannot create the folder of the check", NULL);
    g_setenv("XDG_CONFIG_HOME", folder, TRUE);
    char *machine = NULL;
    if (!g_file_get_contents("/var/lib/dbus/machine-id", &machine, NULL, NULL)
        && !g_file_get_contents("/etc/machine-id", &machine, NULL, NULL)) {
        stop("the machine has no machine id", NULL);
    }
    g_strstrip(machine);
    const char *display = g_getenv("DISPLAY");
    if (!display || display[0] != ':' || strchr(display, '.')) stop("the check runs without a display :<number>", display);
    char *busFolder = g_build_filename(folder, "ibus", "bus", NULL);
    char *name = g_strdup_printf("%s-unix-%s", machine, display + 1);
    char *missing = g_build_filename(busFolder, name, NULL);
    g_free(name);
    g_unsetenv("IBUS_ADDRESS");
    g_unsetenv("IBUS_ADDRESS_FILE");
    char *failure = readFailure();
    char *expected = g_strdup_printf("IBus is not reachable: IBUS_ADDRESS is not set and no IBus daemon wrote its address to %s",
        missing);
    check(g_strcmp0(failure, expected) == 0, "without an address the read names IBus and the address file of the display", failure);
    free(failure);
    g_free(expected);
    adoption *refused = selectEngine("hangul");
    check(refused->count == 1 && refused->error && g_str_has_prefix(refused->error, "IBus is not reachable: "),
        "without an address a selection fails at once with the reason that names IBus", refused->error);
    char *empty = g_build_filename(folder, "empty", NULL);
    if (!g_file_set_contents(empty, "# no address\nIBUS_DAEMON_PID=1\n", -1, NULL)) stop("cannot write an address file", empty);
    g_setenv("IBUS_ADDRESS_FILE", empty, TRUE);
    failure = readFailure();
    expected = g_strdup_printf("IBus is not reachable: the IBus address file %s names no IBUS_ADDRESS", empty);
    check(g_strcmp0(failure, expected) == 0, "an address file without IBUS_ADDRESS is named", failure);
    free(failure);
    g_free(expected);
    char *nowhere = g_strdup_printf("unix:path=%s/socket", folder);
    g_setenv("IBUS_ADDRESS", nowhere, TRUE);
    failure = readFailure();
    expected = g_strdup_printf("IBus is not reachable: connecting to the IBus daemon at %s failed: ", nowhere);
    check(failure && g_str_has_prefix(failure, expected), "an address where no daemon listens names the address and the failure",
        failure);
    free(failure);
    g_free(expected);
    check(main_sp_input_source_current() == NULL, "the host function answers NULL without a reachable daemon", NULL);

    // The address file of the display, as the daemon writes it.
    char *contents = g_strdup_printf("# written by the check\nIBUS_ADDRESS=%s\nIBUS_DAEMON_PID=1\n", daemonAddress);
    if (g_mkdir_with_parents(busFolder, 0700) != 0 || !g_file_set_contents(missing, contents, -1, NULL)) {
        stop("cannot write the address file of the display", missing);
    }
    g_unsetenv("IBUS_ADDRESS");
    g_unsetenv("IBUS_ADDRESS_FILE");

    GError *error = NULL;
    checkBus = g_dbus_connection_new_for_address_sync(daemonAddress,
        G_DBUS_CONNECTION_FLAGS_AUTHENTICATION_CLIENT | G_DBUS_CONNECTION_FLAGS_MESSAGE_BUS_CONNECTION, NULL, NULL, &error);
    if (!checkBus) stop("cannot connect to the IBus daemon of the session", error->message);

    selectRole("latin");
    selectRole("korean");
    selectRole("japanese");
    selectRole("latin");

    adoption *same = selectEngine("xkb:us::eng");
    check(same->count == 1 && same->error == NULL, "a selection of the selected engine completes before the call returns",
        same->error);

    adoption *unknown = selectEngine("soksak-no-engine");
    check(unknown->count == 1
            && g_strcmp0(unknown->error, "selecting soksak-no-engine failed: IBus has no engine with this name") == 0,
        "an engine that IBus does not know fails at once with its name", unknown->error);

    // The end of a pending selection: the selection of hangul waits for the answer of IBus, which the main loop delivers, so the
    // end before the next iteration finds it pending.
    adoption *ended = selectEngine("hangul");
    uintptr_t endedCallback = (uintptr_t)(ended - adoptions);
    check(ended->count == 0, "a selection of another engine waits for IBus", ended->error);
    endInputSourceSelection(endedCallback, "the check ended it");
    check(ended->count == 1
            && g_strcmp0(ended->error,
                   "the key view's text input context holds xkb:us::eng, not hangul, before the check ended it") == 0,
        "the end of a pending selection fails it with the held engine and the reason", ended->error);
    // The selection of latin starts while the call of the ended selection is outstanding, so IBus may still hold xkb:us::eng and
    // apply hangul after a read: the selection waits for that answer and then selects latin, and IBus holds latin at its end.
    selectRole("latin");
    check(ended->count == 1, "the answer of IBus after the end calls no second adoption", NULL);
    endInputSourceSelection(endedCallback, "the check ended it again");
    check(ended->count == 1, "an end after the end of a selection changes nothing", NULL);

    char *ibusFolder = g_build_filename(folder, "ibus", NULL);
    if (g_remove(missing) != 0 || g_remove(empty) != 0 || g_rmdir(busFolder) != 0 || g_rmdir(ibusFolder) != 0 || g_rmdir(folder) != 0) {
        stop("cannot remove the folder of the check", folder);
    }
    g_object_unref(checkBus);
    if (failures > 0) {
        fprintf(stderr, "%d input source checks failed\n", failures);
        return 1;
    }
    return 0;
}
