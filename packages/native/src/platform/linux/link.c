#include "link.h"

#include <gio/gio.h>
#include <stdlib.h>
#include <string.h>
#include "application_log.h"
#include "observe_glib.h"

// The OpenURI portal opens a URL with the handler that the desktop chose for its scheme, and it starts that handler outside the
// process. Its call returns a request object at once, before the handler starts, and the portal tells the result with the signal
// Response of that object (org.freedesktop.portal.Request). The library subscribes to that signal before the call, at the object
// path that the handle token of the call names, so the answer is not missed. The call names no parent window, because the host API
// passes none.
static const char portalName[] = "org.freedesktop.portal.Desktop";
static const char portalPath[] = "/org/freedesktop/portal/desktop";
static const char openUriInterface[] = "org.freedesktop.portal.OpenURI";
static const char requestInterface[] = "org.freedesktop.portal.Request";

// The number of the last request, which makes the handle token of each request unique in the process.
static unsigned requests;

typedef struct {
    GDBusConnection *bus;
    guint subscription;
} pendingRequest;

static void requestEnd(pendingRequest *request) {
    g_dbus_connection_signal_unsubscribe(request->bus, request->subscription);
    g_object_unref(request->bus);
    g_free(request);
}

// Stores the reason as an error record and returns it as the failure text of the caller.
static char *refuse(const char *reason) {
    sp_log_error("link", reason);
    return strdup(reason);
}

static char *refuseError(const char *what, GError *error) {
    char *reason = g_strdup_printf("%s: %s", what, error->message);
    g_error_free(error);
    char *failure = refuse(reason);
    g_free(reason);
    return failure;
}

static void requestAnswered(GDBusConnection *connection, const char *sender, const char *path, const char *interface,
    const char *member, GVariant *parameters, gpointer data) {
    (void)connection;
    (void)sender;
    (void)path;
    (void)interface;
    (void)member;
    requestEnd(data);
    if (!g_variant_is_of_type(parameters, G_VARIANT_TYPE("(ua{sv})"))) {
        sp_log_error("link", "the Response of the OpenURI portal is not of the type (ua{sv})");
        return;
    }
    guint32 response = 0;
    g_variant_get(parameters, "(u@a{sv})", &response, NULL);
    if (response == 0) {
        sp_log_info("link", "the OpenURI portal opened the link URL");
        return;
    }
    char *text = g_strdup_printf("the OpenURI portal did not open the link URL: response %u", response);
    sp_log_error("link", text);
    g_free(text);
}

char *sp_link_open(const char *url) {
    if (!url) return refuse("link URL is missing");
    GError *error = NULL;
    GUri *parsed = g_uri_parse(url, G_URI_FLAGS_NONE, &error);
    if (!parsed) return refuseError("link URL does not parse", error);
    g_uri_unref(parsed);
    GDBusConnection *bus = g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, &error);
    if (!bus) return refuseError("the OpenURI portal does not open the link URL: the session bus is not reachable", error);
    char *token = g_strdup_printf("soksak_link_%u", ++requests);
    char *requester = g_strdup(g_dbus_connection_get_unique_name(bus) + 1);
    g_strdelimit(requester, ".", '_');
    char *handle = g_strdup_printf("%s/request/%s/%s", portalPath, requester, token);
    g_free(requester);
    pendingRequest *request = g_new0(pendingRequest, 1);
    request->bus = bus;
    request->subscription = sp_observe_dbus_signal("link.response", SP_OBSERVE_RECORD, bus, portalName, requestInterface, "Response",
        handle, requestAnswered, request);
    if (!request->subscription) {
        g_free(token);
        g_free(handle);
        g_object_unref(bus);
        g_free(request);
        return refuse("the OpenURI portal does not open the link URL: the answer of the portal cannot be observed");
    }
    GVariantBuilder options;
    g_variant_builder_init(&options, G_VARIANT_TYPE_VARDICT);
    g_variant_builder_add(&options, "{sv}", "handle_token", g_variant_new_string(token));
    g_free(token);
    GVariant *reply = g_dbus_connection_call_sync(bus, portalName, portalPath, openUriInterface, "OpenURI",
        g_variant_new("(ssa{sv})", "", url, &options), G_VARIANT_TYPE("(o)"), G_DBUS_CALL_FLAGS_NONE, -1, NULL, &error);
    if (!reply) {
        g_free(handle);
        requestEnd(request);
        return refuseError("the OpenURI portal does not open the link URL", error);
    }
    const char *answered = NULL;
    g_variant_get(reply, "(&o)", &answered);
    if (strcmp(answered, handle) != 0) {
        // A portal before version 0.9 ignores the handle token, so its Response arrives at another object, which is not observed.
        char *text = g_strdup_printf("the OpenURI portal answered the request %s, not %s, so its response is not observed", answered,
            handle);
        sp_log_error("link", text);
        g_free(text);
        requestEnd(request);
    }
    g_variant_unref(reply);
    g_free(handle);
    return NULL;
}
