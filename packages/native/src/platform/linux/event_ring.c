#define _GNU_SOURCE
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <errno.h>
#include <fcntl.h>
#include <unistd.h>
#include "event_ring.h"

enum { nanosecondsPerMillisecond = 1000000 };
static const uint64_t nanosecondsPerSecond = 1000000000ull;

// A record is an 8-byte header and the bytes of the event, padded to a multiple of 8. The header holds the length of the
// whole record (0 while the producer has only reserved it) and the kind of the record. A record never wraps: when the
// event does not fit before the end of the buffer, the producer reserves a padding record up to the end and the event
// at the start. The consumer zeroes what it consumed, so a length of 0 means that nothing is published there yet.

enum { kindEvent = 1, kindPadding = 2 };
enum { headerBytes = 8, alignment = 8 };

typedef struct {
    _Atomic uint32_t length;
    uint32_t kind;
} Header;

struct sp_event_ring {
    uint8_t *buffer;
    size_t capacity;
    size_t mask;
    // Positions only grow; the offset in the buffer is the position masked. head belongs to the consumer, tail to the
    // producers.
    _Atomic uint64_t head;
    _Atomic uint64_t tail;
    _Atomic uint64_t lostEvents[SP_EVENT_CHANNELS];
    _Atomic uint64_t lostBytes[SP_EVENT_CHANNELS];
};

static size_t align(size_t value) { return (value + alignment - 1) & ~(size_t)(alignment - 1); }

sp_event_ring *sp_event_ring_create(size_t capacity) {
    size_t rounded = 64;
    while (rounded < capacity) rounded <<= 1;
    sp_event_ring *ring = calloc(1, sizeof *ring);
    if (!ring) return NULL;
    ring->buffer = calloc(1, rounded);
    if (!ring->buffer) {
        free(ring);
        return NULL;
    }
    ring->capacity = rounded;
    ring->mask = rounded - 1;
    return ring;
}

void sp_event_ring_destroy(sp_event_ring *ring) {
    if (!ring) return;
    free(ring->buffer);
    free(ring);
}

static void countLoss(sp_event_ring *ring, uint8_t channel, size_t length) {
    atomic_fetch_add_explicit(&ring->lostEvents[channel], 1, memory_order_relaxed);
    atomic_fetch_add_explicit(&ring->lostBytes[channel], length, memory_order_relaxed);
}

bool sp_event_ring_push(sp_event_ring *ring, uint8_t channel, const void *bytes, size_t length) {
    if (channel >= SP_EVENT_CHANNELS) {
        countLoss(ring, SP_EVENT_CHANNEL_OTHER, length);
        return false;
    }
    size_t record = align(headerBytes + length);
    // A record is limited by the 32-bit length field and by half of the buffer, so that padding and event fit together.
    if (record > ring->capacity / 2 || record > UINT32_MAX) {
        countLoss(ring, channel, length);
        return false;
    }
    uint64_t tail = atomic_load_explicit(&ring->tail, memory_order_relaxed);
    for (;;) {
        uint64_t head = atomic_load_explicit(&ring->head, memory_order_acquire);
        size_t index = (size_t)(tail & ring->mask);
        size_t toEnd = ring->capacity - index;
        size_t padding = record > toEnd ? toEnd : 0;
        size_t needed = record + padding;
        if (ring->capacity - (size_t)(tail - head) < needed) {
            countLoss(ring, channel, length);
            return false;
        }
        if (!atomic_compare_exchange_weak_explicit(&ring->tail, &tail, tail + needed, memory_order_relaxed, memory_order_relaxed)) {
            continue;
        }
        if (padding > 0) {
            Header *pad = (Header *)(ring->buffer + index);
            pad->kind = kindPadding;
            atomic_store_explicit(&pad->length, (uint32_t)padding, memory_order_release);
            index = 0;
        }
        Header *header = (Header *)(ring->buffer + index);
        header->kind = kindEvent;
        if (length > 0) memcpy(ring->buffer + index + headerBytes, bytes, length);
        // The length is published last, so a consumer that reads a length reads a complete record.
        atomic_store_explicit(&header->length, (uint32_t)(headerBytes + length), memory_order_release);
        return true;
    }
}

size_t sp_event_ring_drain(sp_event_ring *ring, uint8_t *buffer, size_t capacity) {
    size_t written = 0;
    uint64_t head = atomic_load_explicit(&ring->head, memory_order_relaxed);
    for (;;) {
        size_t index = (size_t)(head & ring->mask);
        Header *header = (Header *)(ring->buffer + index);
        uint32_t length = atomic_load_explicit(&header->length, memory_order_acquire);
        if (length == 0) break;
        size_t record = align(length);
        if (header->kind == kindEvent) {
            size_t payload = length - headerBytes;
            if (written + 4 + payload > capacity) break;
            uint32_t size = (uint32_t)payload;
            memcpy(buffer + written, &size, sizeof size);
            if (payload > 0) memcpy(buffer + written + 4, ring->buffer + index + headerBytes, payload);
            written += 4 + payload;
        }
        // Zero what was consumed so that a length of 0 again means "not published", then give the room back.
        memset(ring->buffer + index, 0, record);
        head += record;
        atomic_store_explicit(&ring->head, head, memory_order_release);
    }
    return written;
}

sp_event_ring_loss sp_event_ring_take_loss(sp_event_ring *ring, uint8_t channel) {
    sp_event_ring_loss loss = {0, 0};
    if (channel >= SP_EVENT_CHANNELS) return loss;
    loss.events = atomic_exchange_explicit(&ring->lostEvents[channel], 0, memory_order_relaxed);
    loss.bytes = atomic_exchange_explicit(&ring->lostBytes[channel], 0, memory_order_relaxed);
    return loss;
}

// The capacity of the ring of the process: the events of a burst of PTY activity wait here until the writer of the host
// pulls them.
static const size_t processRingCapacity = 4u << 20;

static sp_event_ring *processRingStore;
static pthread_once_t processRingOnce = PTHREAD_ONCE_INIT;

static void createProcessRing(void) { processRingStore = sp_event_ring_create(processRingCapacity); }

static sp_event_ring *processRing(void) {
    pthread_once(&processRingOnce, createProcessRing);
    return processRingStore;
}

// The writer sleeps while nothing waits for it, and a thread here must not call into Go or Rust: one byte in a pipe wakes it.
// wakePending keeps the push of a burst to one write, until the writer drains. Each side stores first and reads the other's
// store after a fence, so a record that the drain missed always finds wakePending false.
static _Atomic int wakeWrite = -1;
static atomic_bool wakePending;

// Writes one byte to the wake pipe. A full pipe (EAGAIN) already wakes the writer, so its refused byte loses nothing. Any other
// failure means that the pipe of the library is closed or invalid, which the ring cannot report through itself, so the process
// stops with the reason.
static void writeWake(int descriptor) {
    const uint8_t byte = 0;
    ssize_t written;
    do written = write(descriptor, &byte, 1);
    while (written < 0 && errno == EINTR);
    if (written < 0 && errno != EAGAIN) {
        fprintf(stderr, "native event ring: the wake pipe refuses a byte: %s\n", strerror(errno));
        abort();
    }
}

static void wakeWriter(void) {
    atomic_thread_fence(memory_order_seq_cst);
    if (atomic_load_explicit(&wakePending, memory_order_relaxed)) return;
    // The exchange and the load are sequentially consistent with the store and the load of sp_event_wake_fd, so a record
    // stored while the pipe opens finds the descriptor or is found by the open.
    if (atomic_exchange_explicit(&wakePending, true, memory_order_seq_cst)) return;
    int descriptor = atomic_load_explicit(&wakeWrite, memory_order_seq_cst);
    if (descriptor < 0) return;
    writeWake(descriptor);
}

static int wakeRead = -1;
static pthread_once_t wakeOnce = PTHREAD_ONCE_INIT;

static void openWakePipe(void) {
    int ends[2];
    if (pipe2(ends, O_NONBLOCK | O_CLOEXEC) != 0) return;
    atomic_store_explicit(&wakeWrite, ends[1], memory_order_seq_cst);
    wakeRead = ends[0];
    // A record that a producer stored before the pipe existed set wakePending and found no descriptor, so the pipe opens
    // readable for it (docs/spec/logging.md#writers). A producer that reads the descriptor after the store may write too;
    // a second byte only wakes the writer once more.
    if (atomic_load_explicit(&wakePending, memory_order_seq_cst)) {
        writeWake(ends[1]);
    }
}

int sp_event_wake_fd(void) {
    pthread_once(&wakeOnce, openWakePipe);
    return wakeRead;
}

// CLOCK_MONOTONIC is the monotonic clock of the Go and Rust runtimes and of GLib on Linux, so a record compares with the times
// that they read. It is comparable across the processes of one boot, does not step, and does not advance while the machine is
// suspended.
uint64_t sp_mono_ns(void) {
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return (uint64_t)now.tv_sec * nanosecondsPerSecond + (uint64_t)now.tv_nsec;
}

// Whether the list of identifiers can be stored: no '"', no '\\' and no control character, so a host writes it as the strings
// of a JSON array without escaping, and at most what the 2-byte length of a record holds.
static bool validCids(const char *cids, size_t *length) {
    size_t count = strlen(cids);
    if (count > UINT16_MAX) return false;
    for (size_t index = 0; index < count; index++) {
        unsigned char c = (unsigned char)cids[index];
        if (c < 0x20 || c == 0x7f || c == '"' || c == '\\') return false;
    }
    *length = count;
    return true;
}

// The channel that stores the level: debug and trace go to the debug file, every other level (an invalid one included) to the main file.
static uint8_t channelOfLevel(uint8_t level) {
    return level == SP_EVENT_DEBUG || level == SP_EVENT_TRACE ? SP_EVENT_CHANNEL_DEBUG : SP_EVENT_CHANNEL_OTHER;
}

// The policy of the process (docs/spec/logging.md#policy): for each class the least severe level that is stored, kept as that level
// minus SP_EVENT_TRACE, and -(SP_EVENT_TRACE + 1) stores none. The initial value of each class is the default policy, the level
// SP_EVENT_ERROR, so only errors are stored before the first call of sp_event_set_policy.
static _Atomic int8_t policyOffset[SP_CLASS_COUNT] = {
    SP_EVENT_ERROR - SP_EVENT_TRACE, SP_EVENT_ERROR - SP_EVENT_TRACE, SP_EVENT_ERROR - SP_EVENT_TRACE,
    SP_EVENT_ERROR - SP_EVENT_TRACE, SP_EVENT_ERROR - SP_EVENT_TRACE,
};
// The events that a closed gate refused, for each class and level, since the drain last reported them.
static _Atomic uint64_t gatedCount[SP_CLASS_COUNT][SP_EVENT_TRACE + 1];
// How long a count waits for a drain before it wakes the writer: a count alone costs one write and one index update, and it may
// wait for the next event, up to this bound on what a crash can take with it (docs/spec/logging.md#policy).
static _Atomic uint64_t gatedWaitNs = 60ull * nanosecondsPerSecond;
static _Atomic bool gatedWakeSet;

static bool anyGated(void) {
    for (int eventClass = 0; eventClass < SP_CLASS_COUNT; eventClass++) {
        for (int level = 0; level <= SP_EVENT_TRACE; level++) {
            if (atomic_load_explicit(&gatedCount[eventClass][level], memory_order_relaxed) != 0) return true;
        }
    }
    return false;
}

typedef void (*gated_schedule)(uint64_t wait_ns, void (*wake)(void));
// The schedule of the wake of a count that a check sets, or none for the timer (sp_event_test_set_gated_schedule).
static _Atomic(gated_schedule) gatedSchedule;

// The end of the wait of a count.
static void gatedWake(void) {
    atomic_store_explicit(&gatedWakeSet, false, memory_order_relaxed);
    if (anyGated()) wakeWriter();
}

static bool pushEvent(uint8_t eventClass, uint8_t level, const char *name, const char *cids, const char *fields_json, bool gated,
    bool wake);

// The thread of one wait of a count: it sleeps for the wait and then ends the wait. A signal that interrupts the sleep continues it.
static void *sleepThenWake(void *argument) {
    uint64_t wait = (uint64_t)(uintptr_t)argument;
    struct timespec rest = {(time_t)(wait / nanosecondsPerSecond), (long)(wait % nanosecondsPerSecond)};
    while (clock_nanosleep(CLOCK_MONOTONIC, 0, &rest, &rest) == EINTR) {}
    gatedWake();
    return NULL;
}

// Sets one wake of the writer after the wait of a count, unless one is set. No drain clears it: a wake that finds no count left
// writes nothing to the pipe.
static void wakeWriterForCount(void) {
    if (atomic_load_explicit(&gatedWakeSet, memory_order_relaxed)) return;
    if (atomic_exchange_explicit(&gatedWakeSet, true, memory_order_relaxed)) return;
    uint64_t wait = atomic_load_explicit(&gatedWaitNs, memory_order_relaxed);
    gated_schedule schedule = atomic_load_explicit(&gatedSchedule, memory_order_acquire);
    if (schedule) {
        schedule(wait, gatedWake);
        return;
    }
    // The wait is a bound of time that no event ends, so a thread sleeps through it; one wait exists at a time (gatedWakeSet).
    pthread_t sleeper;
    pthread_attr_t attributes;
    int failed = pthread_attr_init(&attributes);
    if (!failed) failed = pthread_attr_setdetachstate(&attributes, PTHREAD_CREATE_DETACHED);
    if (!failed) failed = pthread_create(&sleeper, &attributes, sleepThenWake, (void *)(uintptr_t)wait);
    pthread_attr_destroy(&attributes);
    if (failed) {
        // No thread waits, so the count wakes the writer now instead of losing its report, and the failure is stored past the
        // gate, so a closed gate does not start another wait.
        char fields[128];
        snprintf(fields, sizeof fields,
            "{\"source\":\"event_ring.gated_wait\",\"kind\":\"thread\",\"reason\":\"pthread_create %d\"}", failed);
        pushEvent(SP_CLASS_LIFECYCLE, SP_EVENT_ERROR, "native.observe.failed", "", fields, false, true);
        atomic_store_explicit(&gatedWakeSet, false, memory_order_relaxed);
        wakeWriter();
    }
}

void sp_event_set_gated_wait_ms(uint32_t milliseconds) {
    atomic_store_explicit(&gatedWaitNs, (uint64_t)milliseconds * nanosecondsPerMillisecond, memory_order_relaxed);
}

void sp_event_test_set_gated_schedule(void (*schedule)(uint64_t wait_ns, void (*wake)(void))) {
    atomic_store_explicit(&gatedSchedule, schedule, memory_order_release);
}


// The functions that each set policy calls (sp_event_on_policy); a function is published after its slot is written.
static void (*policyReports[8])(void);
static _Atomic int policyReportCount;

bool sp_event_on_policy(void (*report)(void)) {
    if (!report) return false;
    int index = atomic_fetch_add_explicit(&policyReportCount, 1, memory_order_acq_rel);
    if (index >= 8) {
        atomic_fetch_sub_explicit(&policyReportCount, 1, memory_order_acq_rel);
        return false;
    }
    policyReports[index] = report;
    return true;
}

bool sp_event_set_policy(const int8_t *levels) {
    if (!levels) return false;
    for (int index = 0; index < SP_CLASS_COUNT; index++) {
        if (levels[index] < -1 || levels[index] > SP_EVENT_TRACE) return false;
    }
    for (int index = 0; index < SP_CLASS_COUNT; index++) {
        atomic_store_explicit(&policyOffset[index], (int8_t)(levels[index] - SP_EVENT_TRACE), memory_order_relaxed);
    }
    int reports = atomic_load_explicit(&policyReportCount, memory_order_acquire);
    for (int index = 0; index < reports && index < 8; index++) {
        if (policyReports[index]) policyReports[index]();
    }
    return true;
}

bool sp_event_enabled(uint8_t eventClass, uint8_t level) {
    // A class or a level outside the enumeration is refused with a count by sp_event_cids, not by the policy.
    if (eventClass >= SP_CLASS_COUNT || level > SP_EVENT_TRACE) return true;
    return (int)level - SP_EVENT_TRACE <= atomic_load_explicit(&policyOffset[eventClass], memory_order_relaxed);
}

bool sp_event_gate(uint8_t eventClass, uint8_t level) {
    if (sp_event_enabled(eventClass, level)) return true;
    atomic_fetch_add_explicit(&gatedCount[eventClass][level], 1, memory_order_relaxed);
    wakeWriterForCount();
    return false;
}

// Stores an event. gated is false for the events that the library reports about itself, which pass every gate. wake is false for
// the report of the drain (reportGated): the drain takes that record itself, so a wake would only make the writer pull an empty ring.
static bool pushEvent(uint8_t eventClass, uint8_t level, const char *name, const char *cids, const char *fields_json, bool gated,
    bool wake) {
    sp_event_ring *ring = processRing();
    if (!ring) return false;
    uint8_t channel = channelOfLevel(level);
    size_t nameLength = name ? strlen(name) : 0;
    size_t cidsLength = 0;
    if (nameLength == 0 || nameLength > 255 || level > SP_EVENT_TRACE || eventClass >= SP_CLASS_COUNT || !fields_json || !cids ||
        !validCids(cids, &cidsLength)) {
        countLoss(ring, channel, nameLength);
        if (wake) wakeWriter();
        return false;
    }
    // A closed gate stores nothing and counts the event.
    if (gated && !sp_event_gate(eventClass, level)) return false;
    size_t fieldsLength = strlen(fields_json);
    size_t length = SP_EVENT_HEADER_BYTES + nameLength + cidsLength + fieldsLength;
    // The record is built in place of a heap allocation for the usual event and in one allocation for a large one.
    uint8_t stack[512];
    uint8_t *record = length <= sizeof stack ? stack : malloc(length);
    if (!record) {
        countLoss(ring, channel, length);
        if (wake) wakeWriter();
        return false;
    }
    struct timespec now;
    clock_gettime(CLOCK_REALTIME, &now);
    uint64_t micros = (uint64_t)now.tv_sec * 1000000u + (uint64_t)now.tv_nsec / 1000u;
    uint64_t mono = sp_mono_ns();
    uint16_t cidsField = (uint16_t)cidsLength;
    memcpy(record, &micros, sizeof micros);
    memcpy(record + 8, &mono, sizeof mono);
    record[16] = level;
    record[17] = eventClass;
    record[18] = (uint8_t)nameLength;
    memcpy(record + 19, &cidsField, sizeof cidsField);
    memcpy(record + SP_EVENT_HEADER_BYTES, name, nameLength);
    memcpy(record + SP_EVENT_HEADER_BYTES + nameLength, cids, cidsLength);
    memcpy(record + SP_EVENT_HEADER_BYTES + nameLength + cidsLength, fields_json, fieldsLength);
    bool stored = sp_event_ring_push(ring, channel, record, length);
    if (record != stack) free(record);
    if (wake) wakeWriter();
    return stored;
}

bool sp_event_cids(uint8_t eventClass, uint8_t level, const char *name, const char *cids, const char *fields_json) {
    // events: forwarded
    return pushEvent(eventClass, level, name, cids, fields_json, true, true);
}

bool sp_event(uint8_t eventClass, uint8_t level, const char *name, const char *fields_json) {
    // events: forwarded
    return sp_event_cids(eventClass, level, name, "", fields_json);
}

// The boot identifier of the run: a string that is never changed or freed once published, so a reader on another thread
// holds a valid pointer. A replacement leaks the earlier one; the host sets it once.
static _Atomic(const char *) bootIdentifier;
static _Atomic uint64_t lastCid;

bool sp_event_set_boot(const char *boot) {
    size_t length = boot ? strlen(boot) : 0;
    if (length == 0 || length > 64) return false;
    for (size_t index = 0; index < length; index++) {
        char c = boot[index];
        if (!((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '-' || c == '_')) return false;
    }
    const char *copy = strdup(boot);
    if (!copy) return false;
    atomic_store_explicit(&bootIdentifier, copy, memory_order_release);
    return true;
}

bool sp_cid_new(char *buffer, size_t capacity) {
    const char *boot = atomic_load_explicit(&bootIdentifier, memory_order_acquire);
    if (!boot || !buffer) return false;
    uint64_t next = atomic_fetch_add_explicit(&lastCid, 1, memory_order_relaxed) + 1;
    int written = snprintf(buffer, capacity, "%s.%llu", boot, (unsigned long long)next);
    if (written < 0 || (size_t)written >= capacity) {
        if (capacity > 0) buffer[0] = 0;
        return false;
    }
    return true;
}

// The interval between two reports of the counts of the gate (docs/spec/logging.md#policy).
static const uint64_t GATED_REPORT_NS = 1000000000ull;
// The time of the earlier report; zero before the first report, which the first drain makes.
static _Atomic uint64_t gatedReportedAt;
typedef uint64_t (*report_clock)(void);
// The clock of the report that a check sets, or none for the monotonic clock (sp_event_test_set_report_clock).
static _Atomic(report_clock) reportClock;

void sp_event_test_set_report_clock(uint64_t (*now)(void)) {
    atomic_store_explicit(&reportClock, now, memory_order_release);
}

// Stores the count of each closed gate as the event `native.log.gated`, so the number of the events that were not built is
// exact. It reports at the first drain and then when a second has passed since the earlier report: the drain runs at each
// batch interval of the writer, and a report each time stored more events than a narrow policy removed.
static void reportGated(void) {
    report_clock readNow = atomic_load_explicit(&reportClock, memory_order_acquire);
    uint64_t now = readNow ? readNow() : sp_mono_ns();
    uint64_t earlier = atomic_load_explicit(&gatedReportedAt, memory_order_relaxed);
    if (earlier != 0 && now - earlier < GATED_REPORT_NS) return;
    // Only a drain that reports a count is a report; the writer is the one caller of the drain.
    bool reported = false;
    static const char *const classNames[SP_CLASS_COUNT] = {"lifecycle", "input", "call", "io", "frame"};
    static const char *const levelNames[SP_EVENT_TRACE + 1] = {"error", "warn", "info", "debug", "trace"};
    for (int eventClass = 0; eventClass < SP_CLASS_COUNT; eventClass++) {
        for (int level = 0; level <= SP_EVENT_TRACE; level++) {
            uint64_t count = atomic_exchange_explicit(&gatedCount[eventClass][level], 0, memory_order_relaxed);
            if (count == 0) continue;
            char fields[96];
            snprintf(fields, sizeof fields, "{\"class\":\"%s\",\"level\":\"%s\",\"count\":%llu}", classNames[eventClass], levelNames[level], (unsigned long long)count);
            pushEvent(SP_CLASS_LIFECYCLE, SP_EVENT_INFO, "native.log.gated", "", fields, false, false);
            reported = true;
        }
    }
    if (reported) atomic_store_explicit(&gatedReportedAt, now, memory_order_relaxed);
}

size_t sp_event_drain(uint8_t *buffer, size_t capacity) {
    sp_event_ring *ring = processRing();
    if (!ring) return 0;
    reportGated();
    size_t drained = sp_event_ring_drain(ring, buffer, capacity);
    atomic_store_explicit(&wakePending, false, memory_order_relaxed);
    atomic_thread_fence(memory_order_seq_cst);
    // What this drain left waits for the next one: a buffer that filled. A count of the gate has its own wake.
    if (atomic_load_explicit(&ring->head, memory_order_relaxed) != atomic_load_explicit(&ring->tail, memory_order_relaxed))
        wakeWriter();
    return drained;
}

sp_event_ring_loss sp_event_take_loss(uint8_t channel) {
    sp_event_ring *ring = processRing();
    sp_event_ring_loss none = {0, 0};
    return ring ? sp_event_ring_take_loss(ring, channel) : none;
}
