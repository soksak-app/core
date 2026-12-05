// The file drop of a window for the language host libraries (host_api_webview.h, file_drop_linux.h). The registration runs on the
// thread that runs the default GLib main context, and the drop and the release run their host callbacks on the worker
// (main_thread_linux.h).
#include "file_drop_linux.h"
#include "host_api_webview.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"

typedef struct {
    void *context;
    const char *json;
} droppedCall;

static void droppedOnWorker(void *context) {
    droppedCall *call = context;
    sp_host_callback_file_dropped((uintptr_t)call->context, (char *)call->json);
}
static void fileDropped(void *context, const char *json) {
    droppedCall call = {context, json};
    hostRunOnWorker(droppedOnWorker, &call);
}

static void releasedOnWorker(void *context) { sp_host_callback_file_drop_released((uintptr_t)context); }
static void fileDropReleased(void *context) { hostRunOnWorker(releasedOnWorker, context); }

typedef struct {
    void *main;
    uintptr_t context;
    bool registered;
} dropCall;

static void dropOnMain(void *context) {
    dropCall *call = context;
    call->registered = sp_window_file_drop(call->main, fileDropped, fileDropReleased, (void *)call->context);
}

bool windowFileDrop(void *main, uintptr_t context) {
    dropCall call = {main, context, false};
    hostRunOnMain(dropOnMain, &call);
    return call.registered;
}
