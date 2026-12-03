#pragma once

// The Objective-C entrances of the one entrance of the native library (observe.h): the registrations that take platform
// objects, blocks and selectors. observe.h holds the C part, which the host API declares.
#import <Cocoa/Cocoa.h>
#import <QuartzCore/QuartzCore.h>
#include "observe.h"

// Registers a block for a notification. Returns the token of the center (remove it with removeObserver:), or nil, after the
// event `native.observe.failed`, when the handler is missing.
id sp_observe_notification(const char *source, sp_observe_mode mode, NSNotificationName name, id object, NSOperationQueue *queue,
    void (^handler)(NSNotification *));

// Registers a block for a notification of the workspace (NSWorkspace.sharedWorkspace.notificationCenter), which posts the
// activations of every application. Returns the token of that center, or nil after the event `native.observe.failed`.
id sp_observe_workspace_notification(const char *source, sp_observe_mode mode, NSNotificationName name, void (^handler)(NSNotification *));

// Registers a block for the extensions of the system that match `attributes` (+[NSExtension beginMatchingExtensionsWithAttributes:
// completion:], private/foundation.h). The system calls it once with the extensions that match now and again each time the extensions
// of the system change, on a queue of its own. Returns the request, or nil after the event `native.observe.failed` when the handler or
// the attributes are missing or the platform has no such method.
id sp_observe_extension_matching(const char *source, sp_observe_mode mode, NSDictionary *attributes, void (^handler)(void));

// Registers a block for the window modification notifications of the application connection to the window server
// (CGSRegisterConnectionNotifyProc, private/coregraphics.h), which WebKit reads to treat its pages as visually idle. The block
// receives whether the modifications have stopped. Stores in `stopped` whether they have stopped now. One registration exists per
// process; a second call, a missing handler or a refusal of the window server returns false after the event `native.observe.failed`.
bool sp_observe_window_modifications(const char *source, sp_observe_mode mode, void (^handler)(bool stopped), bool *stopped);

// Registers the selector of an observer for a notification. The selector calls sp_observe_delivered(source). Returns false after
// the event `native.observe.failed` when the observer or the selector is missing.
bool sp_observe_notification_selector(const char *source, sp_observe_mode mode, id observer, SEL selector, NSNotificationName name, id object);

// Registers `observer` for the key path of `target` with `context`. observeValueForKeyPath calls sp_observe_delivered(source). Returns
// false after the event `native.observe.failed` when an argument is missing. An observer that is a view of the platform receives the
// notifications that the platform registers on it too, so its observeValueForKeyPath compares `context` with the one it registered
// and passes every other notification to its superclass.
bool sp_observe_key_path(const char *source, sp_observe_mode mode, id target, id observer, NSString *keyPath, NSKeyValueObservingOptions options,
    void *context);

// Registers a monitor of the events delivered to this application (local) or to other applications (global), and returns its token, or
// nil, after the event `native.observe.failed`, when the platform or a missing handler refuses it. Main thread only.
id sp_observe_local_monitor(const char *source, sp_observe_mode mode, NSEventMask mask, NSEvent *(^handler)(NSEvent *));
id sp_observe_global_monitor(const char *source, sp_observe_mode mode, NSEventMask mask, void (^handler)(NSEvent *));
// Removes the monitor of `source` that sp_observe_local_monitor returned as `token`, and stores `native.observe.removed` (`source`, `kind`,
// `mode`, `removals`) at the level `info`, where `removals` counts the removals of the source. A nil token stores `native.observe.failed`
// at the level `error` and removes nothing. The caller sets its token to nil. Main thread only.
void sp_observe_remove_local_monitor(const char *source, id token);

// Creates the dispatch source that reports the exit of `pid` on `queue`. The caller sets its cancel handler and resumes it. Returns
// NULL, after the event `native.observe.failed`, when the system refuses it or the handler is missing.
dispatch_source_t sp_observe_process_exit(const char *source, sp_observe_mode mode, pid_t pid, dispatch_queue_t queue, void (^handler)(void));

// Creates a dispatch source for the normal, warn and critical memory pressure of the system on the queue; the handler runs after the
// delivery is counted and receives the level `normal`, `warn` or `critical`. The caller resumes it. Returns NULL, after the event
// `native.observe.failed`, when the system refuses it or the handler is missing.
dispatch_source_t sp_observe_memory_pressure(const char *source, sp_observe_mode mode, dispatch_queue_t queue, void (^handler)(const char *level));

// Creates a timer dispatch source with `flags` (DISPATCH_TIMER_STRICT or 0) on the queue; the handler runs after the delivery is
// counted. The caller sets its time with dispatch_source_set_timer, resumes it and cancels it. Returns NULL, after the event
// `native.observe.failed`, when the system refuses it or the handler is missing.
dispatch_source_t sp_observe_dispatch_timer(const char *source, sp_observe_mode mode, uintptr_t flags, dispatch_queue_t queue,
    void (^handler)(void));

// Adds a run loop observer of `activities` in the common modes of the loop. Returns the observer, or NULL, after the event
// `native.observe.failed`, when the system refuses it or the handler is missing.
CFRunLoopObserverRef sp_observe_run_loop(const char *source, sp_observe_mode mode, CFRunLoopRef loop, CFRunLoopActivity activities,
    bool repeats, CFIndex order, void (^handler)(void));

// Installs `handler` for the Apple event of the class and the id. The selector calls sp_observe_delivered(source). Returns false after
// the event `native.observe.failed` when an argument is missing. Main thread only.
bool sp_observe_apple_event(const char *source, sp_observe_mode mode, id handler, SEL selector, AEEventClass eventClass, AEEventID eventID);

// Schedules a timer on the main run loop. Its target identifies the timer purpose; the handler runs after its delivery is counted.
// Returns the timer, or nil after `native.observe.failed`, if the call is off the main thread, an argument is invalid, or the handler
// is missing.
NSTimer *sp_observe_timer(const char *source, sp_observe_mode mode, NSTimeInterval interval, BOOL repeats, NSString *target,
    void (^handler)(NSTimer *));

// Sets the delegate of `owner` (an object with a `delegate` property). A method of the delegate calls sp_observe_delivered(source).
// Returns false after the event `native.observe.failed` when the owner has no delegate property.
bool sp_observe_delegate(const char *source, sp_observe_mode mode, id owner, id delegate);

// Makes the display link of owner, a window, a screen or a view, with target and selector; the caller adds it to a run loop. The
// selector calls sp_observe_delivered(source). Returns nil after the event `native.observe.failed` when an argument is missing, the
// owner makes no display link, or AppKit provides none for it.
CADisplayLink *sp_observe_display_link(const char *source, sp_observe_mode mode, id owner, id target, SEL selector);
