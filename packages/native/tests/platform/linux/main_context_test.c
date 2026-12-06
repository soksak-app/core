// The start of GTK and the GLib main context of a framework whose event loop runs no GLib loop, as GPUI (main_context.h): the
// check starts GTK on the X11 display of Xvfb through the library and then runs no iteration of the default main context itself.
// The main thread waits for each ready call on a queue, as the event loop of the framework waits for its own events, and runs
// sp_main_context_dispatch after each. A source that another thread attaches and a source that the main thread attaches outside a
// dispatch followed by sp_main_context_wake both run their callbacks on the main thread; each ready call comes in a task of the
// worker; the watch thread polls through the poll function of the context, so the stall watch counts its waits and wakes; a later
// start, as of a second application of the framework in the process, takes the ready calls with its own context; a dispatch without
// a ready call is refused with an error.
#include "main_context.h"
#include "main_thread_linux.h"
#include "observe.h"
#include "stall_watch.h"
#include "x11_display.h"

#include <gdk/gdkx.h>
#include <gtk/gtk.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// The installed worker runs each task on the calling thread and records that a task of the worker runs.
static __thread bool inWorkerTask;
static void worker(sp_main_thread_task task, void *context) {
    inWorkerTask = true;
    task(context);
    inWorkerTask = false;
}
static void mainThread(sp_main_thread_task task, void *context) { task(context); }

// The ready calls, which the main thread takes from the queue as the event loop of a framework takes its events.
static GAsyncQueue *readies;
static int readyOutsideWorker;
static void ready(void *context) {
    if (!inWorkerTask) g_atomic_int_inc(&readyOutsideWorker);
    g_async_queue_push(readies, context);
}

// Runs the main context through the library until done holds: each ready call is followed by one dispatch. A wait has no limit,
// and the limit of the case ends a wait whose source does not run.
static void runUntil(const bool *done) {
    while (!*done) {
        g_async_queue_pop(readies);
        char *error = NULL;
        if (!sp_main_context_dispatch(&error)) {
            fprintf(stderr, "FAIL: the dispatch after a ready call: %s\n", error ? error : "no error text");
            exit(1);
        }
    }
}

static GThread *mainThreadOfCheck;
static bool otherThreadSourceRan, otherThreadSourceOnMain;
static gboolean otherThreadSource(gpointer data) {
    (void)data;
    otherThreadSourceOnMain = g_thread_self() == mainThreadOfCheck;
    otherThreadSourceRan = true;
    return G_SOURCE_REMOVE;
}

static gpointer attachFromOtherThread(gpointer data) {
    (void)data;
    g_idle_add(otherThreadSource, NULL);
    return NULL;
}

static bool mainSourceRan;
static gboolean mainSource(gpointer data) {
    (void)data;
    mainSourceRan = true;
    return G_SOURCE_REMOVE;
}

int main(void) {
    mainThreadOfCheck = g_thread_self();
    hostInstallMainThread(worker, mainThread);
    char *error = NULL;
    check(main_sp_x11_display_start(&error) && !error, "GTK starts on the X11 display");
    check(GDK_IS_X11_DISPLAY(gdk_display_get_default()), "the default display of GDK is an X11 display");
    free(error);
    error = NULL;

    readies = g_async_queue_new();
    check(main_sp_main_context_start(ready, readies, &error) && !error, "the main context starts");
    check(g_main_context_is_owner(NULL), "the main thread owns the default main context");
    free(error);
    error = NULL;
    GThread *other = g_thread_new("attach", attachFromOtherThread, NULL);
    g_thread_join(other);
    runUntil(&otherThreadSourceRan);
    check(otherThreadSourceOnMain, "a source that another thread attaches runs on the main thread");

    g_idle_add(mainSource, NULL);
    main_sp_main_context_wake();
    runUntil(&mainSourceRan);
    check(mainSourceRan, "a source that the main thread attaches outside a dispatch runs after the wake");

    check(g_atomic_int_get(&readyOutsideWorker) == 0, "each ready call comes in a task of the worker");

    // The first heartbeat of the stall watch installs its poll function on the default main context (sp_observe_main_poll) and
    // wakes the wait that polls through the earlier one. The watch thread polls through the poll function of the context, so the
    // watch counts the waits of the context. Each wake ends a wait, which the main thread dispatches; a wait whose timeout is 0,
    // because a source was ready, is no wait of the context, so the check wakes the context until a counted wait ended.
    uint64_t now = 0, answered = 0;
    sp_stall_heartbeat(&now, &answered);
    bool counted = false, dispatched = true;
    for (int wake = 0; wake < 100 && dispatched && !counted; wake++) {
        g_async_queue_pop(readies);
        dispatched = main_sp_main_context_dispatch(&error) && !error;
        free(error);
        error = NULL;
        counted = sp_observe_count("stall_watch.waits") > 0 && sp_observe_count("stall_watch.wakes") > 0;
        if (!counted) main_sp_main_context_wake();
    }
    check(dispatched, "each dispatch after a wake of the stall watch succeeds");
    check(counted, "the stall watch counts the waits and the wakes of the main context");

    // A later start replaces the ready call and its context; the earlier context receives no further ready call. The wait that
    // the last dispatch handed to the watch thread may end before the start, so the new context then receives its ready call at
    // the start.
    GAsyncQueue *earlier = readies;
    readies = g_async_queue_new();
    check(main_sp_main_context_start(ready, readies, &error) && !error, "a later start of the main context succeeds");
    free(error);
    error = NULL;
    int before = g_async_queue_length(earlier);
    g_idle_add(mainSource, NULL);
    mainSourceRan = false;
    main_sp_main_context_wake();
    runUntil(&mainSourceRan);
    check(g_async_queue_length(earlier) == before, "the ready calls after a later start go to the context of that start");
    g_async_queue_unref(earlier);

    // The dispatch after the last ready call handed the next wait to the watch thread, so no wait has ended now unless a source
    // became ready; a source that never becomes ready keeps the wait open.
    g_main_context_wakeup(NULL);
    g_async_queue_pop(readies);
    check(main_sp_main_context_dispatch(&error) && !error, "the dispatch after a ready call succeeds");
    free(error);
    error = NULL;
    check(!main_sp_main_context_dispatch(&error) && error && strstr(error, "no wait"),
        "a dispatch without a ready call is refused with an error");
    free(error);
    return failures ? 1 : 0;
}
