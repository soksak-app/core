// The memory pressure owner of the process (docs/spec/hosts.md#memory-pressure) through the host API: startMemoryPressure creates the
// pressure stall triggers of /proc/pressure/memory once, each change of level is reported in seq order with native.memory.pressure,
// a report of the level in force is no change, and a level falls back to normal when no trigger signals for the calm time. The
// injection delivers a level as a trigger delivers it, because a check cannot make the system stall on memory.
#define _GNU_SOURCE
#include <stdio.h>
#include <string.h>
#include "host_api_memory_pressure.h"
#include "host_api_ui_queue.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "support/event_wait.h"
#include "support/records.h"

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static void directly(sp_main_thread_task task, void *context) { task(context); }

static int reports;
static char levels[8][16];
static unsigned long long seqs[8];

static void pressure(char *level, unsigned long long seq) {
    if (reports < 8) {
        g_strlcpy(levels[reports], level, sizeof levels[reports]);
        seqs[reports] = seq;
    }
    reports++;
}

static bool reportsReached(void *count) { return reports >= *(int *)count; }

int main(void) {
    check(testRecordsStoreEverything(), "the policy that stores every level of every class is accepted");
    installMainThread((uintptr_t)directly, (uintptr_t)directly);
    sp_host_callbacks callbacks = {
#define UNUSED_ENTRY(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_CALLBACKS(UNUSED_ENTRY)
    };
    callbacks.memory_pressure = pressure;
    check(sp_host_callbacks_install(&callbacks) == NULL, "the callback table installs");

    check(!main_sp_memory_pressure_inject("warn"), "an injection before the start reports nothing");
    check(startMemoryPressure(), "the memory pressure source starts");
    const test_record *warn = testRecordFind("native.observe.registered", "source", "memory_pressure.warn");
    const test_record *critical = testRecordFind("native.observe.registered", "source", "memory_pressure.critical");
    check(warn && strcmp(testRecordString(warn, "target"), "some 200000 2000000") == 0 && critical
            && strcmp(testRecordString(critical, "target"), "full 200000 2000000") == 0,
        "the source registers the warn and critical triggers of /proc/pressure/memory");
    check(!startMemoryPressure(), "a second start registers nothing");

    check(main_sp_memory_pressure_inject("warn") && reports == 1 && strcmp(levels[0], "warn") == 0 && seqs[0] == 1,
        "a warn trigger reports warn with seq 1");
    check(main_sp_memory_pressure_inject("warn") && reports == 1, "a trigger of the level in force reports nothing");
    check(main_sp_memory_pressure_inject("critical") && reports == 2 && strcmp(levels[1], "critical") == 0 && seqs[1] == 2,
        "a critical trigger reports critical with seq 2");
    check(main_sp_memory_pressure_inject("warn") && reports == 2, "a warn trigger within the calm time of critical keeps critical");
    const test_record *stored = testRecordFind("native.memory.pressure", "level", "critical");
    check(stored && json_object_get_int_member(stored->object, "seq") == 2, "each report is stored as native.memory.pressure");
    check(!main_sp_memory_pressure_inject("severe") && reports == 2, "an injection of another level is refused");

    uint64_t lastTrigger = sp_mono_ns();
    int three = 3;
    eventWait("the calm time after the last trigger", reportsReached, &three);
    uint64_t calm = sp_mono_ns();
    check(reports == 3 && strcmp(levels[2], "normal") == 0 && seqs[2] == 3 && calm - lastTrigger >= 2200000000ull,
        "the level falls back to normal when no trigger signals for the calm time");
    check(main_sp_memory_pressure_inject("warn") && main_sp_memory_pressure_inject("normal") && reports == 5
            && strcmp(levels[4], "normal") == 0 && seqs[4] == 5,
        "an injected normal ends the level at once");
    return failures ? 1 : 0;
}
