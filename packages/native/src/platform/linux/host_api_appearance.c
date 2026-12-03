#include "host_api_appearance.h"

#include "appearance.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"

// The change of the appearance runs its host callback on the worker, and the native calls run on the main thread
// (main_thread_linux.h).
static void changedOnWorker(void *context) { sp_host_callback_appearance_changed(*(bool *)context); }

static void appearanceChanged(bool dark) { hostRunOnWorker(changedOnWorker, &dark); }

static void observe(void *context) { *(bool *)context = sp_appearance_observe(appearanceChanged); }

bool main_sp_appearance_observe(void) {
    bool observed = false;
    hostRunOnMain(observe, &observed);
    return observed;
}

typedef struct {
    bool *dark;
    bool read;
} darkRead;

static void readDark(void *context) {
    darkRead *call = context;
    call->read = sp_application_appearance_is_dark(call->dark);
}

bool main_sp_application_appearance_is_dark(bool *dark) {
    darkRead call = {dark, false};
    hostRunOnMain(readDark, &call);
    return call.read;
}
