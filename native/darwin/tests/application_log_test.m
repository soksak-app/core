// The records of the native library are events of the process ring (docs/spec/logging.md#writers): sp_log_error and
// sp_log_info store `native.record.error` and `native.record.info` with the fields `where` and `text`. The host writer pulls
// them from the ring.
#import <Foundation/Foundation.h>
#include <time.h>
#import "application_log.h"
#import "event_ring.h"
#import "support/records.h"

/// The records that the process ring holds, decoded; a record that is not a JSON object stops the test.
static void pulled(NSMutableArray<NSString *> *names, NSMutableArray<NSDictionary *> *fieldsOf) {
    uint8_t buffer[1 << 16];
    size_t used = sp_event_drain(buffer, sizeof buffer);
    for (size_t offset = 0; offset < used;) {
        uint32_t length;
        memcpy(&length, buffer + offset, sizeof length);
        NSDictionary *record = decodedRecord(buffer + offset + 4, length);
        [names addObject:record[@"name"]];
        [fieldsOf addObject:record[@"fields"]];
        offset += 4 + length;
    }
}

// The callers of a call whose stack is depth frames deeper, read once at the bottom, and the time the read took.
NSString *callersAtDepth(unsigned depth, uint64_t *took) __attribute__((noinline));
NSString *callersAtDepth(unsigned depth, uint64_t *took) {
    if (depth > 0) {
        NSString *callers = callersAtDepth(depth - 1, took);
        __asm__ volatile("" ::: "memory");
        return callers;
    }
    uint64_t start = clock_gettime_nsec_np(CLOCK_UPTIME_RAW);
    NSString *callers = sp_log_callers(0, 2);
    *took = clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - start;
    return callers;
}

// The shortest of five reads at depth, so a read that the system interrupted does not decide.
static uint64_t shortestRead(unsigned depth, NSString **callers) {
    uint64_t shortest = UINT64_MAX;
    for (int i = 0; i < 5; i++) {
        uint64_t took = 0;
        *callers = callersAtDepth(depth, &took);
        if (took < shortest) shortest = took;
    }
    return shortest;
}

static BOOL check(const char *name, BOOL passed, NSString *detail) {
    fprintf(passed ? stdout : stderr, "%s: %s (%s)\n", passed ? "PASS" : "FAIL", name, detail.UTF8String ?: "nothing");
    return passed;
}

int main(void) { @autoreleasepool {
    // The observations below are info events, which the default policy refuses (docs/spec/logging.md#policy): this test sets the
    // policy that stores every level, and the default policy is tested in event_ring_test.
    const int8_t everything[SP_CLASS_COUNT] = {SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE};
    BOOL ok = check("the policy stores every level of every class", sp_event_set_policy(everything), @"a policy with a level for each class is accepted");
    (void)sp_event_drain((uint8_t[64]){0}, 64);
    NSMutableArray<NSString *> *names = [NSMutableArray array];
    NSMutableArray<NSDictionary *> *fields = [NSMutableArray array];

    struct timespec wall;
    clock_gettime(CLOCK_REALTIME, &wall);
    sp_log_error("surface settle", "the DOM evaluation failed");
    sp_log_info("input method", "insertText text=\"한\"");
    sp_log_info("input method", "first\nsecond\ttab \\ backslash \x01 control");
    pulled(names, fields);
    ok = check("an error is the event native.record.error with where and text",
        names.count == 3 && [names[0] isEqualToString:@"native.record.error"] &&
        [fields[0][@"where"] isEqualToString:@"surface settle"] && [fields[0][@"text"] isEqualToString:@"the DOM evaluation failed"],
        names.description);
    ok = check("an observation is the event native.record.info and keeps quotes and Korean text",
        [names[1] isEqualToString:@"native.record.info"] && [fields[1][@"text"] isEqualToString:@"insertText text=\"한\""],
        fields.description) && ok;
    ok = check("a line feed, a tab, a backslash and a control character are kept in the text",
        [fields[2][@"text"] isEqualToString:@"first\nsecond\ttab \\ backslash \x01 control"], fields.description) && ok;

    // The time of the event is the time of the call.
    sp_log_info("time", "now");
    uint8_t buffer[256];
    size_t used = sp_event_drain(buffer, sizeof buffer);
    uint64_t ts;
    memcpy(&ts, buffer + 4, sizeof ts);
    struct timespec after;
    clock_gettime(CLOCK_REALTIME, &after);
    uint64_t low = (uint64_t)wall.tv_sec * 1000000u, high = (uint64_t)after.tv_sec * 1000000u + 999999u;
    ok = check("the event carries the wall clock of the call", used > 0 && ts >= low && ts <= high + 1000000u,
        [NSString stringWithFormat:@"%llu", ts]) && ok;

    // The callers are read from the frames that the record keeps: a read under a deep stack resolves only those frames, so it
    // costs about what a read under a shallow stack costs, and a record that names its callers on the main thread does not hold
    // that thread for the depth of its stack (F1954, F1955).
    NSString *shallowCallers = nil, *deepCallers = nil;
    uint64_t shallow = shortestRead(4, &shallowCallers);
    uint64_t deep = shortestRead(3000, &deepCallers);
    ok = check("the callers under a deep stack cost what they cost under a shallow one", deep <= shallow * 4 + 100000,
        [NSString stringWithFormat:@"shortest read under 4 frames %llu ns, under 3000 frames %llu ns", (unsigned long long)shallow,
            (unsigned long long)deep]) && ok;
    NSString *expected = @"application_log_test callersAtDepth < application_log_test callersAtDepth";
    ok = check("the callers are image and symbol of the frames above the caller, joined by <",
        [shallowCallers isEqualToString:expected] && [deepCallers isEqualToString:expected],
        [NSString stringWithFormat:@"under 4 frames '%@', under 3000 frames '%@'", shallowCallers, deepCallers]) && ok;

    // A text that cannot fit the ring is refused and counted, and the call returns.
    (void)sp_event_take_loss(SP_EVENT_CHANNEL_OTHER);
    size_t huge = 3u << 20;
    char *big = malloc(huge + 1);
    memset(big, 'x', huge);
    big[huge] = 0;
    sp_log_info("huge", big);
    free(big);
    sp_event_ring_loss loss = sp_event_take_loss(SP_EVENT_CHANNEL_OTHER);
    ok = check("a record larger than half of the ring is refused and counted", loss.events == 1,
        [NSString stringWithFormat:@"%llu events", loss.events]) && ok;
    return ok ? 0 : 1;
}}
