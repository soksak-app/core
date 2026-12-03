// The watch of the layout transactions that the host registers receives the start and the end of a transaction of a window on
// the worker (packages/native/src/platform/linux/surface_layout_linux.h).
#include "host_api_layout.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "surface_layout_linux.h"
#include "support/main_window.h"

#include <stdio.h>
#include <stdlib.h>

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static bool onWorker;
static int workerCalls;
static void worker(sp_main_thread_task task, void *context) {
    workerCalls++;
    onWorker = true;
    task(context);
    onWorker = false;
}
static void mainThread(sp_main_thread_task task, void *context) { task(context); }

static uintptr_t started, ended;
static bool startedOnWorker, endedOnWorker;
static void layoutStarted(uintptr_t window) {
    started = window;
    startedOnWorker = onWorker;
}
static void layoutEnded(uintptr_t window) {
    ended = window;
    endedOnWorker = onWorker;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    hostInstallMainThread(worker, mainThread);
    sp_host_callbacks callbacks = {0};
#define INITIALIZE(mode, result, name, parameters, arguments) callbacks.name = unused_##name;
    SP_HOST_CALLBACKS(INITIALIZE)
    callbacks.native_layout_started = layoutStarted;
    callbacks.native_layout_ended = layoutEnded;
    const char *installed = sp_host_callbacks_install(&callbacks);
    if (installed) {
        fprintf(stderr, "FAIL: the callback table is not installed: %s\n", installed);
        return 1;
    }
    GtkWindow *window = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    sp_surface_layout_started(window);
    sp_surface_layout_ended(window);
    check(started == 0 && ended == 0 && workerCalls == 0, "a transaction before the watch reaches no host callback");

    nativeLayoutObserve();
    sp_surface_layout_started(window);
    check(started == (uintptr_t)window && startedOnWorker,
          "the start of a transaction reaches the host on the worker with its window");
    sp_surface_layout_ended(window);
    check(ended == (uintptr_t)window && endedOnWorker,
          "the end of a transaction reaches the host on the worker with its window");
    mainWindowEnd();
    return failures ? 1 : 0;
}
