#include "quit_request.h"

#include <gio/gio.h>
#include <gtk/gtk.h>
#include <string.h>
#include "application_log.h"
#include "clipboard.h"
#include "observe_glib.h"

static const char portalName[] = "org.freedesktop.portal.Desktop";
static const char portalPath[] = "/org/freedesktop/portal/desktop";
static const char inhibitInterface[] = "org.freedesktop.portal.Inhibit";
static const char requestInterface[] = "org.freedesktop.portal.Request";
// The tokens of the monitor request and of its session, which name their object paths (org.freedesktop.portal.Request).
static const char monitorToken[] = "soksak_quit_monitor";
static const char sessionToken[] = "soksak_quit_session";
// The flag of Inhibit that holds the end of the session, and the session states of StateChanged.
enum { kInhibitLogout = 1, kSessionRunning = 1, kSessionQueryEnd = 2 };

static void (*requestFunction)(int senderPid, const char *sender);
static GDBusConnection *bus;
static char *sessionHandle;
// The inhibitor of a Query End: none, asked for and not yet answered by the portal, or held with its request handle.
static enum { inhibitNone, inhibitAsked, inhibitHeld } inhibitState;
static char *inhibitHandle;
// The Query End signals that wait for the answer of the portal to the inhibitor before their QueryEndResponse.
static unsigned queryEndsWaiting;
// Whether the inhibitor is released as soon as the portal answers it, and whether it is released when the session runs again.
static bool releaseWhenHeld;
static bool releaseWhenRunning;

static void logError(const char *what, const GError *error) {
    char *text = g_strdup_printf("%s: %s", what, error->message);
    sp_log_error("quit request", text);
    g_free(text);
}

// The object path of a request or a session of the portal for the token: the unique name of the connection without its colon and
// with each dot replaced by an underscore, then the token.
static char *portalObjectPath(const char *kind, const char *token) {
    char *sender = g_strdup(g_dbus_connection_get_unique_name(bus) + 1);
    g_strdelimit(sender, ".", '_');
    char *path = g_strdup_printf("%s/%s/%s/%s", portalPath, kind, sender, token);
    g_free(sender);
    return path;
}

static void callAnswered(GObject *object, GAsyncResult *result, gpointer data) {
    GError *error = NULL;
    GVariant *reply = g_dbus_connection_call_finish(G_DBUS_CONNECTION(object), result, &error);
    if (!reply) {
        logError(data, error);
        g_error_free(error);
        return;
    }
    g_variant_unref(reply);
}

static void answerQueryEnd(void) {
    g_dbus_connection_call(bus, portalName, portalPath, inhibitInterface, "QueryEndResponse", g_variant_new("(o)", sessionHandle),
        NULL, G_DBUS_CALL_FLAGS_NONE, -1, NULL, callAnswered, (gpointer) "QueryEndResponse of the Inhibit portal fails");
}

static void releaseInhibitor(void) {
    g_dbus_connection_call(bus, portalName, inhibitHandle, requestInterface, "Close", NULL, NULL, G_DBUS_CALL_FLAGS_NONE, -1, NULL,
        callAnswered, (gpointer) "the inhibitor of the end of the session cannot be released");
    g_free(inhibitHandle);
    inhibitHandle = NULL;
    inhibitState = inhibitNone;
    releaseWhenHeld = false;
    releaseWhenRunning = false;
}

static void inhibitAnswered(GObject *object, GAsyncResult *result, gpointer unused) {
    (void)unused;
    GError *error = NULL;
    GVariant *reply = g_dbus_connection_call_finish(G_DBUS_CONNECTION(object), result, &error);
    if (reply) {
        g_variant_get(reply, "(o)", &inhibitHandle);
        g_variant_unref(reply);
        inhibitState = inhibitHeld;
    } else {
        logError("the Inhibit portal does not hold the end of the session", error);
        g_error_free(error);
        inhibitState = inhibitNone;
    }
    // The portal waits for the answer to each Query End, with or without an inhibitor.
    for (; queryEndsWaiting > 0; queryEndsWaiting--) answerQueryEnd();
    if (inhibitState == inhibitHeld && releaseWhenHeld) releaseInhibitor();
}

static void queryEnd(void) {
    if (inhibitState == inhibitNone) {
        GVariantBuilder options;
        g_variant_builder_init(&options, G_VARIANT_TYPE_VARDICT);
        g_variant_builder_add(&options, "{sv}", "reason", g_variant_new_string("the application saves its open windows"));
        g_dbus_connection_call(bus, portalName, portalPath, inhibitInterface, "Inhibit",
            g_variant_new("(sua{sv})", "", (guint32)kInhibitLogout, &options), G_VARIANT_TYPE("(o)"), G_DBUS_CALL_FLAGS_NONE, -1, NULL,
            inhibitAnswered, NULL);
        inhibitState = inhibitAsked;
        queryEndsWaiting++;
    } else if (inhibitState == inhibitAsked) {
        queryEndsWaiting++;
    } else {
        answerQueryEnd();
    }
    // A new Query End is a new request of the host, which answers or cancels it again.
    releaseWhenHeld = false;
    releaseWhenRunning = false;
    requestFunction(0, NULL);
}

static void stateChanged(GDBusConnection *connection, const char *sender, const char *path, const char *interface,
    const char *member, GVariant *parameters, gpointer unused) {
    (void)connection;
    (void)sender;
    (void)path;
    (void)interface;
    (void)member;
    (void)unused;
    if (!g_variant_is_of_type(parameters, G_VARIANT_TYPE("(oa{sv})"))) {
        char *text = g_strdup_printf("StateChanged of the Inhibit portal has the type %s, not (oa{sv})",
            g_variant_get_type_string(parameters));
        sp_log_error("quit request", text);
        g_free(text);
        return;
    }
    const char *session = NULL;
    GVariant *state = NULL;
    g_variant_get(parameters, "(&o@a{sv})", &session, &state);
    guint32 sessionState = 0;
    bool known = g_variant_lookup(state, "session-state", "u", &sessionState);
    g_variant_unref(state);
    if (strcmp(session, sessionHandle) != 0) return;
    if (!known) {
        sp_log_error("quit request", "StateChanged of the Inhibit portal has no session-state of the type u");
        return;
    }
    if (sessionState == kSessionQueryEnd) {
        queryEnd();
    } else if (sessionState == kSessionRunning && releaseWhenRunning) {
        // The person kept the session after the host cancelled, so the inhibitor holds nothing any more.
        if (inhibitState == inhibitHeld) releaseInhibitor();
        else if (inhibitState == inhibitAsked) releaseWhenHeld = true;
    }
}

static void monitorAnswered(GDBusConnection *connection, const char *sender, const char *path, const char *interface,
    const char *member, GVariant *parameters, gpointer unused) {
    (void)connection;
    (void)sender;
    (void)path;
    (void)interface;
    (void)member;
    (void)unused;
    guint32 response = 0;
    if (!g_variant_is_of_type(parameters, G_VARIANT_TYPE("(ua{sv})"))) {
        sp_log_error("quit request", "the Response of the session monitor of the Inhibit portal is not of the type (ua{sv})");
        return;
    }
    g_variant_get(parameters, "(u@a{sv})", &response, NULL);
    if (response == 0) return;
    char *text = g_strdup_printf("the Inhibit portal refused the session monitor with the response %u", response);
    sp_log_error("quit request", text);
    g_free(text);
}

bool sp_quit_request_install(void (*request)(int senderPid, const char *sender)) {
    if (requestFunction || !request) return false;
    GError *error = NULL;
    GDBusConnection *connection = g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, &error);
    if (!connection) {
        logError("the session bus is not reachable", error);
        g_error_free(error);
        return false;
    }
    bus = connection;
    char *monitorPath = portalObjectPath("request", monitorToken);
    sessionHandle = portalObjectPath("session", sessionToken);
    // The subscriptions come before the call, so the answer of the portal and the first state are not missed.
    guint answered = sp_observe_dbus_signal("quit_request.monitor", SP_OBSERVE_RECORD, bus, portalName, requestInterface, "Response",
        monitorPath, monitorAnswered, NULL);
    guint states = answered ? sp_observe_dbus_signal("quit_request", SP_OBSERVE_RECORD, bus, portalName, inhibitInterface,
                                  "StateChanged", portalPath, stateChanged, NULL)
                            : 0;
    GVariant *reply = NULL;
    if (states) {
        GVariantBuilder options;
        g_variant_builder_init(&options, G_VARIANT_TYPE_VARDICT);
        g_variant_builder_add(&options, "{sv}", "handle_token", g_variant_new_string(monitorToken));
        g_variant_builder_add(&options, "{sv}", "session_handle_token", g_variant_new_string(sessionToken));
        reply = g_dbus_connection_call_sync(bus, portalName, portalPath, inhibitInterface, "CreateMonitor",
            g_variant_new("(sa{sv})", "", &options), G_VARIANT_TYPE("(o)"), G_DBUS_CALL_FLAGS_NONE, -1, NULL, &error);
        if (!reply) {
            logError("the Inhibit portal does not create the session monitor", error);
            g_error_free(error);
        }
    }
    g_free(monitorPath);
    if (!reply) {
        if (answered) g_dbus_connection_signal_unsubscribe(bus, answered);
        if (states) g_dbus_connection_signal_unsubscribe(bus, states);
        g_clear_pointer(&sessionHandle, g_free);
        g_clear_object(&bus);
        return false;
    }
    g_variant_unref(reply);
    requestFunction = request;
    return true;
}

int sp_quit_request_event_type(void) {
    GdkEvent *event = gtk_get_current_event();
    if (!event) return -1;
    int type = (int)gdk_event_get_event_type(event);
    gdk_event_free(event);
    return type;
}

void sp_quit_request_answer(void) {
    sp_log_info("quit request", "the host answered the quit request");
    // The process ends after this call, and the texts that it wrote to a clipboard end with it unless the clipboard manager stores
    // them now.
    sp_clipboard_store();
    if (inhibitState == inhibitHeld) releaseInhibitor();
    else if (inhibitState == inhibitAsked) releaseWhenHeld = true;
}

void sp_quit_request_cancel(void) {
    sp_log_info("quit request", "the host cancelled the quit request");
    if (inhibitState != inhibitNone) releaseWhenRunning = true;
}
