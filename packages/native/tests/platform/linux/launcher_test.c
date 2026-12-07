// The launcher actions of Linux, the counterpart of the Dock menu, through the host API: the installation registers the application
// identifier on a private session bus and writes the desktop entry, whose new window action has the title that the caller passes,
// and the D-Bus service file in the data folder of the check, the items are the titles of the actions of that entry, and the
// selection runs the action through ActivateAction on the bus, which delivers the new window callback. The application answers the
// Open calls of the deep links (docs/spec/hosts.md#linux-deep-links) with the deep link callback, one call for each address in the
// order of the Open call, and an Activate call with one info record. A session bus that cannot be reached, an invalid identifier, a
// missing, empty or non-UTF-8 title of the new window action, a second installation and a title without an action are refused with
// an error record.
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
// The title of the new window action that the check passes, as a host passes the title of its menu table.
static const char newWindowTitle[] = "Open a Window";

static int newWindows;
static void newWindow(void) {
    newWindows++;
    eventWake();
}

static bool newWindowsReached(void *count) { return newWindows >= *(int *)count; }

// The addresses of the deep link callback in the order of their arrival. The library lends each address for the call, so the check
// copies it.
static GPtrArray *deepLinks;
static void deepLinkOpened(char *address) { g_ptr_array_add(deepLinks, g_strdup(address)); }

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

static bool answered(void *done) { return *(bool *)done; }
static void replied(GObject *source, GAsyncResult *result, gpointer done) {
    GError *error = NULL;
    GVariant *reply = g_dbus_connection_call_finish(G_DBUS_CONNECTION(source), result, &error);
    if (reply) g_variant_unref(reply);
    else {
        fprintf(stderr, "the application answered an error: %s\n", error->message);
        g_error_free(error);
    }
    *(bool *)done = true;
    eventWake();
}

// Calls method of org.freedesktop.Application on the application from the connection of a launcher and waits for the answer, which
// GApplication sends after the handlers of the call ran.
static void callApplication(GDBusConnection *launcher, const char *method, GVariant *parameters) {
    bool done = false;
    g_dbus_connection_call(launcher, identifier, "/app/soksak/launcher_test", "org.freedesktop.Application", method, parameters, NULL,
        G_DBUS_CALL_FLAGS_NONE, -1, NULL, replied, &done);
    char *what = g_strdup_printf("the answer of the application to %s", method);
    eventWait(what, answered, &done);
    g_free(what);
}

int main(int argc, char **argv) {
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
    callbacks.deep_link_opened = deepLinkOpened;
    deepLinks = g_ptr_array_new_with_free_func(g_free);
    check(sp_host_callbacks_install(&callbacks) == NULL, "the callback table installs");
    gtk_init(&argc, &argv);

    check(itemsAre("[]"), "the launcher has no action before the installation");
    testRecordsClear();
    check(!main_sp_dock_select(newWindowTitle) && recorded("native.record.error", "the launcher actions have no action with the requested title"),
        "a selection before the installation is refused with an error record");
    check(refused(installDockMenu("not an identifier", newWindowTitle), "not an identifier is not a valid application identifier"),
        "an invalid identifier is refused");
    check(refused(installDockMenu(identifier, NULL), "the new window action has no title"), "a missing title is refused");
    check(refused(installDockMenu(identifier, ""), "the new window action has no title"), "an empty title is refused");
    check(refused(installDockMenu(identifier, "\xff"), "the title of the new window action is not UTF-8"),
        "a title that is not UTF-8 is refused");
    char *missingBus = g_build_filename(data, "no-bus", NULL);
    char *missingAddress = g_strdup_printf("unix:path=%s", missingBus);
    g_setenv("DBUS_SESSION_BUS_ADDRESS", missingAddress, TRUE);
    char *answer = installDockMenu(identifier, newWindowTitle);
    check(answer && g_str_has_prefix(answer, "the application app.soksak.launcher-test is not registered on the session bus: ")
              && recorded("native.record.error", answer),
        "a session bus that cannot be reached is refused with an error record");
    free(answer);
    g_free(missingAddress);
    g_free(missingBus);

    testSessionBusUp();
    answer = installDockMenu(identifier, newWindowTitle);
    check(answer == NULL && g_application_get_default() != NULL &&
              g_strcmp0(g_application_get_application_id(g_application_get_default()), identifier) == 0,
        "the launcher actions install on the session bus in an application that the installation creates");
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
    check(refused(installDockMenu(identifier, newWindowTitle), "the launcher actions are already installed"),
        "a second installation is refused");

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
        testRecordsClear();
        callApplication(launcher, "Activate", g_variant_new("(@a{sv})", g_variant_new_array(G_VARIANT_TYPE("{sv}"), NULL, 0)));
        check(recordCount("native.record.info", "the session bus activated the application without an action") == 1,
            "Activate stores one info record of the launcher actions");
        // A desktop opens the addresses of a scheme whose desktop entry is D-Bus activatable with Open, as gapplication launch does.
        const char *addresses[] = {"soksak://core/open?path=%2Ftmp&name=a+b", "soksak://plugin.example/run", NULL};
        callApplication(launcher, "Open",
            g_variant_new("(^as@a{sv})", addresses, g_variant_new_array(G_VARIANT_TYPE("{sv}"), NULL, 0)));
        bool delivered = deepLinks->len == 2 && strcmp(g_ptr_array_index(deepLinks, 0), addresses[0]) == 0 &&
                         strcmp(g_ptr_array_index(deepLinks, 1), addresses[1]) == 0;
        for (guint index = 0; !delivered && index < deepLinks->len; index++) {
            fprintf(stderr, "the deep link callback received %s\n", (char *)g_ptr_array_index(deepLinks, index));
        }
        check(delivered, "Open delivers each address unchanged through the deep link callback in the order of the call");
        g_object_unref(launcher);
    }

    testSessionBusDown();
    g_ptr_array_unref(deepLinks);
    check(removed(data), "the files and the folders of the installation are the only content of the data folder, and are removed");
    g_free(data);
    return failures ? 1 : 0;
}
