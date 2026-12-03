// The one entrance of the native library for observers, timers and file descriptor sources (observe.h, observe_glib.h).
#include "observe_glib.h"

#include <json-glib/json-glib.h>
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include "event_ring.h"

// One record for each source. The table has a fixed size, so a delivery never allocates; the records are never removed, so a pointer
// to one stays valid for the process.
enum { kMaxSources = 128, kNameBytes = 64 };

typedef struct {
    char name[kNameBytes];
    sp_observe_mode mode;
    _Atomic unsigned long long registrations;
    _Atomic unsigned long long removals;
    _Atomic unsigned long long total;
    _Atomic unsigned long long pending;
    _Atomic uint64_t lastSummary;
} source_record;

static source_record records[kMaxSources];
static size_t recordCount;
static GMutex tableLock;

// At most one summary of a counted source is stored in this interval.
static const uint64_t summaryIntervalNs = 1000000000u;

typedef uint64_t (*summary_clock)(void);
// The clock of the summaries that a check sets, or none for the monotonic clock (sp_observe_test_set_clock).
static _Atomic(summary_clock) summaryClock;

static uint64_t monotonicNs(void) {
    summary_clock readNow = atomic_load_explicit(&summaryClock, memory_order_acquire);
    if (readNow) return readNow();
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return (uint64_t)now.tv_sec * 1000000000u + (uint64_t)now.tv_nsec;
}

void sp_observe_test_set_clock(uint64_t (*now)(void)) {
    atomic_store_explicit(&summaryClock, now, memory_order_release);
}

static bool validSource(const char *source) {
    if (!source) return false;
    size_t length = strlen(source);
    if (length == 0 || length >= kNameBytes) return false;
    for (size_t index = 0; index < length; index++) {
        char c = source[index];
        if (!((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '.' || c == '_' || c == '-')) return false;
    }
    return true;
}

// The JSON text of the members that build adds to an object, which the caller frees with g_free. json-glib escapes the free text of
// a reason and a target.
static char *objectText(void (*build)(JsonBuilder *builder, const void *context), const void *context) {
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    build(builder, context);
    json_builder_end_object(builder);
    JsonNode *root = json_builder_get_root(builder);
    char *text = json_to_string(root, FALSE);
    json_node_unref(root);
    g_object_unref(builder);
    return text;
}

typedef struct {
    const char *source;
    const char *kind;
    const char *reason;
} failure_fields;

static void buildFailure(JsonBuilder *builder, const void *context) {
    const failure_fields *fields = context;
    json_builder_set_member_name(builder, "source");
    json_builder_add_string_value(builder, fields->source ? fields->source : "");
    json_builder_set_member_name(builder, "kind");
    json_builder_add_string_value(builder, fields->kind);
    json_builder_set_member_name(builder, "reason");
    json_builder_add_string_value(builder, fields->reason);
}

// Stores `native.observe.failed`: the reason is free text.
static void fail(const char *source, const char *kind, const char *reason) {
    failure_fields fields = {source, kind, reason};
    char *text = objectText(buildFailure, &fields);
    sp_event(SP_CLASS_LIFECYCLE, SP_EVENT_ERROR, "native.observe.failed", text);
    g_free(text);
}

// The record of `source`, created by its first registration, or NULL after the event `native.observe.failed`. A source that a
// second registration names with another mode is refused, as its deliveries would be recorded in two ways.
static source_record *registerSource(const char *source, sp_observe_mode mode, const char *kind) {
    if (!validSource(source) || (mode != SP_OBSERVE_RECORD && mode != SP_OBSERVE_COUNT && mode != SP_OBSERVE_STORED)) {
        fail(source, kind, "the source name is not 1 to 63 characters of a to z, 0 to 9 and ._-, or the mode is unknown");
        return NULL;
    }
    source_record *found = NULL;
    bool full = false;
    g_mutex_lock(&tableLock);
    for (size_t index = 0; index < recordCount && !found; index++) {
        if (strcmp(records[index].name, source) == 0) found = &records[index];
    }
    if (!found && recordCount < kMaxSources) {
        found = &records[recordCount++];
        g_strlcpy(found->name, source, kNameBytes);
        found->mode = mode;
        atomic_store_explicit(&found->lastSummary, monotonicNs(), memory_order_relaxed);
    } else if (!found) {
        full = true;
    }
    g_mutex_unlock(&tableLock);
    if (full) {
        fail(source, kind, "the table of sources is full");
        return NULL;
    }
    if (found->mode != mode) {
        fail(source, kind, "the source is registered with another mode");
        return NULL;
    }
    return found;
}

static source_record *lookup(const char *source) {
    source_record *found = NULL;
    g_mutex_lock(&tableLock);
    for (size_t index = 0; index < recordCount && !found; index++) {
        if (strcmp(records[index].name, source) == 0) found = &records[index];
    }
    g_mutex_unlock(&tableLock);
    return found;
}

static const char *modeName(sp_observe_mode mode) {
    return mode == SP_OBSERVE_COUNT ? "count" : mode == SP_OBSERVE_STORED ? "stored" : "record";
}

typedef struct {
    const char *source;
    const char *kind;
    const char *target;
    sp_observe_mode mode;
    unsigned long long registrations;
} registration_fields;

static void buildRegistration(JsonBuilder *builder, const void *context) {
    const registration_fields *fields = context;
    json_builder_set_member_name(builder, "source");
    json_builder_add_string_value(builder, fields->source);
    json_builder_set_member_name(builder, "kind");
    json_builder_add_string_value(builder, fields->kind);
    json_builder_set_member_name(builder, "target");
    json_builder_add_string_value(builder, fields->target ? fields->target : "");
    json_builder_set_member_name(builder, "mode");
    json_builder_add_string_value(builder, modeName(fields->mode));
    json_builder_set_member_name(builder, "registrations");
    json_builder_add_int_value(builder, (gint64)fields->registrations);
}

// Stores `native.observe.registered` and returns the record, or NULL after the failure event.
static source_record *recordRegistration(const char *source, sp_observe_mode mode, const char *kind, const char *target) {
    source_record *record = registerSource(source, mode, kind);
    if (!record) return NULL;
    unsigned long long number = atomic_fetch_add_explicit(&record->registrations, 1, memory_order_relaxed) + 1;
    registration_fields fields = {source, kind, target, mode, number};
    char *text = objectText(buildRegistration, &fields);
    sp_event(SP_CLASS_LIFECYCLE, SP_EVENT_INFO, "native.observe.registered", text);
    g_free(text);
    return record;
}

// Stores the summary of a counted source: the count since the earlier summary, the total and the microseconds between them.
static void summarize(source_record *record, uint64_t now, uint64_t before) {
    unsigned long long count = atomic_exchange_explicit(&record->pending, 0, memory_order_relaxed);
    if (count == 0) return;
    char fields[192];
    snprintf(fields, sizeof fields, "{\"source\":\"%s\",\"count\":%llu,\"total\":%llu,\"micros\":%llu}", record->name, count,
        (unsigned long long)atomic_load_explicit(&record->total, memory_order_relaxed),
        before == 0 ? 0ull : (unsigned long long)((now - before) / 1000u));
    sp_event(SP_CLASS_FRAME, SP_EVENT_DEBUG, "native.observe.counted", fields);
}

static void deliver(source_record *record) {
    unsigned long long total = atomic_fetch_add_explicit(&record->total, 1, memory_order_relaxed) + 1;
    if (record->mode == SP_OBSERVE_STORED) return;
    if (record->mode == SP_OBSERVE_RECORD) {
        if (!sp_event_gate(SP_CLASS_INPUT, SP_EVENT_DEBUG)) return;
        char fields[128];
        snprintf(fields, sizeof fields, "{\"source\":\"%s\",\"count\":%llu}", record->name, total);
        sp_event(SP_CLASS_INPUT, SP_EVENT_DEBUG, "native.observe.delivered", fields);
        return;
    }
    atomic_fetch_add_explicit(&record->pending, 1, memory_order_relaxed);
    // A closed gate leaves the summary due: the count stays in pending, so the first summary after the gate opens holds the deliveries
    // since the earlier one. Nothing is refused, so the gate counts nothing and an iteration of the main context does not wake the writer.
    if (!sp_event_enabled(SP_CLASS_FRAME, SP_EVENT_DEBUG)) return;
    uint64_t now = monotonicNs();
    uint64_t last = atomic_load_explicit(&record->lastSummary, memory_order_relaxed);
    if (now - last >= summaryIntervalNs && atomic_compare_exchange_strong_explicit(&record->lastSummary, &last, now,
                                               memory_order_relaxed, memory_order_relaxed)) {
        summarize(record, now, last);
    }
}

void sp_observe_delivered(const char *source) {
    source_record *record = source ? lookup(source) : NULL;
    if (record) deliver(record);
    else fail(source, "delivered", "the source is not registered");
}

unsigned long long sp_observe_count(const char *source) {
    source_record *record = source ? lookup(source) : NULL;
    return record ? atomic_load_explicit(&record->total, memory_order_relaxed) : 0;
}

void sp_observe_flush(void) {
    if (!sp_event_enabled(SP_CLASS_FRAME, SP_EVENT_DEBUG)) return;
    uint64_t now = monotonicNs();
    for (size_t index = 0; index < kMaxSources; index++) {
        source_record *record = NULL;
        g_mutex_lock(&tableLock);
        if (index < recordCount) record = &records[index];
        g_mutex_unlock(&tableLock);
        if (!record) return;
        if (record->mode != SP_OBSERVE_COUNT) continue;
        uint64_t last = atomic_exchange_explicit(&record->lastSummary, now, memory_order_relaxed);
        summarize(record, now, last);
    }
}

bool sp_observe_counter(const char *source, sp_observe_mode mode, const char *target) {
    return recordRegistration(source, mode, "counter", target) != NULL;
}

// The handler of a D-Bus signal subscription and its data, which the subscription frees when it ends.
typedef struct {
    source_record *record;
    GDBusSignalCallback handler;
    gpointer data;
} dbus_delivery;

static void deliverDbusSignal(GDBusConnection *connection, const char *sender, const char *path, const char *interface,
    const char *member, GVariant *parameters, gpointer data) {
    dbus_delivery *delivery = data;
    deliver(delivery->record);
    delivery->handler(connection, sender, path, interface, member, parameters, delivery->data);
}

guint sp_observe_dbus_signal(const char *source, sp_observe_mode mode, GDBusConnection *connection, const char *sender,
    const char *interface, const char *member, const char *path, GDBusSignalCallback handler, gpointer data) {
    if (!connection || !handler) {
        fail(source, "dbus_signal", "the connection or the handler is missing");
        return 0;
    }
    char *target = g_strdup_printf("%s %s.%s %s", sender ? sender : "*", interface ? interface : "*", member ? member : "*",
        path ? path : "*");
    source_record *record = recordRegistration(source, mode, "dbus_signal", target);
    g_free(target);
    if (!record) return 0;
    dbus_delivery *delivery = g_new(dbus_delivery, 1);
    *delivery = (dbus_delivery){record, handler, data};
    return g_dbus_connection_signal_subscribe(connection, sender, interface, member, path, NULL, G_DBUS_SIGNAL_FLAGS_NONE,
        deliverDbusSignal, delivery, g_free);
}

typedef struct {
    source_record *record;
    GUnixFDSourceFunc handler;
    gpointer data;
} fd_delivery;

static gboolean deliverFd(int fd, GIOCondition condition, gpointer data) {
    fd_delivery *delivery = data;
    deliver(delivery->record);
    return delivery->handler(fd, condition, delivery->data);
}

GSource *sp_observe_fd(const char *source, sp_observe_mode mode, int fd, GIOCondition condition, const char *target,
    GUnixFDSourceFunc handler, gpointer data) {
    if (!handler || fd < 0) {
        fail(source, "fd", "the handler is missing or the file descriptor is negative");
        return NULL;
    }
    source_record *record = recordRegistration(source, mode, "fd", target);
    if (!record) return NULL;
    fd_delivery *delivery = g_new(fd_delivery, 1);
    *delivery = (fd_delivery){record, handler, data};
    GSource *created = g_unix_fd_source_new(fd, condition);
    g_source_set_callback(created, (GSourceFunc)(void (*)(void))deliverFd, delivery, g_free);
    g_source_attach(created, NULL);
    return created;
}

// The source of a deadline: it has no descriptor, so its ready time alone dispatches it.
typedef struct {
    GSource base;
    source_record *record;
    void (*handler)(gpointer data);
    gpointer data;
} deadline_source;

static gboolean dispatchDeadline(GSource *source, GSourceFunc callback, gpointer unused) {
    (void)callback;
    (void)unused;
    deadline_source *deadline = (deadline_source *)source;
    g_source_set_ready_time(source, -1);
    deliver(deadline->record);
    deadline->handler(deadline->data);
    return G_SOURCE_CONTINUE;
}

static GSourceFuncs deadlineFunctions = {NULL, NULL, dispatchDeadline, NULL, NULL, NULL};

GSource *sp_observe_deadline(const char *source, sp_observe_mode mode, const char *target, void (*handler)(gpointer data),
    gpointer data) {
    if (!handler) {
        fail(source, "deadline", "the handler is missing");
        return NULL;
    }
    source_record *record = recordRegistration(source, mode, "deadline", target);
    if (!record) return NULL;
    GSource *created = g_source_new(&deadlineFunctions, sizeof(deadline_source));
    deadline_source *deadline = (deadline_source *)created;
    deadline->record = record;
    deadline->handler = handler;
    deadline->data = data;
    g_source_attach(created, NULL);
    return created;
}

// The one poll function of sp_observe_main_poll and the poll function that it wraps.
static GPollFunc earlierPoll;
static source_record *pollWaits;
static source_record *pollWakes;
static void (*pollBefore)(gint timeout);
static void (*pollAfter)(gint timeout);

static gint observedPoll(GPollFD *descriptors, guint count, gint timeout) {
    // A poll with the timeout 0 only checks the descriptors, so it is no wait of the context.
    if (timeout != 0) deliver(pollWaits);
    pollBefore(timeout);
    gint ready = earlierPoll(descriptors, count, timeout);
    if (timeout != 0) deliver(pollWakes);
    pollAfter(timeout);
    return ready;
}

bool sp_observe_main_poll(const char *waits, const char *wakes, sp_observe_mode mode, void (*before)(gint timeout),
    void (*after)(gint timeout)) {
    if (!before || !after) {
        fail(waits, "main_poll", "a function is missing");
        return false;
    }
    if (pollBefore) {
        fail(waits, "main_poll", "the poll function of the default main context is already installed");
        return false;
    }
    source_record *waitRecord = recordRegistration(waits, mode, "main_poll", "the waits of the default main context");
    source_record *wakeRecord = waitRecord ? recordRegistration(wakes, mode, "main_poll", "the wakes of the default main context") : NULL;
    if (!wakeRecord) return false;
    pollWaits = waitRecord;
    pollWakes = wakeRecord;
    pollBefore = before;
    pollAfter = after;
    GMainContext *context = g_main_context_default();
    earlierPoll = g_main_context_get_poll_func(context);
    g_main_context_set_poll_func(context, observedPoll);
    return true;
}

// A closure that counts each call of the closure of the handler that it holds, which a signal emission invokes.
typedef struct {
    GClosure closure;
    source_record *record;
    GClosure *handler;
} counted_closure;

static void invokeCounted(GClosure *closure, GValue *result, guint count, const GValue *values, gpointer hint, gpointer marshal) {
    (void)marshal;
    counted_closure *counted = (counted_closure *)closure;
    deliver(counted->record);
    g_closure_invoke(counted->handler, result, count, values, hint);
}

static void releaseCounted(gpointer data, GClosure *closure) {
    (void)data;
    g_closure_unref(((counted_closure *)closure)->handler);
}

gulong sp_observe_signal(const char *source, sp_observe_mode mode, gpointer instance, const char *signal, GCallback handler,
    gpointer data, GConnectFlags flags) {
    if (!G_IS_OBJECT(instance) || !signal || !handler) {
        fail(source, "signal", "the instance, the signal or the handler is missing");
        return 0;
    }
    char *target = g_strdup_printf("%s::%s", G_OBJECT_TYPE_NAME(instance), signal);
    source_record *record = recordRegistration(source, mode, "signal", target);
    g_free(target);
    if (!record) return 0;
    GClosure *inner = (flags & G_CONNECT_SWAPPED) ? g_cclosure_new_swap(handler, data, NULL) : g_cclosure_new(handler, data, NULL);
    // The marshaller of libffi calls the C handler with the arguments of any signal, as the closure that g_signal_connect makes
    // takes the marshaller of its signal.
    g_closure_set_marshal(inner, g_cclosure_marshal_generic);
    g_closure_ref(inner);
    g_closure_sink(inner);
    GClosure *outer = g_closure_new_simple(sizeof(counted_closure), NULL);
    ((counted_closure *)outer)->record = record;
    ((counted_closure *)outer)->handler = inner;
    g_closure_set_marshal(outer, invokeCounted);
    g_closure_add_finalize_notifier(outer, NULL, releaseCounted);
    gulong identifier = g_signal_connect_closure(instance, signal, outer, (flags & G_CONNECT_AFTER) != 0);
    if (identifier == 0) fail(source, "signal", "the instance has no such signal");
    return identifier;
}

typedef struct {
    source_record *record;
    GSignalEmissionHook hook;
    gpointer data;
} hook_delivery;

static gboolean deliverHook(GSignalInvocationHint *hint, guint count, const GValue *values, gpointer data) {
    hook_delivery *delivery = data;
    deliver(delivery->record);
    return delivery->hook(hint, count, values, delivery->data);
}

bool sp_observe_emission_hook(const char *source, sp_observe_mode mode, GType type, const char *signal, GSignalEmissionHook hook,
    gpointer data) {
    // The class of the type registers its signals; a reference keeps it, so a lookup before the first instance finds them.
    gpointer typeClass = G_TYPE_IS_CLASSED(type) ? g_type_class_ref(type) : NULL;
    guint identifier = signal ? g_signal_lookup(signal, type) : 0;
    GSignalQuery query = {0};
    if (identifier != 0) g_signal_query(identifier, &query);
    if (!hook || identifier == 0 || (query.signal_flags & G_SIGNAL_NO_HOOKS)) {
        if (typeClass) g_type_class_unref(typeClass);
        fail(source, "emission_hook", "the type has no such signal, the signal takes no hooks or the hook is missing");
        return false;
    }
    char *target = g_strdup_printf("%s::%s", g_type_name(type), signal);
    source_record *record = recordRegistration(source, mode, "emission_hook", target);
    g_free(target);
    if (!record) {
        g_type_class_unref(typeClass);
        return false;
    }
    hook_delivery *delivery = g_new(hook_delivery, 1);
    *delivery = (hook_delivery){record, hook, data};
    g_signal_add_emission_hook(identifier, 0, deliverHook, delivery, g_free);
    return true;
}

typedef struct {
    source_record *record;
    GdkFilterFunc filter;
    gpointer data;
} filter_delivery;

static GdkFilterReturn deliverFilter(GdkXEvent *event, GdkEvent *translated, gpointer data) {
    filter_delivery *delivery = data;
    deliver(delivery->record);
    return delivery->filter(event, translated, delivery->data);
}

bool sp_observe_gdk_filter(const char *source, sp_observe_mode mode, GdkWindow *window, const char *target, GdkFilterFunc filter,
    gpointer data) {
    if (!GDK_IS_WINDOW(window) || !filter) {
        fail(source, "gdk_filter", "the window or the filter is missing");
        return false;
    }
    source_record *record = recordRegistration(source, mode, "gdk_filter", target);
    if (!record) return false;
    filter_delivery *delivery = g_new(filter_delivery, 1);
    *delivery = (filter_delivery){record, filter, data};
    gdk_window_add_filter(window, deliverFilter, delivery);
    return true;
}
