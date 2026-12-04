#define _GNU_SOURCE
#include "process_exit.h"

#include <errno.h>
#include <glib.h>
#include <stdio.h>
#include <string.h>
#include <sys/pidfd.h>
#include <unistd.h>
#include "application_log.h"
#include "event_ring.h"
#include "observe_glib.h"

// A wait that has not answered, by the context of its caller. Handled only on the thread of the default GLib main context. A wait
// holds the source of the process file descriptor of a process that runs, or the idle source of the answer for a process that
// no longer exists or whose descriptor the kernel refused.
typedef struct {
    pid_t pid;
    int fd;
    GSource *source;
    guint idle;
    bool idleExited;
    sp_process_exit_done done;
    void *context;
} processExitWait;

static GPtrArray *waits;

static processExitWait *waitOf(void *context) {
    if (!waits) return NULL;
    for (guint index = 0; index < waits->len; index++) {
        processExitWait *wait = g_ptr_array_index(waits, index);
        if (wait->context == context) return wait;
    }
    return NULL;
}

// Removes the wait, releases its sources and its descriptor and calls its done once.
static void answer(processExitWait *wait, bool exited) {
    if (!g_ptr_array_remove(waits, wait)) return;
    if (wait->source) {
        g_source_destroy(wait->source);
        g_source_unref(wait->source);
    }
    if (wait->idle) g_source_remove(wait->idle);
    if (wait->fd >= 0) close(wait->fd);
    sp_process_exit_done done = wait->done;
    void *context = wait->context;
    g_free(wait);
    done(context, exited);
}

static gboolean ended(gint fd, GIOCondition condition, gpointer data) {
    (void)fd;
    (void)condition;
    answer(data, true);
    // answer destroyed the source.
    return G_SOURCE_REMOVE;
}

static gboolean answerLater(gpointer data) {
    processExitWait *wait = data;
    // The source ends with this return, so answer does not remove it.
    wait->idle = 0;
    answer(wait, wait->idleExited);
    return G_SOURCE_REMOVE;
}

void sp_process_when_exited(pid_t pid, sp_process_exit_done done, void *context) {
    if (!waits) waits = g_ptr_array_new();
    processExitWait *wait = g_new0(processExitWait, 1);
    *wait = (processExitWait){.pid = pid, .fd = -1, .done = done, .context = context};
    g_ptr_array_add(waits, wait);
    // A process that ended and waits for its parent still has an identifier, and its descriptor is readable at once.
    wait->fd = pidfd_open(pid, 0);
    if (wait->fd < 0) {
        // A process that no longer exists has ended. Any other refusal of the kernel leaves the wait without a source, so the
        // caller learns that the process did not end, and the record names the refusal.
        int failure = errno;
        wait->idleExited = failure == ESRCH;
        if (failure != ESRCH) {
            char text[128];
            snprintf(text, sizeof text, "pidfd_open of the process %d: %s", (int)pid, strerror(failure));
            sp_log_error("process_exit", text);
        }
        wait->idle = g_idle_add(answerLater, wait);
        return;
    }
    char target[32];
    snprintf(target, sizeof target, "pidfd %d", (int)pid);
    wait->source = sp_observe_fd("process_exit", SP_OBSERVE_RECORD, wait->fd, G_IO_IN, target, ended, wait);
    if (!wait->source) {
        // The entrance stored the event `native.observe.failed`. The wait cannot be made, so the caller learns that the process
        // did not end.
        wait->idleExited = false;
        wait->idle = g_idle_add(answerLater, wait);
    }
}

void sp_process_exit_end(void *context) {
    processExitWait *wait = waitOf(context);
    if (!wait) return;
    char fields[64];
    snprintf(fields, sizeof fields, "{\"pid\":%d}", (int)wait->pid);
    sp_event(SP_CLASS_LIFECYCLE, SP_EVENT_INFO, "native.process.exit_wait_ended", fields);
    answer(wait, false);
}
