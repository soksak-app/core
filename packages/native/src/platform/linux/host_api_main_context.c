// The GLib main context of the gpuikit host for the framework adapter (main_context.h), on the thread that runs the default GLib
// main context (main_thread_linux.h).
#include "main_context.h"
#include "main_thread_linux.h"

#include <stddef.h>

typedef struct {
    sp_main_context_ready ready;
    void *context;
    char **error;
    bool done;
} contextCall;

static void startOnMain(void *context) {
    contextCall *call = context;
    call->done = sp_main_context_start(call->ready, call->context, call->error);
}

static void dispatchOnMain(void *context) {
    contextCall *call = context;
    call->done = sp_main_context_dispatch(call->error);
}

static void wakeOnMain(void *context) {
    (void)context;
    sp_main_context_wake();
}

bool main_sp_main_context_start(sp_main_context_ready ready, void *context, char **error) {
    contextCall call = {.ready = ready, .context = context, .error = error};
    hostRunOnMain(startOnMain, &call);
    return call.done;
}

bool main_sp_main_context_dispatch(char **error) {
    contextCall call = {.error = error};
    hostRunOnMain(dispatchOnMain, &call);
    return call.done;
}

void main_sp_main_context_wake(void) { hostRunOnMain(wakeOnMain, NULL); }
