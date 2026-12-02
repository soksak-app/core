#import <Foundation/Foundation.h>
#include <errno.h>
#include <libproc.h>
#include <limits.h>
#include <sys/resource.h>
#include <unistd.h>
#include <stdatomic.h>
#include "event_ring.h"
#include "observe.h"
#include "stall_watch.h"

// The time of the last answer on the clock of sp_mono_ns, or of the first heartbeat while none exists.
static _Atomic uint64_t lastAnswer;
// True from the start of a wait of the main run loop until it wakes.
static atomic_bool runLoopWaits;
// The threads that wait for a wake of the run loop. Each one is signaled once.
static _Atomic uint32_t blockedThreads;
static dispatch_semaphore_t runLoopWoke;
// The counts of sp_stall_counts: the heartbeats that sent their block to the main thread, the sends whose wake reached a run loop
// that waited, and the blocks of heartbeats that ran.
static _Atomic uint64_t heartbeatsSent;
static _Atomic uint64_t heartbeatsSentInWait;
static _Atomic uint64_t heartbeatsAnswered;
// Set by sp_stall_set_send_in_next_wait_for_test until a send of sp_stall_await_awake reaches a wait of the run loop. Each call of
// the setter takes the next generation, so an injected send that missed its wait sets the injection again only for its own setting.
static atomic_bool sendInNextWait;
static _Atomic uint64_t sendInNextWaitSetting;
typedef void (*blocked_hook)(void);
// The hook of sp_stall_set_blocked_hook_for_test, or none.
static _Atomic(blocked_hook) blockedHook;
// The hook of sp_stall_set_send_hook_for_test, or none.
static _Atomic(blocked_hook) sendHook;

static void wakeBlockedThreads(void) {
    for (uint32_t count = atomic_exchange(&blockedThreads, 0); count > 0; count--) dispatch_semaphore_signal(runLoopWoke);
}

// Whether the current turn of the main run loop ran work of the recording of a check (sp_stall_mark_capture_work).
static atomic_bool captureWork;

void sp_stall_mark_capture_work(void) { atomic_store(&captureWork, true); }

// The time of the wake that started the current turn of the main run loop, or 0 before the first wake that the watch observed.
static _Atomic uint64_t turnEntry;

// Stores the turn that ends in a wait as `native.main.turn`, from its wake to its wait, while the class frame stores its trace events
// (docs/spec/logging.md#entrances), so the log tells the work that the system frameworks run on the main thread from the steps of a host.
// A turn runs at each display refresh of a drawing window, so the record is a trace event, which only a check that reads it stores.
// capture says that the turn ran work of the recording of a check, which a check that records an idle window tells from work.
static void storeTurn(uint64_t waited, bool capture) {
    uint64_t entry = atomic_exchange(&turnEntry, 0);
    if (entry == 0 || !sp_event_gate(SP_CLASS_FRAME, SP_EVENT_TRACE)) return;
    char fields[112];
    snprintf(fields, sizeof fields, "{\"entry_ns\":\"%llu\",\"return_ns\":\"%llu\",\"capture\":%s}", (unsigned long long)entry,
        (unsigned long long)waited, capture ? "true" : "false");
    sp_event(SP_CLASS_FRAME, SP_EVENT_TRACE, "native.main.turn", fields);
}

static void observeRunLoop(void) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        runLoopWoke = dispatch_semaphore_create(0);
        // Each turn that ends in a wait is counted once, as a turn of the recording of a check or as another turn, so the records
        // tell the wakes that a recording causes from the wakes of work; the wakes and the waits themselves are only counted.
        sp_observe_counter("stall_watch.turns", SP_OBSERVE_COUNT, "the turns of the main run loop that ran no work of a recording");
        sp_observe_counter("stall_watch.capture_turns", SP_OBSERVE_COUNT, "the turns of the main run loop that ran work of a recording");
        // The orders put the wait between every other observer of the turn, because a commit of Core Animation runs before the wait
        // and a blocked commit is a stall, and so is whatever runs right after a wake.
        sp_observe_run_loop("stall_watch.waits", SP_OBSERVE_STORED, CFRunLoopGetMain(), kCFRunLoopBeforeWaiting, true, LONG_MAX, ^{
            uint64_t now = sp_mono_ns();
            atomic_store(&lastAnswer, now);
            atomic_store(&runLoopWaits, true);
            bool capture = atomic_exchange(&captureWork, false);
            storeTurn(now, capture);
            sp_observe_delivered(capture ? "stall_watch.capture_turns" : "stall_watch.turns");
        });
        sp_observe_run_loop("stall_watch.wakes", SP_OBSERVE_STORED, CFRunLoopGetMain(), kCFRunLoopAfterWaiting, true, LONG_MIN, ^{
            uint64_t now = sp_mono_ns();
            atomic_store(&lastAnswer, now);
            atomic_store(&turnEntry, now);
            atomic_store(&runLoopWaits, false);
            wakeBlockedThreads();
        });
        // The observers are added from the thread of the watch, and a run loop that already waits reports no wait until its next
        // turn; a heartbeat wakes no run loop that it reads awake, so the watch wakes the run loop once, and its turn ends in a wait
        // that the observer of the waits reads.
        CFRunLoopWakeUp(CFRunLoopGetMain());
    });
}

// Sends the block of a heartbeat to the main run loop and returns whether the run loop waited right before the send. A heartbeat
// that the watch decided while it read the run loop awake does not wake the run loop: a run loop that turns runs the block in that
// turn or the next, and a run loop that started its wait between the read and the send runs it at its next wake, so the heartbeat
// adds no turn to an idle run loop, and the next heartbeat reads the wait. Only the fault injection of the checks, a send that the
// watch decides in a wait (inWaitInjection), wakes the run loop and is counted as a send into a wait.
static bool sendHeartbeat(bool inWaitInjection) {
    CFRunLoopRef loop = CFRunLoopGetMain();
    CFRunLoopPerformBlock(loop, kCFRunLoopCommonModes, ^{
        atomic_store(&lastAnswer, sp_mono_ns());
        atomic_fetch_add(&heartbeatsAnswered, 1);
    });
    atomic_fetch_add(&heartbeatsSent, 1);
    bool inWait = atomic_load(&runLoopWaits);
    if (inWaitInjection) {
        if (inWait) atomic_fetch_add(&heartbeatsSentInWait, 1);
        CFRunLoopWakeUp(loop);
    }
    return inWait;
}

void sp_stall_heartbeat(uint64_t *now, uint64_t *answered) {
    observeRunLoop();
    uint64_t sent = sp_mono_ns();
    uint64_t none = 0;
    atomic_compare_exchange_strong(&lastAnswer, &none, sent);
    if (atomic_load(&runLoopWaits)) {
        uint64_t waitStarted = atomic_load(&lastAnswer);
        *now = waitStarted;
        *answered = waitStarted;
        return;
    }
    blocked_hook hook = atomic_load_explicit(&sendHook, memory_order_acquire);
    if (hook) hook();
    sendHeartbeat(false);
    *now = sent;
    *answered = atomic_load(&lastAnswer);
}

void sp_stall_await_awake(void) {
    observeRunLoop();
    uint64_t setting = atomic_load(&sendInNextWaitSetting);
    if (atomic_load(&runLoopWaits) && atomic_exchange(&sendInNextWait, false)) {
        // Another source can wake the run loop between the state read above and the send, and the send then reaches no wait: the
        // fault was not made, so the injection stays set for the next wait unless the checks changed it meanwhile.
        if (!sendHeartbeat(true)) {
            bool cleared = false;
            if (atomic_load(&sendInNextWaitSetting) == setting) atomic_compare_exchange_strong(&sendInNextWait, &cleared, true);
        }
        return;
    }
    while (atomic_load(&runLoopWaits)) {
        atomic_fetch_add(&blockedThreads, 1);
        blocked_hook hook = atomic_load_explicit(&blockedHook, memory_order_acquire);
        if (hook) hook();
        // A wake between the check above and the addition did not count this thread, so it signals for itself.
        if (!atomic_load(&runLoopWaits)) wakeBlockedThreads();
        dispatch_semaphore_wait(runLoopWoke, DISPATCH_TIME_FOREVER);
    }
}

void sp_stall_set_blocked_hook_for_test(void (*blocked)(void)) {
    atomic_store_explicit(&blockedHook, blocked, memory_order_release);
}

void sp_stall_set_send_hook_for_test(void (*send)(void)) {
    atomic_store_explicit(&sendHook, send, memory_order_release);
}

void sp_stall_counts(uint64_t *sent, uint64_t *sent_in_wait, uint64_t *answered) {
    *sent = atomic_load(&heartbeatsSent);
    *sent_in_wait = atomic_load(&heartbeatsSentInWait);
    *answered = atomic_load(&heartbeatsAnswered);
}

void sp_stall_set_send_in_next_wait_for_test(bool send) {
    atomic_fetch_add(&sendInNextWaitSetting, 1);
    atomic_store(&sendInNextWait, send);
}

int sp_stall_schedule(int32_t *priority, uint64_t *cpu_ns) {
    struct proc_taskinfo task;
    errno = 0;
    if (proc_pidinfo(getpid(), PROC_PIDTASKINFO, 0, &task, sizeof task) != (int)sizeof task) return errno != 0 ? errno : EIO;
    struct rusage usage;
    if (getrusage(RUSAGE_SELF, &usage) != 0) return errno;
    uint64_t user = (uint64_t)usage.ru_utime.tv_sec * 1000000000ull + (uint64_t)usage.ru_utime.tv_usec * 1000ull;
    uint64_t system = (uint64_t)usage.ru_stime.tv_sec * 1000000000ull + (uint64_t)usage.ru_stime.tv_usec * 1000ull;
    *priority = task.pti_priority;
    *cpu_ns = user + system;
    return 0;
}
