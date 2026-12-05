// The application appearance of Linux through the host API: the dark flag is the color-scheme of the Settings portal, which the
// check serves on a private session bus, and the observer reports each change of the flag that SettingChanged announces, and no
// unchanged value. A session bus without the portal fails the read with an error record.
#define _GNU_SOURCE
#include <stdio.h>
#include <string.h>
#include "host_api_appearance.h"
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
static const char settingsInterface[] = "org.freedesktop.portal.Settings";
static const char settingsIntrospection[] =
    "<node><interface name='org.freedesktop.portal.Settings'>"
    "<method name='ReadOne'><arg type='s' direction='in'/><arg type='s' direction='in'/><arg type='v' direction='out'/></method>"
    "<signal name='SettingChanged'><arg type='s'/><arg type='s'/><arg type='v'/></signal>"
    "</interface></node>";

// The color scheme that the portal of the check serves.
static _Atomic guint32 colorScheme = 2;

static void settingsCall(GDBusConnection *connection, const char *sender, const char *path, const char *interface, const char *method,
    GVariant *parameters, GDBusMethodInvocation *invocation, gpointer data) {
    (void)connection;
    (void)sender;
    (void)path;
    (void)interface;
    (void)data;
    const char *settingNamespace = NULL;
    const char *key = NULL;
    g_variant_get(parameters, "(&s&s)", &settingNamespace, &key);
    if (strcmp(method, "ReadOne") != 0 || strcmp(settingNamespace, "org.freedesktop.appearance") != 0
        || strcmp(key, "color-scheme") != 0) {
        g_dbus_method_invocation_return_dbus_error(invocation, "org.freedesktop.portal.Error.NotFound", "the setting is not served");
        return;
    }
    g_dbus_method_invocation_return_value(invocation, g_variant_new("(v)", g_variant_new_uint32(colorScheme)));
}

static const GDBusInterfaceVTable settingsTable = {settingsCall, NULL, NULL, {0}};

static int changes;
static bool lastDark;
static void appearanceChanged(bool dark) {
    changes++;
    lastDark = dark;
}

static bool changesReached(void *count) { return changes >= *(int *)count; }

static void emitScheme(test_service *portal, const char *key, GVariant *value) {
    testServiceEmit(portal, NULL, portalPath, settingsInterface, "SettingChanged", g_variant_new("(ssv)", "org.freedesktop.appearance",
        key, value));
}

int main(void) {
    check(testRecordsStoreEverything(), "the policy that stores every level of every class is accepted");
    installMainThread((uintptr_t)directly, (uintptr_t)directly);
    sp_host_callbacks callbacks = {
#define UNUSED_ENTRY(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_CALLBACKS(UNUSED_ENTRY)
    };
    callbacks.appearance_changed = appearanceChanged;
    check(sp_host_callbacks_install(&callbacks) == NULL, "the callback table installs");
    testSessionBusUp();

    bool dark = true;
    testRecordsClear();
    check(!main_sp_application_appearance_is_dark(&dark) && testRecordFind("native.record.error", "where", "appearance"),
        "a session bus without the Settings portal fails the read with an error record");
    check(!main_sp_appearance_observe(), "a session bus without the Settings portal refuses the observer");

    test_service portal = {.name = "org.freedesktop.portal.Desktop",
        .objects = {{portalPath, settingsIntrospection, &settingsTable}}};
    testServiceStart(&portal);
    check(main_sp_application_appearance_is_dark(&dark) && !dark, "the color scheme light reads as not dark");
    check(!main_sp_application_appearance_is_dark(NULL), "a missing result is refused");
    check(main_sp_appearance_observe(), "the appearance observer registers");
    check(testRecordFind("native.observe.registered", "source", "appearance.application") != NULL,
        "the observer registers through the entrance");
    check(!main_sp_appearance_observe(), "a second observer is refused");

    colorScheme = 1;
    emitScheme(&portal, "color-scheme", g_variant_new_uint32(1));
    int one = 1;
    eventWait("the change to dark", changesReached, &one);
    check(changes == 1 && lastDark, "a change of the color scheme to dark reports dark");
    check(main_sp_application_appearance_is_dark(&dark) && dark, "the color scheme dark reads as dark");

    // A setting of another key and an unchanged flag report nothing; the change to light after them is the second report.
    emitScheme(&portal, "contrast", g_variant_new_uint32(0));
    emitScheme(&portal, "color-scheme", g_variant_new_uint32(1));
    colorScheme = 0;
    emitScheme(&portal, "color-scheme", g_variant_new_uint32(0));
    int two = 2;
    eventWait("the change to no preference", changesReached, &two);
    check(changes == 2 && !lastDark, "another key and an unchanged flag report nothing, and no preference reports light");
    check(sp_observe_count("appearance.application") == 4, "each signal of the portal is a delivery of the observer");

    testServiceStop(&portal);
    testSessionBusDown();
    return failures ? 1 : 0;
}
