#define _GNU_SOURCE
#include "support/event_wait.h"

#include <glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

void eventWake(void) { g_main_context_wakeup(NULL); }

void eventWait(const char *what, bool (*done)(void *context), void *context) {
    if (gettid() != getpid()) {
        fprintf(stderr, "FAIL: the wait for %s does not run on the main thread\n", what);
        exit(1);
    }
    if (done(context)) return;
    fprintf(stdout, "WAIT %s\n", what);
    fflush(stdout);
    // Each iteration blocks until a source of the default context is ready, dispatches the ready sources and returns, so the
    // condition is judged after each of them.
    while (!done(context)) g_main_context_iteration(NULL, TRUE);
}
