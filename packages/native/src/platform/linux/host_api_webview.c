#include "host_api_webview.h"
#include "main_thread_linux.h"
#include "window_facts.h"
#include "window_keyboard.h"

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

// The keyboard of the workbench (window_keyboard.h).
static void focusWorkbenchOnMain(void *window) { sp_window_focus_workbench(window); }
static void keysDecidedOnMain(void *window) { sp_window_keys_decided(window); }
static void keysPageEndedOnMain(void *window) { sp_window_keys_page_ended(window); }
static void modalHoldOnMain(void *window) { sp_window_modal_hold(window); }
static void modalHoldEndOnMain(void *window) { sp_window_modal_hold_end(window); }
void main_sp_window_focus_workbench(uintptr_t window) { hostRunOnMain(focusWorkbenchOnMain, (void *)window); }
void main_sp_window_keys_decided(uintptr_t window) { hostRunOnMain(keysDecidedOnMain, (void *)window); }
void main_sp_window_keys_page_ended(uintptr_t window) { hostRunOnMain(keysPageEndedOnMain, (void *)window); }
void main_sp_window_modal_hold(uintptr_t window) { hostRunOnMain(modalHoldOnMain, (void *)window); }
void main_sp_window_modal_hold_end(uintptr_t window) { hostRunOnMain(modalHoldEndOnMain, (void *)window); }
