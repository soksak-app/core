#import <Cocoa/Cocoa.h>
#import "activity_observers.h"
#import "json_write.h"
#import "application_log.h"
#import "event_ring.h"
#import "observe_objc.h"
#import "window_order.h"
#import <stdatomic.h>

// The observer belongs to the process. Publish capability only after its actual installation succeeds.
static id activationObserver;
static _Atomic bool activationRegistered;

bool sp_activity_activation_registered(void) {
    return atomic_load_explicit(&activationRegistered, memory_order_acquire);
}

static void emit(uint8_t eventClass, NSString *name, NSDictionary *fields) {
    NSString *refusal = nil;
    NSData *json = sp_json_data(fields, 0, &refusal);
    if (!json) {
        sp_log_error("activity observers", [NSString stringWithFormat:@"activity event %@ is not JSON: %@", name, refusal].UTF8String);
        return;
    }
    NSString *text = [[NSString alloc] initWithData:json encoding:NSUTF8StringEncoding];
    // events: forwarded
    sp_event(eventClass, SP_EVENT_INFO, name.UTF8String, text.UTF8String);
    [text release];
}

static NSDictionary *windowFields(NSNotification *note) {
    NSWindow *window = note.object;
    if (![window isKindOfClass:NSWindow.class]) return @{};
    return @{@"window": @(window.windowNumber), @"first_responder": NSStringFromClass([window.firstResponder class])};
}

// The window modification state of the application connection, and whether the class lifecycle stored info at the last policy.
static _Atomic bool modificationsStopped;
static _Atomic bool modificationsKnown;
static _Atomic bool lifecycleOpen;

static void emitModifications(void) {
    emit(SP_CLASS_LIFECYCLE, @"native.window_server.modifications",
        @{@"stopped": @(atomic_load_explicit(&modificationsStopped, memory_order_acquire))});
}

static void emitPower(void) {
    NSProcessInfo *process = NSProcessInfo.processInfo;
    NSArray *thermal = @[@"nominal", @"fair", @"serious", @"critical"];
    NSUInteger state = (NSUInteger)process.thermalState;
    emit(SP_CLASS_LIFECYCLE, @"native.power.state", @{@"lowPower": @(process.lowPowerModeEnabled),
        @"thermal": state < thermal.count ? thermal[state] : [NSString stringWithFormat:@"unknown %lu", (unsigned long)state]});
}

// A policy that opens the class lifecycle stores the states in force, so a reader that opens the class after the start reads them.
static void reportStatesOnPolicy(void) {
    bool open = sp_event_enabled(SP_CLASS_LIFECYCLE, SP_EVENT_INFO);
    bool wasOpen = atomic_exchange_explicit(&lifecycleOpen, open, memory_order_acq_rel);
    if (!open || wasOpen) return;
    @autoreleasepool {
        if (atomic_load_explicit(&modificationsKnown, memory_order_acquire)) emitModifications();
        emitPower();
    }
}

void sp_observe_activity(void) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        NSDictionary<NSNotificationName, NSString *> *application = @{
            NSApplicationDidBecomeActiveNotification: @"native.app.activated",
            NSApplicationDidResignActiveNotification: @"native.app.deactivated",
            NSApplicationDidHideNotification: @"native.app.hidden",
            NSApplicationDidUnhideNotification: @"native.app.unhidden",
        };
        // The workspace posts the activation of every application; the last one of another application is the application that
        // was frontmost when this one becomes active, which the event native.app.activated names.
        static pid_t previousPid = 0;
        static NSString *previousBundle = nil;
        sp_observe_workspace_notification("activity.workspace", SP_OBSERVE_COUNT, NSWorkspaceDidActivateApplicationNotification, ^(NSNotification *note) {
            NSRunningApplication *app = note.userInfo[NSWorkspaceApplicationKey];
            if (![app isKindOfClass:NSRunningApplication.class] || app.processIdentifier == getpid()) return;
            previousPid = app.processIdentifier;
            [previousBundle release];
            previousBundle = [app.bundleIdentifier ?: @"" copy];
        });
        for (NSNotificationName notification in application) {
            NSString *name = application[notification];
            BOOL activation = [notification isEqualToString:NSApplicationDidBecomeActiveNotification];
            BOOL deactivation = [notification isEqualToString:NSApplicationDidResignActiveNotification];
            id observer = sp_observe_notification(activation ? "activity.app.activated" : "activity.app",
                SP_OBSERVE_STORED, notification, nil, nil, ^(NSNotification *note) {
                // default: before any other application was activated, the activation names the pid 0 and the empty bundle.
                NSDictionary *fields;
                if (activation) {
                    fields = @{@"previous_pid": @(previousPid), @"previous_bundle": previousBundle ?: @""};
                } else if (deactivation) {
                    NSRunningApplication *frontmost = NSWorkspace.sharedWorkspace.frontmostApplication;
                    fields = @{
                        @"frontmost_pid": frontmost ? @(frontmost.processIdentifier) : NSNull.null,
                        @"frontmost_bundle": frontmost.bundleIdentifier ?: NSNull.null,
                    };
                } else {
                    fields = @{};
                }
                // events: native.app.activated, native.app.deactivated, native.app.hidden, native.app.unhidden
                emit(SP_CLASS_LIFECYCLE, name, fields);
            });
            if (activation && observer) {
                activationObserver = [observer retain];
                atomic_store_explicit(&activationRegistered, true, memory_order_release);
            }
        }
        NSDictionary<NSNotificationName, NSString *> *windows = @{
            NSWindowDidBecomeKeyNotification: @"native.window.key",
            NSWindowDidResignKeyNotification: @"native.window.resign_key",
            NSWindowDidBecomeMainNotification: @"native.window.main",
            NSWindowDidResignMainNotification: @"native.window.resign_main",
            NSWindowDidMiniaturizeNotification: @"native.window.miniaturized",
            NSWindowDidDeminiaturizeNotification: @"native.window.deminiaturized",
        };
        // events: native.window.key, native.window.resign_key, native.window.main, native.window.resign_main, native.window.miniaturized, native.window.deminiaturized
        for (NSNotificationName notification in windows) {
            NSString *name = windows[notification];
            sp_observe_notification("activity.window", SP_OBSERVE_STORED, notification, nil, nil, ^(NSNotification *note) { emit(SP_CLASS_LIFECYCLE, name, windowFields(note)); });
        }
        sp_observe_notification("activity.occlusion", SP_OBSERVE_STORED, NSWindowDidChangeOcclusionStateNotification, nil, nil, ^(NSNotification *note) {
            NSWindow *window = note.object;
            if (![window isKindOfClass:NSWindow.class]) return;
            BOOL visible = (window.occlusionState & NSWindowOcclusionStateVisible) != 0;
            NSMutableDictionary *fields = [NSMutableDictionary dictionaryWithDictionary:@{@"window": @(window.windowNumber),
                @"visible": [NSNumber numberWithBool:visible]}];
            // A covered window names the windows in front of it, read from the window list of the window server, so the record
            // tells what covers it (sp_window_in_front). Reading the list changes no window.
            if (!visible && sp_event_gate(SP_CLASS_LIFECYCLE, SP_EVENT_INFO)) {
                NSArray *front = sp_window_in_front(window.windowNumber);
                if (front) fields[@"inFront"] = front;
            }
            emit(SP_CLASS_LIFECYCLE, @"native.window.occlusion", fields);
        });
        sp_observe_notification("activity.input_source", SP_OBSERVE_STORED, NSTextInputContextKeyboardSelectionDidChangeNotification, nil, nil, ^(NSNotification *note) {
            emit(SP_CLASS_INPUT, @"native.input.source_changed", @{});
        });
        // AppKit posts the change of the screen parameters, which a Dock change or a display change makes, and answers it in a
        // turn of the main thread; the record tells that turn from the work of the application.
        sp_observe_notification("activity.screen", SP_OBSERVE_STORED, NSApplicationDidChangeScreenParametersNotification, nil, nil, ^(NSNotification *note) {
            emit(SP_CLASS_LIFECYCLE, @"native.screen.changed", @{});
        });
        // Launch Services sends a notification of the workspace to every application when any process starts, ends or changes its
        // name, and AppKit answers it in a turn of the main thread; the record tells that turn from the work of the application.
        sp_observe_workspace_notification("activity.workspace_notified", SP_OBSERVE_STORED, nil, ^(NSNotification *note) {
            NSRunningApplication *app = note.userInfo[NSWorkspaceApplicationKey];
            NSString *bundle = [app isKindOfClass:NSRunningApplication.class] ? app.bundleIdentifier : nil;
            emit(SP_CLASS_LIFECYCLE, @"native.workspace.notified", @{@"name": note.name, @"bundle": bundle ?: NSNull.null});
        });
        // The system reports each change of its extensions to every watcher of the extension points, and WebKit, which watches the
        // points com.apple.services and com.apple.ui-services in each process with a web view (ServicesController of WebKit), queries
        // the sharing services one second later; each query and its end run in turns of the main thread. The record of the same
        // change tells those later turns from the work of the application. The system also calls each watcher once at its start.
        static id servicesRequests[2];
        NSArray<NSString *> *points = @[@"com.apple.services", @"com.apple.ui-services"];
        for (NSUInteger index = 0; index < points.count; index++) {
            NSString *point = points[index];
            servicesRequests[index] = [sp_observe_extension_matching("activity.services", SP_OBSERVE_STORED,
                @{@"NSExtensionPointName": point}, ^{
                    emit(SP_CLASS_LIFECYCLE, @"native.services.changed", @{@"point": point});
                }) retain];
        }
        // WebKit renders a page at half the display rate while the window modifications of the application have stopped, in low
        // power mode or under aggressive thermal mitigation (halfSpeedThrottlingReasons of WebKit); the records of these inputs
        // tell a throttled page from a page that rendered late for another cause. Each is recorded at the start and at each change.
        bool stopped = false;
        if (sp_observe_window_modifications("activity.window_server", SP_OBSERVE_STORED, ^(bool now) {
                atomic_store_explicit(&modificationsStopped, now, memory_order_release);
                emitModifications();
            }, &stopped)) {
            atomic_store_explicit(&modificationsStopped, stopped, memory_order_release);
            atomic_store_explicit(&modificationsKnown, true, memory_order_release);
            emitModifications();
        }
        emitPower();
        sp_observe_notification("activity.power", SP_OBSERVE_STORED, NSProcessInfoPowerStateDidChangeNotification, nil, nil, ^(NSNotification *note) { emitPower(); });
        sp_observe_notification("activity.power", SP_OBSERVE_STORED, NSProcessInfoThermalStateDidChangeNotification, nil, nil, ^(NSNotification *note) { emitPower(); });
        atomic_store_explicit(&lifecycleOpen, sp_event_enabled(SP_CLASS_LIFECYCLE, SP_EVENT_INFO), memory_order_release);
        if (!sp_event_on_policy(reportStatesOnPolicy)) {
            sp_event(SP_CLASS_LIFECYCLE, SP_EVENT_ERROR, "native.observe.failed",
                "{\"source\":\"activity.policy\",\"kind\":\"policy_report\",\"reason\":\"the policy reports are full, so the states are stored only at their changes\"}");
        }
        // The window server reports a move of a window of the application in an AppKit event, and AppKit answers it with a timer
        // that fires two seconds later in a turn of the main thread; the record tells that later turn from the work of the
        // application.
        sp_observe_local_monitor("activity.window_server_moved", SP_OBSERVE_STORED, NSEventMaskAppKitDefined, ^NSEvent *(NSEvent *event) {
            if (event.subtype == NSEventSubtypeWindowMoved) {
                emit(SP_CLASS_LIFECYCLE, @"native.window.server_moved", @{@"window": @(event.windowNumber)});
            }
            return event;
        });
    });
}
