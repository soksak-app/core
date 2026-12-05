// Every registration made through the entrance is recorded, every delivery is counted exactly, and a refused registration is an
// event of the level error (docs/spec/logging.md#entrances). The check posts notifications and changes properties itself;
// it does not activate the application.
#import <Cocoa/Cocoa.h>
#import "observe_objc.h"
#import "support/records.h"
#import "event_ring.h"
#import "host_api_input.h"
#import "main_thread.h"
#import "support/event_wait.h"

static int failures = 0;
static void runDirectly(void (^work)(void)) { work(); }

static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

static NSArray<NSDictionary *> *named(NSArray<NSDictionary *> *events, NSString *name) {
    return [events filteredArrayUsingPredicate:[NSPredicate predicateWithBlock:^BOOL(NSDictionary *event, id bindings) {
        return [event[@"name"] isEqual:name];
    }]];
}

static NSNotificationName const probe = @"ObserveTestProbe";

// The clock of the summaries of the counted sources and of the report of the gate (docs/spec/logging.md#policy): the check sets
// it, so the second of each rule passes when the check moves it, without a sleep. It starts above zero, because zero is the time
// of no earlier report.
static const uint64_t oneSecond = 1000000000ull;
static uint64_t testNow = 1000000000ull;
static uint64_t testClock(void) { return testNow; }

// A target of the selector and key-value registrations.
@interface Probe : NSObject
@property(nonatomic, assign) int value;
@property(nonatomic, assign) id delegate;
@property(nonatomic, assign) int selectorCalls;
@property(nonatomic, assign) int keyPathCalls;
- (void)notified:(NSNotification *)note;
@end

@implementation Probe
- (void)notified:(NSNotification *)note {
    sp_observe_delivered("test.selector");
    self.selectorCalls++;
}
- (void)observeValueForKeyPath:(NSString *)keyPath ofObject:(id)object change:(NSDictionary *)change context:(void *)context {
    sp_observe_delivered("test.key_path");
    self.keyPathCalls++;
}
@end

int main(void) { @autoreleasepool {
    sp_observe_test_set_clock(testClock);
    sp_event_test_set_report_clock(testClock);
    // The records that this test reads include events below the level error, which the default policy refuses (docs/spec/logging.md#policy):
    // the policy that stores every level is set here, and the default policy is tested in event_ring_test.
    const int8_t allLevels[SP_CLASS_COUNT] = {SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE};
    check(sp_event_set_policy(allLevels), @"the policy stores every level of every class");
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
    NSNotificationCenter *center = NSNotificationCenter.defaultCenter;

    // A registration by block is recorded, and each delivery is an event with its exact count.
    __block int calls = 0;
    NSArray<NSDictionary *> *registered = capturedEvents(^{
        id token = sp_observe_notification("test.block", SP_OBSERVE_RECORD, probe, nil, nil, ^(NSNotification *note) { calls++; });
        check(token != nil, @"a block registration returns the token of the center");
    });
    NSArray *registrations = named(registered, @"native.observe.registered");
    NSDictionary *registration = registrations.count == 1 ? registrations[0][@"fields"] : @{};
    check(registrations.count == 1 && [registrations[0][@"level"] intValue] == 2, @"the registration is one event at the level info");
    check([registration[@"source"] isEqual:@"test.block"] && [registration[@"kind"] isEqual:@"notification"]
        && [registration[@"target"] isEqual:probe] && [registration[@"mode"] isEqual:@"record"] && [registration[@"registrations"] intValue] == 1,
        [NSString stringWithFormat:@"the registration names the source, the kind, the target, the mode and its number: %@", registration]);
    NSArray<NSDictionary *> *delivered = capturedEvents(^{
        [center postNotificationName:probe object:nil];
        [center postNotificationName:probe object:nil];
    });
    NSArray *deliveries = named(delivered, @"native.observe.delivered");
    check(calls == 2 && deliveries.count == 2 && [deliveries[0][@"fields"][@"count"] intValue] == 1
        && [deliveries[1][@"fields"][@"count"] intValue] == 2 && [deliveries[0][@"level"] intValue] == 3,
        [NSString stringWithFormat:@"each of two deliveries runs the handler and is one event at the level debug with its count: %@", deliveries]);

    // The same source registered again is counted as its second registration and shares the count.
    NSArray<NSDictionary *> *again = capturedEvents(^{
        sp_observe_notification("test.block", SP_OBSERVE_RECORD, @"ObserveTestOther", nil, nil, ^(NSNotification *note) {});
    });
    check(named(again, @"native.observe.registered").count == 1 && [named(again, @"native.observe.registered")[0][@"fields"][@"registrations"] intValue] == 2,
        @"a second registration of a source is number 2");

    // A delivery in the mode of counting keeps the exact count, and its summaries add up to it.
    __block int fast = 0;
    sp_observe_notification("test.counted", SP_OBSERVE_COUNT, @"ObserveTestFast", nil, nil, ^(NSNotification *note) { fast++; });
    __block uint64_t flushedAt = 0;
    NSArray<NSDictionary *> *counted = capturedEvents(^{
        for (int index = 0; index < 5000; index++) [center postNotificationName:@"ObserveTestFast" object:nil];
        sp_observe_flush();
        flushedAt = testNow;
    });
    NSArray *summaries = named(counted, @"native.observe.counted");
    long sum = 0;
    for (NSDictionary *summary in summaries) sum += [summary[@"fields"][@"count"] longValue];
    check(fast == 5000 && sp_observe_count("test.counted") == 5000, @"5000 deliveries run the handler 5000 times and are counted exactly");
    check(sum == 5000 && summaries.count == 1 && [summaries.lastObject[@"fields"][@"total"] longValue] == 5000,
        [NSString stringWithFormat:@"5000 deliveries within a second of the registration are one summary, at the flush, that holds the total (%lu summaries)", (unsigned long)summaries.count]);
    check(named(counted, @"native.observe.delivered").count == 0, @"a counted source stores no event for each delivery");
    check([summaries[0][@"level"] intValue] == 3, @"a summary is at the level debug");

    // A closed gate leaves the summary due: the deliveries wait in the count, so the gate counts no refused event and the writer has no
    // reason to wake for a turn of the main run loop (docs/spec/logging.md#entrances). The summary of a counted source and the report
    // of the gate are each due one second after the earlier one (observe.m, event_ring.m), a rule of time that the check sets through
    // their clock, so each second that the check passes below makes the next summary or report due; the drain at the end of the
    // capture is the event at which a gated report would be stored.
    const int8_t noFrames[SP_CLASS_COUNT] = {SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, -1};
    check(sp_event_set_policy(noFrames), @"the policy refuses the class frame");
    NSArray<NSDictionary *> *closed = capturedEvents(^{
        testNow += oneSecond;
        [center postNotificationName:@"ObserveTestFast" object:nil];
        sp_observe_flush();
        testNow += oneSecond;
    });
    NSPredicate *gatedFrames = [NSPredicate predicateWithBlock:^BOOL(NSDictionary *event, id bindings) {
        return [event[@"fields"][@"class"] isEqual:@"frame"];
    }];
    check(named(closed, @"native.observe.counted").count == 0, @"a closed gate stores no summary");
    check([named(closed, @"native.log.gated") filteredArrayUsingPredicate:gatedFrames].count == 0,
        @"a summary that a closed gate leaves due is no refused event");
    check(sp_event_set_policy(allLevels), @"the policy stores the class frame again");
    __block uint64_t postedAt = 0;
    NSArray<NSDictionary *> *opened = capturedEvents(^{
        testNow += oneSecond;
        postedAt = testNow;
        [center postNotificationName:@"ObserveTestFast" object:nil];
    });
    NSArray *resumed = named(opened, @"native.observe.counted");
    // The summary spans from the earlier summary, the flush before the closed gate, to the delivery after it opened.
    check(resumed.count == 1 && [resumed[0][@"fields"][@"count"] longValue] == 2 && [resumed[0][@"fields"][@"total"] longValue] == 5002 &&
            [resumed[0][@"fields"][@"micros"] unsignedLongLongValue] == (postedAt - flushedAt) / 1000u,
        [NSString stringWithFormat:@"the first summary after the gate opens holds the deliveries since the earlier summary: %@", resumed]);

    // A selector and a key path count their deliveries through sp_observe_delivered.
    Probe *target = [[Probe alloc] init];
    NSArray<NSDictionary *> *selector = capturedEvents(^{
        check(sp_observe_notification_selector("test.selector", SP_OBSERVE_RECORD, target, @selector(notified:), probe, nil), @"a selector registration succeeds");
        [center postNotificationName:probe object:nil];
    });
    check(target.selectorCalls == 1 && named(selector, @"native.observe.registered").count == 1
        && [named(selector, @"native.observe.registered")[0][@"fields"][@"kind"] isEqual:@"notification_selector"]
        && named(selector, @"native.observe.delivered").count == 2, @"a selector is registered and its delivery is an event");
    NSArray<NSDictionary *> *keyPath = capturedEvents(^{
        check(sp_observe_key_path("test.key_path", SP_OBSERVE_RECORD, target, target, @"value", 0, NULL), @"a key path registration succeeds");
        target.value = 3;
        [target removeObserver:target forKeyPath:@"value"];
    });
    NSArray *keyed = named(keyPath, @"native.observe.delivered");
    check(target.keyPathCalls == 1 && keyed.count == 1 && [keyed[0][@"fields"][@"source"] isEqual:@"test.key_path"]
        && [named(keyPath, @"native.observe.registered")[0][@"fields"][@"target"] isEqual:@"Probe.value"],
        @"a key path is registered with its class and key, and its change is one delivery");

    // A monitor is registered and a delivery of its events is recorded.
    NSArray<NSDictionary *> *monitor = capturedEvents(^{
        id token = sp_observe_local_monitor("test.monitor", SP_OBSERVE_RECORD, NSEventMaskApplicationDefined, ^NSEvent *(NSEvent *event) { return event; });
        check(token != nil, @"a local monitor returns its token");
        NSEvent *event = [NSEvent otherEventWithType:NSEventTypeApplicationDefined location:NSZeroPoint modifierFlags:0
            timestamp:0 windowNumber:0 context:nil subtype:1 data1:0 data2:0];
        [NSApp sendEvent:event];
        [NSEvent removeMonitor:token];
    });
    check(named(monitor, @"native.observe.registered").count == 1 && [named(monitor, @"native.observe.registered")[0][@"fields"][@"kind"] isEqual:@"local_monitor"]
        && named(monitor, @"native.observe.delivered").count == 1, @"a local monitor is registered and the event it receives is one delivery");

    // The host bridge uses the same registration entrance rather than owning a second NSEvent entrance.
    hostInstallMainThread(runDirectly, runDirectly);
    NSWindow *inputWindow = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 32, 32)
        styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    inputWindow.releasedWhenClosed = NO;
    __block uintptr_t inputMonitor = 0;
    NSArray<NSDictionary *> *inputRegistered = capturedEvents(^{
        inputMonitor = surfaceWatchMouse((uintptr_t)inputWindow, 0);
    });
    NSArray *inputRegistrations = named(inputRegistered, @"native.observe.registered");
    NSDictionary *inputRegistration = inputRegistrations.count == 1 ? inputRegistrations[0][@"fields"] : @{};
    check(inputMonitor != 0 && [inputRegistration[@"source"] isEqual:@"host_input.surface"]
        && [inputRegistration[@"kind"] isEqual:@"local_monitor"] && [inputRegistration[@"mode"] isEqual:@"count"],
        @"the host input monitor registers through the observer entrance in count mode");
    // A windowless event reaches the monitor but not this window's Go callback owner.
    NSEvent *inputEvent = [NSEvent mouseEventWithType:NSEventTypeLeftMouseUp location:NSZeroPoint modifierFlags:0
        timestamp:0 windowNumber:0 context:nil eventNumber:0 clickCount:1 pressure:0];
    [NSApp sendEvent:inputEvent];
    check(sp_observe_count("host_input.surface") == 1, @"the host input monitor counts one delivered event");
    surfaceUnwatchMouse(inputMonitor);
    [NSApp sendEvent:inputEvent];
    check(sp_observe_count("host_input.surface") == 1, @"removing the host input monitor ends its counted deliveries");
    [inputWindow close];
    [inputWindow release];

    // A run loop observer and a dispatch source are registered through the entrance too.
    __block int loops = 0;
    NSArray<NSDictionary *> *loop = capturedEvents(^{
        // An observer is not a source of the run loop, so the observer wakes the wait after it counted the turn.
        CFRunLoopObserverRef observer = sp_observe_run_loop("test.run_loop", SP_OBSERVE_COUNT, CFRunLoopGetMain(), kCFRunLoopBeforeWaiting, true, 0, ^{
            loops++;
            eventWake();
        });
        check(observer != NULL, @"a run loop observer is returned");
        eventWait(@"the main run loop starts to wait", ^BOOL { return loops >= 1; });
        CFRunLoopRemoveObserver(CFRunLoopGetMain(), observer, kCFRunLoopCommonModes);
        CFRelease(observer);
    });
    check(loops >= 1 && sp_observe_count("test.run_loop") == (unsigned long long)loops && [named(loop, @"native.observe.registered")[0][@"fields"][@"kind"] isEqual:@"run_loop"],
        [NSString stringWithFormat:@"the run loop observer is registered and its %d deliveries are counted exactly", loops]);
    __block dispatch_source_t exit = NULL;
    NSArray<NSDictionary *> *process = capturedEvents(^{
        exit = sp_observe_process_exit("test.process_exit", SP_OBSERVE_RECORD, getpid(), dispatch_get_main_queue(), ^{});
    });
    check(exit != NULL && named(process, @"native.observe.registered").count == 1
        && [named(process, @"native.observe.registered")[0][@"fields"][@"kind"] isEqual:@"process_exit"], @"a process exit source is registered");
    if (exit) { dispatch_source_set_cancel_handler(exit, ^{}); dispatch_resume(exit); dispatch_source_cancel(exit); }
    // A timer dispatch source counts each firing before its handler runs; the caller sets its time and resumes it.
    __block int ticks = 0;
    __block unsigned long long countAtTick = 0;
    __block dispatch_source_t timerSource = NULL;
    NSArray<NSDictionary *> *dispatched = capturedEvents(^{
        timerSource = sp_observe_dispatch_timer("test.dispatch_timer", SP_OBSERVE_COUNT, DISPATCH_TIMER_STRICT,
            dispatch_get_main_queue(), ^{
                countAtTick = sp_observe_count("test.dispatch_timer");
                if (++ticks == 2) dispatch_source_cancel(timerSource);
                eventWake();
            });
        check(timerSource != NULL, @"a timer dispatch source is returned");
        if (timerSource) {
            dispatch_source_set_timer(timerSource, dispatch_time(DISPATCH_TIME_NOW, 0), NSEC_PER_MSEC, 0);
            dispatch_resume(timerSource);
            eventWait(@"the timer dispatch source fires twice", ^BOOL { return ticks == 2; });
        }
    });
    NSArray<NSDictionary *> *timedRegistrations = named(dispatched, @"native.observe.registered");
    check(ticks == 2 && countAtTick == 2 && sp_observe_count("test.dispatch_timer") == 2 && timedRegistrations.count == 1
            && [timedRegistrations[0][@"fields"][@"kind"] isEqual:@"dispatch_timer"]
            && [timedRegistrations[0][@"fields"][@"target"] isEqual:@"strict"],
        [NSString stringWithFormat:@"a strict timer dispatch source is registered and counts each of its %d firings before its "
            "handler (count at the last firing %llu)", ticks, countAtTick]);
    if (timerSource) dispatch_release(timerSource);

    // A source whose receiver stores its own event is only counted: the entrance stores the registration and no delivery.
    __block int stored = 0;
    NSArray<NSDictionary *> *everything = capturedEvents(^{
        sp_observe_notification("test.stored", SP_OBSERVE_STORED, @"ObserveTestStored", nil, nil, ^(NSNotification *note) { stored++; });
        [center postNotificationName:@"ObserveTestStored" object:nil];
        [center postNotificationName:@"ObserveTestStored" object:nil];
        sp_observe_flush();
    });
    NSArray *own = [everything filteredArrayUsingPredicate:[NSPredicate predicateWithFormat:@"fields.source == 'test.stored'"]];
    check(stored == 2 && sp_observe_count("test.stored") == 2 && own.count == 1 && [own[0][@"fields"][@"mode"] isEqual:@"stored"],
        [NSString stringWithFormat:@"a stored source counts two deliveries exactly and stores only its registration: %@", own]);

    // A closed gate keeps the deliveries of a counted source for a later summary, so the summary it refuses loses nothing: the gate
    // counts no refused event, and a source that keeps delivering at rest stores no event a second. Each second that the check
    // passes makes the summary of the source and the report of the gate due, as above.
    int8_t frameClosed[SP_CLASS_COUNT];
    memcpy(frameClosed, allLevels, sizeof frameClosed);
    frameClosed[SP_CLASS_FRAME] = SP_EVENT_INFO;
    sp_observe_notification("test.closed", SP_OBSERVE_COUNT, @"ObserveTestClosed", nil, nil, ^(NSNotification *note) {});
    check(sp_event_set_policy(frameClosed), @"the policy refuses the summaries of the counted sources");
    NSArray<NSDictionary *> *closedDeliveries = capturedEvents(^{
        [center postNotificationName:@"ObserveTestClosed" object:nil];
        testNow += oneSecond;
        [center postNotificationName:@"ObserveTestClosed" object:nil];
        testNow += oneSecond;
    });
    NSArray *closedCounts = [named(closedDeliveries, @"native.log.gated") filteredArrayUsingPredicate:[NSPredicate predicateWithFormat:@"fields.class == 'frame'"]];
    check(closedCounts.count == 0 && named(closedDeliveries, @"native.observe.counted").count == 0,
        [NSString stringWithFormat:@"a summary refused by a closed gate is neither stored nor counted as refused: %@", closedCounts]);
    check(sp_event_set_policy(allLevels), @"the policy stores the summaries again");
    NSArray<NSDictionary *> *openedDeliveries = capturedEvents(^{ sp_observe_flush(); });
    NSArray *openedSummary = [named(openedDeliveries, @"native.observe.counted") filteredArrayUsingPredicate:[NSPredicate predicateWithFormat:@"fields.source == 'test.closed'"]];
    check(openedSummary.count == 1 && [openedSummary[0][@"fields"][@"count"] intValue] == 2,
        [NSString stringWithFormat:@"the first summary after the gate opens holds the deliveries behind the closed gate: %@", openedSummary]);

    // A delegate is set through the entrance; an owner without a delegate property is refused with an error event.
    Probe *owner = [[Probe alloc] init];
    NSArray<NSDictionary *> *delegate = capturedEvents(^{
        check(sp_observe_delegate("test.delegate", SP_OBSERVE_RECORD, owner, target), @"a delegate is set");
    });
    check(owner.delegate == target && [named(delegate, @"native.observe.registered")[0][@"fields"][@"kind"] isEqual:@"delegate"], @"the delegate is the object that was given, and the registration is an event");

    // A timer is recorded when it is registered, and its delivery is counted before its handler runs. The run loop runs until
    // the handler ran, so the check waits for the delivery itself.
    __block int fired = 0;
    __block unsigned long long countAtHandler = 0;
    NSArray<NSDictionary *> *timed = capturedEvents(^{
        NSTimer *timer = sp_observe_timer("test.timer", SP_OBSERVE_RECORD, 0.001, NO, @"observe test timer", ^(NSTimer *t) {
            countAtHandler = sp_observe_count("test.timer");
            fired++;
        });
        check(timer != nil, @"a timer registration returns its timer");
        while (timer != nil && fired == 0) [NSRunLoop.currentRunLoop runMode:NSDefaultRunLoopMode beforeDate:NSDate.distantFuture];
    });
    NSArray *timerRegistrations = named(timed, @"native.observe.registered");
    NSArray *timerDeliveries = named(timed, @"native.observe.delivered");
    check(fired == 1 && countAtHandler == 1 && timerRegistrations.count == 1
        && [timerRegistrations[0][@"fields"][@"kind"] isEqual:@"timer"]
        && [timerRegistrations[0][@"fields"][@"target"] isEqual:@"observe test timer"]
        && timerDeliveries.count == 1 && [timerDeliveries[0][@"fields"][@"count"] intValue] == 1
        && [timed indexOfObject:timerRegistrations[0]] < [timed indexOfObject:timerDeliveries[0]],
        [NSString stringWithFormat:@"a timer registration is recorded and its delivery is counted before its handler runs: %@", timed]);

    // A display link is recorded when it is made for its window, with the window as its target; a link without a window is refused.
    NSWindow *linked = [[[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 40, 40) styleMask:NSWindowStyleMaskBorderless
        backing:NSBackingStoreBuffered defer:NO] autorelease];
    linked.releasedWhenClosed = NO;
    __block CADisplayLink *link = nil;
    NSArray<NSDictionary *> *linking = capturedEvents(^{
        link = sp_observe_display_link("test.display_link", SP_OBSERVE_COUNT, linked, target, @selector(notified:));
        check(sp_observe_display_link("test.display_link", SP_OBSERVE_COUNT, nil, target, @selector(notified:)) == nil,
            @"a display link without a window is refused");
    });
    [link invalidate];
    NSArray *linkRegistered = named(linking, @"native.observe.registered");
    NSArray *linkFailed = named(linking, @"native.observe.failed");
    check(link != nil && linkRegistered.count == 1 && [linkRegistered[0][@"fields"][@"kind"] isEqual:@"display_link"]
        && [linkRegistered[0][@"fields"][@"target"] isEqual:[NSString stringWithFormat:@"window %ld", (long)linked.windowNumber]]
        && linkFailed.count == 1 && [linkFailed[0][@"fields"][@"kind"] isEqual:@"display_link"],
        [NSString stringWithFormat:@"a display link registration is recorded with its window and a refused one is an error event: %@", linking]);

    // A removed local monitor is an event of its own, so each registration of a source pairs with one removal; a nil token is refused.
    NSArray<NSDictionary *> *monitoring = capturedEvents(^{
        id monitor = sp_observe_local_monitor("test.monitor", SP_OBSERVE_RECORD, NSEventMaskLeftMouseDown, ^NSEvent *(NSEvent *event) { return event; });
        check(monitor != nil, @"a local monitor registration returns its token");
        sp_observe_remove_local_monitor("test.monitor", monitor);
        sp_observe_remove_local_monitor("test.monitor", nil);
    });
    NSArray *monitorRegistered = named(monitoring, @"native.observe.registered");
    NSArray *monitorRemoved = named(monitoring, @"native.observe.removed");
    NSArray *monitorFailed = named(monitoring, @"native.observe.failed");
    check(monitorRegistered.count == 1 && monitorRemoved.count == 1 && monitorFailed.count == 1
        && [monitorRemoved[0][@"fields"][@"source"] isEqual:@"test.monitor"] && [monitorRemoved[0][@"fields"][@"kind"] isEqual:@"local_monitor"]
        && [monitorRemoved[0][@"fields"][@"mode"] isEqual:@"record"] && [monitorRemoved[0][@"fields"][@"removals"] intValue] == 1
        && [monitoring indexOfObject:monitorRegistered[0]] < [monitoring indexOfObject:monitorRemoved[0]],
        [NSString stringWithFormat:@"a removal is one event at the level info after its registration, with its count, and a nil token is one error event: %@", monitoring]);

    // A refused registration is an error event; no registration stays silent.
    NSArray<NSDictionary *> *refused = capturedEvents(^{
        check(sp_observe_notification("test.refused", SP_OBSERVE_RECORD, probe, nil, nil, nil) == nil, @"a registration without a handler returns nil");
        check(!sp_observe_delegate("test.refused", SP_OBSERVE_RECORD, [[NSObject alloc] init], target), @"an owner without a delegate property refuses the delegate");
        check(!sp_observe_key_path("test.refused", SP_OBSERVE_RECORD, nil, target, @"value", 0, NULL), @"a missing target refuses the key path");
    });
    NSArray *failed = named(refused, @"native.observe.failed");
    check(failed.count == 3 && [failed[0][@"level"] intValue] == 0 && [failed[0][@"fields"][@"source"] isEqual:@"test.refused"]
        && [failed[0][@"fields"][@"reason"] length] > 0 && named(refused, @"native.observe.registered").count == 0,
        [NSString stringWithFormat:@"three refused registrations are three events at the level error with a reason and no registration: %@", failed]);

    return failures == 0 ? 0 : 1;
} }
