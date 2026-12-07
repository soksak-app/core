// The heartbeat of the stall watch against a real main run loop: a waiting run loop takes no heartbeat and blocks the watch, a run
// loop that handles an event takes them again, and a run loop that does not turn stays late (docs/spec/logging.md, stalls). Each
// step waits for the state it checks: a worker starts at the wait of the run loop or at the hold of the main thread, and it ends
// the run of the main run loop when its step is done, so a slow schedule of the threads changes no result.
#import <Foundation/Foundation.h>
#include <limits.h>
#include <sched.h>
#include <stdatomic.h>
#include <sys/resource.h>
#include <unistd.h>
#include "event_ring.h"
#import "observe_objc.h"
#include "stall_watch.h"
#include "support/records.h"

static int failures = 0;

static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

static double milliseconds(uint64_t nanos) { return (double)nanos / 1e6; }

// Runs the main run loop until a worker stops it with CFRunLoopStop, and reports whether it did. A timer far beyond the run keeps
// the run loop from returning at once without a source. The run has no limit of its own: the limit of the case ends a run that
// no worker stops.
static BOOL runUntilStopped(void) { return CFRunLoopRunInMode(kCFRunLoopDefaultMode, 1.0e10, false) == kCFRunLoopRunStopped; }

static void onWorker(void (^work)(void)) { dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), work); }

// Runs block on the main run loop, from a worker, and wakes it.
static void sendToMain(void (^block)(void)) {
    CFRunLoopPerformBlock(CFRunLoopGetMain(), kCFRunLoopCommonModes, block);
    CFRunLoopWakeUp(CFRunLoopGetMain());
}

static void stopMain(void) { CFRunLoopStop(CFRunLoopGetMain()); }

// Whether the turn of the heartbeat step answered the heartbeat before its wait.
static _Atomic bool heartbeatAnsweredInTurn;

// The callout of a run loop source whose info is a block.
static void runSourceBlock(void *info) { ((void (^)(void))info)(); }

// waitStarted is signaled at the first start of a wait of the main run loop after waitArmed is set. Its observer has the order of
// the observer of the watch that marks the wait and is added after it, and the run loop runs observers of one order in the order
// they were added, so a heartbeat after the signal reads the wait.
static _Atomic int waitArmed;
static dispatch_semaphore_t waitStarted;

static void awaitSignal(dispatch_semaphore_t semaphore) { dispatch_semaphore_wait(semaphore, DISPATCH_TIME_FOREVER); }

// wakeArmed makes the next wake of the main run loop signal woke.
static _Atomic int wakeArmed;
static dispatch_semaphore_t woke;

// watchBlocked is signaled each time the watch is counted as blocked in sp_stall_await_awake, before it blocks: no event of the
// system tells that a thread blocks, so the watch calls the hook of the check (docs/spec/logging.md, stalls).
static dispatch_semaphore_t watchBlocked;
static void signalWatchBlocked(void) { dispatch_semaphore_signal(watchBlocked); }

// heartbeatHeld is signaled when a heartbeat is held between its read of the run loop and its send; the hold ends with the start of
// the next wait of the run loop (waitStarted).
static dispatch_semaphore_t heartbeatHeld;
static void holdHeartbeat(void) {
    dispatch_semaphore_signal(heartbeatHeld);
    awaitSignal(waitStarted);
}

// The work of a sampled turn: it runs for the given CPU time on the main thread, and its name is in the symbols that the sampler reads.
__attribute__((noinline, visibility("default"))) void stallWatchSampledWork(uint64_t cpuNs) {
    volatile uint64_t work = 0;
    for (uint64_t start = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID); clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - start < cpuNs;) work++;
}

// Works on the main thread until the flag is set: the check reads the state of the main thread while it runs here.
__attribute__((noinline, visibility("default"))) void stallWatchMomentWork(_Atomic int *read) {
    volatile uint64_t work = 0;
    while (!atomic_load(read)) work++;
}

// Works on the main thread until the sampler has delivered samples more reads than before. The sampler reads a turn only after its
// first millisecond, so the turn ends by the reads that the check judges and not by an amount of work, which a loaded machine
// stretches; the limit of the test bounds a sampler that reads nothing.
__attribute__((noinline, visibility("default"))) void stallWatchSampledWorkUntilSamples(uint64_t before, uint64_t samples) {
    volatile uint64_t work = 0;
    while (sp_observe_count("stall_watch.samples") - before < samples) work++;
}

// A leaf without a frame record of its own: it spins until stop is set, so a sample of it has its program counter in a function
// whose caller only the link register names.
void stallWatchFramelessSpin(atomic_int *stop);
__asm__(".globl _stallWatchFramelessSpin\n"
        ".p2align 2\n"
        "_stallWatchFramelessSpin:\n"
        "1: ldar w1, [x0]\n"
        "   cbz w1, 1b\n"
        "   ret\n");

// The work of a sampled turn that runs in the frameless leaf until stop is set.
__attribute__((noinline, visibility("default"))) void stallWatchSampledLeafWork(atomic_int *stop) {
    stallWatchFramelessSpin(stop);
    __asm__ volatile("" ::: "memory");
}

// The callout of the timer that wakes an idle run loop in the check of the due timers; it arms the signal of the next wait.
static dispatch_semaphore_t timerFired;
__attribute__((noinline, visibility("default"))) void stallWatchTimerFired(CFRunLoopTimerRef timer, void *info) {
    (void)timer;
    (void)info;
    atomic_store(&waitArmed, 1);
    dispatch_semaphore_signal(timerFired);
}

int main(void) { @autoreleasepool {
    // Each result line is written at once, so a run that the limit of the case ends keeps the lines of the steps before the one that
    // did not end.
    setvbuf(stdout, NULL, _IOLBF, 0);
    timerFired = dispatch_semaphore_create(0);
    CFRunLoopTimerRef far = CFRunLoopTimerCreateWithHandler(NULL, CFAbsoluteTimeGetCurrent() + 3600, 0, 0, 0, ^(CFRunLoopTimerRef t) {});
    CFRunLoopAddTimer(CFRunLoopGetMain(), far, kCFRunLoopCommonModes);
    uint64_t now = 0, answered = 0;
    sp_stall_heartbeat(&now, &answered);
    check(answered != 0, @"a heartbeat with no answer yet takes its own time as the reference");
    waitStarted = dispatch_semaphore_create(0);
    sp_observe_run_loop("stall_watch_test.waits", SP_OBSERVE_COUNT, CFRunLoopGetMain(), kCFRunLoopBeforeWaiting, true, LONG_MAX, ^{
        if (atomic_exchange(&waitArmed, 0)) dispatch_semaphore_signal(waitStarted);
    });
    woke = dispatch_semaphore_create(0);
    sp_observe_run_loop("stall_watch_test.wakes", SP_OBSERVE_COUNT, CFRunLoopGetMain(), kCFRunLoopAfterWaiting, true, LONG_MIN, ^{
        if (atomic_exchange(&wakeArmed, 0)) dispatch_semaphore_signal(woke);
    });

    // The run loop waits, and a thread sends 16 heartbeats from the start of the wait. The stop of the run is its one wake, and the
    // count of wakes is read after it, so a wake that a heartbeat caused is counted.
    uint64_t wakesBefore = sp_observe_count("stall_watch.wakes");
    uint64_t sentBefore = 0, sentInWaitBefore = 0, answeredBefore = 0;
    sp_stall_counts(&sentBefore, &sentInWaitBefore, &answeredBefore);
    __block _Atomic int equalTimes = 0;
    atomic_store(&waitArmed, 1);
    onWorker(^{
        awaitSignal(waitStarted);
        for (int i = 0; i < 16; i++) {
            uint64_t a = 0, b = 0;
            sp_stall_heartbeat(&a, &b);
            if (a == b) atomic_fetch_add(&equalTimes, 1);
        }
        stopMain();
    });
    check(runUntilStopped(), @"the heartbeats in a wait end with the stop of the run");
    uint64_t wakes = sp_observe_count("stall_watch.wakes") - wakesBefore;
    check(wakes <= 1, [NSString stringWithFormat:@"16 heartbeats wake a waiting run loop %llu times, at most the end of the run", (unsigned long long)wakes]);
    check(atomic_load(&equalTimes) == 16, [NSString stringWithFormat:@"%d of 16 heartbeats read no lateness in a wait", atomic_load(&equalTimes)]);
    uint64_t sentAfter = 0, sentInWaitAfter = 0, answeredAfter = 0;
    sp_stall_counts(&sentAfter, &sentInWaitAfter, &answeredAfter);
    check(sentAfter == sentBefore && sentInWaitAfter == sentInWaitBefore,
        [NSString stringWithFormat:@"16 heartbeats in a wait send nothing, got %llu sent and %llu sent into a wait",
            (unsigned long long)(sentAfter - sentBefore), (unsigned long long)(sentInWaitAfter - sentInWaitBefore)]);

    // A watch blocks for as long as the run loop waits, and it returns while the run loop handles an event, which holds until it
    // does. The sender of the event sends it once the hook of the watch said that the watch is blocked, so only that event can end
    // the block. After the wait the wake is the reference, so a heartbeat reads an answer at or after the send and not the start
    // of the wait.
    __block _Atomic uint64_t awaitStarted = 0;
    __block _Atomic uint64_t sentAt = 0;
    __block _Atomic long heldUntilAwake = -1;
    __block uint64_t afterWakeNow = 0, afterWakeAnswered = 0;
    __block _Atomic uint64_t returnedAt = 0;
    watchBlocked = dispatch_semaphore_create(0);
    sp_stall_set_blocked_hook_for_test(signalWatchBlocked);
    dispatch_semaphore_t watchReturned = dispatch_semaphore_create(0);
    atomic_store(&waitArmed, 1);
    onWorker(^{
        awaitSignal(waitStarted);
        atomic_store(&awaitStarted, sp_mono_ns());
        sp_stall_await_awake();
        atomic_store(&returnedAt, sp_mono_ns());
        sp_stall_heartbeat(&afterWakeNow, &afterWakeAnswered);
        dispatch_semaphore_signal(watchReturned);
        stopMain();
    });
    onWorker(^{
        awaitSignal(watchBlocked);
        atomic_store(&sentAt, sp_mono_ns());
        sendToMain(^{
            atomic_store(&heldUntilAwake, dispatch_semaphore_wait(watchReturned, DISPATCH_TIME_FOREVER));
        });
    });
    check(runUntilStopped(), @"the wait of the watch ends with the stop of the run");
    sp_stall_set_blocked_hook_for_test(NULL);
    check(atomic_load(&heldUntilAwake) == 0, @"the watch returns while the run loop handles an event");
    check(atomic_load(&sentAt) != 0 && atomic_load(&returnedAt) >= atomic_load(&sentAt),
        [NSString stringWithFormat:@"the watch blocks for the %.1f ms of the wait", milliseconds(atomic_load(&returnedAt) - atomic_load(&awaitStarted))]);
    check(afterWakeAnswered >= atomic_load(&sentAt) && afterWakeNow >= afterWakeAnswered,
        [NSString stringWithFormat:@"the first heartbeat after a wait reads the wake as its answer, %.1f ms after the send, and is %.1f ms late",
            milliseconds(afterWakeAnswered - atomic_load(&sentAt)), milliseconds(afterWakeNow - afterWakeAnswered)]);

    // A run loop that handles an event does not turn: a heartbeat during the hold reads the last answer from before the hold, so
    // its lateness is the whole hold until it, and when the run loop waits again a heartbeat reads an answer after the hold and
    // no lateness.
    __block uint64_t heldNow = 0, heldAnswered = 0, endNow = 0, endAnswered = 0;
    __block _Atomic uint64_t holdStarted = 0;
    __block _Atomic long heldUntilBeat = -1;
    dispatch_semaphore_t holding = dispatch_semaphore_create(0);
    dispatch_semaphore_t released = dispatch_semaphore_create(0);
    atomic_store(&waitArmed, 1);
    onWorker(^{
        awaitSignal(waitStarted);
        sendToMain(^{
            atomic_store(&holdStarted, sp_mono_ns());
            dispatch_semaphore_signal(holding);
            atomic_store(&heldUntilBeat, dispatch_semaphore_wait(released, DISPATCH_TIME_FOREVER));
        });
        awaitSignal(holding);
        sp_stall_heartbeat(&heldNow, &heldAnswered);
        atomic_store(&waitArmed, 1);
        dispatch_semaphore_signal(released);
        awaitSignal(waitStarted);
        sp_stall_heartbeat(&endNow, &endAnswered);
        stopMain();
    });
    check(runUntilStopped(), @"the hold of the main thread ends with the stop of the run");
    check(atomic_load(&heldUntilBeat) == 0, @"the main thread is held until the heartbeat during the hold");
    check(heldAnswered <= atomic_load(&holdStarted) && heldNow >= atomic_load(&holdStarted),
        [NSString stringWithFormat:@"a heartbeat to a held main thread reads the answer from before the hold and is %.1f ms late",
            milliseconds(heldNow - heldAnswered)]);
    check(endAnswered > heldAnswered, @"a heartbeat after the hold reads an answer after its start");
    check(endNow == endAnswered, @"the run loop waits again and the heartbeat reads no lateness");

    // A commit of Core Animation runs before the wait, so an observer that holds it holds an awake main thread.
    __block _Atomic int holdCommit = 0;
    __block _Atomic long commitHeldUntilBeat = -1;
    __block _Atomic uint64_t commitHoldStarted = 0;
    dispatch_semaphore_t commitHeld = dispatch_semaphore_create(0);
    dispatch_semaphore_t commitReleased = dispatch_semaphore_create(0);
    sp_observe_run_loop("stall_watch_test.commit", SP_OBSERVE_COUNT, CFRunLoopGetMain(), kCFRunLoopBeforeWaiting, true, 2000000, ^{
        if (!atomic_exchange(&holdCommit, 0)) return;
        atomic_store(&commitHoldStarted, sp_mono_ns());
        dispatch_semaphore_signal(commitHeld);
        atomic_store(&commitHeldUntilBeat, dispatch_semaphore_wait(commitReleased, DISPATCH_TIME_FOREVER));
    });
    __block uint64_t commitNow = 0, commitAnswered = 0;
    atomic_store(&waitArmed, 1);
    onWorker(^{
        awaitSignal(waitStarted);
        atomic_store(&holdCommit, 1);
        sendToMain(^{});
        awaitSignal(commitHeld);
        sp_stall_heartbeat(&commitNow, &commitAnswered);
        dispatch_semaphore_signal(commitReleased);
        stopMain();
    });
    check(runUntilStopped(), @"the held commit ends with the stop of the run");
    check(atomic_load(&commitHeldUntilBeat) == 0, @"the commit is held until the heartbeat during the hold");
    check(commitAnswered <= atomic_load(&commitHoldStarted) && commitNow >= atomic_load(&commitHoldStarted),
        [NSString stringWithFormat:@"a heartbeat during a held commit before the wait reads the answer from before the hold and is %.1f ms late",
            milliseconds(commitNow - commitAnswered)]);

    // The fault injection of a watch that does not block through a wait: its send into the wait is counted, and its block wakes
    // the run loop and runs.
    uint64_t faultWakesBefore = sp_observe_count("stall_watch.wakes");
    uint64_t faultSentBefore = 0, faultSentInWaitBefore = 0, faultAnsweredBefore = 0;
    sp_stall_counts(&faultSentBefore, &faultSentInWaitBefore, &faultAnsweredBefore);
    atomic_store(&waitArmed, 1);
    onWorker(^{
        awaitSignal(waitStarted);
        // Armed while the run loop waits, the signal comes from the first wait after the wake that the injected send causes, and
        // the run ends there.
        atomic_store(&waitArmed, 1);
        sp_stall_set_send_in_next_wait_for_test(true);
        sp_stall_await_awake();
        awaitSignal(waitStarted);
        stopMain();
    });
    check(runUntilStopped(), @"the injected send ends with the stop of the run");
    uint64_t faultSentAfter = 0, faultSentInWait = 0, faultAnswered = 0;
    sp_stall_counts(&faultSentAfter, &faultSentInWait, &faultAnswered);
    check(faultSentInWait - faultSentInWaitBefore == 1 && faultSentAfter - faultSentBefore == 1,
        [NSString stringWithFormat:@"the injected send into a wait is counted once, got %llu sent and %llu sent into a wait",
            (unsigned long long)(faultSentAfter - faultSentBefore), (unsigned long long)(faultSentInWait - faultSentInWaitBefore)]);
    check(faultAnswered - faultAnsweredBefore == 1 && sp_observe_count("stall_watch.wakes") > faultWakesBefore,
        [NSString stringWithFormat:@"the injected send wakes the run loop and its block runs, got %llu blocks and %llu wakes",
            (unsigned long long)(faultAnswered - faultAnsweredBefore),
            (unsigned long long)(sp_observe_count("stall_watch.wakes") - faultWakesBefore)]);

    // A heartbeat that read the run loop awake decided to send, and its wake reaches a run loop that started to wait before the
    // send. The watch decided in no wait, so the send is not a send into a wait: the count of sends into a wait states the decision
    // of the watch, not the schedule of its thread. The hook holds the heartbeat after its read until the wait of the run loop
    // started, which the observer of the check after the observer of the watch signals.
    dispatch_semaphore_t mainAwake = dispatch_semaphore_create(0);
    heartbeatHeld = dispatch_semaphore_create(0);
    __block BOOL heartbeatWoke = NO;
    uint64_t raceSentBefore = 0, raceSentInWaitBefore = 0, raceAnsweredBefore = 0;
    sp_stall_counts(&raceSentBefore, &raceSentInWaitBefore, &raceAnsweredBefore);
    atomic_store(&waitArmed, 0);
    sendToMain(^{
        dispatch_semaphore_signal(mainAwake);
        awaitSignal(heartbeatHeld);
        // The signal of the first wait after this block is the signal that the observer of the watch marked that wait.
        atomic_store(&waitArmed, 1);
    });
    onWorker(^{
        awaitSignal(mainAwake);
        sp_stall_set_send_hook_for_test(holdHeartbeat);
        atomic_store(&wakeArmed, 1);
        uint64_t a = 0, b = 0;
        sp_stall_heartbeat(&a, &b);
        sp_stall_set_send_hook_for_test(NULL);
        // No event tells that a wake did not come, so the worker waits one second for the wake that the send would cause; a run
        // loop that the system schedules late can only make the wait end without the wake.
        heartbeatWoke = dispatch_semaphore_wait(woke, dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC)) == 0;
        atomic_store(&wakeArmed, 0);
        stopMain();
    });
    check(runUntilStopped(), @"the heartbeat that read an awake run loop ends with the stop of the run");
    check(!heartbeatWoke, @"a heartbeat that read an awake run loop does not wake the run loop that started to wait before the send");
    uint64_t raceSent = 0, raceSentInWait = 0, raceAnswered = 0;
    sp_stall_counts(&raceSent, &raceSentInWait, &raceAnswered);
    check(raceSent - raceSentBefore == 1 && raceSentInWait == raceSentInWaitBefore,
        [NSString stringWithFormat:@"a heartbeat that read an awake run loop is no send into a wait when the wait started before the send, got %llu sent and %llu sent into a wait",
            (unsigned long long)(raceSent - raceSentBefore), (unsigned long long)(raceSentInWait - raceSentInWaitBefore)]);

    // The scheduling priority of a process that the system runs in the background is 4, as for an application that is not active
    // and whose windows are not shown; the check puts its own process in the background, which the system does the same way, and
    // the CPU time grows by the work of its thread.
    int32_t priority = 0, backgroundPriority = 0, restoredPriority = 0;
    uint64_t cpuBefore = 0, cpuAfter = 0, unused = 0;
    int read = sp_stall_schedule(&priority, &cpuBefore);
    check(read == 0 && priority > 4, [NSString stringWithFormat:@"a process in the foreground reads a priority above 4, got %d with error %d", priority, read]);
    check(setpriority(PRIO_DARWIN_PROCESS, 0, PRIO_DARWIN_BG) == 0, @"the check puts its process in the background");
    read = sp_stall_schedule(&backgroundPriority, &unused);
    check(read == 0 && backgroundPriority == 4, [NSString stringWithFormat:@"a process in the background reads the priority 4, got %d with error %d", backgroundPriority, read]);
    check(setpriority(PRIO_DARWIN_PROCESS, 0, 0) == 0, @"the check returns its process to the foreground");
    read = sp_stall_schedule(&restoredPriority, &unused);
    check(read == 0 && restoredPriority == priority, [NSString stringWithFormat:@"the process reads its priority %d again, got %d", priority, restoredPriority]);
    // The work is measured by the CPU clock of the thread, not by the wall clock: on a loaded machine the system deschedules the
    // thread, so 50 ms of wall time can hold less than 40 ms of work, and the check judges the CPU time of the reading, not the
    // share of the machine that the thread received.
    volatile uint64_t spin = 0;
    for (uint64_t start = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID); clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - start < 50000000;) spin++;
    read = sp_stall_schedule(&restoredPriority, &cpuAfter);
    check(read == 0 && cpuAfter - cpuBefore >= 40000000, [NSString stringWithFormat:@"50 ms of work of the thread adds at least 40 ms of CPU time, got %.1f ms",
        milliseconds(cpuAfter - cpuBefore)]);

    // A turn of the main run loop that ran work of the recording of a check is counted apart from the other turns, so a check that
    // records an idle window tells the wakes that its recording causes from the wakes of work (docs/spec/logging.md#entrances). The
    // block of each step arms the observer of the wait, so the signal follows the count of the turn that ran the block, and the
    // stop after it ends the run with a wake that reaches no wait.
    unsigned long long turnsBefore = sp_observe_count("stall_watch.turns");
    unsigned long long captureBefore = sp_observe_count("stall_watch.capture_turns");
    atomic_store(&waitArmed, 0);
    onWorker(^{
        sendToMain(^{
            sp_stall_mark_capture_work();
            atomic_store(&waitArmed, 1);
        });
        awaitSignal(waitStarted);
        stopMain();
    });
    check(runUntilStopped(), @"the turn of the recording ends with the stop of the run");
    unsigned long long captureTurns = sp_observe_count("stall_watch.capture_turns") - captureBefore;
    check(captureTurns == 1, [NSString stringWithFormat:@"the turn that ran work of the recording is one capture turn, got %llu", captureTurns]);
    unsigned long long turnsBetween = sp_observe_count("stall_watch.turns");
    captureBefore = sp_observe_count("stall_watch.capture_turns");
    atomic_store(&waitArmed, 0);
    onWorker(^{
        sendToMain(^{ atomic_store(&waitArmed, 1); });
        awaitSignal(waitStarted);
        stopMain();
    });
    check(runUntilStopped(), @"the turn of other work ends with the stop of the run");
    check(sp_observe_count("stall_watch.capture_turns") == captureBefore,
        [NSString stringWithFormat:@"a turn of other work is no capture turn, got %llu", sp_observe_count("stall_watch.capture_turns") - captureBefore]);
    check(sp_observe_count("stall_watch.turns") > turnsBetween && turnsBetween >= turnsBefore,
        [NSString stringWithFormat:@"a turn of other work is a turn, got %llu", sp_observe_count("stall_watch.turns") - turnsBetween]);
    // Each turn of the main run loop that started at a wake is stored as `native.main.turn` from its wake to its wait while the class
    // frame stores its trace events, so the log tells the work that AppKit and WebKit ran on the main thread from the steps of a host.
    // A turn runs at each display refresh of a drawing window, so the record is a trace event and a policy that stores the debug events
    // of the class frame stores no turn. The record names whether the turn ran work of the recording of a check (capture), so a check
    // that records an idle window tells the turns that its recording causes from the turns of work.
    const int8_t frameDebug[SP_CLASS_COUNT] = {SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_DEBUG};
    const int8_t frameTrace[SP_CLASS_COUNT] = {SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_TRACE};
    const int8_t errorsOnly[SP_CLASS_COUNT] = {SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR};
    check(sp_event_set_policy(frameDebug), @"the policy stores the debug events of the class frame");
    unsigned long long samplesBefore = sp_observe_count("stall_watch.samples");
    unsigned long long descriptionsBefore = sp_observe_count("stall_watch.descriptions");
    NSArray<NSDictionary *> *debugEvents = capturedEvents(^{
        atomic_store(&waitArmed, 0);
        onWorker(^{
            sendToMain(^{
                stallWatchSampledWork(4000000);
                atomic_store(&waitArmed, 1);
            });
            awaitSignal(waitStarted);
            stopMain();
        });
        check(runUntilStopped(), @"the turn under the debug policy ends with the stop of the run");
    });
    check(sp_observe_count("stall_watch.descriptions") == descriptionsBefore,
        [NSString stringWithFormat:@"a policy that stores no trace event of the class lifecycle copies no description of the run loop, got %llu",
        sp_observe_count("stall_watch.descriptions") - descriptionsBefore]);
    check(sp_observe_count("stall_watch.samples") == samplesBefore,
        [NSString stringWithFormat:@"a policy that stores the debug events of the class frame reads no stack of a turn of 4 ms, got %llu reads",
        sp_observe_count("stall_watch.samples") - samplesBefore]);
    check(![[debugEvents valueForKey:@"name"] containsObject:@"native.main.turn"],
        [NSString stringWithFormat:@"a policy that stores the debug events of the class frame stores no turn, got %@", [debugEvents valueForKey:@"name"]]);
    check(sp_event_set_policy(frameTrace), @"the policy stores the trace events of the class frame");
    __block uint64_t captureStart = 0, captureEnd = 0;
    NSArray<NSDictionary *> *captureEvents = capturedEvents(^{
        atomic_store(&waitArmed, 0);
        onWorker(^{
            sendToMain(^{
                captureStart = sp_mono_ns();
                sp_stall_mark_capture_work();
                captureEnd = sp_mono_ns();
                atomic_store(&waitArmed, 1);
            });
            awaitSignal(waitStarted);
            stopMain();
        });
        check(runUntilStopped(), @"the turn of the recording ends with the stop of the run");
    });
    BOOL capturedTurn = NO;
    for (NSDictionary *event in captureEvents) {
        if (![event[@"name"] isEqualToString:@"native.main.turn"]) continue;
        unsigned long long entry = [event[@"fields"][@"entry_ns"] longLongValue], back = [event[@"fields"][@"return_ns"] longLongValue];
        if (entry <= captureStart && back >= captureEnd && [event[@"fields"][@"capture"] isEqual:@YES]) capturedTurn = YES;
    }
    check(capturedTurn, [NSString stringWithFormat:@"the turn that ran work of the recording is stored with capture true, got %@",
        [captureEvents valueForKey:@"fields"]]);
    __block uint64_t workStart = 0, workEnd = 0;
    NSArray<NSDictionary *> *turnEvents = capturedEvents(^{
        atomic_store(&waitArmed, 0);
        onWorker(^{
            sendToMain(^{
                workStart = sp_mono_ns();
                volatile uint64_t work = 0;
                for (uint64_t start = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID); clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - start < 2000000;) work++;
                workEnd = sp_mono_ns();
                atomic_store(&waitArmed, 1);
            });
            awaitSignal(waitStarted);
            stopMain();
        });
        check(runUntilStopped(), @"the turn of the recorded work ends with the stop of the run");
    });
    // A turn that runs for milliseconds is read by the sampler of the main thread once each millisecond after its first one, and each
    // read names the functions on the stack of the main thread with the wake of the turn, so a check reads what ran in a late turn. The
    // turn lasts until the sampler delivered three reads taken during the work, so the check does not depend on the speed of the
    // machine.
    __block uint64_t sampledStart = 0;
    NSArray<NSDictionary *> *sampleEvents = capturedEvents(^{
        atomic_store(&waitArmed, 0);
        onWorker(^{
            sendToMain(^{
                sampledStart = sp_mono_ns();
                // One read can be in flight when the work starts, and it can have read the stack before the work, at the wake of the
                // turn: the turn lasts one delivered read more than the three reads that the check judges.
                stallWatchSampledWorkUntilSamples(sp_observe_count("stall_watch.samples"), 4);
                atomic_store(&waitArmed, 1);
            });
            awaitSignal(waitStarted);
            stopMain();
        });
        check(runUntilStopped(), @"the sampled turn ends with the stop of the run");
    });
    NSUInteger namedSamples = 0;
    NSMutableArray *sampleFrames = [NSMutableArray array];
    for (NSDictionary *event in sampleEvents) {
        if (![event[@"name"] isEqualToString:@"native.main.sample"]) continue;
        unsigned long long entry = [event[@"fields"][@"entry_ns"] longLongValue], at = [event[@"fields"][@"at_ns"] longLongValue];
        NSArray<NSString *> *frames = event[@"fields"][@"frames"];
        [sampleFrames addObject:frames.count ? frames[0] : @"none"];
        // A read taken before the work started, at the wake of the turn, names the wake and not the work.
        if (entry > sampledStart || at < sampledStart || at < entry + 1000000) continue;
        for (NSString *frame in frames) {
            if ([frame containsString:@"stallWatchSampledWork"]) {
                namedSamples++;
                break;
            }
        }
    }
    check(namedSamples >= 3, [NSString stringWithFormat:@"a turn of work has at least 3 samples that name the function of the work "
        "at least 1 ms after the wake of the turn, got %lu of %@", (unsigned long)namedSamples, sampleFrames]);
    // A sample taken in the frameless leaf names the work that called it, which only the link register of the main thread holds:
    // the frame pointer still names the frame record of the work, whose return address is the caller of the work.
    __block atomic_int leafStop = 0;
    NSArray<NSDictionary *> *leafEvents = capturedEvents(^{
        atomic_store(&waitArmed, 0);
        atomic_store(&leafStop, 0);
        onWorker(^{
            uint64_t before = sp_observe_count("stall_watch.samples");
            sendToMain(^{
                stallWatchSampledLeafWork(&leafStop);
                atomic_store(&waitArmed, 1);
            });
            // The leaf has no frame to call the count from, so this thread reads the count of the delivered samples; the sampler
            // delivers them on a thread of its own and sends no event that another thread can wait for.
            while (sp_observe_count("stall_watch.samples") - before < 3) sched_yield();
            atomic_store(&leafStop, 1);
            awaitSignal(waitStarted);
            stopMain();
        });
        check(runUntilStopped(), @"the turn of the frameless leaf ends with the stop of the run");
    });
    NSUInteger leafSamples = 0, leafNamed = 0;
    NSMutableArray *leafFrames = [NSMutableArray array];
    for (NSDictionary *event in leafEvents) {
        if (![event[@"name"] isEqualToString:@"native.main.sample"]) continue;
        NSArray<NSString *> *frames = event[@"fields"][@"frames"];
        if (![frames.firstObject containsString:@"stallWatchFramelessSpin"]) continue;
        leafSamples++;
        [leafFrames addObject:[frames subarrayWithRange:NSMakeRange(0, MIN(frames.count, (NSUInteger)3))]];
        for (NSString *frame in frames) {
            if ([frame containsString:@"stallWatchSampledLeafWork"]) {
                leafNamed++;
                break;
            }
        }
    }
    check(leafSamples > 0 && leafNamed == leafSamples,
        [NSString stringWithFormat:@"a sample in a frameless leaf names the function that called the leaf, got %lu of %lu: %@",
            (unsigned long)leafNamed, (unsigned long)leafSamples, leafFrames]);
    // The end of a turn that a timer woke names the callout of that timer while the class lifecycle stores its trace events, from the
    // description of the main run loop that the watch copied at the start of the wait before it.
    const int8_t lifecycleTrace[SP_CLASS_COUNT] = {SP_EVENT_TRACE, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR};
    check(sp_event_set_policy(lifecycleTrace), @"the policy stores the trace events of the class lifecycle");
    NSArray<NSDictionary *> *dueEvents = capturedEvents(^{
        atomic_store(&waitArmed, 0);
        CFRunLoopTimerContext context = {0};
        CFRunLoopTimerRef timer = CFRunLoopTimerCreate(NULL, CFAbsoluteTimeGetCurrent() + 0.3, 0, 0, 0, stallWatchTimerFired, &context);
        CFRunLoopAddTimer(CFRunLoopGetMain(), timer, kCFRunLoopDefaultMode);
        CFRelease(timer);
        onWorker(^{
            awaitSignal(timerFired);
            awaitSignal(waitStarted);
            stopMain();
        });
        check(runUntilStopped(), @"the turn of the timer ends with the stop of the run");
    });
    // The description of the run loop is copied while the main thread adds and removes timers in many short turns; a copy that read a
    // timer that the main thread released at the same time ended the process. The watch copies at a part of the waits only, so the
    // turns go on until it copied 100 descriptions.
    unsigned long long churnDescriptions = sp_observe_count("stall_watch.descriptions");
    capturedEvents(^{
        atomic_store(&waitArmed, 0);
        __block int rounds = 0;
        __block void (^churn)(void) = nil;
        churn = [^{
            for (int index = 0; index < 50; index++) {
                CFRunLoopTimerContext context = {0};
                CFRunLoopTimerRef timer = CFRunLoopTimerCreate(NULL, CFAbsoluteTimeGetCurrent() + 60, 0, 0, 0, stallWatchTimerFired, &context);
                CFRunLoopAddTimer(CFRunLoopGetMain(), timer, kCFRunLoopDefaultMode);
                CFRunLoopRemoveTimer(CFRunLoopGetMain(), timer, kCFRunLoopDefaultMode);
                CFRelease(timer);
            }
            if (++rounds < 2000 || sp_observe_count("stall_watch.descriptions") - churnDescriptions < 100) {
                CFRunLoopPerformBlock(CFRunLoopGetMain(), kCFRunLoopCommonModes, churn);
                CFRunLoopWakeUp(CFRunLoopGetMain());
            } else {
                atomic_store(&waitArmed, 1);
            }
        } copy];
        onWorker(^{
            sendToMain(churn);
            awaitSignal(waitStarted);
            stopMain();
        });
        check(runUntilStopped(), @"the turns that add and remove timers end with the stop of the run");
        [churn release];
    });
    check(sp_observe_count("stall_watch.descriptions") - churnDescriptions >= 100,
        [NSString stringWithFormat:@"the description is copied at the waits between 2000 rounds that add and remove timers, at least 100, got %llu",
        sp_observe_count("stall_watch.descriptions") - churnDescriptions]);
    NSMutableArray *dueRecords = [NSMutableArray array];
    BOOL namedTimer = NO;
    for (NSDictionary *event in dueEvents) {
        if (![event[@"name"] isEqualToString:@"native.main.due"]) continue;
        [dueRecords addObject:event[@"fields"]];
        if ([event[@"fields"][@"timers"] containsObject:@"stallWatchTimerFired"]) namedTimer = YES;
    }
    check(namedTimer, [NSString stringWithFormat:@"the turn that a timer woke names its callout, got %@", dueRecords]);
    // The copies of the description take less than a tenth of the main thread while it runs many short turns with many timers in its
    // run loop, as a window with web views does while it reloads; a copy at every wait took most of the main thread. The watch copies
    // only after a gap of kDescriptionShare times the cost of its last copy, so the share holds over copies that each keep the gap
    // after them: the turns go on until the watch copied at least 5 descriptions, and the measure ends at the start of the next copy
    // and leaves that copy out. A measure that ended right after the last copy held that copy without its gap and fell below an
    // eighth when the last copy took longer than the others (F1941).
    NSMutableArray *heldTimers = [NSMutableArray array];
    for (int index = 0; index < 3000; index++) {
        CFRunLoopTimerContext context = {0};
        CFRunLoopTimerRef timer = CFRunLoopTimerCreate(NULL, CFAbsoluteTimeGetCurrent() + 600, 0, 0, 0, stallWatchTimerFired, &context);
        CFRunLoopAddTimer(CFRunLoopGetMain(), timer, kCFRunLoopDefaultMode);
        [heldTimers addObject:(id)timer];
        CFRelease(timer);
    }
    uint64_t sharedStart = sp_mono_ns(), describedBefore = sp_stall_description_ns_for_test();
    unsigned long long sharedWaits = sp_observe_count("stall_watch.waits"), sharedDescriptions = sp_observe_count("stall_watch.descriptions");
    // copied is the count of copies at the first turn after 500 rounds that saw at least 5, and describedThen their time; the measure
    // ends at the first turn after a later copy, less the time of that copy. A turn runs between waits, so no copy runs during it.
    __block unsigned long long copied = 0;
    __block uint64_t describedThen = 0, sharedEnd = 0;
    capturedEvents(^{
        atomic_store(&waitArmed, 0);
        __block int rounds = 0;
        __block void (^turn)(void) = nil;
        turn = [^{
            unsigned long long count = sp_observe_count("stall_watch.descriptions") - sharedDescriptions;
            uint64_t now = sp_mono_ns(), total = sp_stall_description_ns_for_test();
            if (++rounds >= 500 && copied == 0 && count >= 5) {
                copied = count;
                describedThen = total;
            } else if (copied != 0 && count > copied) {
                sharedEnd = now - (total - describedThen);
                atomic_store(&waitArmed, 1);
                return;
            }
            CFRunLoopPerformBlock(CFRunLoopGetMain(), kCFRunLoopCommonModes, turn);
            CFRunLoopWakeUp(CFRunLoopGetMain());
        } copy];
        onWorker(^{
            sendToMain(turn);
            awaitSignal(waitStarted);
            stopMain();
        });
        check(runUntilStopped(), @"the short turns with 3000 timers end with the stop of the run");
        [turn release];
    });
    uint64_t sharedElapsed = sharedEnd - sharedStart, described = describedThen - describedBefore;
    for (id timer in heldTimers) CFRunLoopRemoveTimer(CFRunLoopGetMain(), (CFRunLoopTimerRef)timer, kCFRunLoopDefaultMode);
    check(described * 8 <= sharedElapsed,
        [NSString stringWithFormat:@"the copies of the description take less than an eighth of %llu ns of %llu waits with 3000 timers, got %llu ns",
            (unsigned long long)sharedElapsed, sp_observe_count("stall_watch.waits") - sharedWaits, (unsigned long long)described]);
    // The state of the main thread at a moment names the function that the main thread runs, while its turn runs and its run loop
    // does not wait, so the watch of a host records what a late main thread was doing when it found the stall.
    __block NSString *moment = nil;
    __block _Atomic int momentRead = 0;
    dispatch_semaphore_t inMomentWork = dispatch_semaphore_create(0);
    capturedEvents(^{
        atomic_store(&waitArmed, 0);
        onWorker(^{
            sendToMain(^{
                dispatch_semaphore_signal(inMomentWork);
                stallWatchMomentWork(&momentRead);
                atomic_store(&waitArmed, 1);
            });
            awaitSignal(inMomentWork);
            // The signal comes right before the work, so a read can still find the main thread in the signal; the main thread
            // stays in the work until the flag is set, so a later read finds it there.
            char buffer[16384];
            for (;;) {
                int32_t length = sp_stall_main_stack(buffer, (int32_t)sizeof buffer);
                if (length < 0 || length >= (int32_t)sizeof buffer) break;
                [moment release];
                moment = [[NSString alloc] initWithUTF8String:buffer];
                if ([moment containsString:@"stallWatchMomentWork"]) break;
            }
            atomic_store(&momentRead, 1);
            awaitSignal(waitStarted);
            stopMain();
        });
        check(runUntilStopped(), @"the turn of the moment ends with the stop of the run");
    });
    NSDictionary *momentState = moment ? [NSJSONSerialization JSONObjectWithData:[moment dataUsingEncoding:NSUTF8StringEncoding] options:0 error:NULL] : nil;
    BOOL namesWork = NO;
    for (NSString *frame in momentState[@"frames"]) namesWork = namesWork || [frame containsString:@"stallWatchMomentWork"];
    check(namesWork && [momentState[@"waits"] isEqual:@NO],
        [NSString stringWithFormat:@"the state of the main thread at a moment names the running function and a run loop that does not wait, got %@", moment]);
    [moment release];
    check(sp_event_set_policy(errorsOnly), @"the policy stores errors only again");
    BOOL holdsWork = NO;
    for (NSDictionary *event in turnEvents) {
        if (![event[@"name"] isEqualToString:@"native.main.turn"]) continue;
        unsigned long long entry = [event[@"fields"][@"entry_ns"] longLongValue], back = [event[@"fields"][@"return_ns"] longLongValue];
        if ([event[@"class"] intValue] == SP_CLASS_FRAME && entry <= workStart && back >= workEnd && [event[@"fields"][@"capture"] isEqual:@NO]) {
            holdsWork = YES;
        }
    }
    check(holdsWork, [NSString stringWithFormat:@"a turn that ran 2 ms of work is stored from its wake to its wait around that work with capture false, got %@",
        [turnEvents valueForKey:@"name"]]);
    // A heartbeat that the watch sends while the run loop runs a turn is answered by that turn and wakes the run loop no more: the
    // run loop wakes once for the source of the worker and once for the stop, which is sent after the answer. The worker sends each
    // of them while the run loop waits, so each takes one wake. The turn runs a source, after whose callout the run loop runs the
    // blocks sent meanwhile in the same turn; a block sent from a block of a turn waits for the next wake when the run loop ran it
    // in its last pass over its blocks before its wait.
    unsigned long long heartbeatWakesBefore = sp_observe_count("stall_watch.wakes");
    dispatch_semaphore_t inTurn = dispatch_semaphore_create(0);
    dispatch_semaphore_t sent = dispatch_semaphore_create(0);
    void (^inSource)(void) = [^{
        dispatch_semaphore_signal(inTurn);
        awaitSignal(sent);
    } copy];
    CFRunLoopSourceContext sourceContext = {.info = inSource, .perform = runSourceBlock};
    CFRunLoopSourceRef heartbeatSource = CFRunLoopSourceCreate(NULL, 0, &sourceContext);
    CFRunLoopAddSource(CFRunLoopGetMain(), heartbeatSource, kCFRunLoopDefaultMode);
    atomic_store(&waitArmed, 1);
    onWorker(^{
        awaitSignal(waitStarted);
        CFRunLoopSourceSignal(heartbeatSource);
        CFRunLoopWakeUp(CFRunLoopGetMain());
        awaitSignal(inTurn);
        uint64_t sentBefore = 0, inWait = 0, answeredBefore = 0;
        sp_stall_counts(&sentBefore, &inWait, &answeredBefore);
        uint64_t a = 0, b = 0;
        atomic_store(&waitArmed, 1);
        sp_stall_heartbeat(&a, &b);
        dispatch_semaphore_signal(sent);
        awaitSignal(waitStarted);
        uint64_t sentNow = 0, inWaitNow = 0, answeredNow = 0;
        sp_stall_counts(&sentNow, &inWaitNow, &answeredNow);
        atomic_store(&heartbeatAnsweredInTurn, answeredNow > answeredBefore);
        sendToMain(^{ stopMain(); });
    });
    check(runUntilStopped(), @"the turn of the heartbeat ends with the stop of the run");
    CFRunLoopRemoveSource(CFRunLoopGetMain(), heartbeatSource, kCFRunLoopDefaultMode);
    CFRelease(heartbeatSource);
    [inSource release];
    check(atomic_load(&heartbeatAnsweredInTurn), @"the turn that a heartbeat was sent into answers it before its wait");
    unsigned long long heartbeatWakes = sp_observe_count("stall_watch.wakes") - heartbeatWakesBefore;
    check(heartbeatWakes == 2, [NSString stringWithFormat:@"a heartbeat sent into a turn adds no wake of the run loop, got %llu wakes", heartbeatWakes]);
    check(sp_observe_count("stall_watch.wakes") > 0 && sp_observe_count("stall_watch.waits") > 0,
        @"the wakes and the waits of the main run loop stay counted");

    CFRunLoopRemoveTimer(CFRunLoopGetMain(), far, kCFRunLoopCommonModes);
    CFRelease(far);
    return failures == 0 ? 0 : 1;
}}
