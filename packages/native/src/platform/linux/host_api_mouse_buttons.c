#include "host_api_mouse_buttons.h"

#include <stdbool.h>

#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "mouse_buttons.h"

typedef struct {
    unsigned long long mask;
} changedCall;

static void changedOnWorker(void *context) { sp_host_callback_mouse_buttons_changed(0, ((changedCall *)context)->mask); }

// The callback runs its host function on the worker, and the native call runs on the main thread (main_thread_linux.h).
static void mouseButtonsChangedBridge(void *context, unsigned long long mask) {
    (void)context;
    changedCall call = {mask};
    hostRunOnWorker(changedOnWorker, &call);
}

static void watchOnMain(void *context) { *(bool *)context = sp_mouse_buttons_watch(mouseButtonsChangedBridge, NULL); }

bool watchButtons(void) {
    bool watching = false;
    hostRunOnMain(watchOnMain, &watching);
    return watching;
}
