// The live count of the library objects of windows on Linux (window_objects.h, window_objects_linux.h).
#include "window_objects_linux.h"

#include <glib.h>

// GTK finalizes the widgets and the web views of the library on the thread of the default main context, which reports each change.
static long counts[3];

typedef struct {
    bool hasExpected;
    sp_window_objects expected;
    sp_window_objects_done done;
    void *context;
} objectsWaiter;

// The open waits in the order of their registration.
static GPtrArray *waiters;
// The idle source that compares the open waits, or 0. A change while the source is pending adds no second source.
static guint compareSource;

sp_window_objects sp_window_objects_count(void) {
    return (sp_window_objects){
        .windowCompositions = counts[SP_WINDOW_OBJECT_COMPOSITION],
        .surfaceHosts = counts[SP_WINDOW_OBJECT_SURFACE_HOST],
        .inputRegistrations = counts[SP_WINDOW_OBJECT_INPUT_REGISTRATION],
    };
}

static bool same(sp_window_objects left, sp_window_objects right) {
    return left.windowCompositions == right.windowCompositions && left.surfaceHosts == right.surfaceHosts &&
        left.inputRegistrations == right.inputRegistrations;
}

static void settle(objectsWaiter *waiter, bool reached) {
    g_ptr_array_remove(waiters, waiter);
    sp_window_objects current = sp_window_objects_count();
    waiter->done(waiter->context, &current, reached);
    g_free(waiter);
}

// A window that GTK destroys finalizes its widgets during the destruction, but a web view or a widget that another reference holds,
// such as a signal emission or a pending callback of WebKit, ends when that reference drops in a later iteration of the main context.
// So the open waits compare the count in an idle source after each change and after their registration, when the work that the
// change queued has run: a count that changes again queues another comparison, and a count that no longer changes queues nothing.
// The wait has no limit: the count, or the end of its request (sp_window_objects_end), ends it.
static gboolean compareWaiters(gpointer data) {
    (void)data;
    compareSource = 0;
    sp_window_objects current = sp_window_objects_count();
    for (guint index = 0; index < waiters->len;) {
        objectsWaiter *waiter = g_ptr_array_index(waiters, index);
        if (!waiter->hasExpected || same(current, waiter->expected)) {
            settle(waiter, true);
        } else {
            index++;
        }
    }
    return G_SOURCE_REMOVE;
}

static void queueComparison(void) {
    if (compareSource || !waiters || waiters->len == 0) return;
    compareSource = g_idle_add(compareWaiters, NULL);
}

void sp_window_object_change(sp_window_object_kind kind, long delta) {
    counts[kind] += delta;
    queueComparison();
}

void sp_window_objects_when(const sp_window_objects *expected, sp_window_objects_done done, void *context) {
    if (!waiters) waiters = g_ptr_array_new();
    objectsWaiter *waiter = g_new0(objectsWaiter, 1);
    waiter->hasExpected = expected != NULL;
    if (expected) waiter->expected = *expected;
    waiter->done = done;
    waiter->context = context;
    g_ptr_array_add(waiters, waiter);
    queueComparison();
}

void sp_window_objects_end(void *context) {
    if (!waiters) return;
    for (guint index = 0; index < waiters->len;) {
        objectsWaiter *waiter = g_ptr_array_index(waiters, index);
        if (waiter->context == context) {
            settle(waiter, false);
        } else {
            index++;
        }
    }
}
