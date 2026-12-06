#include "host_api_system.h"
#include "main_thread_linux.h"
#include "window_facts.h"
#include "x11_display.h"

// The native calls of this file run on the thread that runs the default GLib main context (main_thread_linux.h).
static void activeOnMain(void *context) { *(bool *)context = sp_application_active(); }
bool main_sp_application_active(void) {
    bool active = false;
    hostRunOnMain(activeOnMain, &active);
    return active;
}

static void displayCheckOnMain(void *context) { *(char **)context = sp_x11_display_check(); }
char *main_sp_x11_display_check(void) {
    char *failure = NULL;
    hostRunOnMain(displayCheckOnMain, &failure);
    return failure;
}

typedef struct {
    char **error;
    bool done;
} displayStart;
static void displayStartOnMain(void *context) {
    displayStart *call = context;
    call->done = sp_x11_display_start(call->error);
}
bool main_sp_x11_display_start(char **error) {
    displayStart call = {.error = error};
    hostRunOnMain(displayStartOnMain, &call);
    return call.done;
}
