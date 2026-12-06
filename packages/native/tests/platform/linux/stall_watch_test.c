// The stall watch of Linux (stall_watch.h): the first heartbeat installs the watch of the poll function of the default GLib main
// context, a heartbeat while the context waits reports the start of the wait as both times, sp_stall_await_awake
// returns after the context wakes, a heartbeat while the main thread runs reports the time since its last poll, each turn that ends
// in a wait is stored as native.main.turn, and sp_stall_schedule reads the priority and the CPU time of the process. The counts
// state the polls of the context and no wake of the watch, and the fault injection makes the next wait of the watch wake the waiting
// context and return without blocking, which the counts state as a send into a wait. The poll hook of the checks hears each wait of
// the context with the timeout of its poll and then its wake, and the send of the fault injection lies between the two.
#define _GNU_SOURCE
#include <errno.h>
#include <semaphore.h>
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>
#include <sys/resource.h>
#include <time.h>
#include "observe.h"
#include "stall_watch.h"
#include "support/event_wait.h"
#include "support/records.h"

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// The poll function of the check, which the watch wraps: it tells the thread of the check that the context waits, after the watch
// marked the wait and before the context blocks. While holdWait is set, it holds that wait until the thread of the check posts
// waitReleased, so the heartbeats read a context that waits even when a source is already ready: the first heartbeat wakes the
// context once (stall_watch.c), so the first poll of the check returns at once and the context runs again before a thread of the
// check that the load of the machine delays reads it.
static sem_t contextWaits;
static atomic_bool holdWait;
static sem_t waitReleased;

static gint pollOfCheck(GPollFD *descriptors, guint count, gint timeout) {
    if (timeout != 0) {
        sem_post(&contextWaits);
        if (atomic_exchange(&holdWait, false)) sem_wait(&waitReleased);
    }
    return g_poll(descriptors, count, timeout);
}

static uint64_t waitingNow;
static uint64_t waitingAnswered;
static uint64_t secondNow;
static uint64_t secondAnswered;
static atomic_bool blocked;
static atomic_bool awake;

// Releases and wakes the held context once the thread of the check blocks in sp_stall_await_awake, so the return proves the wait
// for the wake.
static void wakeWhenBlocked(void) {
    atomic_store(&blocked, true);
    g_main_context_wakeup(NULL);
    sem_post(&waitReleased);
}

static gpointer watchWhileWaiting(gpointer unused) {
    (void)unused;
    sem_wait(&contextWaits);
    sp_stall_heartbeat(&waitingNow, &waitingAnswered);
    sp_stall_heartbeat(&secondNow, &secondAnswered);
    sp_stall_set_blocked_hook_for_test(wakeWhenBlocked);
    sp_stall_await_awake();
    sp_stall_set_blocked_hook_for_test(NULL);
    atomic_store(&awake, true);
    eventWake();
    return NULL;
}

static bool flagSet(void *flag) { return atomic_load((atomic_bool *)flag); }

static atomic_bool woken;

static gboolean setWoken(gpointer unused) {
    (void)unused;
    atomic_store(&woken, true);
    return G_SOURCE_REMOVE;
}

// Wakes the context with an idle source once it waits.
static gpointer wakeWhenWaiting(gpointer unused) {
    (void)unused;
    sem_wait(&contextWaits);
    g_idle_add(setWoken, NULL);
    return NULL;
}

static atomic_bool faultBlocked;
static atomic_bool faultReturned;

static void markFaultBlocked(void) { atomic_store(&faultBlocked, true); }

// Sets the fault injection once the context waits and waits for its wake: the watch wakes the context and returns.
static gpointer sendIntoTheWait(gpointer unused) {
    (void)unused;
    sem_wait(&contextWaits);
    sp_stall_set_blocked_hook_for_test(markFaultBlocked);
    sp_stall_set_send_in_next_wait_for_test(true);
    sp_stall_await_awake();
    sp_stall_set_blocked_hook_for_test(NULL);
    atomic_store(&faultReturned, true);
    eventWake();
    return NULL;
}

// The calls of the poll hook of the checks (sp_stall_set_poll_hook_for_test) in their order: whether each heard a wake, the timeout
// of its poll, and the sends of the watch into a wait at the call. The hook runs on the main thread alone.
#define HEARD_CAPACITY 16
static struct {
    bool wake;
    int timeout;
    uint64_t sentInWait;
} heard[HEARD_CAPACITY];
static int heardCount;

static void hearPoll(bool wake, int timeout) {
    uint64_t sent = 0, sentInWait = 0, polls = 0;
    sp_stall_counts(&sent, &sentInWait, &polls);
    if (heardCount < HEARD_CAPACITY) heard[heardCount] = (typeof(heard[0])){wake, timeout, sentInWait};
    heardCount++;
}

static gboolean keepSource(gpointer unused) {
    (void)unused;
    return G_SOURCE_CONTINUE;
}

// Runs the context through one wait that a source ends: the context waits, the thread of the check attaches an idle source, and
// the context wakes and dispatches it.
static void waitAndWake(void) {
    while (sem_trywait(&contextWaits) == 0) {}
    atomic_store(&woken, false);
    GThread *thread = g_thread_new("stall-watch-wake", wakeWhenWaiting, NULL);
    eventWait("the wake of a waiting context", flagSet, &woken);
    g_thread_join(thread);
}

int main(void) {
    check(testRecordsStoreEverything(), "the policy that stores every level of every class is accepted");
    sem_init(&contextWaits, 0, 0);
    sem_init(&waitReleased, 0, 0);
    g_main_context_set_poll_func(NULL, pollOfCheck);

    uint64_t now = 0;
    uint64_t answered = 0;
    sp_stall_heartbeat(&now, &answered);
    check(now >= answered && now - answered < 1000000000ull, "the first heartbeat reports the time of its call");
    check(testRecordFind("native.observe.registered", "source", "stall_watch.waits") != NULL
            && testRecordFind("native.observe.registered", "source", "stall_watch.wakes") != NULL,
        "the first heartbeat registers the waits and the wakes of the main context through the entrance");

    uint64_t beforeWait = sp_mono_ns();
    atomic_store(&holdWait, true);
    GThread *thread = g_thread_new("stall-watch-check", watchWhileWaiting, NULL);
    eventWait("the heartbeat while the context waits", flagSet, &awake);
    g_thread_join(thread);
    check(waitingNow == waitingAnswered && waitingAnswered >= beforeWait,
        "a heartbeat while the context waits reports the start of the wait as both times");
    check(secondNow == waitingNow && secondAnswered == waitingAnswered, "a second heartbeat while the context waits reports the same wait");
    check(atomic_load(&blocked) && atomic_load(&awake), "sp_stall_await_awake blocks while the context waits and returns after it wakes");

    // The main thread runs for 100 ms without a poll of the context, as a stalled turn does.
    sp_stall_heartbeat(&now, &answered);
    struct timespec busy = {0, 100000000};
    clock_nanosleep(CLOCK_MONOTONIC, 0, &busy, NULL);
    sp_stall_heartbeat(&now, &answered);
    check(now - answered >= 100000000ull, "a heartbeat while the main thread runs reports the time since the last poll");
    sp_stall_await_awake();
    check(true, "sp_stall_await_awake returns at once while the context does not wait");

    // Two waits that a source ends hold one whole turn, from the wake of the first to the start of the second wait.
    testRecordsClear();
    waitAndWake();
    waitAndWake();
    const test_record *turn = testRecordFind("native.main.turn", NULL, NULL);
    check(turn && strtoull(testRecordString(turn, "entry_ns"), NULL, 10) <= strtoull(testRecordString(turn, "return_ns"), NULL, 10)
            && turn->eventClass == SP_CLASS_FRAME && turn->level == SP_EVENT_TRACE,
        "a turn that ends in a wait is stored as native.main.turn from its wake to its wait");
    check(sp_observe_count("stall_watch.waits") >= 1 && sp_observe_count("stall_watch.wakes") >= 1
            && sp_observe_count("stall_watch.turns") >= 1,
        "each wait, wake and turn of the context is counted");

    uint64_t sent = 0, sentInWait = 0, polls = 0;
    sp_stall_counts(&sent, &sentInWait, &polls);
    uint64_t pollsBefore = polls;
    waitAndWake();
    sp_stall_counts(&sent, &sentInWait, &polls);
    check(sent == 0 && sentInWait == 0 && polls > pollsBefore, "the counts state each poll of the context and no wake of the watch");
    while (sem_trywait(&contextWaits) == 0) {}
    thread = g_thread_new("stall-watch-fault", sendIntoTheWait, NULL);
    eventWait("the return of the watch that sends into the wait", flagSet, &faultReturned);
    g_thread_join(thread);
    sp_stall_counts(&sent, &sentInWait, &polls);
    check(sent == 1 && sentInWait == 1 && !atomic_load(&faultBlocked),
        "the fault injection wakes the waiting context once and returns without blocking, a send into the wait");

    // The hook hears a wait with the timeout of its poll and then its wake: a timer of 50 ms gives the poll a timeout, and the idle
    // source of the check ends the wait before the timer.
    while (sem_trywait(&contextWaits) == 0) {}
    guint timer = g_timeout_add(50, keepSource, NULL);
    heardCount = 0;
    sp_stall_set_poll_hook_for_test(hearPoll);
    waitAndWake();
    sp_stall_set_poll_hook_for_test(NULL);
    g_source_remove(timer);
    bool heardWait = heardCount >= 2 && !heard[0].wake && heard[0].timeout > 0 && heard[0].timeout <= 50 && heard[1].wake
        && heard[1].timeout == heard[0].timeout;
    check(heardWait, "the poll hook hears a wait with the timeout of its poll and then its wake");
    if (!heardWait && heardCount >= 2) {
        fprintf(stderr, "%d calls, the first wake %d timeout %d, the second wake %d timeout %d\n", heardCount, heard[0].wake,
            heard[0].timeout, heard[1].wake, heard[1].timeout);
    }
    // The send of the fault injection into a wait lies between the wait and the wake that the hook heard.
    while (sem_trywait(&contextWaits) == 0) {}
    heardCount = 0;
    atomic_store(&faultReturned, false);
    sp_stall_set_poll_hook_for_test(hearPoll);
    thread = g_thread_new("stall-watch-fault", sendIntoTheWait, NULL);
    eventWait("the return of the watch that sends into the wait", flagSet, &faultReturned);
    g_thread_join(thread);
    sp_stall_set_poll_hook_for_test(NULL);
    int wait = -1;
    for (int index = 0; index + 1 < heardCount && index + 1 < HEARD_CAPACITY; index++) {
        if (!heard[index].wake && heard[index + 1].wake && heard[index + 1].sentInWait == heard[index].sentInWait + 1) wait = index;
    }
    check(wait >= 0, "the send of the watch into a wait lies between the wait and the wake that the poll hook heard");
    sp_stall_counts(&sent, &sentInWait, &polls);
    heardCount = 0;
    sp_stall_set_poll_hook_for_test(hearPoll);
    sp_stall_set_poll_hook_for_test(NULL);
    waitAndWake();
    check(heardCount == 0, "a removed poll hook hears no wait");

    int32_t priority = 0;
    uint64_t cpu = 0;
    errno = 0;
    int nice = getpriority(PRIO_PROCESS, 0);
    check(sp_stall_schedule(&priority, &cpu) == 0 && priority == 20 + nice && cpu > 0,
        "the schedule is the priority of /proc/self/stat and the CPU time of the process");
    return failures ? 1 : 0;
}
