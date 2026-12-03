#include "ui_queue.h"

#include <glib.h>

typedef struct {
    void (*callback)(uintptr_t);
    uintptr_t context;
} queuedCall;

static gboolean runQueuedCall(gpointer data) {
    queuedCall *call = data;
    call->callback(call->context);
    return G_SOURCE_REMOVE;
}

// An idle source of the default priority runs in the next iteration of the context that has no source of a higher priority
// ready, after the sources of the same priority that were attached before it, so the calls keep their order. g_source_attach
// wakes the context from any thread.
void sp_ui_enqueue(void (*callback)(uintptr_t), uintptr_t context) {
    queuedCall *call = g_new(queuedCall, 1);
    call->callback = callback;
    call->context = context;
    GSource *source = g_idle_source_new();
    g_source_set_priority(source, G_PRIORITY_DEFAULT);
    g_source_set_callback(source, runQueuedCall, call, g_free);
    g_source_attach(source, NULL);
    g_source_unref(source);
}
