// The memory pressure source of Linux: two pressure stall triggers of the kernel on /proc/pressure/memory (Documentation/accounting/
// psi.rst). The file reports the memory pressure of the whole system, as the memory pressure source of macOS does; the memory.events
// file of a cgroup counts only the limit events of one cgroup and tells no pressure of the system. A trigger makes the kernel signal
// POLLPRI on its descriptor when the time in a window during which tasks stalled on memory exceeds a threshold, so the owner wakes on
// that event and reads no averages in a loop.
#include "memory_pressure.h"

#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include "application_log.h"
#include "event_ring.h"
#include "observe_glib.h"

// The window of the triggers: 2 s is the shortest window that the kernel accepts from a process without CAP_SYS_RESOURCE, which
// it accepts only in multiples of 2 s. warn is a stall of some tasks for a tenth of the window; critical is a stall of all
// non-idle tasks at once for a tenth of the window, the state in which the system makes no progress outside memory reclaim.
static const char *const warnTrigger = "some 200000 2000000";
static const char *const criticalTrigger = "full 200000 2000000";
// The kernel signals a trigger at most once in a window while the stall stays above its threshold, and signals nothing when the
// stall falls below it. It updates the triggers at a tenth of the window, so a stall that lasts signals again within 2.2 s; the
// level falls back to normal when no trigger signals for that time, and from critical to warn when only the warn trigger signals in
// that time. No event of the kernel reports the end of a stall, so this deadline is the only end of a level.
static const gint64 calmMicroseconds = 2200000;

static void (*reportFunction)(const char *level, unsigned long long seq);
static GSource *warnSource;
static GSource *criticalSource;
static GSource *calmDeadline;
static const char *levelInForce = "normal";
static unsigned long long lastSeq;
static gint64 lastCritical = -1;

// The name of the level as the contract spells it, or NULL for another text.
static const char *knownLevel(const char *level) {
    if (!level) return NULL;
    static const char *const levels[] = {"normal", "warn", "critical"};
    for (size_t index = 0; index < sizeof levels / sizeof levels[0]; index++) {
        if (strcmp(level, levels[index]) == 0) return levels[index];
    }
    return NULL;
}

static void receive(const char *level) {
    if (strcmp(level, levelInForce) == 0) return;
    levelInForce = level;
    unsigned long long seq = ++lastSeq;
    char fields[64];
    snprintf(fields, sizeof fields, "{\"level\":\"%s\",\"seq\":%llu}", level, seq);
    sp_event(SP_CLASS_LIFECYCLE, SP_EVENT_INFO, "native.memory.pressure", fields);
    reportFunction(level, seq);
}

// A signal of the trigger of level: the level holds until no trigger signals for the calm time.
static void triggered(const char *level) {
    gint64 now = g_get_monotonic_time();
    g_source_set_ready_time(calmDeadline, now + calmMicroseconds);
    if (strcmp(level, "critical") == 0) {
        lastCritical = now;
        receive("critical");
    } else if (lastCritical < 0 || now - lastCritical >= calmMicroseconds) {
        receive("warn");
    }
}

static void calm(gpointer unused) {
    (void)unused;
    lastCritical = -1;
    receive("normal");
}

static gboolean triggerSignaled(int fd, GIOCondition condition, gpointer data) {
    const char *level = data;
    if (condition & (G_IO_ERR | G_IO_HUP | G_IO_NVAL)) {
        // The kernel ends a trigger with POLLERR when the file it watches goes away, and no level is reported from it again.
        char text[128];
        snprintf(text, sizeof text, "the %s trigger of /proc/pressure/memory ended (poll condition 0x%x)", level, (unsigned)condition);
        sp_log_error("memory pressure", text);
        close(fd);
        return G_SOURCE_REMOVE;
    }
    triggered(level);
    return G_SOURCE_CONTINUE;
}

// Opens a trigger of /proc/pressure/memory and returns its descriptor, or -1 after an error record.
static int openTrigger(const char *trigger) {
    int fd = open("/proc/pressure/memory", O_RDWR | O_NONBLOCK | O_CLOEXEC);
    if (fd < 0) {
        char text[160];
        snprintf(text, sizeof text, "/proc/pressure/memory cannot be opened: %s", strerror(errno));
        sp_log_error("memory pressure", text);
        return -1;
    }
    // The kernel reads the trigger with its terminating zero.
    if (write(fd, trigger, strlen(trigger) + 1) < 0) {
        char text[192];
        snprintf(text, sizeof text, "the trigger \"%s\" of /proc/pressure/memory is refused: %s", trigger, strerror(errno));
        sp_log_error("memory pressure", text);
        close(fd);
        return -1;
    }
    return fd;
}

static void releaseSources(void) {
    GSource **sources[] = {&warnSource, &criticalSource, &calmDeadline};
    for (size_t index = 0; index < sizeof sources / sizeof sources[0]; index++) {
        if (!*sources[index]) continue;
        g_source_destroy(*sources[index]);
        g_source_unref(*sources[index]);
        *sources[index] = NULL;
    }
}

bool sp_memory_pressure_start(void (*report)(const char *level, unsigned long long seq)) {
    if (reportFunction || !report) return false;
    int warnFd = openTrigger(warnTrigger);
    int criticalFd = warnFd < 0 ? -1 : openTrigger(criticalTrigger);
    if (criticalFd < 0) {
        if (warnFd >= 0) close(warnFd);
        return false;
    }
    warnSource = sp_observe_fd("memory_pressure.warn", SP_OBSERVE_STORED, warnFd, G_IO_PRI | G_IO_ERR, warnTrigger,
        triggerSignaled, (gpointer) "warn");
    criticalSource = warnSource ? sp_observe_fd("memory_pressure.critical", SP_OBSERVE_STORED, criticalFd, G_IO_PRI | G_IO_ERR,
                                      criticalTrigger, triggerSignaled, (gpointer) "critical")
                                : NULL;
    calmDeadline = criticalSource ? sp_observe_deadline("memory_pressure.calm", SP_OBSERVE_STORED,
                                        "2.2 s without a pressure stall trigger", calm, NULL)
                                  : NULL;
    if (!calmDeadline) {
        releaseSources();
        close(warnFd);
        close(criticalFd);
        return false;
    }
    reportFunction = report;
    return true;
}

bool sp_memory_pressure_inject(const char *level) {
    const char *known = knownLevel(level);
    if (!reportFunction || !known) return false;
    if (strcmp(known, "normal") == 0) {
        g_source_set_ready_time(calmDeadline, -1);
        calm(NULL);
    } else {
        triggered(known);
    }
    return true;
}
