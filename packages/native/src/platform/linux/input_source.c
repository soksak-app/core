// Reads and changes the selected keyboard input source through the interface org.freedesktop.IBus of the IBus daemon, called with
// GDBus. libibus provides the same calls and the address lookup, but the shared object would then need libibus to load, and every
// application loads the shared object at its start, so an application could not start on a system that uses another input method
// framework; the module instead answers each input source call there with an error that names IBus.
#include "input_source.h"

#include <gio/gio.h>
#include <stdlib.h>
#include <string.h>
#include "application_log.h"
#include "observe_glib.h"

static const struct { const char *role; const char *identifier; } SPInputSourceRoles[] = {
    // The US layout engine of ibus (component simple.xml) types Latin letters without composition.
    {"latin", "xkb:us::eng"},
    // The engine of ibus-hangul composes Hangul with the 2-set layout, its default keyboard layout.
    {"korean", "hangul"},
    // The engine of ibus-mozc composes kana from romaji, its default input style.
    {"japanese", "mozc-jp"},
};

const char *sp_input_source_role_identifier(const char *role) {
    if (!role) return NULL;
    for (size_t index = 0; index < G_N_ELEMENTS(SPInputSourceRoles); index++) {
        if (strcmp(SPInputSourceRoles[index].role, role) == 0) return SPInputSourceRoles[index].identifier;
    }
    return NULL;
}

const char *sp_input_source_identifier_role(const char *identifier) {
    if (!identifier) return NULL;
    for (size_t index = 0; index < G_N_ELEMENTS(SPInputSourceRoles); index++) {
        if (strcmp(SPInputSourceRoles[index].identifier, identifier) == 0) return SPInputSourceRoles[index].role;
    }
    return NULL;
}

static const char ibusName[] = "org.freedesktop.IBus";
static const char ibusPath[] = "/org/freedesktop/IBus";
static const char ibusInterface[] = "org.freedesktop.IBus";
// The answer of the IBus daemon to a read of GlobalEngine before any engine was selected (bus/ibusimpl.c of IBus).
static const char noGlobalEngine[] = "No global engine.";

// A malloc-allocated copy of the printf result, which a caller frees with free, as it frees every string of the module.
static char *format(const char *pattern, ...) G_GNUC_PRINTF(1, 2);
static char *format(const char *pattern, ...) {
    va_list arguments;
    va_start(arguments, pattern);
    char *text = g_strdup_vprintf(pattern, arguments);
    va_end(arguments);
    char *result = strdup(text);
    g_free(text);
    if (!result) abort();
    return result;
}

// The identifier of the machine as IBus names it in the address file: the first line of /var/lib/dbus/machine-id or of
// /etc/machine-id. Returns a GLib string or NULL with *error.
static char *machineIdentifier(char **error) {
    static const char *files[] = {"/var/lib/dbus/machine-id", "/etc/machine-id"};
    for (size_t index = 0; index < G_N_ELEMENTS(files); index++) {
        char *contents = NULL;
        if (!g_file_get_contents(files[index], &contents, NULL, NULL)) continue;
        g_strstrip(contents);
        if (contents[0] != '\0') return contents;
        g_free(contents);
    }
    *error = format("IBus is not reachable: IBUS_ADDRESS is not set and the machine id that names the IBus address file is in "
                    "neither %s nor %s", files[0], files[1]);
    return NULL;
}

// The address file that the IBus daemon of the display of the process writes, as ibus_get_socket_path of libibus names it:
// IBUS_ADDRESS_FILE, or `<user config folder>/ibus/bus/<machine id>-<host>-<display>`, where a Wayland display gives the host
// `unix` and its socket name, and an X display `host:number.screen` gives its host (`unix` when empty) and its number (`0` when
// the process has no display). Returns a GLib string or NULL with *error.
static char *addressFile(char **error) {
    const char *named = g_getenv("IBUS_ADDRESS_FILE");
    if (named && named[0] != '\0') return g_strdup(named);
    char *machine = machineIdentifier(error);
    if (!machine) return NULL;
    char *host = NULL;
    char *number = NULL;
    const char *wayland = g_getenv("WAYLAND_DISPLAY");
    if (wayland && wayland[0] != '\0') {
        host = g_strdup("unix");
        number = g_strdup(wayland);
    } else {
        const char *display = g_getenv("DISPLAY");
        const char *colon = display ? strchr(display, ':') : NULL;
        host = colon && colon > display ? g_strndup(display, colon - display) : g_strdup("unix");
        if (colon && colon[1] != '\0') {
            const char *dot = strchr(colon + 1, '.');
            number = dot ? g_strndup(colon + 1, dot - colon - 1) : g_strdup(colon + 1);
        } else {
            number = g_strdup("0");
        }
    }
    char *name = g_strdup_printf("%s-%s-%s", machine, host, number);
    char *file = g_build_filename(g_get_user_config_dir(), "ibus", "bus", name, NULL);
    g_free(name);
    g_free(number);
    g_free(host);
    g_free(machine);
    return file;
}

// The address of the IBus daemon: IBUS_ADDRESS, or the line IBUS_ADDRESS= of the address file. Returns a GLib string or NULL
// with *error.
static char *ibusAddress(char **error) {
    const char *address = g_getenv("IBUS_ADDRESS");
    if (address && address[0] != '\0') return g_strdup(address);
    char *file = addressFile(error);
    if (!file) return NULL;
    char *contents = NULL;
    GError *failure = NULL;
    if (!g_file_get_contents(file, &contents, NULL, &failure)) {
        *error = g_error_matches(failure, G_FILE_ERROR, G_FILE_ERROR_NOENT)
            ? format("IBus is not reachable: IBUS_ADDRESS is not set and no IBus daemon wrote its address to %s", file)
            : format("IBus is not reachable: the IBus address file %s cannot be read: %s", file, failure->message);
        g_error_free(failure);
        g_free(file);
        return NULL;
    }
    char *found = NULL;
    char **lines = g_strsplit(contents, "\n", -1);
    for (char **line = lines; *line && !found; line++) {
        if (g_str_has_prefix(*line, "IBUS_ADDRESS=") && (*line)[strlen("IBUS_ADDRESS=")] != '\0') {
            found = g_strdup(*line + strlen("IBUS_ADDRESS="));
        }
    }
    g_strfreev(lines);
    g_free(contents);
    if (!found) *error = format("IBus is not reachable: the IBus address file %s names no IBUS_ADDRESS", file);
    g_free(file);
    return found;
}

// A selection that waits for the answer of SetGlobalEngine and for GlobalEngineChanged with its engine. The pending list owns it
// until it finishes, and an unanswered call of SetGlobalEngine owns it until the answer arrives.
typedef struct selection {
    char *identifier;
    const void *key;
    sp_input_source_adopted adopted;
    void *context;
    bool queued;
    bool calling;
    bool answered;
    bool signalled;
    bool finished;
} selection;

// The connection to the IBus daemon, kept until it closes, and the selections that wait for their engine.
static GDBusConnection *ibusBus;
static guint engineSubscription;
static gulong closeHandler;
static GPtrArray *pendingSelections;
// The calls of SetGlobalEngine of the module whose answer has not arrived, and the selections that wait for them to start. IBus
// answers SetGlobalEngine after it set the engine, but a read of the global engine while a call is outstanding can answer the
// engine before that call, which IBus sets after the read; a selection that compared that read with its engine would complete
// while IBus changes to the engine of the call. A selection therefore reads the global engine only when no call of the module is
// outstanding, also no call of an ended selection.
static guint outstandingCalls;
static GQueue queuedSelections = G_QUEUE_INIT;
// The global engine that IBus reported last to the module, by a read or by GlobalEngineChanged, or NULL before the first report:
// the engine that the active text context held for the module when a selection ends.
static char *reportedEngine;

static void reported(const char *engine) {
    g_free(reportedEngine);
    reportedEngine = g_strdup(engine);
}

static void release(selection *wait) {
    if (wait->finished && !wait->calling && !wait->queued) {
        g_free(wait->identifier);
        g_free(wait);
    }
}

static void finish(selection *wait, const char *error) {
    if (wait->finished) return;
    wait->finished = true;
    g_ptr_array_remove(pendingSelections, wait);
    wait->adopted(wait->context, error);
    release(wait);
}

// Calls finish for each pending selection that matches, on a copy of the list, because an adoption may start another selection.
static void finishMatching(bool (*matches)(selection *wait, const void *data), const void *data,
    char *(*failure)(selection *wait, const void *data)) {
    if (!pendingSelections) return;
    GPtrArray *waits = g_ptr_array_copy(pendingSelections, NULL, NULL);
    for (guint index = 0; index < waits->len; index++) {
        selection *wait = g_ptr_array_index(waits, index);
        if (wait->finished || !matches(wait, data)) continue;
        char *error = failure ? failure(wait, data) : NULL;
        finish(wait, error);
        free(error);
    }
    g_ptr_array_unref(waits);
}

static bool namesEngine(selection *wait, const void *data) {
    if (strcmp(wait->identifier, data) != 0) return false;
    wait->signalled = true;
    return wait->answered;
}

static void globalEngineChanged(GDBusConnection *connection, const char *sender, const char *path, const char *interface,
    const char *member, GVariant *parameters, gpointer unused) {
    (void)connection;
    (void)sender;
    (void)path;
    (void)interface;
    (void)member;
    (void)unused;
    if (!g_variant_is_of_type(parameters, G_VARIANT_TYPE("(s)"))) {
        char *text = g_strdup_printf("GlobalEngineChanged of IBus has the type %s, not (s)", g_variant_get_type_string(parameters));
        sp_log_error("input source", text);
        g_free(text);
        return;
    }
    const char *engine = NULL;
    g_variant_get(parameters, "(&s)", &engine);
    reported(engine);
    finishMatching(namesEngine, engine, NULL);
}

static bool anySelection(selection *wait, const void *data) {
    (void)wait;
    (void)data;
    return true;
}

static char *closedFailure(selection *wait, const void *data) {
    return format("the connection to the IBus daemon closed before IBus reported %s: %s", wait->identifier, (const char *)data);
}

static void connectionClosed(GDBusConnection *connection, gboolean remote, GError *error, gpointer unused) {
    (void)remote;
    (void)unused;
    if (connection != ibusBus) return;
    g_dbus_connection_signal_unsubscribe(ibusBus, engineSubscription);
    g_signal_handler_disconnect(ibusBus, closeHandler);
    engineSubscription = 0;
    closeHandler = 0;
    GDBusConnection *closed = ibusBus;
    ibusBus = NULL;
    finishMatching(anySelection, error ? error->message : "the connection ended", closedFailure);
    g_object_unref(closed);
}

// The connection to the IBus daemon, which the module opens at its first call and again after a close, or NULL with *error.
static GDBusConnection *ibusConnection(char **error) {
    if (ibusBus) return ibusBus;
    char *address = ibusAddress(error);
    if (!address) return NULL;
    GError *failure = NULL;
    GDBusConnection *bus = g_dbus_connection_new_for_address_sync(address,
        G_DBUS_CONNECTION_FLAGS_AUTHENTICATION_CLIENT | G_DBUS_CONNECTION_FLAGS_MESSAGE_BUS_CONNECTION, NULL, NULL, &failure);
    if (!bus) {
        *error = format("IBus is not reachable: connecting to the IBus daemon at %s failed: %s", address, failure->message);
        g_error_free(failure);
        g_free(address);
        return NULL;
    }
    g_free(address);
    g_dbus_connection_set_exit_on_close(bus, FALSE);
    guint subscription = sp_observe_dbus_signal("input_source.global_engine", SP_OBSERVE_RECORD, bus, NULL, ibusInterface,
        "GlobalEngineChanged", ibusPath, globalEngineChanged, NULL);
    gulong handler = subscription ? sp_observe_signal("input_source.closed", SP_OBSERVE_RECORD, bus, "closed",
        G_CALLBACK(connectionClosed), NULL, 0) : 0;
    if (!handler) {
        if (subscription) g_dbus_connection_signal_unsubscribe(bus, subscription);
        g_object_unref(bus);
        *error = format("IBus is not reachable: GlobalEngineChanged or the close of the connection to the IBus daemon cannot be "
                        "observed");
        return NULL;
    }
    ibusBus = bus;
    engineSubscription = subscription;
    closeHandler = handler;
    return bus;
}

static char *remoteMessage(GError *failure) {
    if (g_dbus_error_is_remote_error(failure)) g_dbus_error_strip_remote_error(failure);
    return failure->message;
}

// Reads the engine name of the global engine into *engine, a GLib string, or NULL when the daemon has no global engine. Returns
// false with *error when the read fails.
static bool readGlobalEngine(GDBusConnection *bus, char **engine, char **error) {
    GError *failure = NULL;
    GVariant *reply = g_dbus_connection_call_sync(bus, ibusName, ibusPath, "org.freedesktop.DBus.Properties", "Get",
        g_variant_new("(ss)", ibusInterface, "GlobalEngine"), G_VARIANT_TYPE("(v)"), G_DBUS_CALL_FLAGS_NONE, -1, NULL, &failure);
    if (!reply) {
        bool none = g_dbus_error_is_remote_error(failure) && strcmp(remoteMessage(failure), noGlobalEngine) == 0;
        if (none) {
            *engine = NULL;
            reported(NULL);
        } else {
            *error = format("IBus does not answer its global engine: %s", failure->message);
        }
        g_error_free(failure);
        return none;
    }
    // The property holds the serialized IBusEngineDesc in a variant: ("IBusEngineDesc", attachments, name, long name, ...).
    GVariant *value = NULL;
    g_variant_get(reply, "(v)", &value);
    while (g_variant_is_of_type(value, G_VARIANT_TYPE_VARIANT)) {
        GVariant *inner = g_variant_get_variant(value);
        g_variant_unref(value);
        value = inner;
    }
    bool described = g_variant_is_of_type(value, G_VARIANT_TYPE_TUPLE) && g_variant_n_children(value) > 2;
    GVariant *type = described ? g_variant_get_child_value(value, 0) : NULL;
    GVariant *name = described ? g_variant_get_child_value(value, 2) : NULL;
    described = described && g_variant_is_of_type(type, G_VARIANT_TYPE_STRING)
        && strcmp(g_variant_get_string(type, NULL), "IBusEngineDesc") == 0 && g_variant_is_of_type(name, G_VARIANT_TYPE_STRING);
    if (described) {
        *engine = g_variant_dup_string(name, NULL);
        reported(*engine);
    } else {
        *error = format("the global engine of IBus has the type %s, not an IBusEngineDesc", g_variant_get_type_string(value));
    }
    if (type) g_variant_unref(type);
    if (name) g_variant_unref(name);
    g_variant_unref(value);
    g_variant_unref(reply);
    return described;
}

char *sp_input_source_current(char **error) {
    char *reason = NULL;
    GDBusConnection *bus = ibusConnection(&reason);
    char *engine = NULL;
    if (bus && readGlobalEngine(bus, &engine, &reason) && !engine) {
        reason = format("IBus has no global engine: no engine was selected since the IBus daemon started");
    }
    if (!engine) {
        if (error) *error = reason;
        else free(reason);
        return NULL;
    }
    char *result = strdup(engine);
    g_free(engine);
    if (!result) abort();
    return result;
}

// Whether the daemon knows the engine identifier, from GetEnginesByNames, or false with *error.
static bool engineKnown(GDBusConnection *bus, const char *identifier, char **error) {
    const char *names[] = {identifier, NULL};
    GError *failure = NULL;
    GVariant *reply = g_dbus_connection_call_sync(bus, ibusName, ibusPath, ibusInterface, "GetEnginesByNames",
        g_variant_new("(^as)", names), G_VARIANT_TYPE("(av)"), G_DBUS_CALL_FLAGS_NONE, -1, NULL, &failure);
    if (!reply) {
        *error = format("selecting %s failed: IBus does not list its engines: %s", identifier, failure->message);
        g_error_free(failure);
        return false;
    }
    GVariant *engines = g_variant_get_child_value(reply, 0);
    bool known = g_variant_n_children(engines) > 0;
    g_variant_unref(engines);
    g_variant_unref(reply);
    if (!known) *error = format("selecting %s failed: IBus has no engine with this name", identifier);
    return known;
}

// Finishes the selection of an answer of SetGlobalEngine, or releases one that an end or a close finished before the answer.
static void answer(selection *wait, GVariant *reply, GError *failure) {
    if (wait->finished) {
        if (reply) g_variant_unref(reply);
        if (failure) {
            char *text = g_strdup_printf("selecting %s failed after its selection ended: %s", wait->identifier, remoteMessage(failure));
            sp_log_error("input source", text);
            g_free(text);
            g_error_free(failure);
        }
        release(wait);
        return;
    }
    if (!reply) {
        char *error = format("selecting %s failed: IBus refused it: %s", wait->identifier, remoteMessage(failure));
        g_error_free(failure);
        sp_log_error("input source", error);
        finish(wait, error);
        free(error);
        return;
    }
    g_variant_unref(reply);
    wait->answered = true;
    if (wait->signalled) finish(wait, NULL);
}

static void startQueued(void);

// The answer of SetGlobalEngine: the call is no longer outstanding, so the queued selections start when no other call is.
static void selectionAnswered(GObject *source, GAsyncResult *result, gpointer data) {
    selection *wait = data;
    wait->calling = false;
    outstandingCalls--;
    GError *failure = NULL;
    GVariant *reply = g_dbus_connection_call_finish(G_DBUS_CONNECTION(source), result, &failure);
    answer(wait, reply, failure);
    startQueued();
}

// Reads the global engine and finishes the selection when IBus holds its engine, or calls SetGlobalEngine.
static void start(selection *wait) {
    char *error = NULL;
    GDBusConnection *bus = ibusConnection(&error);
    char *current = NULL;
    if (!bus || !readGlobalEngine(bus, &current, &error)) {
        sp_log_error("input source", error);
        finish(wait, error);
        free(error);
        return;
    }
    bool selected = current && strcmp(current, wait->identifier) == 0;
    g_free(current);
    if (selected) {
        finish(wait, NULL);
        return;
    }
    wait->calling = true;
    outstandingCalls++;
    g_dbus_connection_call(bus, ibusName, ibusPath, ibusInterface, "SetGlobalEngine", g_variant_new("(s)", wait->identifier), NULL,
        G_DBUS_CALL_FLAGS_NONE, -1, NULL, selectionAnswered, wait);
}

// Starts the queued selections in order while no call is outstanding, and releases the ones that an end or a close finished.
static void startQueued(void) {
    while (outstandingCalls == 0 && !g_queue_is_empty(&queuedSelections)) {
        selection *wait = g_queue_pop_head(&queuedSelections);
        wait->queued = false;
        if (wait->finished) release(wait);
        else start(wait);
    }
}

void sp_input_source_select_and_await(const char *identifier, const void *key, sp_input_source_adopted adopted, void *context) {
    if (!adopted) {
        sp_log_error("input source", "the adoption callback is required");
        return;
    }
    if (!identifier || !g_utf8_validate(identifier, -1, NULL)) {
        adopted(context, "the identifier to select is missing or not valid UTF-8");
        return;
    }
    char *error = NULL;
    GDBusConnection *bus = ibusConnection(&error);
    if (!bus || !engineKnown(bus, identifier, &error)) {
        sp_log_error("input source", error);
        adopted(context, error);
        free(error);
        return;
    }
    selection *wait = g_new0(selection, 1);
    wait->identifier = g_strdup(identifier);
    wait->key = key;
    wait->adopted = adopted;
    wait->context = context;
    if (!pendingSelections) pendingSelections = g_ptr_array_new();
    g_ptr_array_add(pendingSelections, wait);
    if (outstandingCalls == 0) {
        start(wait);
    } else {
        wait->queued = true;
        g_queue_push_tail(&queuedSelections, wait);
    }
}

// The selections of one key that an end finishes, and the reason that their failure names.
typedef struct {
    const void *key;
    const char *reason;
} selectionEnd;

static bool hasKey(selection *wait, const void *data) { return wait->key == ((const selectionEnd *)data)->key; }

// The failure names the engine that IBus reported last, not a read at the end: the daemon may hold the engine already while its
// answer and its signal still wait in the main context, and the selection completes only on those reports.
static char *endFailure(selection *wait, const void *data) {
    return format("the key view's text input context holds %s, not %s, before %s", reportedEngine ? reportedEngine : "no global engine",
        wait->identifier, ((const selectionEnd *)data)->reason);
}

void sp_input_source_selection_end(const void *key, const char *reason) {
    if (!key) return;
    selectionEnd end = {key, reason ? reason : "its wait ended"};
    finishMatching(hasKey, &end, endFailure);
}
