// The host API of the window object counts on Linux (host_api_window_objects.h).
#include "host_api_window_objects.h"

#include <glib.h>
#include <stdbool.h>
#include <stdint.h>
#include "host_callbacks.h"
#include "main_thread_linux.h"

typedef struct {
    uintptr_t handle;
    bool hasExpected;
    sp_window_objects expected;
} countCall;

typedef struct {
    uintptr_t handle;
    sp_window_objects counts;
    bool reached;
} countAnswer;

static void countedOnWorker(void *context) {
    countAnswer *answer = context;
    sp_host_diagnostic_callback_window_objects_counted(answer->handle, answer->counts.windowCompositions,
        answer->counts.surfaceHosts, answer->counts.inputRegistrations, answer->reached);
    g_free(answer);
}

// The callback runs its function on the worker, and the native call runs on the main thread (main_thread_linux.h).
static void counted(void *context, const sp_window_objects *counts, bool reached) {
    countAnswer *answer = g_new(countAnswer, 1);
    *answer = (countAnswer){(uintptr_t)context, *counts, reached};
    hostRunOnWorker(countedOnWorker, answer);
}

static void countOnMain(void *context) {
    countCall *call = context;
    sp_window_objects_when(call->hasExpected ? &call->expected : NULL, counted, (void *)call->handle);
    g_free(call);
}

void countWhen(const sp_window_objects *expected, uintptr_t handle) {
    // The expected count is copied: the task runs after the caller returned.
    countCall *call = g_new0(countCall, 1);
    call->handle = handle;
    call->hasExpected = expected != NULL;
    if (expected) call->expected = *expected;
    hostRunOnMain(countOnMain, call);
}

static void endOnMain(void *handle) { sp_window_objects_end(handle); }

void endCountWait(uintptr_t handle) { hostRunOnMain(endOnMain, (void *)handle); }
