#import <Cocoa/Cocoa.h>
#import <QuartzCore/QuartzCore.h>
#import <objc/runtime.h>
#include <libproc.h>
#include <mach/mach_time.h>
#include <sys/resource.h>
#include <time.h>
#import "surface_layout_objc.h"
#import "json_write.h"
#import "application_log.h"
#import "event_ring.h"
#import "observe_objc.h"
#import "window_controls.h"
#import "window_facts.h"
#import "window_reveal.h"
#import "private/quartzcore.h"
#import "private/webkit.h"

@interface SPLayoutRequest : NSObject
@property(nonatomic, assign) void *owner;
@property(nonatomic, assign) uint64_t ticket;
@property(nonatomic, copy) void (^ready)(int);
@end
@implementation SPLayoutRequest
- (void)dealloc { [_ready release]; [super dealloc]; }
@end

// SPSettleWait is one settled wait from its request to its answer: its window, the step that it waits for and the time of its
// request, which surfaceLayoutSettleState reports.
@interface SPSettleWait : NSObject
@property(nonatomic, assign) NSInteger window;
@property(nonatomic, copy) NSString *stage;
@property(nonatomic, assign) double started;
@end
@implementation SPSettleWait
- (void)dealloc { [_stage release]; [super dealloc]; }
@end

// SPSettleRequest is a presentation wait for every layout transaction of the window to be settled.
@interface SPSettleRequest : NSObject
@property(nonatomic, retain) NSWindow *window;
@property(nonatomic, copy) surfaceLayoutPresent present;
@property(nonatomic, copy) void (^done)(double, const char *);
@property(nonatomic, retain) SPSettleWait *wait;
@end
@implementation SPSettleRequest
- (void)dealloc { [_window release]; [_present release]; [_done release]; [_wait release]; [super dealloc]; }
@end

// SPHeldInput is one piece of the input of a window that waits: an event of the window system or an injected call. key and press
// tell an injected call of a key and of a press; dropped answers an injected key that the close of its window drops.
@interface SPHeldInput : NSObject
@property(nonatomic, assign) void *owner;
@property(nonatomic, retain) NSEvent *event;
@property(nonatomic, copy) void (^call)(void);
@property(nonatomic, copy) void (^dropped)(void);
@property(nonatomic, assign) BOOL key;
@property(nonatomic, assign) BOOL press;
// The number of the piece in the process, which its records of native.input.held carry.
@property(nonatomic, assign) unsigned long number;
@end
@implementation SPHeldInput
- (void)dealloc { [_event release]; [_call release]; [_dropped release]; [super dealloc]; }
@end

// SPKeyWait is the wait of the keys of a window for the decision of the workbench about the keyboard and for the modal web view
// that takes the keyboard (docs/spec/native-surfaces.md#keyboard-of-a-surface). The keys wait while either waits; no pointer
// event waits in it, and no time or count ends it.
@interface SPKeyWait : NSObject
@property(nonatomic, assign) BOOL decision;
@property(nonatomic, assign) BOOL modal;
@property(nonatomic, retain) NSMutableArray<SPHeldInput *> *keys;
@end
@implementation SPKeyWait
- (void)dealloc { [_keys release]; [super dealloc]; }
@end

// SPViewJoin is a view that the open layout transaction of its owner waits for. It ends once: by its presentation, by an
// abandon, by the close of the view or by a press or key event that ends the hold. ended answers each end that the host did not
// ask for, with its reason.
@interface SPViewJoin : NSObject
@property(nonatomic, assign) void *owner;
@property(nonatomic, retain) WKWebView *view;
@property(nonatomic, assign) BOOL resolved;
@property(nonatomic, copy) void (^ended)(const char *reason);
@end
@implementation SPViewJoin
- (void)dealloc { [_view release]; [_ended release]; [super dealloc]; }
@end

// SPFrameDraw is the first presentation of a view web view after a preparation of the open transaction of its window changed its
// frame (docs/spec/native-surfaces.md#view-surfaces, presentation wait). A join of that view in the transaction ends with it, also
// when it came before the join: WebKit holds the next rendering update of a view until the display refresh that follows its last
// commit, so a presentation asked for at the join would draw the view once more, a display refresh later. A later frame change
// replaces the record, so a presentation of an earlier frame marks only its own record.
@interface SPFrameDraw : NSObject
@property(nonatomic, assign) BOOL presented;
@property(nonatomic, retain) NSMutableArray *waiters;
@end
@implementation SPFrameDraw
- (void)dealloc { [_waiters release]; [super dealloc]; }
@end

// SPWindowLayout is the open layout transaction of one window (docs/spec/native-surfaces.md#layout-transaction): its
// preparation, whether its commit waits for its joined views, those views, and the preparations of the window that wait for that
// commit. No transaction waits for the transaction of another window.
@interface SPWindowLayout : NSObject
@property(nonatomic, assign) void *owner;
@property(nonatomic, assign) uint64_t preparation;
@property(nonatomic, assign) BOOL committing;
// The page of the window posted the drawing notice of the preparation: its drawing is in the document and its presentation
// follows, so a later preparation waits for the commit instead of taking it over.
@property(nonatomic, assign) BOOL presenting;
@property(nonatomic, retain) NSMutableArray<SPViewJoin *> *joins;
@property(nonatomic, retain) NSMutableArray<SPLayoutRequest *> *waiting;
// The earlier preparations of the open transaction that a later preparation took over: their changes are sent with the commit of
// the transaction, so the trace records that commit for them too.
@property(nonatomic, retain) NSMutableArray<NSNumber *> *carried;
// The frame draw of each view web view whose frame a preparation of the transaction changed; it ends with the transaction.
@property(nonatomic, retain) NSMapTable<WKWebView *, SPFrameDraw *> *frameDraws;
@end
@implementation SPWindowLayout
- (void)dealloc { [_joins release]; [_waiting release]; [_carried release]; [_frameDraws release]; [super dealloc]; }
@end

// The preparation that started last, which the diagnostic trace names.
static uint64_t preparation;
// The open layout transaction of each window.
static NSMutableDictionary<NSValue *, SPWindowLayout *> *layouts;
// YES while the Core Animation transaction that holds the changes of every window is open: from the start of the first open
// layout transaction to the end of the last one.
static BOOL holdOpen;
// The preparations of each window whose transaction a press or key event ended before the host asked for their commit; each
// commit then reports the commit that the input made, once, also after a newer layout of the window began. The cancel of a
// ticket or of the window removes its preparations, and a page commits or cancels each preparation that it made.
static NSMutableDictionary<NSValue *, NSMutableSet<NSNumber *> *> *inputEnded;

// Records that input committed the transaction of ticket in owner.
static void recordInputEnded(void *owner, uint64_t ticket) {
    if (!inputEnded) inputEnded = [[NSMutableDictionary alloc] init];
    NSValue *key = [NSValue valueWithPointer:owner];
    if (!inputEnded[key]) inputEnded[key] = [NSMutableSet set];
    [inputEnded[key] addObject:@(ticket)];
}

// Removes the record that input committed the transaction of ticket in owner, and tells whether the record existed.
static bool takeInputEnded(void *owner, uint64_t ticket) {
    NSValue *key = [NSValue valueWithPointer:owner];
    NSMutableSet<NSNumber *> *tickets = inputEnded[key];
    if (![tickets containsObject:@(ticket)]) return false;
    [tickets removeObject:@(ticket)];
    if (tickets.count == 0) [inputEnded removeObjectForKey:key];
    return true;
}
static NSMutableArray<SPSettleRequest *> *settling;
// The settled waits that have not answered, in the order of their requests.
static NSMutableArray<SPSettleWait *> *settleWaits;
static bool injectSettledFailure;
static void (^layoutStarted)(void *);
static void (^layoutEnded)(void *);
// YES while surfaceLayoutPressWaits asks where a press goes once the open transaction has reached the screen.
static BOOL pastPreparation;
// The input of a window that waits for the end of its open transaction, in the order it arrived.
static NSMutableArray<SPHeldInput *> *heldInput;
// The windows whose released input is on its way back through the event queue, once for each release.
static NSCountedSet<NSValue *> *returning;
// The turns of the event queue that the release of a window posted: an injected call, or the end of the release with no call.
static NSMutableDictionary<NSNumber *, SPHeldInput *> *heldTurns;
static long nextHeldTurn;
// The subtype of an application event that is a turn of held input.
static const short kHeldTurnSubtype = 0x6869;
// The windows whose keys wait for the decision of the workbench about the keyboard or for a modal.
static NSMutableDictionary<NSValue *, SPKeyWait *> *keyWaits;
// The windows whose open left press began on the workbench.
static NSMutableSet<NSValue *> *workbenchPresses;
static bool (^pressOnWorkbench)(void *, double, double);

static void releaseSettled(void);

// Diagnostic trace. Records the SURFACE_LAYOUT_TRACE_STAGES values of surface_layout.h for each transaction. The drag check uses it to divide the delay of the recording frames into stages.
static NSMutableArray<NSMutableArray<NSNumber *> *> *trace;
// Counts the starts and stops of the trace, so a commit handler marks only the trace that ran when it was added.
static NSUInteger traceGeneration;
// The presentation requests of the running trace: the ticket of each request that has no answer yet, and the last request of each
// ticket. A request and its presentation are one pair, so a record keeps the presentation of its last request only (F1953).
static NSMutableDictionary<NSNumber *, NSNumber *> *traceRequestTickets;
static NSMutableDictionary<NSNumber *, NSNumber *> *traceLastRequests;
static uint64_t nextTraceRequest;

// The CATransaction pairs of this code that are open, the layout transaction included.
static NSUInteger openTransactions;

void surfaceTransactionBegin(void) {
    NSCAssert(NSThread.isMainThread, @"a transaction of the surfaces requires the UI thread");
    openTransactions++;
    [CATransaction begin];
}

void surfaceTransactionCommit(void) {
    NSCAssert(NSThread.isMainThread, @"a transaction of the surfaces requires the UI thread");
    NSCAssert(openTransactions > 0, @"a transaction of the surfaces commits without its begin");
    openTransactions--;
    [CATransaction commit];
}

static void traceValue(uint64_t ticket, NSUInteger stage, double value) {
    if (!trace) return;
    NSMutableArray<NSNumber *> *record = nil;
    for (NSMutableArray<NSNumber *> *item in trace.reverseObjectEnumerator) {
        if (item[0].unsignedLongLongValue == ticket) { record = item; break; }
    }
    if (!record) {
        record = [NSMutableArray arrayWithObject:@(ticket)];
        for (NSUInteger i = 1; i < SURFACE_LAYOUT_TRACE_STAGES; i++) [record addObject:@(NAN)];
        [trace addObject:record];
    }
    record[stage] = @(value);
}

static void traceMark(uint64_t ticket, NSUInteger stage) {
    traceValue(ticket, stage, CACurrentMediaTime() * 1000);
}

void surfaceLayoutTraceRefresh(double flushed, double timestamp, double target, double *refreshed, double *displayed) {
    double period = target - timestamp;
    // The refreshes of the display lie one period apart, so the callback names every refresh around it, also when the main thread
    // delivered it refreshes after the flush or for the refresh before it.
    *refreshed = timestamp + ceil((flushed - timestamp) / period) * period;
    *displayed = *refreshed + period;
}

// SPTraceRefresh records the display refresh that carried a layout transaction to the screen: the first refresh of the display at
// or after the transaction was sent to the render server (refreshed), on the grid of the first refresh callback after that send,
// and the refresh that follows it (displayed), whose frame the render server composes with the content sent before the first
// refresh. The main thread delivers the callback late when it is busy, so neither is the refresh of the callback itself. It marks
// only a record of the trace that ran when the transaction was sent.
@interface SPTraceRefresh : NSObject
@property(nonatomic) uint64_t ticket;
@property(nonatomic) NSUInteger generation;
@property(nonatomic) double flushed;
- (void)tick:(CADisplayLink *)link;
@end
@implementation SPTraceRefresh
- (void)tick:(CADisplayLink *)link {
    sp_observe_delivered("surface_layout.trace_refresh");
    double refreshed = NAN, displayed = NAN;
    surfaceLayoutTraceRefresh(self.flushed, link.timestamp * 1000, link.targetTimestamp * 1000, &refreshed, &displayed);
    [link invalidate];
    if (!trace || traceGeneration != self.generation) return;
    for (NSMutableArray<NSNumber *> *item in trace.reverseObjectEnumerator) {
        if (item[0].unsignedLongLongValue == self.ticket) {
            item[8] = @(displayed);
            item[9] = @(refreshed);
            return;
        }
    }
}
@end

// Records when the outermost Core Animation transaction of the thread, which carries the commit of the layout transaction of
// ticket, has been sent to the render server, and then the display refresh of screen that carried it (SPTraceRefresh). A commit
// nested in another open transaction is sent only with that one. A window on no screen has no display refresh, and its record
// keeps none. The handler marks only a record of the running trace, so a handler of a stopped trace adds nothing to a later one.
static void traceFlushed(uint64_t ticket, void *owner) {
    if (!trace) return;
    // The owner of a transaction is a window only for the trace: it is read as one only while a trace runs.
    NSScreen *screen = ((NSWindow *)owner).screen;
    NSUInteger generation = traceGeneration;
    void (^flushed)(void) = ^{
        if (!trace || traceGeneration != generation) return;
        double sent = CACurrentMediaTime() * 1000;
        for (NSMutableArray<NSNumber *> *item in trace.reverseObjectEnumerator) {
            if (item[0].unsignedLongLongValue == ticket) { item[7] = @(sent); break; }
        }
        if (!screen) return;
        SPTraceRefresh *refresh = [[SPTraceRefresh new] autorelease];
        refresh.ticket = ticket;
        refresh.generation = generation;
        refresh.flushed = sent;
        // A link retains its target until it is invalidated.
        CADisplayLink *link = sp_observe_display_link("surface_layout.trace_refresh", SP_OBSERVE_COUNT, screen, refresh, @selector(tick:));
        [link addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
    };
    [CATransaction addCommitHandler:[[flushed copy] autorelease] forPhase:kSPTransactionPhasePostCommit];
}

// Records a presentation request of the transaction of ticket and returns the request, which tracePresentation answers. When one
// transaction checks the presentation several times, its record keeps the last request, and a later request clears the
// presentation of an earlier one, so the record never holds a presentation before its request. Without a trace it returns 0.
static uint64_t traceRequest(uint64_t ticket) {
    if (!trace) return 0;
    uint64_t request = ++nextTraceRequest;
    traceMark(ticket, 4);
    traceValue(ticket, 2, NAN);
    traceRequestTickets[@(request)] = @(ticket);
    traceLastRequests[@(ticket)] = @(request);
    return request;
}

// Records the presentation that answers request, when it is the last request of its transaction in the running trace.
static void tracePresentation(uint64_t request) {
    NSNumber *ticket = trace ? traceRequestTickets[@(request)] : nil;
    if (!ticket) return;
    [traceRequestTickets removeObjectForKey:@(request)];
    if (traceLastRequests[ticket].unsignedLongLongValue == request) traceMark(ticket.unsignedLongLongValue, 2);
}

uint64_t surfaceLayoutTraceRequested(void) {
    NSCAssert(NSThread.isMainThread, @"surface layout trace requires the UI thread");
    return traceRequest(preparation);
}

void surfaceLayoutTracePresented(uint64_t request) {
    NSCAssert(NSThread.isMainThread, @"surface layout trace requires the UI thread");
    tracePresentation(request);
}

void surfaceLayoutTraceStart(void) {
    NSCAssert(NSThread.isMainThread, @"surface layout trace requires the UI thread");
    [trace release];
    trace = [[NSMutableArray alloc] init];
    [traceRequestTickets release];
    traceRequestTickets = [[NSMutableDictionary alloc] init];
    [traceLastRequests release];
    traceLastRequests = [[NSMutableDictionary alloc] init];
    traceGeneration++;
}

size_t surfaceLayoutTraceStop(double *out, size_t capacity) {
    NSCAssert(NSThread.isMainThread, @"surface layout trace requires the UI thread");
    size_t total = trace.count;
    size_t count = 0;
    for (NSMutableArray<NSNumber *> *record in trace) {
        if (count >= capacity) break;
        for (NSUInteger i = 0; i < SURFACE_LAYOUT_TRACE_STAGES; i++) out[count * SURFACE_LAYOUT_TRACE_STAGES + i] = record[i].doubleValue;
        count++;
    }
    [trace release];
    trace = nil;
    [traceRequestTickets release];
    traceRequestTickets = nil;
    [traceLastRequests release];
    traceLastRequests = nil;
    traceGeneration++;
    return total;
}

// Takes a press that surfaceLayoutPressWaits holds back, and every later pointer and key event of the window, so the input stays
// in order.
static BOOL inputHeld(void *owner) {
    BOOL held = NO;
    for (SPHeldInput *earlier in heldInput) held = held || earlier.owner == owner;
    return held;
}

static SPHeldInput *heldPiece(void *owner, NSEvent *event, void (^call)(void), BOOL key, BOOL press) {
    static unsigned long pieces;
    SPHeldInput *input = [[[SPHeldInput alloc] init] autorelease];
    input.owner = owner;
    input.event = event;
    input.call = call;
    input.key = key;
    input.press = press;
    input.number = ++pieces;
    return input;
}

// Records one step of a held piece as native.input.held: held (the layout hold keeps it), waited (the key wait keeps it), returned
// (a release posts it back to the event queue), ran (its injected call runs) or dropped (the close of its window drops it). The
// numbers of the pieces of one window show the order in which the steps took them (docs/spec/native-surfaces.md#keyboard-of-a-surface).
static void recordPiece(SPHeldInput *piece, const char *step) {
    if (!sp_event_gate(SP_CLASS_INPUT, SP_EVENT_DEBUG)) return;
    NSString *kind = piece.call ? @"call" : @"event";
    NSString *fields = [NSString stringWithFormat:@"{\"window\":%ld,\"piece\":%lu,\"step\":\"%s\",\"kind\":\"%@\",\"key\":%s,\"press\":%s,\"type\":%ld}",
        (long)((__bridge NSWindow *)piece.owner).windowNumber, piece.number, step, kind, piece.key ? "true" : "false",
        piece.press ? "true" : "false", piece.event ? (long)piece.event.type : -1L];
    sp_event(SP_CLASS_INPUT, SP_EVENT_DEBUG, "native.input.held", fields.UTF8String);
}

static void keepInput(SPHeldInput *input) {
    if (!heldInput) heldInput = [[NSMutableArray alloc] init];
    [heldInput addObject:input];
    recordPiece(input, "held");
}

static SPWindowLayout *layoutOf(void *owner) {
    return owner ? layouts[[NSValue valueWithPointer:owner]] : nil;
}

// Whether event passes the input that a transaction holds at once: the hold keeps only the content of its window, so a pointer
// event outside the content view (the window buttons and the title bar of the frame) and a key that the menu answers, one with
// the Command modifier, go on, and the hold never keeps the close of its window.
static BOOL passesHold(NSEvent *event) {
    NSWindow *window = event.window;
    if (!window) return YES;
    NSEventType type = event.type;
    if (type == NSEventTypeKeyDown || type == NSEventTypeKeyUp) return (event.modifierFlags & NSEventModifierFlagCommand) != 0;
    // silent: the predicate answers NO for a modifier change or a scroll, which belongs to the content and waits in the hold.
    if (type == NSEventTypeFlagsChanged || type == NSEventTypeScrollWheel) return NO;
    NSView *content = window.contentView;
    if (!content) return YES;
    NSRect frame = [content convertRect:content.bounds toView:nil];
    return !NSPointInRect(event.locationInWindow, frame);
}

// Whether event ends the hold: a press of any button or a key event (docs/spec/native-surfaces.md#layout-transaction). Moves and
// drags of the pointer end nothing, so the frames of a drag keep their hold.
static BOOL endsHold(NSEvent *event) {
    switch (event.type) {
        case NSEventTypeLeftMouseDown: case NSEventTypeRightMouseDown: case NSEventTypeOtherMouseDown:
        case NSEventTypeKeyDown: case NSEventTypeKeyUp: case NSEventTypeFlagsChanged:
            return YES;
        default:
            // silent: the predicate answers NO for a move or a drag of the pointer, which ends no hold.
            return NO;
    }
}

static BOOL holdInput(NSEvent *event) {
    const NSEventMask presses = NSEventMaskLeftMouseDown | NSEventMaskRightMouseDown;
    const NSEventMask later = presses | NSEventMaskLeftMouseDragged | NSEventMaskLeftMouseUp | NSEventMaskRightMouseDragged
        | NSEventMaskRightMouseUp | NSEventMaskOtherMouseDown | NSEventMaskOtherMouseDragged | NSEventMaskOtherMouseUp
        | NSEventMaskMouseMoved | NSEventMaskScrollWheel | NSEventMaskKeyDown | NSEventMaskKeyUp | NSEventMaskFlagsChanged;
    NSEventMask type = NSEventMaskFromType(event.type);
    NSWindow *window = event.window;
    // silent: the predicate answers NO for an event that no hold keeps, and the caller sends it on.
    if (!(type & later) || passesHold(event)) return NO;
    // A release puts its events at the start of the queue, so while it returns every event of the window is in its turn.
    BOOL waits = window && (type & later) && ![returning containsObject:[NSValue valueWithPointer:window]]
        && (inputHeld(window) || ((type & presses) && surfaceLayoutPressWaits(window, event.locationInWindow.x, event.locationInWindow.y)));
    if (waits) keepInput(heldPiece(window, event, nil, NO, NO));
    return waits;
}

static void (*applicationSendEvent)(id, SEL, NSEvent *);

static void releaseInput(void *owner);
static void returnInput(void *owner, NSArray<SPHeldInput *> *pieces);

// Gives the input of owner back when no open transaction of owner holds it and no earlier release of owner is on its way back. A
// release posts its turns at the start of the queue, so a release during another would put later input ahead of the turns that the
// earlier release posted; the end of that earlier release gives the input back instead, in its order.
static void releaseWhenFree(void *owner) {
    if (!layoutOf(owner) && ![returning containsObject:[NSValue valueWithPointer:owner]]) releaseInput(owner);
}

static SPKeyWait *keyWait(void *owner) {
    return keyWaits[[NSValue valueWithPointer:owner]];
}

// Ends the key wait of owner: the keys that waited return in their order through the event queue, followed by after, the press
// that ended the wait. Returns whether after went with them.
static BOOL giveKeys(void *owner, SPKeyWait *wait, SPHeldInput *after) {
    [[wait retain] autorelease];
    [keyWaits removeObjectForKey:[NSValue valueWithPointer:owner]];
    // silent: a wait without keys has nothing to return, so after was not sent with them and its caller sends it on.
    if (wait.keys.count == 0) return NO;
    NSMutableArray<SPHeldInput *> *pieces = [NSMutableArray arrayWithArray:wait.keys];
    if (after) [pieces addObject:after];
    returnInput(owner, pieces);
    return after != nil;
}

// Ends the wait of the decision of owner; the keys go when the modal does not wait either.
static BOOL endDecision(void *owner, SPHeldInput *after) {
    SPKeyWait *wait = keyWait(owner);
    // silent: an owner without a key wait has no decision to end, so the caller sends the press on itself.
    if (!wait) return NO;
    wait.decision = NO;
    // silent: the modal still waits, so the keys keep waiting and the caller sends the press on itself.
    if (wait.modal) return NO;
    return giveKeys(owner, wait, after);
}

// The key wait of owner takes a key, and a press ends the decision that it waits for: the keys go first and the press after them.
// Returns whether the piece was taken; a piece that is not taken goes on now.
static BOOL keyWaitTakes(void *owner, SPHeldInput *piece) {
    SPKeyWait *wait = keyWait(owner);
    // silent: an owner without a key wait takes no piece, so the piece goes on now.
    if (!wait) return NO;
    if (piece.key) {
        if (!wait.keys) wait.keys = [NSMutableArray array];
        [wait.keys addObject:piece];
        recordPiece(piece, "waited");
        return YES;
    }
    return piece.press && wait.decision && endDecision(owner, piece);
}

static void forgetReturnedActions(void *owner);

// Runs one turn of a release: an injected call, or the end of the release, which sends on what arrived while it returned. A key
// call that comes back while the keys of its window wait waits again, in its order, and a press call ends the decision.
static void runHeldTurn(long turn) {
    SPHeldInput *input = [[heldTurns[@(turn)] retain] autorelease];
    // A turn that a discard already ran comes back with no piece.
    if (!input) return;
    [heldTurns removeObjectForKey:@(turn)];
    if (input.call) {
        if (!keyWaitTakes(input.owner, input)) {
            recordPiece(input, "ran");
            input.call();
        }
    } else {
        [returning removeObject:[NSValue valueWithPointer:input.owner]];
        if (![returning containsObject:[NSValue valueWithPointer:input.owner]]) forgetReturnedActions(input.owner);
        releaseWhenFree(input.owner);
    }
}

// The key wait of the window of event takes a key event or ends its decision at a press event.
static BOOL keyWaitTakesEvent(NSEvent *event) {
    NSWindow *window = event.window;
    // silent: an event without a window or of a window without a key wait is not taken, so it goes on now.
    if (!window || !keyWait(window)) return NO;
    NSEventType type = event.type;
    BOOL key = type == NSEventTypeKeyDown || type == NSEventTypeKeyUp || type == NSEventTypeFlagsChanged;
    BOOL press = type == NSEventTypeLeftMouseDown || type == NSEventTypeRightMouseDown || type == NSEventTypeOtherMouseDown;
    // silent: an event that is neither a key nor a press is not taken by a key wait, so it goes on now.
    if (!key && !press) return NO;
    return keyWaitTakes(window, heldPiece(window, event, nil, key, press));
}

static void endHoldByInput(void);

// The observers of the actions of the user, which surfaceInputActionObserve adds.
static NSMutableArray *actionObservers;
// The observers of the moves and scrolls of the pointer, which surfaceInputPointerObserve adds.
static NSMutableArray *pointerObservers;

// Whether event is a move or a scroll of the pointer, which the device tells to the observers of moves and which ends no hold.
static BOOL movesPointer(NSEvent *event) {
    return event.type == NSEventTypeMouseMoved || event.type == NSEventTypeScrollWheel;
}

// The told events that a release gave back to the queue, each as its owner and its content. -[NSApplication postEvent:atStart:]
// hands the event back as another object with the same content, so the content names it. An event that comes back carries a
// location that AppKit computes again from the screen, the location of the pointer at its new dispatch for a key event and a
// point that can differ by a fraction of a point for a pointer event, so the content holds no location. The end of the release of
// owner comes after its events in the queue, so it forgets what of owner did not come back, as an event that a tracking loop
// discarded.
static NSMutableArray<NSArray *> *returnedActions;

// The content of a told event; a scroll has no button number.
static NSString *actionContent(NSEvent *event) {
    BOOL key = event.type == NSEventTypeKeyDown || event.type == NSEventTypeKeyUp || event.type == NSEventTypeFlagsChanged;
    return [NSString stringWithFormat:@"%lu %.9f %ld %lu %ld", (unsigned long)event.type, event.timestamp, (long)event.windowNumber,
        (unsigned long)event.modifierFlags,
        key ? (long)event.keyCode : event.type == NSEventTypeScrollWheel ? 0 : (long)event.buttonNumber];
}

static void markReturnedAction(void *owner, NSEvent *event) {
    if (!returnedActions) returnedActions = [[NSMutableArray alloc] init];
    [returnedActions addObject:@[ [NSValue valueWithPointer:owner], actionContent(event) ]];
}

// Whether event is a told action that comes back; it takes its mark.
static BOOL takeReturnedAction(NSEvent *event) {
    // silent: the predicate answers NO while no told action waits to come back.
    if (returnedActions.count == 0) return NO;
    NSString *content = actionContent(event);
    for (NSUInteger index = 0; index < returnedActions.count; index++) {
        if (![returnedActions[index][1] isEqualToString:content]) continue;
        [returnedActions removeObjectAtIndex:index];
        return YES;
    }
    // silent: the predicate answers NO for an event that no told action marks.
    return NO;
}

static void forgetReturnedActions(void *owner) {
    NSValue *key = [NSValue valueWithPointer:owner];
    NSIndexSet *gone = [returnedActions indexesOfObjectsPassingTest:^BOOL(NSArray *mark, NSUInteger index, BOOL *stop) {
        return [mark[0] isEqual:key];
    }];
    [returnedActions removeObjectsAtIndexes:gone];
}

static void sendEventAfterLayout(id application, SEL selector, NSEvent *event) {
    if (event.type == NSEventTypeApplicationDefined && event.subtype == kHeldTurnSubtype) {
        runHeldTurn(event.data1);
        return;
    }
    // Every press and key event that reaches the application, a synthetic one sent through -[NSApplication sendEvent:] included,
    // is told to each observer of the actions of the user before any monitor, gate or view sees it.
    // The end of the layout hold is one of these observers. When input of the window of the event waits for the hold, the event
    // takes its place behind that input, which the end of the hold gives back in its order. While a release of the window returns,
    // the event is in its turn, as holdInput reads it: a returned call sends its event in its turn, ahead of the input that arrived
    // during the return and waits.
    // A move and a scroll of the pointer are told to the observers of moves in the same way, and they end no hold.
    // An event that a release gave back comes through this method again; its action was already told, so it is told once.
    BOOL told = (endsHold(event) || movesPointer(event)) && !takeReturnedAction(event);
    BOOL action = told && endsHold(event);
    if (told && !action) {
        for (void (^observer)(NSEvent *) in [[pointerObservers copy] autorelease]) observer(event);
    }
    if (action) {
        NSWindow *window = event.window;
        BOOL behind = holdOpen && window && !passesHold(event) && inputHeld(window)
            && ![returning containsObject:[NSValue valueWithPointer:window]];
        if (behind) keepInput(heldPiece(window, event, nil, NO, NO));
        for (void (^observer)(NSEvent *) in [[actionObservers copy] autorelease]) observer(event);
        if (behind) return;
    }
    if (!holdInput(event) && !keyWaitTakesEvent(event)) {
        if (event.window && (event.type == NSEventTypeLeftMouseDown || event.type == NSEventTypeLeftMouseUp)) {
            surfaceLayoutPointerPassing(event.window, event.type == NSEventTypeLeftMouseDown, event.locationInWindow.x,
                event.locationInWindow.y);
        }
        applicationSendEvent(application, selector, event);
    }
}

// -[NSApplication sendEvent:] calls the local monitors, in no fixed order, and a monitor that returns nil ends the others. A
// framework's application class can override the method, read the event before super and send a key past super. The hold stands
// in front of the method of the class of the application, so no monitor or override of the library, a host or a framework sees
// an event that waits, and each sees the event once when it comes back.
static void (*applicationDiscard)(id, SEL, NSEventMask, NSEvent *);

// A tracking loop that discards events before its release takes the turns of held input from the queue with them. Each turn that
// a discard of application events took runs in the discarding turn, in its order, so each injected call runs once and the end of
// each release lets its window take input again.
static void discardAfterLayout(id application, SEL selector, NSEventMask mask, NSEvent *before) {
    applicationDiscard(application, selector, mask, before);
    if (!(mask & NSEventMaskApplicationDefined) || heldTurns.count == 0) return;
    for (NSNumber *turn in [heldTurns.allKeys sortedArrayUsingSelector:@selector(compare:)]) runHeldTurn(turn.longValue);
}

static void watchInput(void);

void surfaceInputPointerObserve(void (^observer)(NSEvent *event)) {
    NSCAssert(NSThread.isMainThread, @"the actions of the user belong to the UI thread");
    watchInput();
    if (!pointerObservers) pointerObservers = [[NSMutableArray alloc] init];
    [pointerObservers addObject:[[observer copy] autorelease]];
}

void surfaceInputActionObserve(void (^observer)(NSEvent *event)) {
    NSCAssert(NSThread.isMainThread, @"the actions of the user belong to the UI thread");
    watchInput();
    if (!actionObservers) actionObservers = [[NSMutableArray alloc] init];
    [actionObservers addObject:[[observer copy] autorelease]];
}

static void watchInput(void) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        Class application = object_getClass([NSApplication sharedApplication]);
        Method method = class_getInstanceMethod(application, @selector(sendEvent:));
        applicationSendEvent = (void (*)(id, SEL, NSEvent *))method_getImplementation(method);
        method_setImplementation(method, (IMP)sendEventAfterLayout);
        Method discard = class_getInstanceMethod(application, @selector(discardEventsMatchingMask:beforeEvent:));
        applicationDiscard = (void (*)(id, SEL, NSEventMask, NSEvent *))method_getImplementation(discard);
        method_setImplementation(discard, (IMP)discardAfterLayout);
        // A press or a key down ends the layout hold at once; a key up and a modifier change continue an action that came before
        // them and end no hold, so the key up of a keystroke that changed the layout does not commit it before its views presented
        // (docs/spec/native-surfaces.md#layout-transaction).
        if (!actionObservers) actionObservers = [[NSMutableArray alloc] init];
        [actionObservers addObject:[[^(NSEvent *event) {
            if (event.type != NSEventTypeKeyUp && event.type != NSEventTypeFlagsChanged) endHoldByInput();
        } copy] autorelease]];
    });
}

// Posts a turn of the event queue at the start of the queue.
static void postHeldTurn(SPHeldInput *input) {
    long turn = ++nextHeldTurn;
    if (!heldTurns) heldTurns = [[NSMutableDictionary alloc] init];
    heldTurns[@(turn)] = input;
    NSEvent *event = [NSEvent otherEventWithType:NSEventTypeApplicationDefined location:NSZeroPoint modifierFlags:0 timestamp:0
        windowNumber:0 context:nil subtype:kHeldTurnSubtype data1:turn data2:0];
    [NSApp postEvent:event atStart:YES];
}

// Gives pieces of the input of owner back through the event queue, because a press can run a loop of its own and the
// application reads NSApp.currentEvent. The turns go to the start of the queue from the last to the first, so they stay in order
// and ahead of the input that arrived after them, and the end of the release comes after them; until that end the injected calls
// of owner wait behind them.
static void returnInput(void *owner, NSArray<SPHeldInput *> *pieces) {
    if (!returning) returning = [[NSCountedSet alloc] init];
    [returning addObject:[NSValue valueWithPointer:owner]];
    SPHeldInput *end = [[[SPHeldInput alloc] init] autorelease];
    end.owner = owner;
    postHeldTurn(end);
    for (SPHeldInput *input in pieces) recordPiece(input, "returned");
    for (SPHeldInput *input in pieces.reverseObjectEnumerator) {
        if (input.event) {
            // Each press, key event, move and scroll was told when it first reached the application; its return is not told again.
            if (endsHold(input.event) || movesPointer(input.event)) markReturnedAction(owner, input.event);
            [NSApp postEvent:input.event atStart:YES];
        } else {
            postHeldTurn(input);
        }
    }
}

// Gives the waiting input of owner back after its transaction ended.
static void releaseInput(void *owner) {
    if (!inputHeld(owner)) return;
    NSMutableArray<SPHeldInput *> *pieces = [NSMutableArray array];
    for (SPHeldInput *input in [[heldInput copy] autorelease]) {
        if (input.owner != owner) continue;
        [pieces addObject:input];
        [heldInput removeObjectIdenticalTo:input];
    }
    returnInput(owner, pieces);
}

static void observeWindowClose(void);

static void startDrawn(void *owner, uint64_t ticket);
static void endDrawn(void *owner);

static void startLayout(SPLayoutRequest *request) {
    watchInput();
    observeWindowClose();
    if (!holdOpen) {
        surfaceTransactionBegin();
        [CATransaction setDisableActions:YES];
        holdOpen = YES;
    }
    NSValue *key = [NSValue valueWithPointer:request.owner];
    SPWindowLayout *layout = layouts[key];
    if (!layout) {
        layout = [[[SPWindowLayout alloc] init] autorelease];
        layout.owner = request.owner;
        layout.joins = [NSMutableArray array];
        layout.waiting = [NSMutableArray array];
        layout.carried = [NSMutableArray array];
        layout.frameDraws = [NSMapTable weakToStrongObjectsMapTable];
        if (!layouts) layouts = [[NSMutableDictionary alloc] init];
        layouts[key] = layout;
    }
    // A preparation that starts in the open transaction of its window takes the earlier preparation over and commits its changes.
    if (layout.preparation != 0 && layout.preparation != request.ticket) [layout.carried addObject:@(layout.preparation)];
    layout.preparation = request.ticket;
    preparation = request.ticket;
    traceMark(request.ticket, 1);
    startDrawn(request.owner, request.ticket);
    if (layoutStarted) layoutStarted(request.owner);
    request.ready(true);
}

// Each window owns its transaction, so the transactions of several windows are open at once. Core Animation commits the changes
// of every window of the UI thread together, so they share one hold.
void surfaceLayoutObserve(void (^started)(void *), void (^ended)(void *)) {
    NSCAssert(NSThread.isMainThread, @"surface layout requires the UI thread");
    [layoutStarted release];
    [layoutEnded release];
    layoutStarted = [started copy];
    layoutEnded = [ended copy];
}

// The preparations of each window whose transaction ended and that start in the next turn of the main queue, in their order.
static NSMutableDictionary<NSValue *, NSMutableArray<SPLayoutRequest *> *> *starting;

static void beginRequest(SPLayoutRequest *request) {
    SPWindowLayout *layout = layoutOf(request.owner);
    // A preparation that arrives while the commit of its window waits for joined views, or while the page presents the drawing of
    // the open preparation, starts after that transaction ends, because it would otherwise commit with the views of the earlier
    // ticket or take over a preparation whose drawing is in the document.
    if (!layout || (!layout.committing && !layout.presenting)) {
        startLayout(request);
        return;
    }
    [layout.waiting addObject:request];
}

void surfaceLayoutBegin(void *owner, uint64_t ticket, void (^ready)(int)) {
    NSCAssert(NSThread.isMainThread, @"surface layout requires the UI thread");
    SPLayoutRequest *request = [[[SPLayoutRequest alloc] init] autorelease];
    request.owner = owner;
    request.ticket = ticket;
    request.ready = ready;
    NSMutableArray<SPLayoutRequest *> *queued = starting[[NSValue valueWithPointer:owner]];
    if (queued) {
        [queued addObject:request];
        return;
    }
    beginRequest(request);
}

// Starts the preparations of owner that waited for the end of its transaction. They start in the turn after that end, which can
// be the delivery of a press that ends the hold or a call inside the commit of the host, so the press is delivered under the
// committed layout and the commit of the host returns before the next preparation applies its layout.
static void startWaiting(void *owner, NSArray<SPLayoutRequest *> *requests) {
    if (requests.count == 0) return;
    NSValue *key = [NSValue valueWithPointer:owner];
    if (!starting) starting = [[NSMutableDictionary alloc] init];
    NSMutableArray<SPLayoutRequest *> *queued = starting[key];
    if (queued) {
        [queued addObjectsFromArray:requests];
        return;
    }
    starting[key] = [NSMutableArray arrayWithArray:requests];
    dispatch_async(dispatch_get_main_queue(), ^{
        NSArray<SPLayoutRequest *> *next = [[starting[key] retain] autorelease];
        [starting removeObjectForKey:key];
        for (SPLayoutRequest *request in next) beginRequest(request);
        releaseSettled();
    });
}

// Refuses the preparations of owner that wait for the turn after the end of its transaction; with a ticket, only that one.
static void refuseStarting(void *owner, bool exact, uint64_t ticket) {
    NSMutableArray<SPLayoutRequest *> *queued = starting[[NSValue valueWithPointer:owner]];
    for (SPLayoutRequest *request in [[queued copy] autorelease]) {
        if (exact && request.ticket != ticket) continue;
        [queued removeObjectIdenticalTo:request];
        request.ready(false);
    }
}

// The name of a commit path (SURFACE_LAYOUT_COMMIT_*) in native.layout.commit, as in the layout trace of the endpoint.
static const char *commitPathName(int path) {
    switch (path) {
        case SURFACE_LAYOUT_COMMIT_PRESENT: return "present";
        case SURFACE_LAYOUT_COMMIT_START: return "start";
        case SURFACE_LAYOUT_COMMIT_VIEW_JOIN: return "view-join";
        case SURFACE_LAYOUT_COMMIT_VIEW_ABANDON: return "view-abandon";
        case SURFACE_LAYOUT_COMMIT_CANCEL: return "cancel";
        case SURFACE_LAYOUT_COMMIT_INPUT: return "input";
        default: return "unknown";
    }
}

// The time that the threads of this process have spent runnable without running, in nanoseconds of the monotonic clock, or 0
// when the system does not answer. The system counts it in units of the mach timebase.
static uint64_t processRunnableNs(void) {
    struct rusage_info_v4 usage;
    if (proc_pid_rusage(getpid(), RUSAGE_INFO_V4, (rusage_info_t *)&usage) != 0) return 0;
    static mach_timebase_info_data_t timebase;
    if (timebase.denom == 0) mach_timebase_info(&timebase);
    return usage.ri_runnable_time * timebase.numer / timebase.denom;
}

// The parts of one end of a layout transaction on the clock of sp_mono_ns, which is also the clock of the dispatch stamps of the
// hosts: the call, the commit of the Core Animation hold that sends the layout to the render server, the flush of the implicit
// transaction, and the call of the host that hears the end. The CPU time of the main thread over the call and over the commit of
// the hold, and the runnable time of the process over the call, tell a wait (little CPU time, little runnable time), a busy main
// thread (CPU time near the wall time) and a starved one (runnable time) apart (F1954).
typedef struct {
    bool on;
    uint64_t entered, commit, committed, flush, flushed, ended, endedReturn, returned;
    uint64_t cpuEntered, cpuReturned, cpuCommit, cpuCommitted, runnableEntered, runnableReturned;
} SPCommitParts;

static uint64_t threadCpuNs(void) { return clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID); }

// Stores the parts as native.layout.commit while the class frame stores its trace events.
static void storeCommitParts(const SPCommitParts *parts, uint64_t ticket, int path) {
    if (!parts->on) return;
    NSMutableString *fields = [NSMutableString stringWithFormat:@"{\"ticket\":%llu,\"path\":\"%s\",\"entered_ns\":\"%llu\","
        "\"returned_ns\":\"%llu\",\"cpu_ns\":\"%llu\",\"runnable_ns\":\"%llu\"", (unsigned long long)ticket, commitPathName(path),
        (unsigned long long)parts->entered, (unsigned long long)parts->returned,
        (unsigned long long)(parts->cpuReturned - parts->cpuEntered),
        (unsigned long long)(parts->runnableReturned >= parts->runnableEntered ? parts->runnableReturned - parts->runnableEntered : 0)];
    if (parts->commit) {
        [fields appendFormat:@",\"commit_ns\":\"%llu\",\"committed_ns\":\"%llu\",\"commit_cpu_ns\":\"%llu\"",
            (unsigned long long)parts->commit, (unsigned long long)parts->committed,
            (unsigned long long)(parts->cpuCommitted - parts->cpuCommit)];
    }
    if (parts->flush) {
        [fields appendFormat:@",\"flush_ns\":\"%llu\",\"flushed_ns\":\"%llu\"", (unsigned long long)parts->flush,
            (unsigned long long)parts->flushed];
    }
    if (parts->ended) {
        [fields appendFormat:@",\"ended_ns\":\"%llu\",\"ended_return_ns\":\"%llu\"", (unsigned long long)parts->ended,
            (unsigned long long)parts->endedReturn];
    }
    [fields appendString:@"}"];
    sp_event(SP_CLASS_FRAME, SP_EVENT_TRACE, "native.layout.commit", fields.UTF8String);
}

// Ends the open transaction of owner through path (SURFACE_LAYOUT_COMMIT_*). The hold commits when no other transaction is open,
// and the preparations of the window that waited for this commit start. The record of the transaction names the path and the
// other pairs of this code that were open at the commit.
static void finishTransaction(void *owner, int path) {
    SPWindowLayout *layout = [[layoutOf(owner) retain] autorelease];
    if (!layout) return;
    SPCommitParts parts = {.on = sp_event_gate(SP_CLASS_FRAME, SP_EVENT_TRACE)};
    if (parts.on) {
        // The wall times enclose the CPU and runnable reads, so the CPU time of a part never exceeds its wall time.
        parts.entered = sp_mono_ns();
        parts.runnableEntered = processRunnableNs();
        parts.cpuEntered = threadCpuNs();
    }
    uint64_t ticket = layout.preparation;
    [layouts removeObjectForKey:[NSValue valueWithPointer:owner]];
    // The transaction sends the changes of every preparation that it carried, so each of their records names this commit.
    NSMutableArray<NSNumber *> *tickets = [NSMutableArray arrayWithArray:layout.carried];
    [tickets addObject:@(ticket)];
    for (NSNumber *sent in tickets) {
        traceValue(sent.unsignedLongLongValue, 5, path);
        traceValue(sent.unsignedLongLongValue, 6, openTransactions - (holdOpen ? 1 : 0));
        traceFlushed(sent.unsignedLongLongValue, owner);
    }
    if (holdOpen && layouts.count == 0) {
        holdOpen = NO;
        if (parts.on) {
            parts.commit = sp_mono_ns();
            parts.cpuCommit = threadCpuNs();
        }
        surfaceTransactionCommit();
        if (parts.on) {
            parts.cpuCommitted = threadCpuNs();
            parts.committed = sp_mono_ns();
        }
    }
    for (NSNumber *sent in tickets) traceMark(sent.unsignedLongLongValue, 3);
    // A hold that opened while the implicit transaction of the thread was open, which a layer change outside every explicit
    // transaction opens, such as a drawable that presents with the transaction, nests in it; the system commits that transaction
    // at a later update of the display, so the flush sends it, and the commit with it, now.
    if (openTransactions == 0) {
        if (parts.on) parts.flush = sp_mono_ns();
        [CATransaction flush];
        if (parts.on) parts.flushed = sp_mono_ns();
    }
    endDrawn(owner);
    if (layoutEnded) {
        if (parts.on) parts.ended = sp_mono_ns();
        layoutEnded(owner);
        if (parts.on) parts.endedReturn = sp_mono_ns();
    }
    releaseWhenFree(owner);
    startWaiting(owner, [[layout.waiting copy] autorelease]);
    releaseSettled();
    if (parts.on) {
        parts.cpuReturned = threadCpuNs();
        parts.runnableReturned = processRunnableNs();
        parts.returned = sp_mono_ns();
    }
    storeCommitParts(&parts, ticket, path);
}

// Detaches a join from the transaction of its owner. It returns false when the join already ended, so each join ends once.
static bool detachViewJoin(SPViewJoin *join) {
    if (join.resolved) return false;
    join.resolved = YES;
    [layoutOf(join.owner).joins removeObjectIdenticalTo:join];
    return true;
}

// Finishes the deferred commit of owner through path once its last joined view has ended.
static void finishDeferredCommit(void *owner, int path) {
    SPWindowLayout *layout = layoutOf(owner);
    if (layout.committing && layout.joins.count == 0) finishTransaction(owner, path);
}

// Ends every view wait of the transaction of layout without a presentation; a reason tells each join why.
static void endViewJoins(SPWindowLayout *layout, const char *reason) {
    for (SPViewJoin *join in [[layout.joins copy] autorelease]) {
        if (detachViewJoin(join) && reason && join.ended) join.ended(reason);
    }
}

// Commits the open transaction of owner when ticket is its preparation, through path, or defers the commit to the last joined
// view. A preparation whose transaction a press or key event ended reports that commit once, also after a newer layout of the
// window began.
static bool commitLayout(void *owner, uint64_t ticket, int path) {
    NSCAssert(NSThread.isMainThread, @"surface layout requires the UI thread");
    if (takeInputEnded(owner, ticket)) return true;
    SPWindowLayout *layout = layoutOf(owner);
    if (!layout) return false;
    if (ticket != layout.preparation || layout.committing) return false;
    if (layout.joins.count) {
        layout.committing = YES;
        return true;
    }
    finishTransaction(owner, path);
    return true;
}

// A press or key event ends the hold at once: each open transaction commits what its joined peers presented, and each join that
// has not presented ends with the reason input (docs/spec/native-surfaces.md#layout-transaction).
static void endHoldByInput(void) {
    if (!holdOpen) return;
    for (SPWindowLayout *layout in [[layouts.allValues copy] autorelease]) {
        void *owner = layout.owner;
        if (layoutOf(owner) != layout) continue;
        endViewJoins(layout, "input");
        if (!layout.committing) {
            recordInputEnded(owner, layout.preparation);
        }
        finishTransaction(owner, SURFACE_LAYOUT_COMMIT_INPUT);
    }
}

bool surfaceLayoutCommit(void *owner, uint64_t ticket) {
    return commitLayout(owner, ticket, SURFACE_LAYOUT_COMMIT_PRESENT);
}

bool surfaceLayoutIsPreparing(void *owner) {
    NSCAssert(NSThread.isMainThread, @"surface layout requires the UI thread");
    return !pastPreparation && layoutOf(owner) != nil;
}

bool surfaceLayoutPressWaits(void *owner, double x, double y) {
    NSCAssert(NSThread.isMainThread, @"surface layout requires the UI thread");
    if (!layoutOf(owner)) return false;
    NSView *content = ((NSWindow *)owner).contentView;
    NSPoint point = [content.superview convertPoint:NSMakePoint(x, y) fromView:nil];
    NSView *now = [content hitTest:point];
    pastPreparation = YES;
    NSView *committed = [content hitTest:point];
    pastPreparation = NO;
    return now != committed;
}

bool surfaceLayoutHoldCall(void *owner, bool press, double x, double y, void (^call)(void)) {
    NSCAssert(NSThread.isMainThread, @"surface layout requires the UI thread");
    SPHeldInput *piece = heldPiece(owner, nil, call, NO, press);
    if ([returning containsObject:[NSValue valueWithPointer:owner]] || inputHeld(owner) || (press && surfaceLayoutPressWaits(owner, x, y))) {
        keepInput(piece);
        return true;
    }
    return keyWaitTakes(owner, piece);
}

bool surfaceLayoutHoldKey(void *owner, void (^call)(void), void (^dropped)(void)) {
    NSCAssert(NSThread.isMainThread, @"surface layout requires the UI thread");
    SPHeldInput *piece = heldPiece(owner, nil, call, YES, NO);
    piece.dropped = dropped;
    if ([returning containsObject:[NSValue valueWithPointer:owner]] || inputHeld(owner)) {
        keepInput(piece);
        return true;
    }
    return keyWaitTakes(owner, piece);
}

// The close of a window drops the keys that wait, records how many, and answers each injected key with its refusal.
static void dropKeyWait(void *owner) {
    SPKeyWait *wait = [[keyWait(owner) retain] autorelease];
    if (!wait) return;
    [keyWaits removeObjectForKey:[NSValue valueWithPointer:owner]];
    for (SPHeldInput *input in wait.keys) {
        recordPiece(input, "dropped");
        if (input.dropped) input.dropped();
    }
    if (wait.keys.count == 0) return;
    NSString *fields = [NSString stringWithFormat:@"{\"count\":%lu,\"reason\":\"closed\"}", (unsigned long)wait.keys.count];
    sp_event(SP_CLASS_INPUT, SP_EVENT_WARN, "native.keyboard.wait_dropped", fields.UTF8String);
}

static void observeKeyWaitClose(void) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        sp_observe_notification("surface_layout.key_wait_close", SP_OBSERVE_RECORD, NSWindowWillCloseNotification, nil, nil,
            ^(NSNotification *note) {
                [workbenchPresses removeObject:[NSValue valueWithPointer:note.object]];
                dropKeyWait(note.object);
            });
    });
}

// The key wait of owner, opened when the window has none.
static SPKeyWait *openKeyWait(void *owner) {
    SPKeyWait *wait = keyWait(owner);
    if (wait) return wait;
    watchInput();
    observeKeyWaitClose();
    wait = [[[SPKeyWait alloc] init] autorelease];
    if (!keyWaits) keyWaits = [[NSMutableDictionary alloc] init];
    keyWaits[[NSValue valueWithPointer:owner]] = wait;
    return wait;
}

void surfaceLayoutKeysDecided(void *owner) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a window belongs to the UI thread");
    endDecision(owner, nil);
}

void surfaceLayoutKeysWaitForModal(void *owner) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a window belongs to the UI thread");
    if (!owner) return;
    openKeyWait(owner).modal = YES;
}

bool surfaceLayoutKeysModalWaits(void *owner) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a window belongs to the UI thread");
    return keyWait(owner).modal;
}

void surfaceLayoutKeysWaitOpen(void *owner, bool decision) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a window belongs to the UI thread");
    SPKeyWait *wait = openKeyWait(owner);
    if (decision) wait.decision = YES;
}

bool surfaceLayoutKeysWaitState(void *owner, bool *decision, bool *modal) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a window belongs to the UI thread");
    SPKeyWait *wait = keyWait(owner);
    *decision = wait.decision;
    *modal = wait.modal;
    return wait != nil;
}

void surfaceLayoutKeysModalEnded(void *owner) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a window belongs to the UI thread");
    SPKeyWait *wait = keyWait(owner);
    if (!wait.modal) return;
    wait.modal = NO;
    if (!wait.decision) giveKeys(owner, wait, nil);
}

void surfaceLayoutObserveWorkbench(bool (^onWorkbench)(void *window, double x, double y)) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a window belongs to the UI thread");
    if (pressOnWorkbench) return;
    pressOnWorkbench = [onWorkbench copy];
    watchInput();
}

void surfaceLayoutPointerPassing(void *owner, bool down, double x, double y) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a window belongs to the UI thread");
    NSValue *key = [NSValue valueWithPointer:owner];
    if (down) {
        if (!workbenchPresses) workbenchPresses = [[NSMutableSet alloc] init];
        if (pressOnWorkbench && pressOnWorkbench(owner, x, y)) [workbenchPresses addObject:key];
        else [workbenchPresses removeObject:key];
    } else if ([workbenchPresses containsObject:key]) {
        [workbenchPresses removeObject:key];
        openKeyWait(owner).decision = YES;
    }
}

// Refuses the preparations of owner that wait for its deferred commit; with a ticket, only that one.
static void refuseWaiting(SPWindowLayout *layout, bool exact, uint64_t ticket) {
    for (SPLayoutRequest *request in [[layout.waiting copy] autorelease]) {
        if (exact && request.ticket != ticket) continue;
        [layout.waiting removeObjectIdenticalTo:request];
        request.ready(false);
    }
}

void surfaceLayoutCancel(void *owner) {
    NSCAssert(NSThread.isMainThread, @"surface layout requires the UI thread");
    [inputEnded removeObjectForKey:[NSValue valueWithPointer:owner]];
    refuseStarting(owner, false, 0);
    SPWindowLayout *layout = layoutOf(owner);
    if (layout) {
        refuseWaiting(layout, false, 0);
        endViewJoins(layout, NULL);
        finishTransaction(owner, SURFACE_LAYOUT_COMMIT_CANCEL);
    }
    releaseSettled();
}

void surfaceLayoutCancelTicket(void *owner, uint64_t ticket) {
    NSCAssert(NSThread.isMainThread, @"surface layout requires the UI thread");
    takeInputEnded(owner, ticket);
    refuseStarting(owner, true, ticket);
    SPWindowLayout *layout = layoutOf(owner);
    if (layout) {
        refuseWaiting(layout, true, ticket);
        if (layout.preparation == ticket) {
            endViewJoins(layout, NULL);
            finishTransaction(owner, SURFACE_LAYOUT_COMMIT_CANCEL);
        }
    }
    releaseSettled();
}

// The will-close of a window cancels its transactions in that turn, so a window that closes leaves no transaction and no
// waiting preparation behind.
static void forgetDrawnPage(void *window);

static void observeWindowClose(void) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        sp_observe_notification("surface_layout.window_close", SP_OBSERVE_RECORD, NSWindowWillCloseNotification, nil, nil,
            ^(NSNotification *note) {
                surfaceLayoutCancel(note.object);
                forgetDrawnPage(note.object);
            });
    });
}

// SPDisplayedFrame reads the target time of the next display refresh once. Content committed after a presentation
// update finishes appears on the screen by that refresh at the latest. The refresh of the screen continues even when the window is occluded, so the display link is used.
@interface SPDisplayedFrame : NSObject
@property(nonatomic, copy) void (^done)(double, const char *);
- (void)tick:(CADisplayLink *)link;
@end
@implementation SPDisplayedFrame
- (void)dealloc { [_done release]; [super dealloc]; }
- (void)tick:(CADisplayLink *)link {
    sp_observe_delivered("surface_layout.next_frame");
    double displayed = link.targetTimestamp * 1000;
    [link invalidate];
    self.done(displayed, NULL);
}
@end

static void afterNextFrame(NSScreen *screen, void (^done)(double, const char *)) {
    if (screen == nil) {
        done(CACurrentMediaTime() * 1000, NULL);
        return;
    }
    SPDisplayedFrame *frame = [[SPDisplayedFrame new] autorelease];
    frame.done = done;
    // A link retains its target until it is invalidated.
    CADisplayLink *link = sp_observe_display_link("surface_layout.next_frame", SP_OBSERVE_COUNT, screen, frame, @selector(tick:));
    if (!link) {
        done(CACurrentMediaTime() * 1000, "the screen provided no display link");
        return;
    }
    [link addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
}

void surfaceLayoutAfterRefresh(void *window, void (^done)(double, const char *)) {
    NSCAssert(NSThread.isMainThread, @"a refresh wait requires the main thread");
    NSScreen *screen = ((NSWindow *)window).screen;
    if (screen == nil) {
        done(0, "the window is on no screen");
        return;
    }
    // The callback of the link runs at a refresh, and the time is the target time of the refresh after it.
    afterNextFrame(screen, done);
}

// On macOS, WebKit enables by default the feature that limits page rendering updates to about 60 fps. One layout
// waits for the next presentation of the app DOM (_doAfterNextPresentationUpdate), so even on a 120 Hz display the
// layout is limited to a 60 Hz cycle and during a drag the screen lags the pointer by two or more cycles. This feature is turned on and off with the feature flag list of WebKit (_WKFeature).
// The list does not change in a process, and each read of it allocates every feature in the WebKit heap of the process, so the
// list is read once for every feature that this file uses: a status watcher reads the window facts for each frame of a region.
static _WKFeature *near60;
// The feature AllowMultipleCommitLayerTreePending, which the drawing presentation of the main page turns off.
static _WKFeature *multipleCommits;

static void readFeatures(void) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        for (_WKFeature *feature in [WKPreferences _features]) {
            if ([feature.key isEqualToString:@"PreferPageRenderingUpdatesNear60FPSEnabled"]) near60 = [feature retain];
            if ([feature.key isEqualToString:@"AllowMultipleCommitLayerTreePending"]) multipleCommits = [feature retain];
        }
    });
}

static _WKFeature *near60FPSFeature(void) {
    readFeatures();
    return near60;
}

bool surfaceLayoutRenderAtDisplayRate(void *handle) {
    NSCAssert(NSThread.isMainThread, @"webview configuration requires the UI thread");
    WKWebView *view = (WKWebView *)handle;
    _WKFeature *feature = near60FPSFeature();
    if (!feature) return false;
    [view.configuration.preferences _setEnabled:NO forFeature:feature];
    return true;
}

int surfaceLayoutPrefersNear60FPS(void *handle) {
    WKWebView *view = (WKWebView *)handle;
    _WKFeature *feature = near60FPSFeature();
    if (!feature) return -1;
    return [view.configuration.preferences _isEnabledForFeature:feature] ? 1 : 0;
}

void surfaceLayoutAfterPresentation(void *handle, void (^done)(void)) {
    NSCAssert(NSThread.isMainThread, @"surface presentation requires the UI thread");
    WKWebView *main = (WKWebView *)handle;
    // The app DOM is a separate web view; plugin roots and nested document regions are independent web views.
    // Time at which the presentation check of the DOM drawn by the page was requested. This time and presented measure whether the wait
    // for presentation waits for the update of the frame that was drawn or for the update after it (docs/features.md F92).
    uint64_t request = surfaceLayoutTraceRequested();
    void (^finish)(void) = [[done copy] autorelease];
    [main _doAfterNextPresentationUpdate:^{
        surfaceLayoutTracePresented(request);
        finish();
    }];
}

// The registration of the main page of a window: the page, held weakly because the framework that created the window releases it,
// which can come before the close of its window, and the user content controller of the page, which holds the handler surfaceDrawn
// until the close of the window removes the handler.
@interface SPDrawnPage : NSObject {
    id _page;
}
@property(nonatomic, retain) WKUserContentController *controller;
- (WKWebView *)page;
- (void)setPage:(WKWebView *)page;
@end
@implementation SPDrawnPage
- (WKWebView *)page { return objc_loadWeak(&_page); }
- (void)setPage:(WKWebView *)page { objc_storeWeak(&_page, page); }
- (void)dealloc {
    objc_storeWeak(&_page, nil);
    [_controller release];
    [super dealloc];
}
@end

// The registration of the main page of each registered window, keyed by the window. The close of a window removes it.
static NSMutableDictionary<NSValue *, SPDrawnPage *> *drawnPages;

// Marks a user content controller that holds the handler surfaceDrawn.
static const char drawnHandlerKey;

static WKWebView *drawnPage(void *owner) {
    return [drawnPages[[NSValue valueWithPointer:owner]] page];
}

// Receives the message surfaceDrawn of a main page: its body is the ticket of the preparation whose drawing the rendering
// update of the message shows.
@interface SPDrawnHandler : NSObject <WKScriptMessageHandler>
@end

static void drawnMarked(void *owner, uint64_t ticket);

@implementation SPDrawnHandler
- (void)userContentController:(WKUserContentController *)controller didReceiveScriptMessage:(WKScriptMessage *)message {
    NSValue *owner = nil;
    for (NSValue *window in drawnPages) {
        if ([drawnPages[window] page] == message.webView) owner = window;
    }
    if (!owner) {
        sp_log_error("surface layout", "a drawing notice came from a web view that is no registered main page");
        return;
    }
    id body = message.body;
    if (![body isKindOfClass:NSNumber.class] || [body doubleValue] < 1 || [body doubleValue] != floor([body doubleValue])) {
        sp_log_error("surface layout", "a drawing notice names no preparation ticket");
        return;
    }
    drawnMarked(owner.pointerValue, [body unsignedLongLongValue]);
}
@end

const char *surfaceLayoutWatchDrawn(void *window, void *handle) {
    NSCAssert(NSThread.isMainThread, @"surface layout requires the UI thread");
    WKWebView *main = (WKWebView *)handle;
    NSValue *key = [NSValue valueWithPointer:window];
    WKWebView *registered = [drawnPages[key] page];
    if (registered == main) return NULL;
    if (registered) return "the window already has another main page";
    readFeatures();
    // The drawing presentation judges a presentation update by the order of the drawing notice and the commits of the web
    // content process: with this feature the UI process lets that process begin a rendering update while an earlier commit is
    // still pending, so a notice could precede the commit of an update that does not show the drawing. A WebKit without the
    // feature, such as the one of macOS 15, predates it and starts no rendering update before the UI process received the
    // previous commit, so it keeps that order with nothing to turn off.
    if (multipleCommits) [main.configuration.preferences _setEnabled:NO forFeature:multipleCommits];
    // Web views of one configuration share its controller, which takes one handler of a name; the handler finds the window of each
    // message by its web view.
    WKUserContentController *controller = main.configuration.userContentController;
    if (!objc_getAssociatedObject(controller, &drawnHandlerKey)) {
        [controller addScriptMessageHandler:[[SPDrawnHandler new] autorelease] name:@"surfaceDrawn"];
        objc_setAssociatedObject(controller, &drawnHandlerKey, @YES, OBJC_ASSOCIATION_RETAIN);
    }
    if (!drawnPages) drawnPages = [[NSMutableDictionary alloc] init];
    SPDrawnPage *registration = [[[SPDrawnPage alloc] init] autorelease];
    registration.page = main;
    registration.controller = controller;
    drawnPages[key] = registration;
    return NULL;
}

// SPDrawnWait is the drawing presentation of one preparation of a window. Its chain keeps one presentation update callback of
// the main page outstanding from the start of the preparation: a callback that runs before the drawing notice of the ticket
// belongs to a rendering update that does not show the drawing and asks again inside the callback, which the UI process runs
// before it lets the web content process begin its next rendering update; the first callback after the notice belongs to the
// rendering update that shows the drawing.
@interface SPDrawnWait : NSObject
@property(nonatomic, assign) void *owner;
@property(nonatomic, assign) uint64_t ticket;
// The trace request of the last wait for the presentation, which the presentation answers.
@property(nonatomic, assign) uint64_t traceRequest;
@property(nonatomic, assign) BOOL marked;
@property(nonatomic, assign) BOOL armed;
@property(nonatomic, assign) BOOL presented;
@property(nonatomic, assign) BOOL ended;
@property(nonatomic, copy) NSString *failure;
@property(nonatomic, retain) NSMutableArray<void (^)(const char *)> *dones;
@end
@implementation SPDrawnWait
- (void)dealloc { [_failure release]; [_dones release]; [super dealloc]; }
@end

static NSMutableArray<SPDrawnWait *> *drawnWaits;

static SPDrawnWait *drawnWait(void *owner, uint64_t ticket, BOOL create) {
    for (SPDrawnWait *wait in drawnWaits) {
        if (wait.owner == owner && wait.ticket == ticket) return wait;
    }
    if (!create) return nil;
    SPDrawnWait *wait = [[[SPDrawnWait alloc] init] autorelease];
    wait.owner = owner;
    wait.ticket = ticket;
    wait.dones = [NSMutableArray array];
    if (!drawnWaits) drawnWaits = [[NSMutableArray alloc] init];
    [drawnWaits addObject:wait];
    return wait;
}

// Calls every done of wait with its result. A wait whose transaction ended has no further request and is removed.
static void deliverDrawn(SPDrawnWait *wait) {
    NSArray<void (^)(const char *)> *dones = [[wait.dones copy] autorelease];
    [wait.dones removeAllObjects];
    const char *failure = wait.failure.UTF8String;
    for (void (^done)(const char *) in dones) done(failure);
    if (wait.ended) [drawnWaits removeObject:wait];
}

static void armDrawn(SPDrawnWait *wait);

static void drawnUpdate(SPDrawnWait *wait) {
    wait.armed = NO;
    if (![drawnWaits containsObject:wait]) return;
    if (wait.marked) {
        wait.presented = YES;
        tracePresentation(wait.traceRequest);
        deliverDrawn(wait);
        return;
    }
    // A transaction that ended before its page asked for the presentation of its drawing needs no presentation.
    if (wait.ended && wait.dones.count == 0) {
        [drawnWaits removeObject:wait];
        return;
    }
    armDrawn(wait);
}

static void armDrawn(SPDrawnWait *wait) {
    WKWebView *main = drawnPage(wait.owner);
    if (!main) {
        wait.failure = @"the window has no registered main page";
        deliverDrawn(wait);
        return;
    }
    wait.armed = YES;
    // WebKit runs the callback at once when the page has no running web content process; a callback inside this call is that
    // case, and the chain fails instead of asking again without end.
    __block BOOL returned = NO;
    __block BOOL inside = NO;
    [main _doAfterNextPresentationUpdate:^{
        if (!returned) {
            inside = YES;
            return;
        }
        drawnUpdate(wait);
    }];
    returned = YES;
    if (inside) {
        wait.armed = NO;
        wait.failure = @"the main page has no running web content process";
        deliverDrawn(wait);
    }
}

// Starts the chain of the preparation ticket of owner when owner has a registered main page; a wait of an earlier preparation of
// owner that no request waits for ends.
static void startDrawn(void *owner, uint64_t ticket) {
    if (!drawnPage(owner)) return;
    for (SPDrawnWait *wait in [[drawnWaits copy] autorelease]) {
        if (wait.owner == owner && wait.ticket != ticket && wait.dones.count == 0) [drawnWaits removeObject:wait];
    }
    SPDrawnWait *wait = drawnWait(owner, ticket, YES);
    if (!wait.armed && !wait.presented) armDrawn(wait);
}

// Ends the chains of owner with its transaction; a chain that a request waits for continues until the drawing presents.
static void endDrawn(void *owner) {
    for (SPDrawnWait *wait in [[drawnWaits copy] autorelease]) {
        if (wait.owner != owner) continue;
        wait.ended = YES;
        if (wait.dones.count == 0) [drawnWaits removeObject:wait];
    }
}

static void drawnMarked(void *owner, uint64_t ticket) {
    // A notice that comes after its transaction ended, before the page asked for the presentation, is kept for that request.
    drawnWait(owner, ticket, YES).marked = YES;
    SPWindowLayout *layout = layoutOf(owner);
    if (layout.preparation == ticket) layout.presenting = YES;
}

// Removes the registration of the main page of a closing window and its waits; a request that waits fails.
static void forgetDrawnPage(void *window) {
    NSValue *key = [NSValue valueWithPointer:window];
    SPDrawnPage *registration = [[drawnPages[key] retain] autorelease];
    if (!registration) return;
    [drawnPages removeObjectForKey:key];
    // The controller holds the handler until it is removed, and WebKit keeps a controller with a handler, so the handler of the
    // controller of the closing window is removed when no other registered window shares that controller.
    WKUserContentController *controller = registration.controller;
    BOOL shared = NO;
    for (SPDrawnPage *other in drawnPages.allValues) {
        if (other.controller == controller) shared = YES;
    }
    if (!shared) {
        [controller removeScriptMessageHandlerForName:@"surfaceDrawn"];
        objc_setAssociatedObject(controller, &drawnHandlerKey, nil, OBJC_ASSOCIATION_RETAIN);
    }
    for (SPDrawnWait *wait in [[drawnWaits copy] autorelease]) {
        if (wait.owner != window) continue;
        wait.ended = YES;
        wait.failure = @"the window closed before the drawing presented";
        deliverDrawn(wait);
        [drawnWaits removeObject:wait];
    }
}

void surfaceLayoutAfterDrawn(void *window, uint64_t ticket, void (^done)(const char *error)) {
    NSCAssert(NSThread.isMainThread, @"surface layout requires the UI thread");
    if (!drawnPage(window)) {
        done("the window has no registered main page");
        return;
    }
    SPDrawnWait *wait = drawnWait(window, ticket, YES);
    // A drawing that already presented answers from that presentation, so it records no new request.
    if (wait.presented || wait.failure) {
        done(wait.failure.UTF8String);
        return;
    }
    wait.traceRequest = traceRequest(ticket);
    [wait.dones addObject:[[done copy] autorelease]];
    if (!wait.armed) armDrawn(wait);
}

// Returns whether a change of the window owner can reach the screen only later: while the hold is open, no change of any window
// reaches the screen, and the waiting preparations of a window lie inside its open transaction.
static bool layoutOpen(void *owner) {
    return holdOpen || layoutOf(owner) != nil || starting[[NSValue valueWithPointer:owner]] != nil;
}

// Runs done after every shown modal has presented. A modal is the only web view placed directly in the content view
// beside the composition; a surface's web views live inside it and render independently of this wait. A shown modal
// starts drawing when it becomes visible, and the presentation of the content of the window says nothing about it.
static void afterModalsPresented(NSWindow *window, void (^done)(void)) {
    dispatch_group_t group = dispatch_group_create();
    BOOL waiting = NO;
    for (NSView *view in window.contentView.subviews) {
        if (![view isKindOfClass:WKWebView.class] || view.isHiddenOrHasHiddenAncestor) continue;
        waiting = YES;
        dispatch_group_enter(group);
        [(WKWebView *)view _doAfterNextPresentationUpdate:^{ dispatch_group_leave(group); }];
    }
    if (waiting) dispatch_group_notify(group, dispatch_get_main_queue(), done);
    else done();
    dispatch_release(group);
}

static void settle(NSWindow *window, surfaceLayoutPresent present, SPSettleWait *wait, void (^done)(double, const char *)) {
    if (layoutOpen(window)) {
        wait.stage = @"transaction";
        SPSettleRequest *request = [[SPSettleRequest new] autorelease];
        request.window = window;
        request.present = present;
        request.done = done;
        request.wait = wait;
        if (!settling) settling = [[NSMutableArray alloc] init];
        [settling addObject:request];
        return;
    }
    surfaceLayoutPresent again = [[present copy] autorelease];
    void (^finish)(double, const char *) = [[done copy] autorelease];
    [window retain];
    [wait retain];
    wait.stage = @"presentation";
    present(^(const char *error) {
        if (error) {
            finish(0, error);
            [window release];
            [wait release];
            return;
        }
        wait.stage = @"modals";
        afterModalsPresented(window, ^{
            // When a new transaction opened while waiting for presentation, the wait starts again from the settlement of that transaction.
            if (layoutOpen(window)) {
                settle(window, again, wait, finish);
            } else {
                // A window that waits for its reveal shows nothing, so the screen that shows its state is the frame after the reveal.
                wait.stage = @"reveal";
                sp_window_after_reveal(window, ^{
                    wait.stage = @"frame";
                    afterNextFrame(window.screen, finish);
                });
            }
            [window release];
            [wait release];
        });
    });
}

static void releaseSettled(void) {
    for (SPSettleRequest *request in [[settling copy] autorelease]) {
        if (layoutOpen(request.window)) continue;
        [[request retain] autorelease];
        [settling removeObjectIdenticalTo:request];
        settle(request.window, request.present, request.wait, request.done);
    }
}

surfaceLayoutPresent surfaceLayoutMainPresentation(void *handle) {
    WKWebView *main = (WKWebView *)handle;
    return [[^(void (^presented)(const char *)) {
        [main evaluateJavaScript:@"void document.documentElement.offsetWidth" completionHandler:^(id value, NSError *error) {
            if (error) {
                sp_log_error("surface settle", [NSString stringWithFormat:@"DOM completion failed: %@", error.localizedDescription].UTF8String);
                presented(error.localizedDescription.UTF8String);
                return;
            }
            // DOM evaluation only finishes layout. The web content process must commit the rendering of that DOM before it appears on the screen.
            [main _doAfterNextPresentationUpdate:^{ presented(NULL); }];
        }];
    } copy] autorelease];
}

void surfaceLayoutAfterSettled(void *window, surfaceLayoutPresent present, void (^done)(double, const char *)) {
    NSCAssert(NSThread.isMainThread, @"surface presentation requires the UI thread");
    if (injectSettledFailure) {
        injectSettledFailure = false;
        done(0, "injected native presentation failure");
        return;
    }
    if (!window) {
        done(0, "the settled wait has no window");
        return;
    }
    if (!present) {
        done(0, "the settled wait has no presentation block");
        return;
    }
    SPSettleWait *wait = [[SPSettleWait new] autorelease];
    wait.window = ((NSWindow *)window).windowNumber;
    wait.started = CACurrentMediaTime();
    if (!settleWaits) settleWaits = [[NSMutableArray alloc] init];
    [settleWaits addObject:wait];
    void (^answer)(double, const char *) = [[done copy] autorelease];
    settle((NSWindow *)window, present, wait, ^(double displayed, const char *error) {
        [settleWaits removeObjectIdenticalTo:wait];
        answer(displayed, error);
    });
}

char *surfaceLayoutSettleState(void) {
    NSCAssert(NSThread.isMainThread, @"the settle state belongs to the UI thread");
    double now = CACurrentMediaTime();
    NSMutableArray *open = [NSMutableArray array];
    for (SPWindowLayout *layout in layouts.allValues) {
        NSUInteger pending = 0;
        for (SPViewJoin *join in layout.joins) if (!join.resolved) pending++;
        [open addObject:@{
            @"window": @(((NSWindow *)layout.owner).windowNumber), @"ticket": @(layout.preparation),
            @"committing": @(layout.committing), @"joins": @(layout.joins.count), @"unresolved": @(pending),
            @"waiting": @(layout.waiting.count),
        }];
    }
    NSMutableArray *waits = [NSMutableArray array];
    for (SPSettleWait *wait in settleWaits) {
        [waits addObject:@{ @"window": @(wait.window), @"stage": wait.stage ?: @"start", @"ms": @((now - wait.started) * 1000) }];
    }
    NSString *refusal = nil;
    NSData *data = sp_json_data(@{ @"holdOpen": @(holdOpen), @"layouts": open, @"waits": waits }, 0, &refusal);
    if (!data) data = sp_json_data(@{ @"error": [NSString stringWithFormat:@"the settle state is not JSON: %@", refusal] }, 0, NULL);
    char *text = malloc(data.length + 1);
    memcpy(text, data.bytes, data.length);
    text[data.length] = 0;
    return text;
}

void surfaceLayoutInjectSettledFailure(void) {
    NSCAssert(NSThread.isMainThread, @"surface presentation failure injection requires the UI thread");
    injectSettledFailure = true;
}

// SPStartCommit commits the start transaction at the next presentation update after the read of the new page finishes,
// and releases itself. This is the same time at which window_reveal.m reveals a new window. When a new preparation of
// the same window took over the transaction in the meantime, the ticket changed, so SPStartCommit does not commit and the presentation of that preparation commits.
@interface SPStartCommit : NSObject {
    WKWebView *_webview;
    void *_owner;
    uint64_t _ticket;
    BOOL _started;
}
- (instancetype)initWithWebview:(WKWebView *)webview owner:(void *)owner ticket:(uint64_t)ticket;
@end

@implementation SPStartCommit

- (instancetype)initWithWebview:(WKWebView *)webview owner:(void *)owner ticket:(uint64_t)ticket {
    if ((self = [super init])) {
        _webview = [webview retain];
        _owner = owner;
        _ticket = ticket;
        // The start document is requested during the read of the new page, so the read has already started.
        _started = webview.loading;
    }
    return self;
}

- (void)start {
    if (!_webview.loading) {
        [self commitAfterPresentation];
        return;
    }
    sp_observe_key_path("surface_layout.loading", SP_OBSERVE_RECORD, _webview, self, @"loading", 0, NULL);
}

- (void)observeValueForKeyPath:(NSString *)keyPath ofObject:(id)object change:(NSDictionary *)change context:(void *)context {
    sp_observe_delivered("surface_layout.loading");
    if (_webview.loading) {
        _started = YES;
        return;
    }
    if (!_started) return;
    [_webview removeObserver:self forKeyPath:@"loading"];
    [self commitAfterPresentation];
}

- (void)commitAfterPresentation {
    [_webview _doAfterNextPresentationUpdate:^{
        commitLayout(self->_owner, self->_ticket, SURFACE_LAYOUT_COMMIT_START);
        [self release];
    }];
}

- (void)dealloc {
    [_webview release];
    [super dealloc];
}

@end

void surfaceLayoutStartPage(void *owner, uint64_t ticket, double height, void (^ready)(const char *failure)) {
    NSCAssert(NSThread.isMainThread, @"surface layout requires the UI thread");
    NSWindow *window = (NSWindow *)owner;
    WKWebView *main = (WKWebView *)sp_window_main_webview(window);
    if (main == nil) {
        ready("the start title bar needs a registered main webview");
        return;
    }
    char *failure = NULL;
    // A window that is not visible has no previous page. A new window is transparent until the first page presents (window_reveal.h).
    if (!window.isVisible || window.alphaValue == 0) {
        bool set = windowSetTitlebarHeight(window, height, &failure);
        ready(set ? NULL : failure);
        free(failure);
        return;
    }
    void (^finish)(const char *) = [[ready copy] autorelease];
    [main retain];
    surfaceLayoutBegin(owner, ticket, ^(int allowed) {
        if (!allowed) {
            finish("the window closed before the start transaction began");
            [main release];
            return;
        }
        char *problem = NULL;
        if (!windowSetTitlebarHeight(window, height, &problem)) {
            surfaceLayoutCancel(owner);
            finish(problem);
            free(problem);
            [main release];
            return;
        }
        // The observer releases itself when it commits.
        [[[SPStartCommit alloc] initWithWebview:main owner:owner ticket:ticket] start];
        finish(NULL);
        [main release];
    });
}

void surfaceLayoutViewFrameChanged(void *owner, void *handle) {
    NSCAssert(NSThread.isMainThread, @"surface layout requires the UI thread");
    WKWebView *view = (WKWebView *)handle;
    SPWindowLayout *layout = layoutOf(owner);
    if (!view || !layout || layout.committing) return;
    SPFrameDraw *draw = [[[SPFrameDraw alloc] init] autorelease];
    draw.waiters = [NSMutableArray array];
    [layout.frameDraws setObject:draw forKey:view];
    [view _doAfterNextPresentationUpdate:^{
        draw.presented = YES;
        NSArray *waiters = [[draw.waiters copy] autorelease];
        [draw.waiters removeAllObjects];
        for (void (^waiter)(void) in waiters) waiter();
    }];
}

void surfaceLayoutViewShownChanged(void *owner, void *handle) {
    NSCAssert(NSThread.isMainThread, @"surface layout requires the UI thread");
    SPWindowLayout *layout = layoutOf(owner);
    if (handle && layout) [layout.frameDraws removeObjectForKey:(WKWebView *)handle];
}

// Joins the view webview to the open layout transaction of owner. The commit waits until the view presents or its join ends: the
// frame draw of the view when a preparation of the transaction changed its frame, else the next presentation of the view.
bool surfaceLayoutJoinViewEnds(void *owner, uint64_t ticket, void *handle, void (^presented)(void), void (^ended)(const char *reason)) {
    NSCAssert(NSThread.isMainThread, @"surface layout requires the UI thread");
    WKWebView *view = (WKWebView *)handle;
    SPWindowLayout *layout = layoutOf(owner);
    if (!view || !layout || ticket != layout.preparation || layout.committing) return false;
    SPViewJoin *join = [[[SPViewJoin alloc] init] autorelease];
    join.owner = owner;
    join.view = view;
    join.ended = ended;
    [layout.joins addObject:join];
    void (^finish)(void) = [[presented copy] autorelease];
    void (^done)(void) = ^{
        if (!detachViewJoin(join)) return;
        if (finish) finish();
        finishDeferredCommit(owner, SURFACE_LAYOUT_COMMIT_VIEW_JOIN);
    };
    SPFrameDraw *draw = [layout.frameDraws objectForKey:view];
    if (!draw) {
        [view _doAfterNextPresentationUpdate:done];
    } else if (draw.presented) {
        // The join ends in a later turn, as one that WebKit answers does, so the caller has recorded the join first.
        dispatch_async(dispatch_get_main_queue(), done);
    } else {
        [draw.waiters addObject:[[done copy] autorelease]];
    }
    return true;
}

bool surfaceLayoutJoinView(void *owner, uint64_t ticket, void *handle, void (^presented)(void)) {
    return surfaceLayoutJoinViewEnds(owner, ticket, handle, presented, nil);
}

// Ends the view wait of the open transaction of owner without a presentation.
bool surfaceLayoutAbandonView(void *owner, void *handle) {
    NSCAssert(NSThread.isMainThread, @"surface layout requires the UI thread");
    SPWindowLayout *layout = layoutOf(owner);
    SPViewJoin *found = nil;
    for (SPViewJoin *join in layout.joins) {
        if ((void *)join.view == handle) { found = join; break; }
    }
    if (!found) return false;
    detachViewJoin(found);
    finishDeferredCommit(owner, SURFACE_LAYOUT_COMMIT_VIEW_ABANDON);
    return true;
}

void surfaceLayoutViewClosed(void *handle) {
    NSCAssert(NSThread.isMainThread, @"surface layout requires the UI thread");
    if (!handle) return;
    for (SPWindowLayout *layout in [[layouts.allValues copy] autorelease]) {
        BOOL ended = NO;
        for (SPViewJoin *join in [[layout.joins copy] autorelease]) {
            if ((void *)join.view != handle || !detachViewJoin(join)) continue;
            ended = YES;
            if (join.ended) join.ended("closed");
        }
        if (ended) finishDeferredCommit(layout.owner, SURFACE_LAYOUT_COMMIT_VIEW_ABANDON);
    }
}

size_t surfaceLayoutViewJoinCount(void *owner) {
    return layoutOf(owner).joins.count;
}
