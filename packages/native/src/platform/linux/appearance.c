#include "appearance.h"

#include <gio/gio.h>
#include <string.h>
#include "application_log.h"
#include "observe_glib.h"

static const char portalName[] = "org.freedesktop.portal.Desktop";
static const char portalPath[] = "/org/freedesktop/portal/desktop";
static const char settingsInterface[] = "org.freedesktop.portal.Settings";
static const char appearanceNamespace[] = "org.freedesktop.appearance";
static const char colorSchemeKey[] = "color-scheme";

// The value of color-scheme that names a preference of dark.
enum { kColorSchemeDark = 1 };

static void logError(const char *what, const GError *error) {
    char *text = g_strdup_printf("%s: %s", what, error->message);
    sp_log_error("appearance", text);
    g_free(text);
}

// Reads the dark flag of a color-scheme value, or returns false after an error record when it is not an unsigned integer.
static bool darkOfValue(GVariant *value, bool *dark) {
    if (!g_variant_is_of_type(value, G_VARIANT_TYPE_UINT32)) {
        char *text = g_strdup_printf("the color-scheme of the Settings portal has the type %s, not u", g_variant_get_type_string(value));
        sp_log_error("appearance", text);
        g_free(text);
        return false;
    }
    *dark = g_variant_get_uint32(value) == kColorSchemeDark;
    return true;
}

static GDBusConnection *sessionBus(void) {
    GError *error = NULL;
    GDBusConnection *bus = g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, &error);
    if (!bus) {
        logError("the session bus is not reachable", error);
        g_error_free(error);
    }
    return bus;
}

static bool readDark(GDBusConnection *bus, bool *dark) {
    GError *error = NULL;
    GVariant *reply = g_dbus_connection_call_sync(bus, portalName, portalPath, settingsInterface, "ReadOne",
        g_variant_new("(ss)", appearanceNamespace, colorSchemeKey), G_VARIANT_TYPE("(v)"), G_DBUS_CALL_FLAGS_NONE, -1, NULL, &error);
    if (!reply) {
        logError("the Settings portal does not read org.freedesktop.appearance color-scheme", error);
        g_error_free(error);
        return false;
    }
    GVariant *value = NULL;
    g_variant_get(reply, "(v)", &value);
    bool read = darkOfValue(value, dark);
    g_variant_unref(value);
    g_variant_unref(reply);
    return read;
}

bool sp_application_appearance_is_dark(bool *dark) {
    if (!dark) {
        sp_log_error("appearance", "the result of the application appearance is missing");
        return false;
    }
    GDBusConnection *bus = sessionBus();
    if (!bus) return false;
    bool read = readDark(bus, dark);
    g_object_unref(bus);
    return read;
}

// The observer of the color scheme. It delivers the dark flag only when the flag changes.
static const char appearanceSource[] = "appearance.application";
static void (*appearanceReport)(bool dark);
static bool appearanceDark;
static GDBusConnection *appearanceBus;

static void settingChanged(GDBusConnection *connection, const char *sender, const char *path, const char *interface,
    const char *member, GVariant *parameters, gpointer unused) {
    (void)connection;
    (void)sender;
    (void)path;
    (void)interface;
    (void)member;
    (void)unused;
    if (!g_variant_is_of_type(parameters, G_VARIANT_TYPE("(ssv)"))) {
        char *text = g_strdup_printf("SettingChanged of the Settings portal has the type %s, not (ssv)",
            g_variant_get_type_string(parameters));
        sp_log_error("appearance", text);
        g_free(text);
        return;
    }
    const char *settingNamespace = NULL;
    const char *key = NULL;
    GVariant *value = NULL;
    g_variant_get(parameters, "(&s&sv)", &settingNamespace, &key, &value);
    bool dark = false;
    bool changed = strcmp(settingNamespace, appearanceNamespace) == 0 && strcmp(key, colorSchemeKey) == 0
        && darkOfValue(value, &dark) && dark != appearanceDark;
    g_variant_unref(value);
    if (!changed) return;
    appearanceDark = dark;
    appearanceReport(dark);
}

bool sp_appearance_observe(void (*report)(bool dark)) {
    if (!report) {
        sp_log_error("appearance", "the appearance report is missing");
        return false;
    }
    if (appearanceReport) {
        sp_log_error("appearance", "an appearance observer is already registered");
        return false;
    }
    GDBusConnection *bus = sessionBus();
    if (!bus) return false;
    // The subscription comes before the read, so a change between the two is delivered and compared with the flag that was read.
    guint subscription = sp_observe_dbus_signal(appearanceSource, SP_OBSERVE_RECORD, bus, portalName, settingsInterface,
        "SettingChanged", portalPath, settingChanged, NULL);
    bool dark = false;
    if (!subscription || !readDark(bus, &dark)) {
        if (subscription) g_dbus_connection_signal_unsubscribe(bus, subscription);
        g_object_unref(bus);
        return false;
    }
    appearanceBus = bus;
    appearanceDark = dark;
    appearanceReport = report;
    return true;
}
