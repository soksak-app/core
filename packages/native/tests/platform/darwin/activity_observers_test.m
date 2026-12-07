// The activity of the application and of its windows is recorded as events of the ring (docs/spec/logging.md#entrances).
// The check posts the notifications that AppKit posts and reads the events; it does not activate the application.
#import <Cocoa/Cocoa.h>
#import "activity_observers.h"
#import "support/records.h"
#import "event_ring.h"
#import "observe_objc.h"
#import "window_facts.h"

static int failures = 0;

static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

static NSDictionary *activationObservation(NSWindow *window) {
    char *text = sp_window_facts(window, window.contentView);
    check(text != NULL, @"activation observation is available through real window facts");
    if (!text) return nil;
    NSDictionary *facts = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:text length:strlen(text)] options:0 error:NULL];
    sp_facts_free(text);
    NSDictionary *observation = facts[@"activationObservation"];
    check([observation isKindOfClass:NSDictionary.class], @"window facts include activation observation capability and count");
    return observation;
}

int main(void) { @autoreleasepool {
    // The records that this test reads include events below the level error, which the default policy refuses (docs/spec/logging.md#policy):
    // the policy that stores every level is set here, and the default policy is tested in event_ring_test.
    const int8_t everything[SP_CLASS_COUNT] = {SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE};
    check(sp_event_set_policy(everything), @"the policy stores every level of every class");
    [NSApplication sharedApplication];
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 200, 100)
        styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
    [window setReleasedWhenClosed:NO];
    NSTextView *field = [[NSTextView alloc] initWithFrame:NSMakeRect(0, 0, 100, 50)];
    [window.contentView addSubview:field];
    [window makeFirstResponder:field];

    NSDictionary *unregistered = activationObservation(window);
    check([unregistered[@"registered"] isEqual:@NO] && [unregistered[@"count"] isEqual:@"0"],
        @"before activity installation, zero count is explicitly unregistered");
    // The system calls each watcher of the extensions once at its start, each on a queue of its own and in no order between the
    // watchers: the watcher of the check can be called before the watchers of the installation ended. The check waits for the count
    // of the installation, which counts a delivery after its handler stored its record.
    dispatch_semaphore_t matched = dispatch_semaphore_create(0);
    NSArray<NSDictionary *> *installed = capturedEvents(^{
        sp_observe_activity();
        sp_observe_activity();  // a second call installs nothing more
        id request = sp_observe_extension_matching("check.services", SP_OBSERVE_STORED, @{@"NSExtensionPointName": @"com.apple.ui-services"}, ^{
            dispatch_semaphore_signal(matched);
        });
        check(request != nil, @"the watcher of the check starts");
        check(dispatch_semaphore_wait(matched, dispatch_time(DISPATCH_TIME_NOW, 10 * NSEC_PER_SEC)) == 0,
            @"the system calls the watcher of the check within 10 s of its start");
        uint64_t deadline = clock_gettime_nsec_np(CLOCK_UPTIME_RAW) + 10 * NSEC_PER_SEC;
        while (sp_observe_count("activity.services") < 2 && clock_gettime_nsec_np(CLOCK_UPTIME_RAW) < deadline) usleep(1000);
        check(sp_observe_count("activity.services") >= 2, @"the system calls both watchers of the installation within 10 s of their start");
    });
    NSMutableSet<NSString *> *points = [NSMutableSet set];
    for (NSDictionary *event in installed) {
        if ([event[@"name"] isEqual:@"native.services.changed"]) [points addObject:event[@"fields"][@"point"] ?: @"(none)"];
    }
    NSSet *wantPoints = [NSSet setWithArray:@[@"com.apple.services", @"com.apple.ui-services"]];
    check([points isEqualToSet:wantPoints], [NSString stringWithFormat:
        @"the start of the watchers of the extension points that WebKit watches records native.services.changed for each point (%@)", points]);
    check(sp_observe_count("activity.services") >= 2, @"the watchers of the extension points count their deliveries");
    // WebKit renders a page at half the display rate while the window modifications of the application have stopped, in low power
    // mode or under aggressive thermal mitigation (halfSpeedThrottlingReasons of WebKit), so the start records each input.
    NSDictionary *modifications = nil, *power = nil;
    for (NSDictionary *event in installed) {
        if ([event[@"name"] isEqual:@"native.window_server.modifications"]) modifications = modifications ?: event[@"fields"];
        if ([event[@"name"] isEqual:@"native.power.state"]) power = power ?: event[@"fields"];
    }
    id stopped = modifications[@"stopped"];
    check(stopped && CFGetTypeID((__bridge CFTypeRef)stopped) == CFBooleanGetTypeID(), [NSString stringWithFormat:
        @"the start records the window modification state of the application connection as a boolean (%@)", modifications]);
    NSProcessInfo *process = NSProcessInfo.processInfo;
    NSArray *thermal = @[@"nominal", @"fair", @"serious", @"critical"];
    check([power[@"lowPower"] isEqual:@(process.lowPowerModeEnabled)]
        && [power[@"thermal"] isEqual:thermal[(NSUInteger)process.thermalState]], [NSString stringWithFormat:
        @"the start records the low power mode and the thermal state of the process (%@)", power]);
    check(sp_observe_count("activity.window_server") == 0 && sp_observe_count("activity.power") == 0,
        @"the start reads the states without a delivery of a change");
    // A policy that opens the class lifecycle after the start, as a check does when it declares its policy, stores the states again,
    // so a reader that opens the class later reads the states in force.
    const int8_t closed[SP_CLASS_COUNT] = {SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR};
    const int8_t *closing = closed, *opening = everything;
    NSArray<NSDictionary *> *reopened = capturedEvents(^{
        check(sp_event_set_policy(closing), @"the policy closes the class lifecycle");
        check(sp_event_set_policy(opening), @"the policy opens the class lifecycle again");
    });
    NSMutableArray<NSString *> *states = [NSMutableArray array];
    for (NSDictionary *event in reopened) {
        if ([event[@"name"] isEqual:@"native.window_server.modifications"] || [event[@"name"] isEqual:@"native.power.state"]) {
            [states addObject:event[@"name"]];
        }
    }
    check([states isEqualToArray:@[@"native.window_server.modifications", @"native.power.state"]], [NSString stringWithFormat:
        @"the policy that opens the class lifecycle stores each state once, and the policy that closes it stores none (%@)", states]);
    NSDictionary *registered = activationObservation(window);
    id capability = registered[@"registered"];
    check(capability && CFGetTypeID((__bridge CFTypeRef)capability) == CFBooleanGetTypeID() && [capability boolValue],
        @"the actual activation observer is installed once and reported as a boolean capability");
    unsigned long long baseline = sp_observe_count("activity.app.activated");
    check([registered[@"count"] isEqual:[NSString stringWithFormat:@"%llu", baseline]],
        @"the public count is a canonical decimal string of the existing exact counter");
    const int8_t errorsOnly[SP_CLASS_COUNT] = {SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR};
    check(sp_event_set_policy(errorsOnly), @"activation counting is tested with info and debug events disabled");
    NSNotificationCenter *activationCenter = NSNotificationCenter.defaultCenter;
    [activationCenter postNotificationName:NSApplicationDidBecomeActiveNotification object:NSApp];
    [activationCenter postNotificationName:NSApplicationDidResignActiveNotification object:NSApp];
    [activationCenter postNotificationName:NSApplicationDidHideNotification object:NSApp];
    [activationCenter postNotificationName:NSApplicationDidUnhideNotification object:NSApp];
    NSDictionary *counted = activationObservation(window);
    check(sp_observe_count("activity.app.activated") == baseline + 1 &&
        [counted[@"count"] isEqual:[NSString stringWithFormat:@"%llu", baseline + 1]],
        @"one activation counts once despite repeated installation and a closed event gate; other activity does not count");
    NSDictionary *reread = activationObservation(window);
    check([reread isEqual:counted], @"reading activation facts neither installs an observer nor changes the count");
    check(sp_event_set_policy(everything), @"the remaining activity checks retain their original all-level policy");
    NSRunningApplication *frontmostAtDeactivation = NSWorkspace.sharedWorkspace.frontmostApplication;
    NSArray<NSDictionary *> *events = capturedEvents(^{
        NSNotificationCenter *center = NSNotificationCenter.defaultCenter;
        [center postNotificationName:NSApplicationDidBecomeActiveNotification object:NSApp];
        [center postNotificationName:NSApplicationDidResignActiveNotification object:NSApp];
        [center postNotificationName:NSWindowDidBecomeKeyNotification object:window];
        [center postNotificationName:NSWindowDidResignKeyNotification object:window];
        [center postNotificationName:NSWindowDidBecomeMainNotification object:window];
        [center postNotificationName:NSWindowDidChangeOcclusionStateNotification object:window];
        [center postNotificationName:NSTextInputContextKeyboardSelectionDidChangeNotification object:nil];
        [center postNotificationName:NSApplicationDidChangeScreenParametersNotification object:NSApp];
    });
    NSMutableArray<NSString *> *names = [NSMutableArray array];
    for (NSDictionary *event in events) [names addObject:event[@"name"]];
    NSArray *want = @[@"native.app.activated", @"native.app.deactivated", @"native.window.key", @"native.window.resign_key",
        @"native.window.main", @"native.window.occlusion", @"native.input.source_changed", @"native.screen.changed"];
    check([names isEqualToArray:want], [NSString stringWithFormat:@"the events are %@ (want %@)", names, want]);
    for (NSDictionary *event in events) check([event[@"level"] intValue] == 2, [NSString stringWithFormat:@"%@ is at the level info", event[@"name"]]);
    NSDictionary *deactivated = events.count > 1 ? events[1][@"fields"] : @{};
    id expectedFrontmostPid = frontmostAtDeactivation ? @(frontmostAtDeactivation.processIdentifier) : NSNull.null;
    id expectedFrontmostBundle = frontmostAtDeactivation.bundleIdentifier ?: NSNull.null;
    check([deactivated[@"frontmost_pid"] isEqual:expectedFrontmostPid] &&
        [deactivated[@"frontmost_bundle"] isEqual:expectedFrontmostBundle],
        [NSString stringWithFormat:@"deactivation records the event-time frontmost process (%@, want %@ %@)",
            deactivated, expectedFrontmostPid, expectedFrontmostBundle]);
    NSDictionary *key = events.count > 2 ? events[2][@"fields"] : @{};
    check([key[@"window"] intValue] == (int)window.windowNumber, @"the key event names the window number");
    check([key[@"first_responder"] isEqual:NSStringFromClass([field class])], @"the key event names the class of the first responder");
    NSDictionary *occlusion = events.count > 5 ? events[5][@"fields"] : @{};
    check([occlusion[@"visible"] isKindOfClass:NSNumber.class] && CFGetTypeID((__bridge CFTypeRef)occlusion[@"visible"]) == CFBooleanGetTypeID(),
        @"the occlusion event says whether the window is visible as a boolean");

    // The activation of the application names the application that another activation made frontmost before it, from the
    // notifications of the workspace, so the source of an activation is found from the records.
    NSRunningApplication *previous = nil;
    for (NSRunningApplication *app in NSWorkspace.sharedWorkspace.runningApplications) {
        if (app.processIdentifier != getpid() && app.bundleIdentifier.length > 0) {
            previous = app;
            break;
        }
    }
    check(previous != nil, @"another application with a bundle identifier runs");
    NSArray<NSDictionary *> *activations = capturedEvents(^{
        [NSWorkspace.sharedWorkspace.notificationCenter postNotificationName:NSWorkspaceDidActivateApplicationNotification
            object:NSWorkspace.sharedWorkspace userInfo:@{NSWorkspaceApplicationKey: previous}];
        [NSNotificationCenter.defaultCenter postNotificationName:NSApplicationDidBecomeActiveNotification object:NSApp];
    });
    NSDictionary *activated = nil;
    for (NSDictionary *event in activations) {
        if ([event[@"name"] isEqual:@"native.app.activated"]) activated = event[@"fields"];
    }
    check([activated[@"previous_pid"] intValue] == previous.processIdentifier && [activated[@"previous_bundle"] isEqual:previous.bundleIdentifier],
        [NSString stringWithFormat:@"the activation names the application that was frontmost before it (%@, want %d %@)", activated,
            previous.processIdentifier, previous.bundleIdentifier]);

    // A notification of the workspace, which another process causes when it starts a process or changes its name, and a window move
    // that the window server reports in an AppKit event are recorded, so a check tells the turns that answer them from the work of
    // the application.
    NSEvent *moved = [NSEvent otherEventWithType:NSEventTypeAppKitDefined location:NSZeroPoint modifierFlags:0 timestamp:0
        windowNumber:window.windowNumber context:nil subtype:NSEventSubtypeWindowMoved data1:0 data2:0];
    NSArray<NSDictionary *> *outside = capturedEvents(^{
        [NSWorkspace.sharedWorkspace.notificationCenter postNotificationName:@"NSWorkspaceApplicationNameDidChangeNotification"
            object:NSWorkspace.sharedWorkspace userInfo:@{NSWorkspaceApplicationKey: previous}];
        [NSApp sendEvent:moved];
    });
    NSDictionary *notified = nil, *serverMoved = nil;
    for (NSDictionary *event in outside) {
        if ([event[@"name"] isEqual:@"native.workspace.notified"]) notified = event[@"fields"];
        if ([event[@"name"] isEqual:@"native.window.server_moved"]) serverMoved = event[@"fields"];
    }
    check([notified[@"name"] isEqual:@"NSWorkspaceApplicationNameDidChangeNotification"] && [notified[@"bundle"] isEqual:previous.bundleIdentifier],
        [NSString stringWithFormat:@"a notification of the workspace is recorded with its name and the bundle of its application (%@)", notified]);
    check([serverMoved[@"window"] intValue] == (int)window.windowNumber,
        [NSString stringWithFormat:@"a window move that the window server reports is recorded with the window (%@)", serverMoved]);
    return failures == 0 ? 0 : 1;
} }
