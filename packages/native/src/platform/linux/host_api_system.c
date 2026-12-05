#include "host_api_system.h"
#include "main_thread_linux.h"
#include "window_facts.h"

// The native calls of this file run on the thread that runs the default GLib main context (main_thread_linux.h).
static void activeOnMain(void *context) { *(bool *)context = sp_application_active(); }
bool main_sp_application_active(void) {
    bool active = false;
    hostRunOnMain(activeOnMain, &active);
    return active;
}
