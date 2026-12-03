// Checks that callbacks run on the thread of the default GLib main context only after the caller released its event lock, in
// the order of their calls, also when another thread queues them.
#define _GNU_SOURCE
#include "ui_queue.h"
#include "support/event_wait.h"
#include <glib.h>
#include <stdio.h>
#include <unistd.h>

static GMutex eventLock;
static int calls;
static uintptr_t order[3];
static bool failed;

static void completed(uintptr_t context) {
    bool unlocked = g_mutex_trylock(&eventLock);
    if (gettid() != getpid() || !unlocked || calls >= 3) failed = true;
    if (unlocked) g_mutex_unlock(&eventLock);
    if (calls < 3) order[calls] = context;
    calls++;
}

static bool ran(void *count) { return calls >= *(int *)count; }

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, passed ? "PASS: %s\n" : "FAIL: %s\n", name);
    if (!passed) failed = true;
}

static gpointer queueFromThread(gpointer unused) {
    (void)unused;
    sp_ui_enqueue(completed, 789);
    return NULL;
}

int main(void) {
    g_mutex_lock(&eventLock);
    sp_ui_enqueue(completed, 123);
    sp_ui_enqueue(completed, 456);
    bool synchronous = calls != 0;
    g_mutex_unlock(&eventLock);
    int two = 2;
    eventWait("the two UI completions run", ran, &two);
    check(!synchronous && !failed && calls == 2 && order[0] == 123 && order[1] == 456,
          "UI completions run on the main thread after the caller releases its event lock, in the order of their calls");
    // The thread ends before the wait, so the queued call alone wakes the context.
    GThread *thread = g_thread_new("queue", queueFromThread, NULL);
    g_thread_join(thread);
    int three = 3;
    eventWait("the UI completion that another thread queued runs", ran, &three);
    check(!failed && calls == 3 && order[2] == 789, "a UI completion that another thread queues runs on the main thread");
    return failed ? 1 : 0;
}
