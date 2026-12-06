// The default GLib main context of a framework whose event loop runs no GLib loop (main_context.h).
#include "main_context.h"
#include "application_log.h"
#include "main_thread_linux.h"

#include <errno.h>
#include <glib.h>
#include <stdlib.h>
#include <string.h>

// The stage of a wait: the watch thread holds it while it is WAITING, and the main thread holds it while it is READY.
typedef enum { WAITING, READY } stage;

// The wait of the context: the file descriptors and the timeout that g_main_context_query gave and the priority that
// g_main_context_prepare gave, which the two threads hand to each other under the lock.
typedef struct {
    GMutex lock;
    GCond handed;
    stage stage;
    GPollFD *fds;
    gint count;
    gint capacity;
    gint priority;
    gint timeout;
    sp_main_context_ready ready;
    void *context;
} driver;

static driver *running;

static char *errorText(const char *text) { return strdup(text); }

// Prepares the next iteration of the context, which the calling thread owns, and records its file descriptors, its priority and
// the timeout of its wait in milliseconds (-1 waits without a limit). The caller holds the wait.
// g_main_context_prepare, g_main_context_query and g_main_context_check take no NULL for the default main context.
static void query(driver *state) {
    GMainContext *defaultContext = g_main_context_default();
    g_main_context_prepare(defaultContext, &state->priority);
    for (;;) {
        gint needed = g_main_context_query(defaultContext, state->priority, &state->timeout, state->fds, state->capacity);
        if (needed <= state->capacity) {
            state->count = needed;
            return;
        }
        state->capacity = needed;
        state->fds = g_renew(GPollFD, state->fds, state->capacity);
    }
}

// The ready call and its context that were current when a wait ended.
typedef struct {
    sp_main_context_ready ready;
    void *context;
} readyCall;

static void readyOnWorker(void *context) {
    const readyCall *call = context;
    call->ready(call->context);
}

static gpointer watch(gpointer data) {
    driver *state = data;
    for (;;) {
        g_mutex_lock(&state->lock);
        while (state->stage != WAITING) g_cond_wait(&state->handed, &state->lock);
        g_mutex_unlock(&state->lock);
        // The poll function of the context, which an observer such as the stall watch replaces (sp_observe_main_poll), polls as
        // g_main_context_iteration polls; the context reads it under its own lock, so a replacement applies from the next wait.
        GPollFunc poll = g_main_context_get_poll_func(g_main_context_default());
        if (poll(state->fds, (guint)state->count, state->timeout) < 0 && errno != EINTR) {
            char *text = g_strdup_printf("poll: %s", g_strerror(errno));
            sp_log_error("glib main context", text);
            g_free(text);
            return NULL;
        }
        g_mutex_lock(&state->lock);
        state->stage = READY;
        readyCall call = {state->ready, state->context};
        g_mutex_unlock(&state->lock);
        hostRunOnWorker(readyOnWorker, &call);
    }
}

// A later start keeps the watch thread and its wait and replaces the ready call under the lock, so each end of a wait goes to the
// ready call that is current then. A wait that ended before the start goes to the new ready call at once, because the earlier ready
// call received it for a framework task that no longer dispatches.
static bool restart(driver *state, sp_main_context_ready ready, void *context, char **error) {
    if (!g_main_context_is_owner(NULL)) {
        *error = errorText("the default GLib main context is owned by another thread");
        return false;
    }
    g_mutex_lock(&state->lock);
    state->ready = ready;
    state->context = context;
    bool ended = state->stage == READY;
    g_mutex_unlock(&state->lock);
    if (ended) {
        readyCall call = {ready, context};
        hostRunOnWorker(readyOnWorker, &call);
    }
    return true;
}

bool sp_main_context_start(sp_main_context_ready ready, void *context, char **error) {
    *error = NULL;
    if (running) return restart(running, ready, context, error);
    if (!g_main_context_acquire(NULL)) {
        *error = errorText("the default GLib main context is owned by another thread");
        return false;
    }
    driver *state = g_new0(driver, 1);
    g_mutex_init(&state->lock);
    g_cond_init(&state->handed);
    state->ready = ready;
    state->context = context;
    query(state);
    state->stage = WAITING;
    GError *failure = NULL;
    GThread *thread = g_thread_try_new("glib-watch", watch, state, &failure);
    if (!thread) {
        char *text = g_strdup_printf("the GLib watch thread did not start: %s", failure->message);
        *error = errorText(text);
        g_free(text);
        g_error_free(failure);
        g_main_context_release(NULL);
        g_free(state->fds);
        g_mutex_clear(&state->lock);
        g_cond_clear(&state->handed);
        g_free(state);
        return false;
    }
    // The watch thread runs until the process ends.
    g_thread_unref(thread);
    running = state;
    return true;
}

bool sp_main_context_dispatch(char **error) {
    *error = NULL;
    driver *state = running;
    if (!state) {
        *error = errorText("no wait of the GLib main context ended: the main context does not run");
        return false;
    }
    g_mutex_lock(&state->lock);
    bool ended = state->stage == READY;
    g_mutex_unlock(&state->lock);
    if (!ended) {
        *error = errorText("no wait of the GLib main context ended since the last dispatch");
        return false;
    }
    GMainContext *defaultContext = g_main_context_default();
    if (g_main_context_check(defaultContext, state->priority, state->fds, state->count)) g_main_context_dispatch(defaultContext);
    query(state);
    g_mutex_lock(&state->lock);
    state->stage = WAITING;
    g_cond_signal(&state->handed);
    g_mutex_unlock(&state->lock);
    return true;
}

void sp_main_context_wake(void) { g_main_context_wakeup(NULL); }
