// The one entrance of the native library for every observer, monitor, key-value observer, run loop observer, dispatch source, Apple
// event handler, timer, display link, delegate and counter (docs/spec/logging.md#entrances). A registration is made only through these functions:
// each records the registration as the event `native.observe.registered` (or `native.observe.failed` at the level error when the
// platform refuses it) and counts every delivery by the name of its source, so a new registration is covered without a record at its
// call site. `make check-events` rejects the registration API outside observe.m.
//
// A `source` names one kind of registration (1 to 63 characters of a to z, 0 to 9 and `._-`); all registrations of a source
// share its counts. The delivery of a block is recorded by the block this entrance installs; a selector, a key-value observer, an
// Apple event handler and a delegate call sp_observe_delivered(source) first in the method that receives the delivery.
//
// A delivery is recorded in one of three modes:
//   SP_OBSERVE_RECORD  each delivery is the event `native.observe.delivered` {source, count} at the level debug, in order, with the
//                      real time of the delivery. It is for deliveries at the speed of a person or slower.
//   SP_OBSERVE_COUNT   each delivery increments an exact count. At most once per second a delivery stores the event
//                      `native.observe.counted` {source, count, total, micros} with the count since the earlier summary, so no
//                      delivery is lost from the count and a delivery at the speed of a frame costs one atomic add and no allocation.
//                      The first summary comes one interval after the first registration of the source. The count after the last
//                      summary is stored by sp_observe_flush and is readable with sp_observe_count. A closed gate of the class frame
//                      leaves the summary due, without a count of the gate, and the first summary after it opens holds the count.
//   SP_OBSERVE_STORED  the receiver stores an event of its own for each occurrence, so the entrance only counts (sp_observe_count). It
//                      is for a delivery whose event carries more than the delivery.
//
// No function of this header allocates for a delivery. Every function runs on any thread unless a platform call says otherwise.
#pragma once

#ifdef __OBJC__
#import <Cocoa/Cocoa.h>
#import <QuartzCore/QuartzCore.h>
#endif
#include <stdbool.h>
#include <stdint.h>

typedef enum { SP_OBSERVE_RECORD = 0, SP_OBSERVE_COUNT = 1, SP_OBSERVE_STORED = 2 } sp_observe_mode;

#ifdef __OBJC__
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

#endif

// Registers `source` for occurrences that the native library tells apart itself, with no registration of the platform: the code that
// decides an occurrence calls sp_observe_delivered(source). `target` names what is counted. Returns false after the event
// `native.observe.failed` when the source or the mode is invalid.
bool sp_observe_counter(const char *source, sp_observe_mode mode, const char *target);

// Counts one delivery of `source` and stores its record by the mode of the source.
void sp_observe_delivered(const char *source);

// The exact number of deliveries of `source` since the process started, or 0 for a source that was never registered.
unsigned long long sp_observe_count(const char *source);

// Stores the summary of every source of the mode SP_OBSERVE_COUNT that has deliveries after its last summary.
void sp_observe_flush(void);

// The second between two summaries as an input of a check (docs/spec/logging.md#policy): sets the clock that the summaries of the
// sources of the mode SP_OBSERVE_COUNT read, before the first registration of such a source; NULL sets the monotonic clock again.
void sp_observe_test_set_clock(uint64_t (*now)(void));
