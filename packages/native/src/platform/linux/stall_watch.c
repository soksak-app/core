// The stall watch of Linux (stall_watch.h). The main thread of a Linux host runs the default GLib main context, and each iteration
// of the context calls its poll function, with the timeout 0 when a source is ready and with a timeout that may wait otherwise. The
// watch installs a poll function through the entrance (sp_observe_main_poll) that calls the earlier one: each call is an answer,
// because the main thread runs it, or, where a watch thread polls for a framework without a GLib loop (main_context.h), starts it
// after the main thread dispatched the sources of the last wait; a poll that may wait is a wait of the context, and its return is a
// wake. The heartbeat therefore
// sends nothing to the main thread: the answer of a turn is the next poll of the context, which the main thread reaches after the
// sources that it dispatches, as a block that it ran would be answered, and an idle context is never woken by the watch.
//
// The darwin watch also stores samples of the stack of the main thread during a turn and the timers due at a wake. Neither exists
// on Linux: the stacks of a stall are in the sample of the threads (stall_sample.h), and GLib has no interface that lists the
// sources of a context with their ready times.
//
// The counts of sp_stall_counts have the roles of the darwin counts: a send is a wake of the main context that the watch makes
// (g_main_context_wakeup), which only the fault injection of the checks makes, and an answer is a poll of the context.
#define _GNU_SOURCE
#include "stall_watch.h"

#include <errno.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>
#include <sys/resource.h>
#include "event_ring.h"
#include "observe_glib.h"

// The time of the last answer on the clock of sp_mono_ns, or of the first heartbeat while none exists.
static _Atomic uint64_t lastAnswer;
// True from the start of a wait of the main context until it wakes. The lock and the condition hold the threads of
// sp_stall_await_awake until the wake.
static atomic_bool contextWaits;
static pthread_mutex_t waitLock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t contextWoke = PTHREAD_COND_INITIALIZER;
// Whether the current turn of the main context ran work of the recording of a check (sp_stall_mark_capture_work).
static atomic_bool captureWork;
// The time of the wake that started the current turn of the main context, or 0 before the first wake that the watch observed.
static _Atomic uint64_t turnEntry;
// The counts of sp_stall_counts: the wakes of the main context that the watch sent, those that found the context waiting, and the
// polls of the context.
static _Atomic uint64_t wakesSent;
static _Atomic uint64_t wakesSentInWait;
static _Atomic uint64_t polls;
// Set by sp_stall_set_send_in_next_wait_for_test until sp_stall_await_awake finds the context waiting and wakes it.
static atomic_bool sendInNextWait;

void sp_stall_mark_capture_work(void) { atomic_store(&captureWork, true); }

// The hook of the checks that hears each wait and wake of the main context (sp_stall_set_poll_hook_for_test).
static void (*_Atomic pollHook)(bool wake, int timeout);

void sp_stall_set_poll_hook_for_test(void (*hook)(bool wake, int timeout)) { atomic_store(&pollHook, hook); }

// Stores the turn that ends in a wait as `native.main.turn`, from its wake to its wait, while the class frame stores its trace events
// (docs/spec/logging.md#entrances). A turn runs at each frame of a drawing window, so the record is a trace event, which only a check
// that reads it stores. capture says that the turn ran work of the recording of a check.
static void storeTurn(uint64_t waited, bool capture) {
    uint64_t entry = atomic_exchange(&turnEntry, 0);
    if (entry == 0 || !sp_event_gate(SP_CLASS_FRAME, SP_EVENT_TRACE)) return;
    char fields[112];
    snprintf(fields, sizeof fields, "{\"entry_ns\":\"%llu\",\"return_ns\":\"%llu\",\"capture\":%s}", (unsigned long long)entry,
        (unsigned long long)waited, capture ? "true" : "false");
    sp_event(SP_CLASS_FRAME, SP_EVENT_TRACE, "native.main.turn", fields);
}

static void beforePoll(gint timeout) {
    uint64_t now = sp_mono_ns();
    atomic_store(&lastAnswer, now);
    atomic_fetch_add(&polls, 1);
    if (timeout == 0) return;
    // The hook hears the wait before the watch reads it, so a send of the watch into the wait follows the wait that the hook heard.
    void (*hook)(bool, int) = atomic_load(&pollHook);
    if (hook) hook(false, timeout);
    atomic_store(&contextWaits, true);
    bool capture = atomic_exchange(&captureWork, false);
    storeTurn(now, capture);
    sp_observe_delivered(capture ? "stall_watch.capture_turns" : "stall_watch.turns");
}

static void afterPoll(gint timeout) {
    uint64_t now = sp_mono_ns();
    atomic_store(&lastAnswer, now);
    if (timeout == 0) return;
    atomic_store(&turnEntry, now);
    pthread_mutex_lock(&waitLock);
    atomic_store(&contextWaits, false);
    pthread_cond_broadcast(&contextWoke);
    pthread_mutex_unlock(&waitLock);
    // The hook hears the wake after the watch read it, so every send of the watch into the wait precedes the wake that it heard.
    void (*hook)(bool, int) = atomic_load(&pollHook);
    if (hook) hook(true, timeout);
}

static pthread_once_t observeOnce = PTHREAD_ONCE_INIT;

static void observeMainContext(void) {
    // Each turn that ends in a wait is counted once, as a turn of the recording of a check or as another turn, so the records tell
    // the wakes that a recording causes from the wakes of work; the waits and the wakes themselves are only counted.
    sp_observe_counter("stall_watch.turns", SP_OBSERVE_COUNT, "the turns of the main context that ran no work of a recording");
    sp_observe_counter("stall_watch.capture_turns", SP_OBSERVE_COUNT, "the turns of the main context that ran work of a recording");
    if (!sp_observe_main_poll("stall_watch.waits", "stall_watch.wakes", SP_OBSERVE_STORED, beforePoll, afterPoll)) return;
    // A context that already polls uses the earlier poll function until that poll returns, so the watch wakes it once, and its next
    // poll is observed.
    g_main_context_wakeup(NULL);
}

void sp_stall_heartbeat(uint64_t *now, uint64_t *answered) {
    pthread_once(&observeOnce, observeMainContext);
    uint64_t called = sp_mono_ns();
    uint64_t none = 0;
    atomic_compare_exchange_strong(&lastAnswer, &none, called);
    if (atomic_load(&contextWaits)) {
        uint64_t waitStarted = atomic_load(&lastAnswer);
        *now = waitStarted;
        *answered = waitStarted;
        return;
    }
    *now = called;
    *answered = atomic_load(&lastAnswer);
}

// The hook of the checks that hears a thread block in sp_stall_await_awake (sp_stall_set_blocked_hook_for_test).
static void (*_Atomic blockedHook)(void);

void sp_stall_set_blocked_hook_for_test(void (*blocked)(void)) { atomic_store(&blockedHook, blocked); }

void sp_stall_await_awake(void) {
    pthread_once(&observeOnce, observeMainContext);
    pthread_mutex_lock(&waitLock);
    while (atomic_load(&contextWaits)) {
        // The fault injection wakes the waiting context and returns, as a watch that does not block through a wait does. The
        // context waits until afterPoll clears the wait under this lock, so the wake reaches the wait.
        if (atomic_exchange(&sendInNextWait, false)) {
            atomic_fetch_add(&wakesSent, 1);
            atomic_fetch_add(&wakesSentInWait, 1);
            g_main_context_wakeup(NULL);
            break;
        }
        // The hook runs under the lock, so the wake that it causes clears the wait only after this thread blocks.
        void (*blocked)(void) = atomic_load(&blockedHook);
        if (blocked) blocked();
        pthread_cond_wait(&contextWoke, &waitLock);
    }
    pthread_mutex_unlock(&waitLock);
}

void sp_stall_counts(uint64_t *sent, uint64_t *sent_in_wait, uint64_t *answered) {
    *sent = atomic_load(&wakesSent);
    *sent_in_wait = atomic_load(&wakesSentInWait);
    *answered = atomic_load(&polls);
}

void sp_stall_set_send_in_next_wait_for_test(bool send) { atomic_store(&sendInNextWait, send); }

// The scheduling priority is the field priority of /proc/self/stat (proc(5)): 20 plus the nice value for a process of a normal
// policy, and -1 minus the real-time priority for a real-time policy. The CPU time is that of every thread of the process.
int sp_stall_schedule(int32_t *priority, uint64_t *cpu_ns) {
    FILE *file = fopen("/proc/self/stat", "re");
    if (!file) return errno;
    char text[1024];
    size_t length = fread(text, 1, sizeof text - 1, file);
    int readError = ferror(file) ? EIO : 0;
    fclose(file);
    if (readError) return readError;
    text[length] = '\0';
    // The name of the process is in parentheses and may hold spaces, so the fields are counted after its last parenthesis: the
    // state is field 3 and the priority field 18.
    char *rest = strrchr(text, ')');
    long value = 0;
    if (!rest || sscanf(rest + 1, " %*c %*d %*d %*d %*d %*d %*u %*u %*u %*u %*u %*u %*u %*d %*d %ld", &value) != 1) return EINVAL;
    struct rusage usage;
    if (getrusage(RUSAGE_SELF, &usage) != 0) return errno;
    uint64_t user = (uint64_t)usage.ru_utime.tv_sec * 1000000000ull + (uint64_t)usage.ru_utime.tv_usec * 1000ull;
    uint64_t system = (uint64_t)usage.ru_stime.tv_sec * 1000000000ull + (uint64_t)usage.ru_stime.tv_usec * 1000ull;
    *priority = (int32_t)value;
    *cpu_ns = user + system;
    return 0;
}
