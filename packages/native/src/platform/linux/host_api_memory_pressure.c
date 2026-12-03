#include "host_api_memory_pressure.h"

#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "memory_pressure.h"

// The report runs its host function on the worker, and the native calls run on the main thread (main_thread_linux.h).
typedef struct {
    const char *level;
    unsigned long long seq;
} pressureReport;

static void reportOnWorker(void *context) {
    pressureReport *report = context;
    sp_host_callback_memory_pressure((char *)report->level, report->seq);
}

static void reportPressure(const char *level, unsigned long long seq) {
    pressureReport report = {level, seq};
    hostRunOnWorker(reportOnWorker, &report);
}

static void start(void *context) { *(bool *)context = sp_memory_pressure_start(reportPressure); }

bool startMemoryPressure(void) {
    bool started = false;
    hostRunOnMain(start, &started);
    return started;
}

typedef struct {
    const char *level;
    bool injected;
} injection;

static void inject(void *context) {
    injection *call = context;
    call->injected = sp_memory_pressure_inject(call->level);
}

bool main_sp_memory_pressure_inject(const char *level) {
    injection call = {level, false};
    hostRunOnMain(inject, &call);
    return call.injected;
}
