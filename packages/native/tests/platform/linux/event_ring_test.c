// The event ring of the native library (docs/spec/logging.md#writers): many producer threads copy variable-length events into a
// bounded lock-free ring, and one consumer drains them. The ring of the process stores records under the policy, counts what a closed
// gate refuses and wakes a writer that sleeps through a pipe, at once for a record and after the wait of a count of the gate.
#define _GNU_SOURCE
#include <errno.h>
#include <glib-unix.h>
#include <pthread.h>
#include <sched.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include "event_ring.h"
#include "support/event_wait.h"
#include "support/records.h"

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// The clock of the report of the gate (docs/spec/logging.md#policy): the check sets it, so a second of the rule passes when the check
// moves it, without a sleep. It starts above zero, because zero is the time of no earlier report.
static const uint64_t oneSecond = 1000000000ull;
static uint64_t reportNow = 1000000000ull;
static uint64_t reportClock(void) { return reportNow; }

// The events of one ring that its drain returns, joined by '|'.
static GString *drained(sp_event_ring *ring) {
    GString *events = g_string_new(NULL);
    uint8_t buffer[4096];
    size_t used;
    while ((used = sp_event_ring_drain(ring, buffer, sizeof buffer)) > 0) {
        for (size_t offset = 0; offset < used;) {
            uint32_t length;
            memcpy(&length, buffer + offset, sizeof length);
            g_string_append_len(events, (const char *)buffer + offset + 4, length);
            g_string_append_c(events, '|');
            offset += 4 + length;
        }
    }
    return events;
}

static bool drainedEquals(sp_event_ring *ring, const char *expected) {
    GString *events = drained(ring);
    bool equal = strcmp(events->str, expected) == 0;
    g_string_free(events, TRUE);
    return equal;
}

typedef struct {
    sp_event_ring *ring;
    int producer;
    int count;
} producer;

static void *produce(void *argument) {
    producer *parameters = argument;
    char text[64];
    for (int index = 0; index < parameters->count; index++) {
        int length = snprintf(text, sizeof text, "p%d:%d", parameters->producer, index);
        // A full ring counts the loss; the producer tries again so that the check keeps every event.
        while (!sp_event_ring_push(parameters->ring, SP_EVENT_CHANNEL_OTHER, text, (size_t)length)) sched_yield();
    }
    return NULL;
}

static void checkRing(void) {
    sp_event_ring *ring = sp_event_ring_create(1024);
    sp_event_ring_push(ring, SP_EVENT_CHANNEL_OTHER, "first", 5);
    sp_event_ring_push(ring, SP_EVENT_CHANNEL_OTHER, "second event", 12);
    sp_event_ring_push(ring, SP_EVENT_CHANNEL_OTHER, "", 0);
    check(drainedEquals(ring, "first|second event||"), "events come back whole and in order");
    check(drainedEquals(ring, ""), "an empty ring drains nothing");

    sp_event_ring *small = sp_event_ring_create(256);
    int accepted = 0;
    for (int index = 0; index < 100; index++) {
        char text[40];
        int length = snprintf(text, sizeof text, "event %d", index);
        if (sp_event_ring_push(small, SP_EVENT_CHANNEL_OTHER, text, (size_t)length)) accepted++;
    }
    sp_event_ring_loss loss = sp_event_ring_take_loss(small, SP_EVENT_CHANNEL_OTHER);
    check(accepted > 0 && accepted < 100 && loss.events == (uint64_t)(100 - accepted) && loss.bytes > 0,
        "a full ring counts the lost events and bytes");
    check(sp_event_ring_take_loss(small, SP_EVENT_CHANNEL_OTHER).events == 0, "taking the loss resets the counter");
    check(!sp_event_ring_push(small, 2, "x", 1) && sp_event_ring_take_loss(small, SP_EVENT_CHANNEL_OTHER).events == 1,
        "a channel outside the enumeration is refused and counted in the channel other");

    enum { producers = 8, perProducer = 20000 };
    sp_event_ring *shared = sp_event_ring_create(1 << 16);
    pthread_t threads[producers];
    producer parameters[producers];
    for (int index = 0; index < producers; index++) {
        parameters[index] = (producer){shared, index, perProducer};
        pthread_create(&threads[index], NULL, produce, &parameters[index]);
    }
    int next[producers] = {0};
    int total = 0;
    bool orderKept = true;
    uint8_t buffer[4096];
    while (total < producers * perProducer) {
        size_t used = sp_event_ring_drain(shared, buffer, sizeof buffer);
        for (size_t offset = 0; offset < used;) {
            uint32_t length;
            memcpy(&length, buffer + offset, sizeof length);
            char text[64] = {0};
            memcpy(text, buffer + offset + 4, length < sizeof text - 1 ? length : sizeof text - 1);
            int from = 0, index = 0;
            sscanf(text, "p%d:%d", &from, &index);
            if (index != next[from]) orderKept = false;
            next[from] = index + 1;
            total++;
            offset += 4 + length;
        }
    }
    for (int index = 0; index < producers; index++) pthread_join(threads[index], NULL);
    check(total == producers * perProducer && orderKept, "8 producers deliver every event once and in order");
    sp_event_ring_destroy(ring);
    sp_event_ring_destroy(small);
    sp_event_ring_destroy(shared);
}

static void checkProcessRing(void) {
    bool defaultsEnabled = true;
    for (uint8_t eventClass = 0; eventClass < SP_CLASS_COUNT; eventClass++) {
        defaultsEnabled = defaultsEnabled && sp_event_enabled(eventClass, SP_EVENT_ERROR);
        for (uint8_t level = SP_EVENT_WARN; level <= SP_EVENT_TRACE; level++) {
            defaultsEnabled = defaultsEnabled && !sp_event_enabled(eventClass, level);
        }
    }
    check(defaultsEnabled, "the default policy stores each error of every class and no warn, info, debug or trace event");
    check(sp_event(SP_CLASS_IO, SP_EVENT_ERROR, "native.test.default", "{}") && !sp_event(SP_CLASS_IO, SP_EVENT_INFO, "native.test.default", "{}"),
        "sp_event stores an error and refuses an info event of the default policy");
    testRecordsClear();
    reportNow += oneSecond;
    check(testRecordsStoreEverything(), "the policy that stores every level of every class is accepted");

    struct timespec monoBefore, monoAfter;
    clock_gettime(CLOCK_MONOTONIC, &monoBefore);
    check(sp_event(SP_CLASS_INPUT, SP_EVENT_WARN, "native.test.first", "{\"index\":1}"), "sp_event accepts an event");
    clock_gettime(CLOCK_MONOTONIC, &monoAfter);
    const test_record *first = testRecordFind("native.test.first", NULL, NULL);
    uint64_t before = (uint64_t)monoBefore.tv_sec * oneSecond + (uint64_t)monoBefore.tv_nsec;
    uint64_t after = (uint64_t)monoAfter.tv_sec * oneSecond + (uint64_t)monoAfter.tv_nsec;
    check(first && first->level == SP_EVENT_WARN && first->eventClass == SP_CLASS_INPUT
            && json_object_get_int_member(first->object, "index") == 1 && first->cids[0] == '\0',
        "a drained record holds the level, the class, the name and the fields");
    check(first && first->mono >= before && first->mono <= after,
        "a drained record holds the monotonic clock of the call (CLOCK_MONOTONIC)");
    uint64_t now = sp_mono_ns();
    check(now >= after && now - after < 10 * oneSecond, "sp_mono_ns reads the clock of the records");

    char cid[64];
    check(!sp_cid_new(cid, sizeof cid), "an identifier cannot be assigned before the host gave the boot identifier");
    check(sp_event_set_boot("b3-7") && !sp_event_set_boot("") && !sp_event_set_boot("a,b") && !sp_event_set_boot("a\"b"),
        "a boot identifier is accepted once it is made of letters, digits, '-' and '_'");
    check(sp_cid_new(cid, sizeof cid) && strcmp(cid, "b3-7.1") == 0, "identifiers count from 1 under the boot identifier");

    testRecordsClear();
    (void)sp_event_take_loss(SP_EVENT_CHANNEL_OTHER);
    check(!sp_event(SP_CLASS_CALL, SP_EVENT_INFO, NULL, "{}") && !sp_event(SP_CLASS_CALL, 99, "native.test.level", "{}")
            && !sp_event(99, SP_EVENT_INFO, "native.test.class", "{}"),
        "an event with no name, an unknown level or an unknown class is refused");
    check(sp_event_take_loss(SP_EVENT_CHANNEL_OTHER).events == 3, "each refused event is counted in the channel of its level");

    const int8_t narrow[SP_CLASS_COUNT] = {SP_EVENT_TRACE, SP_EVENT_DEBUG, SP_EVENT_INFO, -1, SP_EVENT_ERROR};
    check(sp_event_set_policy(narrow) && !sp_event_enabled(SP_CLASS_CALL, SP_EVENT_DEBUG) && sp_event_enabled(SP_CLASS_CALL, SP_EVENT_INFO),
        "a policy with a level or -1 for each class decides each class and level");
    const int8_t outside[SP_CLASS_COUNT] = {SP_EVENT_TRACE, SP_EVENT_TRACE, 9, SP_EVENT_TRACE, SP_EVENT_TRACE};
    check(!sp_event_set_policy(outside) && !sp_event_set_policy(NULL), "a policy with a level outside the enumeration, or none, is refused");
    reportNow += oneSecond;
    for (int index = 0; index < 4; index++) (void)sp_event(SP_CLASS_CALL, SP_EVENT_DEBUG, "native.test.gated", "{}");
    testRecordsClear();
    reportNow += oneSecond;
    (void)sp_event_gate(SP_CLASS_CALL, SP_EVENT_DEBUG);
    const test_record *gated = testRecordFind("native.log.gated", "class", "call");
    check(gated && json_object_get_int_member(gated->object, "count") == 1 && !testRecordFind("native.test.gated", NULL, NULL),
        "the drain reports the count of a closed gate and stores none of its events");
}

typedef struct {
    int fd;
    bool readable;
} wakeWait;

static gboolean wakeReadable(int fd, GIOCondition condition, gpointer data) {
    (void)fd;
    (void)condition;
    ((wakeWait *)data)->readable = true;
    return G_SOURCE_REMOVE;
}

static bool readableNow(void *data) { return ((wakeWait *)data)->readable; }

// The schedule of the wake of a count while the checks above run: it keeps the wake, so no thread of a wait writes the pipe during
// the checks of the pipe, and the check runs the wake before it lets the library schedule its own wait.
static void (*scheduledWake)(void);
static void keepWake(uint64_t wait, void (*wake)(void)) {
    (void)wait;
    scheduledWake = wake;
}

static void checkWake(void) {
    int wake = sp_event_wake_fd();
    check(wake >= 0, "the wake pipe opens");
    uint8_t pulled[8192];
    uint8_t bytes[64];
    if (scheduledWake) scheduledWake();
    sp_event_test_set_gated_schedule(NULL);
    reportNow += oneSecond;
    while (sp_event_drain(pulled, sizeof pulled) > 0) {}
    while (read(wake, bytes, sizeof bytes) > 0) {}
    check(read(wake, bytes, sizeof bytes) == -1 && errno == EAGAIN, "an empty ring leaves the pipe empty");
    sp_event(SP_CLASS_LIFECYCLE, SP_EVENT_INFO, "native.test.wake", "{}");
    sp_event(SP_CLASS_LIFECYCLE, SP_EVENT_INFO, "native.test.wake", "{}");
    check(read(wake, bytes, sizeof bytes) == 1, "a burst of events writes the pipe once");
    while (sp_event_drain(pulled, sizeof pulled) > 0) {}
    check(read(wake, bytes, sizeof bytes) == -1 && errno == EAGAIN, "a drain that takes everything leaves the pipe quiet");

    // The drain stores the count of a closed gate as a record that it takes itself, so that record wakes no writer either.
    const int8_t lifecycleClosed[SP_CLASS_COUNT] = {-1, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE};
    sp_event_test_set_gated_schedule(keepWake);
    check(sp_event_set_policy(lifecycleClosed), "a policy that closes the class lifecycle is accepted");
    (void)sp_event_gate(SP_CLASS_LIFECYCLE, SP_EVENT_INFO);
    scheduledWake = NULL;
    reportNow += oneSecond;
    size_t reported = sp_event_drain(pulled, sizeof pulled);
    while (sp_event_drain(pulled, sizeof pulled) > 0) {}
    check(reported > 0 && read(wake, bytes, sizeof bytes) == -1 && errno == EAGAIN,
        "a drain that stores the count of a closed gate leaves the pipe quiet");
    sp_event_test_set_gated_schedule(NULL);

    // A count of the gate waits for a drain and wakes the writer once its wait has passed; the wait is a time of the rule.
    const int8_t lifecycleOff[SP_CLASS_COUNT] = {-1, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE};
    sp_event_set_gated_wait_ms(200);
    check(sp_event_set_policy(lifecycleOff), "a policy that turns the class lifecycle off is accepted");
    uint64_t counted = sp_mono_ns();
    (void)sp_event_gate(SP_CLASS_LIFECYCLE, SP_EVENT_INFO);
    check(read(wake, bytes, sizeof bytes) == -1 && errno == EAGAIN, "a count of the gate leaves the pipe quiet");
    wakeWait waiting = {wake, false};
    g_unix_fd_add(wake, G_IO_IN, wakeReadable, &waiting);
    eventWait("the wake of a count of the gate", readableNow, &waiting);
    uint64_t woke = sp_mono_ns();
    check(woke - counted >= 200000000ull && read(wake, bytes, sizeof bytes) == 1,
        "a count of the gate wakes the writer once its wait has passed");
}

int main(void) {
    sp_event_test_set_report_clock(reportClock);
    sp_event_test_set_gated_schedule(keepWake);
    checkRing();
    checkProcessRing();
    checkWake();
    return failures ? 1 : 0;
}
