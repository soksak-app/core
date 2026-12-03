#include "host_api_webview.h"
#include "main_thread_linux.h"
#include "window_facts.h"

// The native calls of this file run on the thread that runs the default GLib main context (main_thread_linux.h).
typedef struct {
    uintptr_t window;
    void *main;
} mainWebviewCall;

static void mainWebviewOnMain(void *context) {
    mainWebviewCall *call = context;
    call->main = sp_window_main_webview((void *)call->window);
}

void *main_sp_window_main_webview(uintptr_t window) {
    mainWebviewCall call = {.window = window};
    hostRunOnMain(mainWebviewOnMain, &call);
    return call.main;
}
