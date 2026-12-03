#include "host_api_events.h"
#include "activity_observers.h"
#include "main_thread_linux.h"

// The native calls of this file run on the thread that runs the default GLib main context (main_thread_linux.h).
static void observeOnMain(void *context) {
    (void)context;
    sp_observe_activity();
}
void main_sp_observe_activity(void) { hostRunOnMain(observeOnMain, NULL); }
