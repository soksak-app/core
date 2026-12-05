#include "notifications.h"

#include <gio/gio.h>
#include <json-glib/json-glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "application_log.h"
#include "observe_glib.h"

static const char serverName[] = "org.freedesktop.Notifications";
static const char serverPath[] = "/org/freedesktop/Notifications";
static const char serverInterface[] = "org.freedesktop.Notifications";
// The action that the server invokes when the person clicks the notification itself.
static const char defaultAction[] = "default";

static sp_notification_event handler;
static void *handlerContext;
static GDBusConnection *bus;
// The last failure of a post or a removal, reported with the state event.
static char *lastError;

// A notification that the host posted and did not remove: id is the identifier that the server gave it, 0 until the server answered
// the first post. A post while another post of the identifier waits for the server is sent after that answer (repost), so it replaces
// the notification that the answer names.
typedef struct {
    char *identifier;
    char *title;
    char *body;
    guint32 id;
    bool posting;
    bool repost;
} notification;

static GHashTable *current;

// A call before the start is a defect of the binding, which the start orders before every other call.
static void requireStarted(void) {
    if (bus) return;
    fprintf(stderr, "system notifications must be started before they are used\n");
    abort();
}

static void logSignalType(const char *member, GVariant *parameters, const char *expected) {
    char *text = g_strdup_printf("%s of the notification server has the type %s, not %s", member, g_variant_get_type_string(parameters),
        expected);
    sp_log_error("notifications", text);
    g_free(text);
}

static void freeNotification(gpointer data) {
    notification *entry = data;
    g_free(entry->identifier);
    g_free(entry->title);
    g_free(entry->body);
    g_free(entry);
}

static void emitObject(JsonBuilder *builder) {
    json_builder_end_object(builder);
    JsonNode *root = json_builder_get_root(builder);
    char *text = json_to_string(root, FALSE);
    handler(handlerContext, text);
    g_free(text);
    json_node_unref(root);
    g_object_unref(builder);
}

static void emitIdentified(const char *type, const char *identifier) {
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "type");
    json_builder_add_string_value(builder, type);
    json_builder_set_member_name(builder, "identifier");
    json_builder_add_string_value(builder, identifier);
    emitObject(builder);
}

static void reportState(void) {
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "type");
    json_builder_add_string_value(builder, "state");
    json_builder_set_member_name(builder, "authorization");
    json_builder_add_string_value(builder, "authorized");
    json_builder_set_member_name(builder, "error");
    if (lastError) json_builder_add_string_value(builder, lastError);
    else json_builder_add_null_value(builder);
    emitObject(builder);
}

static gboolean reportStartState(gpointer unused) {
    (void)unused;
    reportState();
    return G_SOURCE_REMOVE;
}

// Records the failure of operation as the last failure and reports it with the state.
static void fail(const char *operation, const GError *error) {
    g_free(lastError);
    lastError = g_strdup_printf("%s: %s", operation, error->message);
    reportState();
}

static notification *notificationWithId(guint32 id) {
    GHashTableIter iterator;
    gpointer value;
    g_hash_table_iter_init(&iterator, current);
    while (g_hash_table_iter_next(&iterator, NULL, &value)) {
        notification *entry = value;
        if (entry->id == id && id != 0) return entry;
    }
    return NULL;
}

static void closeAnswered(GObject *object, GAsyncResult *result, gpointer unused) {
    (void)unused;
    GError *error = NULL;
    GVariant *reply = g_dbus_connection_call_finish(G_DBUS_CONNECTION(object), result, &error);
    if (!reply) {
        fail("remove", error);
        g_error_free(error);
        return;
    }
    g_variant_unref(reply);
}

static void closeNotification(guint32 id) {
    g_dbus_connection_call(bus, serverName, serverPath, serverInterface, "CloseNotification", g_variant_new("(u)", id), NULL,
        G_DBUS_CALL_FLAGS_NONE, -1, NULL, closeAnswered, NULL);
}

static void sendNotify(notification *entry);

static void notifyAnswered(GObject *object, GAsyncResult *result, gpointer data) {
    char *identifier = data;
    GError *error = NULL;
    GVariant *reply = g_dbus_connection_call_finish(G_DBUS_CONNECTION(object), result, &error);
    guint32 id = 0;
    if (reply) {
        g_variant_get(reply, "(u)", &id);
        g_variant_unref(reply);
    }
    notification *entry = g_hash_table_lookup(current, identifier);
    if (!reply) {
        fail("post", error);
        g_error_free(error);
    } else if (!entry) {
        // The host removed the notification while the server took it, so it is removed now.
        closeNotification(id);
    } else {
        entry->id = id;
        emitIdentified("posted", identifier);
    }
    g_free(identifier);
    if (!entry) return;
    entry->posting = false;
    if (entry->repost) {
        entry->repost = false;
        sendNotify(entry);
    }
}

static void sendNotify(notification *entry) {
    const char *actions[] = {defaultAction, "", NULL};
    const char *application = g_get_application_name();
    GVariantBuilder hints;
    g_variant_builder_init(&hints, G_VARIANT_TYPE_VARDICT);
    entry->posting = true;
    g_dbus_connection_call(bus, serverName, serverPath, serverInterface, "Notify",
        g_variant_new("(susss^asa{sv}i)", application ? application : "", entry->id, "", entry->title, entry->body, actions, &hints,
            (gint32)-1),
        G_VARIANT_TYPE("(u)"), G_DBUS_CALL_FLAGS_NONE, -1, NULL, notifyAnswered, g_strdup(entry->identifier));
}

static void actionInvoked(GDBusConnection *connection, const char *sender, const char *path, const char *interface,
    const char *member, GVariant *parameters, gpointer unused) {
    (void)connection;
    (void)sender;
    (void)path;
    (void)interface;
    (void)unused;
    if (!g_variant_is_of_type(parameters, G_VARIANT_TYPE("(us)"))) {
        logSignalType(member, parameters, "(us)");
        return;
    }
    guint32 id = 0;
    const char *action = NULL;
    g_variant_get(parameters, "(u&s)", &id, &action);
    notification *entry = notificationWithId(id);
    if (entry && strcmp(action, defaultAction) == 0) emitIdentified("activated", entry->identifier);
}

static void notificationClosed(GDBusConnection *connection, const char *sender, const char *path, const char *interface,
    const char *member, GVariant *parameters, gpointer unused) {
    (void)connection;
    (void)sender;
    (void)path;
    (void)interface;
    (void)unused;
    if (!g_variant_is_of_type(parameters, G_VARIANT_TYPE("(uu)"))) {
        logSignalType(member, parameters, "(uu)");
        return;
    }
    guint32 id = 0;
    g_variant_get(parameters, "(uu)", &id, NULL);
    notification *entry = notificationWithId(id);
    if (!entry) return;
    // A post of the identifier that waits for the server shows a new notification, which the entry then names.
    if (entry->posting) entry->id = 0;
    else g_hash_table_remove(current, entry->identifier);
}

const char *sp_notifications_start(sp_notification_event event, void *context) {
    if (bus) return "system notifications are already started";
    GError *error = NULL;
    GDBusConnection *connection = g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, &error);
    if (!connection) {
        static char reason[256];
        g_snprintf(reason, sizeof reason, "the session bus is not reachable: %s", error->message);
        g_error_free(error);
        return reason;
    }
    guint invoked = sp_observe_dbus_signal("notifications.action", SP_OBSERVE_RECORD, connection, serverName, serverInterface,
        "ActionInvoked", serverPath, actionInvoked, NULL);
    guint closed = invoked ? sp_observe_dbus_signal("notifications.closed", SP_OBSERVE_RECORD, connection, serverName,
                                 serverInterface, "NotificationClosed", serverPath, notificationClosed, NULL)
                           : 0;
    if (!closed) {
        if (invoked) g_dbus_connection_signal_unsubscribe(connection, invoked);
        g_object_unref(connection);
        return "the signals of the notification server cannot be subscribed (see the native error record)";
    }
    bus = connection;
    handler = event;
    handlerContext = context;
    current = g_hash_table_new_full(g_str_hash, g_str_equal, NULL, freeNotification);
    g_idle_add(reportStartState, NULL);
    return NULL;
}

void sp_notifications_post(const char *identifier, const char *title, const char *body) {
    requireStarted();
    notification *entry = g_hash_table_lookup(current, identifier);
    if (!entry) {
        entry = g_new0(notification, 1);
        entry->identifier = g_strdup(identifier);
        g_hash_table_insert(current, entry->identifier, entry);
    }
    g_free(entry->title);
    g_free(entry->body);
    entry->title = g_strdup(title);
    entry->body = g_strdup(body);
    if (entry->posting) entry->repost = true;
    else sendNotify(entry);
}

void sp_notifications_remove(const char *identifier) {
    requireStarted();
    notification *entry = g_hash_table_lookup(current, identifier);
    if (!entry) return;
    if (entry->id != 0) closeNotification(entry->id);
    g_hash_table_remove(current, identifier);
}

typedef struct {
    void (*done)(void *context, const char *json);
    void *context;
    char *json;
} deliveredAnswer;

static gboolean answerDelivered(gpointer data) {
    deliveredAnswer *answer = data;
    answer->done(answer->context, answer->json);
    g_free(answer->json);
    g_free(answer);
    return G_SOURCE_REMOVE;
}

void sp_notifications_delivered(void (*done)(void *context, const char *json), void *context) {
    requireStarted();
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_array(builder);
    GHashTableIter iterator;
    gpointer value;
    g_hash_table_iter_init(&iterator, current);
    while (g_hash_table_iter_next(&iterator, NULL, &value)) {
        notification *entry = value;
        if (entry->id == 0) continue;
        json_builder_begin_object(builder);
        json_builder_set_member_name(builder, "identifier");
        json_builder_add_string_value(builder, entry->identifier);
        json_builder_set_member_name(builder, "title");
        json_builder_add_string_value(builder, entry->title);
        json_builder_set_member_name(builder, "body");
        json_builder_add_string_value(builder, entry->body);
        json_builder_end_object(builder);
    }
    json_builder_end_array(builder);
    JsonNode *root = json_builder_get_root(builder);
    deliveredAnswer *answer = g_new(deliveredAnswer, 1);
    *answer = (deliveredAnswer){done, context, json_to_string(root, FALSE)};
    json_node_unref(root);
    g_object_unref(builder);
    g_idle_add(answerDelivered, answer);
}
