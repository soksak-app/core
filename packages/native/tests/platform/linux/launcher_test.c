// The launcher actions of Linux, the counterpart of the Dock menu, through the host API: the installation registers the application
// identifier on a private session bus and writes the desktop entry and the D-Bus service file in the data folder of the check, the
// items are the titles of the actions of that entry, and the selection runs the action through ActivateAction on the bus, which
// delivers the new window callback. A session bus that cannot be reached, an invalid identifier, a second installation and a title
// without an action are refused with an error record. A process of the check installs the launcher actions without a GApplication of
// a framework, so the installation creates the application, whose activation the launcher actions record.
#define _GNU_SOURCE
#include <glib/gstdio.h>
#include <gtk/gtk.h>
#include <stdio.h>
#include <string.h>
#include "host_api_dock.h"
#include "host_api_ui_queue.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"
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

static const char identifier[] = "app.soksak.launcher-test";
// The title of the new window action, the title of the new window item of the Dock menu of macOS.
static const char newWindowTitle[] = "\xec\x83\x88 \xec\xb0\xbd";

static int newWindows;
static void newWindow(void) {
    newWindows++;
    eventWake();
}

static bool newWindowsReached(void *count) { return newWindows >= *(int *)count; }

// The activate handler of the application of the framework, which records the activation itself, as the deep links of the gpuikit
// host do.
static int frameworkActivations;
static void frameworkActivated(GApplication *application, gpointer data) {
    (void)application;
    (void)data;
    frameworkActivations++;
    eventWake();
}
static bool frameworkActivationsReached(void *count) { return frameworkActivations >= *(int *)count; }

// The number of records name of the place dock menu whose text is text.
static guint recordCount(const char *name, const char *text) {
    testRecordsDrain();
    guint count = 0;
    for (guint index = 0; index < testRecords->len; index++) {
        const test_record *record = g_ptr_array_index(testRecords, index);
        const char *where = testRecordString(record, "where");
        const char *found = testRecordString(record, "text");
        if (strcmp(record->name, name) == 0 && where && strcmp(where, "dock menu") == 0 && found && strcmp(found, text) == 0) count++;
    }
    return count;
}

// Whether the records hold a record name of the place dock menu whose text is text.
static bool recorded(const char *name, const char *text) {
    if (recordCount(name, text) > 0) return true;
    fprintf(stderr, "no %s record of the place dock menu has the text %s\n", name, text);
    return false;
}

// Whether the install refused with failure and stored it as an error record.
static bool refused(char *answer, const char *failure) {
    bool same = answer && strcmp(answer, failure) == 0;
    if (!same) fprintf(stderr, "the installation answered %s, not %s\n", answer ? answer : "(none)", failure);
    free(answer);
    return same && recorded("native.record.error", failure);
}

static bool itemsAre(const char *expected) {
    char *items = main_sp_dock_items();
    bool same = items && strcmp(items, expected) == 0;
    if (!same) fprintf(stderr, "the items are %s, not %s\n", items ? items : "(none)", expected);
    free(items);
    return same;
}

static char *fileText(const char *folder, const char *name) {
    char *path = g_build_filename(g_get_user_data_dir(), folder, name, NULL);
    char *text = NULL;
    if (!g_file_get_contents(path, &text, NULL, NULL)) fprintf(stderr, "the file %s cannot be read\n", path);
    g_free(path);
    return text;
}

static bool textIs(char *text, const char *expected, const char *what) {
    bool same = text && strcmp(text, expected) == 0;
    if (!same) fprintf(stderr, "the %s is\n%s\nnot\n%s\n", what, text ? text : "(none)", expected);
    g_free(text);
    return same;
}

// Removes the two files of the installation, their folders and the data folder of the check; a folder that holds another file is
// not removed.
static bool removed(const char *data) {
    const char *paths[] = {"applications/app.soksak.launcher-test.desktop", "dbus-1/services/app.soksak.launcher-test.service",
        "applications", "dbus-1/services", "dbus-1", ""};
    bool all = true;
    for (size_t index = 0; index < G_N_ELEMENTS(paths); index++) {
        char *path = g_build_filename(data, paths[index], NULL);
        if (g_remove(path) != 0) {
            fprintf(stderr, "%s cannot be removed\n", path);
            all = false;
        }
        g_free(path);
    }
    return all;
}

static bool activateAnswered(void *answered) { return *(bool *)answered; }
static void activateReplied(GObject *source, GAsyncResult *result, gpointer answered) {
    GVariant *reply = g_dbus_connection_call_finish(G_DBUS_CONNECTION(source), result, NULL);
    if (reply) g_variant_unref(reply);
    *(bool *)answered = true;
    eventWake();
}

// The process of the check whose installation creates the GApplication, because no framework of the process registered one: the
// launcher actions connect their activate handler to it, which stores one info record for each Activate of a launcher. The process
// shares the data folder and the session bus of the check through its environment, and ends with the status 1 when a check fails.
static int createdApplication(int argc, char **argv) {
    check(testRecordsStoreEverything(), "the policy that stores every level of every class is accepted");
    installMainThread((uintptr_t)directly, (uintptr_t)directly);
    sp_host_callbacks callbacks = {
#define UNUSED_ENTRY(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_CALLBACKS(UNUSED_ENTRY)
    };
    check(sp_host_callbacks_install(&callbacks) == NULL, "the callback table installs");
    gtk_init(&argc, &argv);
    char *answer = installDockMenu(identifier);
    check(answer == NULL && g_application_get_default() != NULL &&
              g_strcmp0(g_application_get_application_id(g_application_get_default()), identifier) == 0,
        "the launcher actions install on the session bus in an application that the installation creates");
    free(answer);
    GDBusConnection *launcher = g_dbus_connection_new_for_address_sync(g_getenv("DBUS_SESSION_BUS_ADDRESS"),
        G_DBUS_CONNECTION_FLAGS_AUTHENTICATION_CLIENT | G_DBUS_CONNECTION_FLAGS_MESSAGE_BUS_CONNECTION, NULL, NULL, NULL);
    check(launcher != NULL, "the launcher of the check connects to the session bus");
    if (launcher) {
        testRecordsClear();
        bool answered = false;
        g_dbus_connection_call(launcher, identifier, "/app/soksak/launcher_test", "org.freedesktop.Application", "Activate",
            g_variant_new("(@a{sv})", g_variant_new_array(G_VARIANT_TYPE("{sv}"), NULL, 0)), NULL, G_DBUS_CALL_FLAGS_NONE, -1, NULL,
            activateReplied, &answered);
        // GApplication answers Activate after its activate handlers ran.
        eventWait("the answer of the application to Activate", activateAnswered, &answered);
        check(recordCount("native.record.info", "the session bus activated the application without an action") == 1,
            "Activate of an application that the installation created stores one info record of the launcher actions");
        g_object_unref(launcher);
    }
    return failures ? 1 : 0;
}

int main(int argc, char **argv) {
    if (argc == 2 && strcmp(argv[1], "created") == 0) return createdApplication(argc, argv);
    // GLib reads the data folder of the user once, so the check sets it before its first call of GLib.
    char *data = g_dir_make_tmp("launcher-data-XXXXXX", NULL);
    if (!data) {
        fprintf(stderr, "FAIL: the data folder of the check cannot be created\n");
        return 1;
    }
    g_setenv("XDG_DATA_HOME", data, TRUE);
    check(testRecordsStoreEverything(), "the policy that stores every level of every class is accepted");
    installMainThread((uintptr_t)directly, (uintptr_t)directly);
    sp_host_callbacks callbacks = {
#define UNUSED_ENTRY(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_CALLBACKS(UNUSED_ENTRY)
    };
    callbacks.dock_new_window = newWindow;
    check(sp_host_callbacks_install(&callbacks) == NULL, "the callback table installs");
    gtk_init(&argc, &argv);

    check(itemsAre("[]"), "the launcher has no action before the installation");
    testRecordsClear();
    check(!main_sp_dock_select(newWindowTitle) && recorded("native.record.error", "the launcher actions have no action with the requested title"),
        "a selection before the installation is refused with an error record");
    check(refused(installDockMenu("not an identifier"), "not an identifier is not a valid application identifier"),
        "an invalid identifier is refused");
    char *missingBus = g_build_filename(data, "no-bus", NULL);
    char *missingAddress = g_strdup_printf("unix:path=%s", missingBus);
    g_setenv("DBUS_SESSION_BUS_ADDRESS", missingAddress, TRUE);
    char *answer = installDockMenu(identifier);
    check(answer && g_str_has_prefix(answer, "the application app.soksak.launcher-test is not registered on the session bus: ")
              && recorded("native.record.error", answer),
        "a session bus that cannot be reached is refused with an error record");
    free(answer);
    g_free(missingAddress);
    g_free(missingBus);

    testSessionBusUp();
    // The process ends before the framework below registers the identifier, so its application leaves the name on the bus free.
    GError *createdError = NULL;
    GSubprocess *created = g_subprocess_new(G_SUBPROCESS_FLAGS_NONE, &createdError, "/proc/self/exe", "created", NULL);
    check(created && g_subprocess_wait(created, NULL, &createdError) && g_subprocess_get_if_exited(created) &&
              g_subprocess_get_exit_status(created) == 0,
        "the process whose installation creates the application passes its checks and ends with the status 0");
    if (createdError) fprintf(stderr, "the process of the created application: %s\n", createdError->message);
    g_clear_error(&createdError);
    g_clear_object(&created);
    // A framework of the process registered a GApplication under the identifier for its own methods, as the gpuikit host does for
    // its deep links, so the installation adds its action to that application.
    GApplication *framework = g_application_new(identifier, G_APPLICATION_HANDLES_OPEN);
    g_signal_connect(framework, "activate", G_CALLBACK(frameworkActivated), NULL);
    GError *frameworkError = NULL;
    check(g_application_register(framework, NULL, &frameworkError), "the application of the framework registers on the session bus");
    g_clear_error(&frameworkError);
    answer = installDockMenu(identifier);
    check(answer == NULL, "the launcher actions install on the session bus beside the application of the framework");
    free(answer);
    char *executable = g_file_read_link("/proc/self/exe", NULL);
    char *quoted = g_shell_quote(executable);
    char *service = g_strdup_printf("[D-BUS Service]\nName=%s\nExec=%s\n", identifier, quoted);
    check(textIs(fileText("dbus-1/services", "app.soksak.launcher-test.service"), service, "D-Bus service file"),
        "the D-Bus service file starts the executable of the process for the identifier");
    g_free(service);
    g_free(quoted);
    g_free(executable);
    char *entry = g_strdup_printf("[Desktop Entry]\nType=Application\nVersion=1.5\nName=%s\nExec=gapplication launch %s\n"
                                  "DBusActivatable=true\nStartupWMClass=%s\nActions=new-window;\n\n"
                                  "[Desktop Action new-window]\nName=%s\nExec=gapplication action %s new-window\n",
        g_get_application_name(), identifier, gdk_get_program_class(), newWindowTitle, identifier);
    check(textIs(fileText("applications", "app.soksak.launcher-test.desktop"), entry, "desktop entry"),
        "the desktop entry lists the new window action and activates the identifier through D-Bus");
    g_free(entry);
    char *expectedItems = g_strdup_printf("[\"%s\"]", newWindowTitle);
    check(itemsAre(expectedItems), "the items are the titles of the actions of the desktop entry");
    g_free(expectedItems);
    check(refused(installDockMenu(identifier), "the launcher actions are already installed"), "a second installation is refused");

    check(main_sp_dock_select(newWindowTitle), "the new window action is selected");
    int one = 1;
    eventWait("the new window callback of the selection", newWindowsReached, &one);
    check(newWindows == 1, "the selection runs the new window callback through ActivateAction on the session bus");
    testRecordsClear();
    check(!main_sp_dock_select("Missing") && recorded("native.record.error", "the launcher actions have no action with the requested title"),
        "a title without an action is refused with an error record");

    // A launcher calls ActivateAction and Activate from its own connection, as gapplication(1) does.
    GDBusConnection *launcher = g_dbus_connection_new_for_address_sync(testSessionBusAddress,
        G_DBUS_CONNECTION_FLAGS_AUTHENTICATION_CLIENT | G_DBUS_CONNECTION_FLAGS_MESSAGE_BUS_CONNECTION, NULL, NULL, NULL);
    check(launcher != NULL, "the launcher of the check connects to the session bus");
    if (launcher) {
        g_dbus_connection_call(launcher, identifier, "/app/soksak/launcher_test", "org.freedesktop.Application", "ActivateAction",
            g_variant_new("(s@av@a{sv})", "new-window", g_variant_new_array(G_VARIANT_TYPE_VARIANT, NULL, 0),
                g_variant_new_array(G_VARIANT_TYPE("{sv}"), NULL, 0)),
            NULL, G_DBUS_CALL_FLAGS_NONE, -1, NULL, NULL, NULL);
        int two = 2;
        eventWait("the new window callback of the launcher", newWindowsReached, &two);
        check(newWindows == 2, "ActivateAction of another connection runs the new window callback");
        g_dbus_connection_call(launcher, identifier, "/app/soksak/launcher_test", "org.freedesktop.Application", "Activate",
            g_variant_new("(@a{sv})", g_variant_new_array(G_VARIANT_TYPE("{sv}"), NULL, 0)), NULL, G_DBUS_CALL_FLAGS_NONE, -1, NULL,
            NULL, NULL);
        // The activate handlers of one emission run before the main loop goes on, so the launcher actions have answered the
        // activation when the handler of the framework has.
        int once = 1;
        eventWait("the activation of the application of the framework", frameworkActivationsReached, &once);
        check(frameworkActivations == 1, "Activate runs the activate handler of the application of the framework");
        check(recordCount("native.record.info", "the session bus activated the application without an action") == 0,
            "the launcher actions store no record of the activation of the application of a framework, which records it");
        g_object_unref(launcher);
    }

    testSessionBusDown();
    check(removed(data), "the files and the folders of the installation are the only content of the data folder, and are removed");
    g_free(data);
    return failures ? 1 : 0;
}
