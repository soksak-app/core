// The composition window of the gpuikit host for the framework adapter (composition_window.h), on the thread that runs the default
// GLib main context (main_thread_linux.h).
#include "composition_window.h"
#include "main_thread_linux.h"

typedef struct {
    unsigned long gpui;
    sp_composition_window_inset inset;
    void *context;
    void *window;
    char **error;
    bool done;
} compositionCall;

static void openOnMain(void *context) {
    compositionCall *call = context;
    call->window = sp_composition_window_open(call->gpui, call->inset, call->context, call->error);
}

static void closeOnMain(void *context) {
    compositionCall *call = context;
    call->done = sp_composition_window_close(call->window, call->error);
}

void *main_sp_composition_window_open(unsigned long gpui, sp_composition_window_inset inset, void *context, char **error) {
    compositionCall call = {.gpui = gpui, .inset = inset, .context = context, .error = error};
    hostRunOnMain(openOnMain, &call);
    return call.window;
}

bool main_sp_composition_window_close(void *window, char **error) {
    compositionCall call = {.window = window, .error = error};
    hostRunOnMain(closeOnMain, &call);
    return call.done;
}
