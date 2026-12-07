// Checks that the app DOM presentation wait excludes independent webviews and that a layout transaction can join a
// resized plugin root webview. A busy document must not block the app DOM layout. The check does not activate the app.
#import <Cocoa/Cocoa.h>
#include <math.h>
#import <IOSurface/IOSurface.h>
#import <QuartzCore/QuartzCore.h>
#import "surface_layout.h"
#import "event_ring.h"
#import "support/records.h"
#import "capture.h"
#import "image_region.h"
#import "input_inject.h"
#import "input_virtual.h"
#import "support/event_wait.h"
#import "webview_geometry.h"
#import "window_facts.h"
#import "private/webkit.h"
#import "support/surface_view.h"
#import "support/temporary_folder.h"

static int failures = 0;

static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

// Returns the same empty document for every requested address. The host of the address sets the origin. It holds a
// request of the path /hold, which a busy script makes synchronously, so the web process of that script stays busy until
// the check answers it.
@interface SPPageScheme : NSObject <WKURLSchemeHandler>
@property(retain) id<WKURLSchemeTask> held;
- (void)answerHeld;
@end
@implementation SPPageScheme
- (void)webView:(WKWebView *)view startURLSchemeTask:(id<WKURLSchemeTask>)task {
    if ([task.request.URL.path isEqualToString:@"/hold"]) {
        self.held = task;
        return;
    }
    NSData *body = [@"<!doctype html><body style='margin:0'></body>" dataUsingEncoding:NSUTF8StringEncoding];
    NSURLResponse *response = [[[NSURLResponse alloc] initWithURL:task.request.URL MIMEType:@"text/html"
        expectedContentLength:(NSInteger)body.length textEncodingName:@"utf-8"] autorelease];
    [task didReceiveResponse:response];
    [task didReceiveData:body];
    [task didFinish];
}
- (void)webView:(WKWebView *)view stopURLSchemeTask:(id<WKURLSchemeTask>)task {
    if (task == self.held) self.held = nil;
}
// Answers the held request, which ends the busy script.
- (void)answerHeld {
    id<WKURLSchemeTask> task = [[self.held retain] autorelease];
    self.held = nil;
    NSData *body = [@"released" dataUsingEncoding:NSUTF8StringEncoding];
    NSURLResponse *response = [[[NSURLResponse alloc] initWithURL:task.request.URL MIMEType:@"text/plain"
        expectedContentLength:(NSInteger)body.length textEncodingName:@"utf-8"] autorelease];
    [task didReceiveResponse:response];
    [task didReceiveData:body];
    [task didFinish];
}
- (void)dealloc {
    [_held release];
    [super dealloc];
}
@end

// Counts a fixed number of display refreshes and calls done, when it is set, with the target time (ms) of the last one.
@interface SPFrames : NSObject
@property int left;
@property (copy) void (^done)(double target);
- (void)tick:(CADisplayLink *)link;
@end
@implementation SPFrames
- (void)tick:(CADisplayLink *)link {
    if (--self.left != 0) return;
    // The link releases its target when it is invalidated, so the block is kept until it has run.
    void (^done)(double) = [[self.done retain] autorelease];
    double target = link.targetTimestamp * 1000;
    [link invalidate];
    if (done) done(target);
}
- (void)dealloc {
    [_done release];
    [super dealloc];
}
@end

// Calls done on the main thread after count refreshes of screen.
static SPFrames *afterFrames(NSScreen *screen, int count, void (^done)(double target)) {
    SPFrames *frames = [[SPFrames new] autorelease];
    frames.left = count;
    frames.done = done;
    // A link retains its target until it is invalidated.
    [[screen displayLinkWithTarget:frames selector:@selector(tick:)]
        addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
    return frames;
}

static void waitFrames(NSScreen *screen, int count) {
    SPFrames *frames = [afterFrames(screen, count, nil) retain];
    eventWait([NSString stringWithFormat:@"the display refreshes %d times", count], ^BOOL { return frames.left == 0; });
    [frames release];
}

// Runs the run loop until the next presentation of view that comes after every earlier presentation request of view. A check that
// a callback did not come is made after this marker, so no check of this file decides by time
// (docs/spec/native-surfaces.md#layout-transaction).
static void untilMarker(WKWebView *view) {
    __block BOOL marked = NO;
    surfaceLayoutAfterPresentation(view, ^{ marked = YES; });
    eventWait(@"the presentation of the view after its earlier presentation requests", ^BOOL { return marked; });
}

// A display that finishes while the layout transaction of the window is open does not end the wait. If a newer
// request extends the transaction that an earlier request opened, the commit of the earlier request fails, and the
// wait ends after the newer request commits.
static void checkSettledWaitsForLayout(NSWindow *window, WKWebView *main) {
    __block int order = 0;
    __block int settledAt = 0;
    surfaceLayoutBegin(window, 101, ^(int allowed) {});
    surfaceLayoutAfterSettled(main.window, surfaceLayoutMainPresentation(main), ^(double displayed, const char *error) {
        check(error == NULL, @"a settled layout has no DOM error");
        settledAt = ++order;
    });
    surfaceLayoutBegin(window, 102, ^(int allowed) {});
    check(!surfaceLayoutCommit(window, 101), @"an older request does not commit an extended layout transaction");
    untilMarker(main);
    check(settledAt == 0, @"a presentation inside the open layout transaction does not end the settled wait");
    check(surfaceLayoutCommit(window, 102), @"the newest request commits the layout transaction");
    int committedAt = ++order;
    eventWait(@"the settled wait ends after the layout transaction commits", ^BOOL { return settledAt != 0; });
    check(settledAt > committedAt,
        [NSString stringWithFormat:@"the settled wait ends after the open layout transaction commits (settled %d, committed %d)",
            settledAt, committedAt]);
}

// A web view that holds the completion of its next presentation until the check releases it.
@interface SPHeldPresentation : WKWebView
@property(nonatomic, copy) void (^held)(void);
@end
@implementation SPHeldPresentation
- (void)_doAfterNextPresentationUpdate:(void (^)(void))completion { self.held = completion; }
- (void)dealloc { [_held release]; [super dealloc]; }
@end

// A shown modal is drawn by its own web view, so the settled wait ends after the modal has presented. A hidden modal
// shows nothing and is not waited for.
static void checkSettledWaitsForModal(NSWindow *window, WKWebView *main, WKWebViewConfiguration *configuration) {
    SPHeldPresentation *modal = [[[SPHeldPresentation alloc] initWithFrame:window.contentView.bounds
        configuration:configuration] autorelease];
    [window.contentView addSubview:modal];
    __block BOOL settled = NO;
    surfaceLayoutAfterSettled(main.window, surfaceLayoutMainPresentation(main), ^(double displayed, const char *error) {
        check(error == NULL, @"the settled wait with a shown modal has no error");
        settled = YES;
    });
    eventWait(@"the settled wait ends or asks the shown modal for its presentation", ^BOOL { return settled || modal.held != nil; });
    check(!settled && modal.held != nil, @"the settled wait does not end before a shown modal has presented");
    if (modal.held) modal.held();
    eventWait(@"the settled wait ends after the shown modal presents", ^BOOL { return settled; });
    check(settled, @"the settled wait ends when the shown modal has presented");

    modal.held = nil;
    modal.hidden = YES;
    settled = NO;
    surfaceLayoutAfterSettled(main.window, surfaceLayoutMainPresentation(main), ^(double displayed, const char *error) {
        check(error == NULL, @"the settled wait with a hidden modal has no error");
        settled = YES;
    });
    eventWait(@"the settled wait with a hidden modal ends", ^BOOL { return settled; });
    check(modal.held == nil, @"the settled wait does not ask a hidden modal for its presentation");
    [modal removeFromSuperview];
}

// Notifies when the document load finishes.
@interface SPLoaded : NSObject <WKNavigationDelegate>
@property BOOL finished;
@end
@implementation SPLoaded
- (void)webView:(WKWebView *)view didFinishNavigation:(WKNavigation *)navigation { self.finished = YES; }
@end

static WKWebView *page(NSWindow *window, WKWebViewConfiguration *configuration, NSRect frame, NSString *address) {
    WKWebView *view = [[[WKWebView alloc] initWithFrame:frame configuration:configuration] autorelease];
    [window.contentView addSubview:view];
    SPLoaded *loaded = [[SPLoaded new] autorelease];
    view.navigationDelegate = loaded;
    [view loadRequest:[NSURLRequest requestWithURL:[NSURL URLWithString:address]]];
    eventWait(@"the navigation of the page finishes", ^BOOL { return loaded.finished; });
    view.navigationDelegate = nil;
    return view;
}

static BOOL snapshotShowsMarkerAtX(NSImage *image, CGFloat x) {
    NSRect proposed = NSZeroRect;
    CGImageRef cgImage = [image CGImageForProposedRect:&proposed context:nil hints:nil];
    if (cgImage == NULL || image.size.width <= 0) return NO;
    NSBitmapImageRep *bitmap = [[[NSBitmapImageRep alloc] initWithCGImage:cgImage] autorelease];
    CGFloat scale = bitmap.pixelsWide / image.size.width;
    NSInteger px = (NSInteger)floor(x * scale);
    if (px < 0 || px >= bitmap.pixelsWide) return NO;
    NSInteger markerRows = 0;
    for (NSInteger py = 0; py < bitmap.pixelsHigh; py++) {
        NSColor *color = [[bitmap colorAtX:px y:py] colorUsingColorSpace:NSColorSpace.sRGBColorSpace];
        // WebKit snapshots convert CSS colors when they create the bitmap, so identify the fixture's blue marker by its channel range.
        if (color != nil && color.redComponent < 0.05 && color.greenComponent > 0.35 && color.greenComponent < 0.45
            && color.blueComponent > 0.65 && color.blueComponent < 0.85) markerRows++;
    }
    return markerRows >= (NSInteger)ceil(60 * scale);
}

// Starts a recording of the opened window with one still at each refresh of its display, long enough for every check of this
// file: each check stops it at the state it judges. The start answers once still 0 is written.
static bool startRecording(NSWindow *window, const char *directory, char **error) {
    return sp_capture_start(directory, 1000.0 / window.screen.maximumFramesPerSecond, 0, 4096, 0, error);
}

// A joined plugin root webview presents its resized content while its window transaction remains open, then the
// transaction commits and allows the next layout request to start.
static void checkRootViewResizeJoin(WKWebViewConfiguration *configuration) {
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(120, 520, 400, 200)
        styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    window.animationBehavior = NSWindowAnimationBehaviorNone;
    WKWebView *view = page(window, configuration, NSMakeRect(0, 0, 400, 200), @"sptest://app/root-resize");
    [window orderFrontRegardless];
    __block BOOL installed = NO;
    [view evaluateJavaScript:@"document.head.innerHTML='<style>html,body{margin:0;width:100%;height:100%;overflow:hidden}#marker{position:fixed;right:0;top:20px;width:8px;height:80px;background:rgb(0,80,180)}</style>';document.body.innerHTML='<div id=marker></div>'"
        completionHandler:^(id value, NSError *error) {
            check(error == nil, @"the root resize fixture installs a right-anchored marker"); installed = YES;
        }];
    eventWait(@"the root resize fixture installs its marker", ^BOOL { return installed; });
    __block BOOL fixtureStateRead = NO;
    [view evaluateJavaScript:@"({viewport:[innerWidth,innerHeight],marker:(()=>{const r=document.querySelector('#marker').getBoundingClientRect(),s=getComputedStyle(document.querySelector('#marker'));return {rect:[r.x,r.y,r.width,r.height],background:s.backgroundColor}})()})"
        completionHandler:^(id value, NSError *error) {
            NSDictionary *state = [value isKindOfClass:NSDictionary.class] ? value : @{};
            NSDictionary *marker = [state[@"marker"] isKindOfClass:NSDictionary.class] ? state[@"marker"] : @{};
            check(error == nil && [state[@"viewport"] isEqual:@[@400, @200]]
                    && [marker[@"rect"] isEqual:@[@392, @20, @8, @80]]
                    && [marker[@"background"] isEqual:@"rgb(0, 80, 180)"],
                [NSString stringWithFormat:@"the root resize fixture reports its expected viewport and marker geometry (%@, %@)", value, error]);
            fixtureStateRead = YES;
        }];
    eventWait(@"the script reads the state of the root resize fixture", ^BOOL { return fixtureStateRead; });
    __block BOOL initialPresented = NO;
    surfaceLayoutAfterPresentation(view, ^{ initialPresented = YES; });
    eventWait(@"the root view presents", ^BOOL { return initialPresented; });
    __block BOOL initialSnapshotFinished = NO;
    __block BOOL initialPixels = NO;
    WKSnapshotConfiguration *initialSnapshotConfiguration = [[[WKSnapshotConfiguration alloc] init] autorelease];
    [view takeSnapshotWithConfiguration:initialSnapshotConfiguration completionHandler:^(NSImage *image, NSError *error) {
        check(error == nil && image != nil, @"the initial root snapshot completes");
        initialPixels = error == nil && image != nil && snapshotShowsMarkerAtX(image, 396);
        initialSnapshotFinished = YES;
    }];
    eventWait(@"the snapshot of the root view before the resize finishes", ^BOOL { return initialSnapshotFinished; });
    check(initialPixels, @"the initial root snapshot contains the marker at its original right edge");

    __block BOOL presented = NO;
    __block BOOL blockedAtPresentation = NO;
    __block BOOL blockedDuringSnapshot = NO;
    __block BOOL resizedPixels = NO;
    surfaceLayoutBegin(window, 309, ^(int allowed) { check(allowed, @"the root resize transaction starts"); });
    NSRect resizedFrame = view.frame;
    resizedFrame.size.width = 320;
    view.frame = resizedFrame;
    check(surfaceLayoutJoinView(window, 309, view, ^{
        blockedAtPresentation = surfaceLayoutIsPreparing(window);
        __block BOOL snapshotFinished = NO;
        WKSnapshotConfiguration *snapshotConfiguration = [[[WKSnapshotConfiguration alloc] init] autorelease];
        snapshotConfiguration.afterScreenUpdates = NO;
        [view takeSnapshotWithConfiguration:snapshotConfiguration
            completionHandler:^(NSImage *image, NSError *error) {
                check(error == nil && image != nil,
                    [NSString stringWithFormat:@"the joined root snapshot completes before commit (%@)", error]);
                blockedDuringSnapshot = surfaceLayoutIsPreparing(window);
                resizedPixels = error == nil && image != nil && snapshotShowsMarkerAtX(image, 316);
                snapshotFinished = YES;
            }];
        eventWait(@"the snapshot of the resized root view finishes", ^BOOL { return snapshotFinished; });
        presented = YES;
    }), @"the resized root view joins its open layout transaction");
    BOOL deferred = surfaceLayoutCommit(window, 309);
    check(deferred, @"the root resize commit defers until its presentation callback");
    check(surfaceLayoutIsPreparing(window), @"the root resize transaction stays open for resized root pixels");
    if (deferred) eventWait(@"the resized root presents and its transaction commits", ^BOOL {
        return presented && !surfaceLayoutIsPreparing(window);
    });
    surfaceLayoutCancel(window);
    check(blockedAtPresentation, @"the resized root pixels arrive before the transaction commits");
    check(blockedDuringSnapshot, @"the transaction stays open while the resized snapshot completes");
    check(resizedPixels, @"the joined snapshot contains the marker at the resized right edge");
    [window close];
    [window release];
}

// A layout transaction that joins a view waits for the view's presentation before it commits. The transaction of another
// owner does not wait for that commit. An end without presentation (surfaceLayoutAbandonView) releases the deferred
// commit, and a presentation that comes after the abandon is not reported.
static void checkViewJoin(WKWebViewConfiguration *configuration) {
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(120, 520, 400, 200)
        styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    window.animationBehavior = NSWindowAnimationBehaviorNone;
    WKWebView *view = page(window, configuration, NSMakeRect(0, 0, 400, 200), @"sptest://app/view-join");
    [window orderFrontRegardless];
    int otherOwner = 0;
    __block int presented = 0;
    __block BOOL otherStarted = NO;
    check(!surfaceLayoutJoinView(window, 301, view, ^{ presented++; }), @"a view join needs an open transaction of its ticket");
    surfaceLayoutBegin(window, 301, ^(int allowed) {});
    check(surfaceLayoutJoinView(window, 301, view, ^{ presented++; }), @"a view joins the open transaction");
    check(surfaceLayoutViewJoinCount(window) == 1, @"the transaction counts the joined view");
    surfaceLayoutBegin(&otherOwner, 302, ^(int allowed) { otherStarted = allowed; });
    check(otherStarted, @"a transaction of another window starts while the transaction of the window is open");
    BOOL committed = surfaceLayoutCommit(window, 301);
    check(committed, @"the transaction with a joined view commits");
    if (committed) eventWait(@"the joined view presents", ^BOOL { return presented != 0; });
    check(presented == 1, @"the joined view reports its presentation once");
    check(surfaceLayoutCommit(&otherOwner, 302), @"the transaction of the other window commits");

    otherStarted = NO;
    surfaceLayoutBegin(window, 303, ^(int allowed) {});
    check(surfaceLayoutJoinView(window, 303, view, ^{ presented++; }), @"the view joins the next transaction");
    check(surfaceLayoutCommit(window, 303), @"the transaction joined to the view commits");
    surfaceLayoutBegin(&otherOwner, 304, ^(int allowed) { otherStarted = allowed; });
    check(otherStarted, @"a transaction of another window starts while the commit waits for a joined view");
    check(surfaceLayoutAbandonView(window, view), @"the abandon ends the view wait");
    check(!surfaceLayoutAbandonView(window, view), @"a second abandon of the view has no join to end");
    untilMarker(view);
    check(presented == 1, @"a presentation after the abandon is not reported");
    check(surfaceLayoutCommit(&otherOwner, 304), @"the transaction after the abandon commits");

    __block BOOL replacementStarted = NO;
    surfaceLayoutBegin(window, 305, ^(int allowed) { check(allowed, @"the ticket-scoped cancellation fixture starts its original ticket"); });
    check(surfaceLayoutJoinView(window, 305, view, ^{}), @"the ticket-scoped cancellation fixture joins its view");
    check(surfaceLayoutCommit(window, 305), @"the original ticket waits for its joined view");
    surfaceLayoutBegin(window, 306, ^(int allowed) { replacementStarted = allowed; });
    check(!replacementStarted, @"the replacement ticket waits for the original joined view");
    check(surfaceLayoutAbandonView(window, view), @"abandoning the original ticket releases its last join");
    surfaceLayoutCancelTicket(window, 305);
    eventWait(@"the replacement ticket starts in the turn after the end of the original transaction", ^BOOL { return replacementStarted; });
    check(replacementStarted && surfaceLayoutCommit(window, 306),
        @"cancelling the original ticket after abandonment preserves the replacement ticket");

    surfaceLayoutBegin(window, 307, ^(int allowed) { check(allowed, @"the preparation replacement starts its older ticket"); });
    surfaceLayoutBegin(window, 308, ^(int allowed) { check(allowed, @"the preparation replacement starts its newer ticket"); });
    surfaceLayoutCancelTicket(window, 307);
    check(surfaceLayoutCommit(window, 308), @"cancelling a superseded ticket leaves the active preparation open");

    __block BOOL afterActiveCancelStarted = NO;
    __block int canceledJoinPresented = 0;
    surfaceLayoutBegin(window, 309, ^(int allowed) { check(allowed, @"the active ticket cancellation fixture starts"); });
    check(surfaceLayoutJoinView(window, 309, view, ^{ canceledJoinPresented++; }),
        @"the active ticket cancellation fixture joins its view");
    check(surfaceLayoutCommit(window, 309), @"the active ticket cancellation fixture defers its commit");
    surfaceLayoutBegin(&otherOwner, 310, ^(int allowed) { afterActiveCancelStarted = allowed; });
    check(afterActiveCancelStarted, @"another owner does not wait for the joined view of the ticket");
    surfaceLayoutCancelTicket(window, 309);
    check(surfaceLayoutViewJoinCount(window) == 0, @"canceling the exact open ticket releases its joined wait");
    check(surfaceLayoutCommit(&otherOwner, 310), @"the owner after the canceled active ticket commits");
    untilMarker(view);
    check(canceledJoinPresented == 0, @"the canceled active ticket does not report a later presentation");

    // The check leaves no transaction of its owners behind for the next check, whatever its outcome.
    surfaceLayoutCancel(window);
    surfaceLayoutCancel(&otherOwner);
    [window close];
    [window release];
}

// Each window owns its transaction: a cancel of one ticket of a window refuses only that waiting request of the window, and no
// owner waits for another (docs/spec/native-surfaces.md#layout-transaction).
static void checkQueuedTicketCancel(WKWebViewConfiguration *configuration) {
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(120, 520, 400, 200)
        styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    WKWebView *view = page(window, configuration, NSMakeRect(0, 0, 400, 200), @"sptest://app/ticket-cancel");
    [window orderFrontRegardless];
    int activeOwner = 0, otherOwner = 0;
    __block int canceledAllowed = -1;
    __block BOOL targetTicketStarted = NO;
    __block BOOL otherOwnerStarted = NO;
    surfaceLayoutBegin(&activeOwner, 401, ^(int allowed) { check(allowed, @"the cancellation fixture starts the other owner"); });
    surfaceLayoutBegin(window, 400, ^(int allowed) { check(allowed, @"the cancellation fixture starts its window"); });
    check(surfaceLayoutJoinView(window, 400, view, ^{}), @"the cancellation fixture joins its view");
    check(surfaceLayoutCommit(window, 400), @"the cancellation fixture waits for its joined view");
    surfaceLayoutBegin(window, 402, ^(int allowed) { canceledAllowed = allowed; });
    surfaceLayoutBegin(window, 403, ^(int allowed) { targetTicketStarted = allowed; });
    surfaceLayoutBegin(&otherOwner, 404, ^(int allowed) { otherOwnerStarted = allowed; });
    check(otherOwnerStarted, @"an owner starts at once while other owners hold transactions");
    surfaceLayoutCancelTicket(window, 402);
    check(canceledAllowed == 0, @"canceling a waiting exact ticket resolves that request as denied");
    check(!targetTicketStarted, @"the other waiting ticket of the window waits for the deferred commit of its window");
    check(surfaceLayoutAbandonView(window, view), @"the abandon ends the deferred commit of the window");
    check(!targetTicketStarted, @"the preserved ticket of the window does not start in the turn of the end of its deferred commit");
    eventWait(@"the preserved ticket of the window starts after its deferred commit ends", ^BOOL { return targetTicketStarted; });
    check(surfaceLayoutCommit(window, 403), @"the preserved ticket of the canceled owner commits");
    check(surfaceLayoutCommit(&activeOwner, 401), @"the other owner commits");
    check(surfaceLayoutCommit(&otherOwner, 404), @"the third owner commits");
    // The check leaves no transaction of its owners behind for the next check, whatever its outcome.
    surfaceLayoutAbandonView(window, view);
    surfaceLayoutCancel(window);
    surfaceLayoutCancel(&activeOwner);
    surfaceLayoutCancel(&otherOwner);
    [window close];
    [window release];
}

// Records the rendering updates of a page: the page posts the number of each update to the handler frames from its animation
// frame, and the negative number of the update in which it posts a drawing notice.
@interface SPUpdates : NSObject <WKScriptMessageHandler>
@property long last;
@property long marked;
@end
@implementation SPUpdates
- (void)userContentController:(WKUserContentController *)controller didReceiveScriptMessage:(WKScriptMessage *)message {
    long value = [message.body longValue];
    if (value < 0) self.marked = -value;
    else self.last = value;
}
@end

// The drawing presentation of a preparation (docs/spec/native-surfaces.md#drawing-presentation) ends in the application of the
// commit of the first rendering update that shows the drawing: neither at an earlier commit, when the wait was asked before the
// page drew, nor at a later one, when it was asked after that rendering update had begun. The page numbers its rendering updates
// from its animation frames, so each check reads the update of the end without a time.
static void checkDrawnPresentation(WKWebViewConfiguration *configuration) {
    configuration.userContentController = [[WKUserContentController new] autorelease];
    SPUpdates *updates = [[SPUpdates new] autorelease];
    [configuration.userContentController addScriptMessageHandler:updates name:@"frames"];
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(120, 520, 400, 200)
        styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    WKWebView *view = page(window, configuration, NSMakeRect(0, 0, 400, 200), @"sptest://app/drawn");
    [window orderFrontRegardless];
    const char *watched = surfaceLayoutWatchDrawn(window, view);
    check(watched == NULL, [NSString stringWithFormat:@"the main page registers for the drawing presentation: %s", watched ?: "registered"]);
    check(surfaceLayoutWatchDrawn(window, view) == NULL, @"a second registration of the same main page does nothing");
    [view evaluateJavaScript:@"window.update = 0; const tick = () => { if (window.stopped) return; window.update += 1; webkit.messageHandlers.frames.postMessage(window.update);"
        " requestAnimationFrame(tick); }; requestAnimationFrame(tick);" completionHandler:nil];
    eventWait(@"the page counts its rendering updates", ^BOOL { return updates.last > 2; });
    // The page draws the preparation and names it in the animation frame of the next rendering update. It posts the drawing notice
    // before the number of the update, and the messages of a page arrive in their order, so a check that has read the number has
    // also delivered the notice: a preparation that the check starts then arrives after the notice.
    NSString *(^draw)(uint64_t, NSString *) = ^NSString *(uint64_t ticket, NSString *color) {
        return [NSString stringWithFormat:@"document.body.style.background = '%@'; requestAnimationFrame(() => {"
            " webkit.messageHandlers.surfaceDrawn.postMessage(%llu); webkit.messageHandlers.frames.postMessage(-window.update); });",
            color, ticket];
    };

    // The wait is asked when the drawing notice arrives, after the rendering update of the drawing began.
    __block long endedAt = 0;
    __block BOOL failed = NO;
    updates.marked = 0;
    surfaceLayoutBegin(window, 601, ^(int allowed) { check(allowed, @"the first drawing fixture starts"); });
    [view evaluateJavaScript:draw(601, @"rgb(10, 20, 30)") completionHandler:nil];
    eventWait(@"the page names the first drawing", ^BOOL { return updates.marked > 0; });
    long markedAt = updates.marked;
    surfaceLayoutAfterDrawn(window, 601, ^(const char *error) { failed = error != NULL; endedAt = updates.last; });
    eventWait(@"the first drawing presents", ^BOOL { return endedAt > 0; });
    check(!failed, @"the drawing presentation that is asked after its rendering update began succeeds");
    check(endedAt == markedAt, [NSString stringWithFormat:@"the drawing presentation that is asked after its rendering update began ends"
        " in that update (%ld), not in a later one (%ld)", markedAt, endedAt]);
    check(surfaceLayoutCommit(window, 601), @"the first drawing fixture commits");

    // A wait asked after its drawing presented ends from that presentation and records no new request, so the trace keeps the
    // request that the presentation answered (F1953).
    endedAt = 0;
    updates.marked = 0;
    surfaceLayoutTraceStart();
    surfaceLayoutBegin(window, 603, ^(int allowed) { check(allowed, @"the traced drawing fixture starts"); });
    [view evaluateJavaScript:draw(603, @"rgb(20, 10, 30)") completionHandler:nil];
    eventWait(@"the page names the traced drawing", ^BOOL { return updates.marked > 0; });
    surfaceLayoutAfterDrawn(window, 603, ^(const char *error) { failed = error != NULL; endedAt = updates.last; });
    eventWait(@"the traced drawing presents", ^BOOL { return endedAt > 0; });
    __block BOOL answeredAgain = NO;
    surfaceLayoutAfterDrawn(window, 603, ^(const char *error) { answeredAgain = error == NULL; });
    check(answeredAgain, @"a wait asked after its drawing presented ends at once");
    check(surfaceLayoutCommit(window, 603), @"the traced drawing fixture commits");
    double drawnTrace[2 * SURFACE_LAYOUT_TRACE_STAGES];
    size_t drawnTraced = surfaceLayoutTraceStop(drawnTrace, 2 * SURFACE_LAYOUT_TRACE_STAGES);
    check(drawnTraced == 1 && drawnTrace[0] == 603 && !isnan(drawnTrace[2]) && drawnTrace[4] <= drawnTrace[2],
        [NSString stringWithFormat:@"a second wait of a presented drawing keeps the request before its presentation (%zu records: "
            "ticket %.0f, requested %.3f, presented %.3f)", drawnTraced, drawnTrace[0], drawnTrace[4], drawnTrace[2]]);

    // The wait is asked before the page draws, while rendering updates without the drawing commit.
    endedAt = 0;
    updates.marked = 0;
    __block long markedBefore = -1;
    surfaceLayoutBegin(window, 602, ^(int allowed) { check(allowed, @"the second drawing fixture starts"); });
    surfaceLayoutAfterDrawn(window, 602, ^(const char *error) { failed = error != NULL; markedBefore = updates.marked; endedAt = updates.last; });
    long asked = updates.last;
    eventWait(@"the page renders two updates without the drawing", ^BOOL { return updates.last >= asked + 2; });
    check(endedAt == 0, @"the drawing presentation does not end at an update before the drawing");
    [view evaluateJavaScript:draw(602, @"rgb(30, 20, 10)") completionHandler:nil];
    eventWait(@"the second drawing presents", ^BOOL { return endedAt > 0; });
    check(!failed, @"the drawing presentation that is asked before the drawing succeeds");
    check(markedBefore > 0 && endedAt == markedBefore, [NSString stringWithFormat:@"the drawing presentation that is asked before the"
        " drawing ends in the update that names it (%ld), at %ld", markedBefore, endedAt]);
    check(surfaceLayoutCommit(window, 602), @"the second drawing fixture commits");

    // A preparation that arrives after the drawing notice of the open preparation waits for its commit and starts in a later
    // main-thread turn than that commit (docs/spec/native-surfaces.md#layout-transaction).
    endedAt = 0;
    updates.marked = 0;
    __block int nextAllowed = -1;
    surfaceLayoutBegin(window, 605, ^(int allowed) { check(allowed, @"the presenting fixture starts"); });
    [view evaluateJavaScript:draw(605, @"rgb(10, 30, 20)") completionHandler:nil];
    eventWait(@"the page names the presenting drawing", ^BOOL { return updates.marked > 0; });
    surfaceLayoutBegin(window, 606, ^(int allowed) { nextAllowed = allowed; });
    check(nextAllowed == -1, @"a preparation that arrives after the drawing notice of the open preparation waits");
    surfaceLayoutAfterDrawn(window, 605, ^(const char *error) { failed = error != NULL; endedAt = updates.last; });
    eventWait(@"the presenting drawing presents", ^BOOL { return endedAt > 0; });
    check(surfaceLayoutCommit(window, 605), @"the presenting preparation commits, not taken over by the waiting one");
    check(nextAllowed == -1, @"the waiting preparation does not start in the turn of the commit");
    eventWait(@"the waiting preparation starts after the commit", ^BOOL { return nextAllowed != -1; });
    check(nextAllowed == 1, @"the waiting preparation starts");
    check(surfaceLayoutCommit(window, 606), @"the waiting preparation commits");

    // A cancel of a preparation that waits for the turn after the commit refuses it.
    updates.marked = 0;
    __block int cancelledAllowed = -1;
    surfaceLayoutBegin(window, 607, ^(int allowed) { check(allowed, @"the cancel fixture starts"); });
    [view evaluateJavaScript:draw(607, @"rgb(30, 10, 20)") completionHandler:nil];
    eventWait(@"the page names the cancel drawing", ^BOOL { return updates.marked > 0; });
    surfaceLayoutBegin(window, 608, ^(int allowed) { cancelledAllowed = allowed; });
    check(surfaceLayoutCommit(window, 607), @"the cancel fixture commits");
    surfaceLayoutCancelTicket(window, 608);
    check(cancelledAllowed == 0, @"a cancel refuses a preparation that waits for the turn after the commit");
    __block BOOL turned = NO;
    dispatch_async(dispatch_get_main_queue(), ^{ turned = YES; });
    eventWait(@"the main queue runs the turn after the commit", ^BOOL { return turned; });
    check(cancelledAllowed == 0 && !surfaceLayoutIsPreparing(window), @"a refused waiting preparation opens no transaction");

    [view evaluateJavaScript:@"window.stopped = true;" completionHandler:nil];
    surfaceLayoutCancel(window);
    [window close];
    [window release];
}

// Whether refresh names the same display refresh as other or an earlier one. A refresh of the trace is computed on the grid of a
// refresh callback and another refresh is read from another callback, so two times of one refresh can differ by the rounding of
// that computation; refreshes lie a period apart, so a time less than half a period after other names the refresh of other.
static BOOL refreshNotAfter(double refresh, double other, double period) {
    return refresh - other < period / 2;
}

// The composition of the real DOM bounds and the native region must keep both bounds during preparation. Controls the
// commit after the display confirmation and also records the frames of the transaction in progress. With pageChange NO the
// page draws nothing and the transaction narrows only the native plane, committed at once. The layout trace of the transaction
// judges it: its ticket, its begin, its commit by the host and the time it was sent to the render server. The recording is
// evidence of the composition and is not judged (docs/features.md, F752).
static void checkRecordedComposition(WKWebViewConfiguration *configuration, BOOL pageChange) {
    int failed = failures;
    NSString *variant = pageChange ? @"composition" : @"native plane only";
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(120, 120, 400, 200)
        styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    window.animationBehavior = NSWindowAnimationBehaviorNone;
    // A window background far from the color of the native plane, so the area that a narrower plane leaves shows in the frames
    // whatever the page or the window draws there.
    if (!pageChange) window.backgroundColor = [NSColor colorWithSRGBRed:1 green:0 blue:0 alpha:1];
    WKWebView *main = page(window, configuration, NSMakeRect(0, 0, 400, 200), @"sptest://app/composition");
    check(sp_window_set_main_webview(window, main), @"the composition fixture registers its main DOM");
    void *surface = sp_surface_create(sp_window_set_main_webview(main.window, main));
    check(surface != NULL, @"the composition fixture creates its native surface");
    if (surface == NULL) { [window close]; [window release]; return; }
    webviewSetFrame(surface, 40, 40, 260, 120);
    webviewSetSurfaceHidden(surface, false);
    NSView *region = (NSView *)sp_surface_native_plane(surface);
    region.wantsLayer = YES;
    region.layer.backgroundColor = [NSColor colorWithSRGBRed:25.0/255 green:27.0/255 blue:36.0/255 alpha:1].CGColor;
    __block BOOL loaded = NO;
    [main evaluateJavaScript:@"document.head.innerHTML='<style>body{margin:0;isolation:isolate}body::before{content:\"\";position:fixed;inset:0;z-index:-1;background:rgb(25,27,36);clip-path:path(\"M0,0H400V200H0ZM40,40v120h260v-120Z\")}</style>';"
        "document.body.innerHTML='<div id=box style=\"position:absolute;left:39px;top:39px;width:260px;height:120px;border:1px solid rgb(43,46,61)\"></div>'"
        completionHandler:^(id value, NSError *error) {
            check(error == nil, @"the composition fixture installs its DOM border"); loaded = YES;
        }];
    eventWait(@"the composition fixture installs its DOM border", ^BOOL { return loaded; });
    [window orderFrontRegardless];
    __block double shown = 0;
    surfaceLayoutAfterSettled(main.window, surfaceLayoutMainPresentation(main), ^(double at, const char *error) {
        check(error == NULL, @"the initial composition fixture is presented"); shown = at;
    });
    eventWait(@"the settled wait of the initial composition ends", ^BOOL { return shown != 0; });
    NSString *folder = temporaryFolder(@"soksak-composition-test-");
    char *operationError = NULL;
    BOOL opened = sp_capture_open(window.windowNumber, false, &operationError);
    BOOL started = NO;
    if (opened) {
        free(operationError);
        operationError = NULL;
        started = startRecording(window, folder.fileSystemRepresentation, &operationError);
    }
    // The recording is evidence: a recording that does not start or ends with an error is reported and not judged.
    if (!started) fprintf(stdout, "%s: the composition recording did not start (%s)\n", variant.UTF8String,
        operationError == NULL ? "" : operationError);
    free(operationError);
    {
        surfaceLayoutTraceStart();
        double began = CACurrentMediaTime() * 1000;
        surfaceLayoutBegin(window, 107, ^(int allowed) { check(allowed, @"the composition transaction starts"); });
        webviewSetFrame(surface, 40, 40, 250, 120);
        if (pageChange) {
            __block BOOL ready = NO;
            [main evaluateJavaScript:@"document.getElementById('box').style.width='250px'"
                completionHandler:^(id value, NSError *error) {
                    check(error == nil, @"the composition DOM border moves during preparation");
                    surfaceLayoutAfterPresentation(main, ^{ ready = YES; });
                }];
            eventWait(@"the app DOM presents the moved border", ^BOOL { return ready; });
            waitFrames(window.screen, 1);
            __block BOOL clipped = NO;
            [main evaluateJavaScript:@"document.styleSheets[0].cssRules[1].style.clipPath='path(\"M0,0H400V200H0ZM40,40v120h250v-120Z\")'"
                completionHandler:^(id value, NSError *error) {
                    check(error == nil, @"the composition paint clip changes while the native transaction is pending");
                    surfaceLayoutAfterPresentation(main, ^{ clipped = YES; });
                }];
            eventWait(@"the app DOM presents the changed paint clip", ^BOOL { return clipped; });
            waitFrames(window.screen, 5);
        }
        check(surfaceLayoutCommit(window, 107), [NSString stringWithFormat:@"%@: the controlled transaction commits", variant]);
        shown = 0;
        surfaceLayoutAfterSettled(main.window, surfaceLayoutMainPresentation(main), ^(double at, const char *error) {
            check(error == NULL, @"the final composition fixture is presented"); shown = at;
        });
        eventWait(@"the settled wait of the final composition ends", ^BOOL { return shown != 0; });
        double ended = CACurrentMediaTime() * 1000;
        if (started) {
            int count = sp_capture_stop(shown, 0);
            const char *captureError = sp_capture_error();
            fprintf(stdout, "%s: recording of %d frames, error %s\n", variant.UTF8String, count,
                captureError[0] ? captureError : "none");
        }
        // The refresh callback that records the display refresh of the commit and the one that ended the settled wait can come in
        // either order within one refresh, so the trace stops after two more refreshes.
        waitFrames(window.screen, 2);
        double timeline[SURFACE_LAYOUT_TRACE_STAGES] = {0};
        size_t traced = surfaceLayoutTraceStop(timeline, 1);
        check(traced == 1 && timeline[0] == 107 && began <= timeline[1] && timeline[1] <= timeline[3] && timeline[3] <= ended
                && timeline[5] == SURFACE_LAYOUT_COMMIT_PRESENT,
            [NSString stringWithFormat:@"%@: the trace records ticket 107 begun and committed by the host before the final "
                "composition is presented (%zu records: ticket %.0f, begun %.3f, committed %.3f within %.3f..%.3f, path %.0f)",
                variant, traced, timeline[0], timeline[1], timeline[3], began, ended, timeline[5]]);
        check(traced == 1 && timeline[1] <= timeline[7] && timeline[7] <= ended, [NSString stringWithFormat:
            @"%@: the trace records when the commit of ticket 107 was sent to the render server (begun %.3f, flushed %.3f, "
            "presented by %.3f)", variant, timeline[1], timeline[7], ended]);
        check(traced == 1 && timeline[7] <= timeline[8] && refreshNotAfter(timeline[8], shown, timeline[8] - timeline[9]),
            [NSString stringWithFormat:@"%@: the trace records the display refresh that carried the commit of ticket 107, after "
                "it was sent and not after the refresh of the settled composition (flushed %.6f, displayed %.6f, settled refresh "
                "%.6f, displayed after it by %.3e, refreshed %.6f)", variant, timeline[7], timeline[8], shown, timeline[8] - shown,
                timeline[9]]);
        // The callback that read the display refresh came after the flush and after the refresh before it, so that refresh is
        // before the one that carried the commit and not later than the callback, which was before the stop.
        check(traced == 1 && timeline[9] < timeline[8] && timeline[9] <= CACurrentMediaTime() * 1000,
            [NSString stringWithFormat:@"%@: the trace records the refresh before the callback that read the display refresh of "
                "ticket 107 (refreshed %.3f, displayed %.3f)", variant, timeline[9], timeline[8]]);
    }
    // The folder of a failing check holds its frames as evidence with the request and completion times of every still
    // (stills.jsonl); a passing check removes its folder at once.
    if (failures > failed) keepTemporaryFolder(folder);
    else removeTemporaryFolder(folder);
    sp_surface_close(surface);
    [window close]; [window release];
}

// held keeps the buttons that AppKit reported and the frontmost application of a rejection for a button held; view is the web view
// that a delivered press or release reached.
typedef struct { BOOL done; sp_input_result result; unsigned long long mask; int pid; char front[256]; void *view; } PointerDone;

static void pointerDone(void *context, sp_input_result result, const sp_input_held *held, void *view) {
    PointerDone *state = context;
    state->result = result;
    state->view = view;
    if (held) {
        state->mask = held->mask;
        state->pid = held->pid;
        snprintf(state->front, sizeof state->front, "%s", held->bundleIdentifier ? held->bundleIdentifier : "");
    }
    state->done = YES;
}

// Counts the messages that the page sends after it draws a pointer move. The host starts the presentation wait at each one.
@interface SPCommitDrawn : NSObject <WKScriptMessageHandler>
@property (nonatomic, assign) NSInteger count;
@end
@implementation SPCommitDrawn
- (void)userContentController:(WKUserContentController *)controller didReceiveScriptMessage:(WKScriptMessage *)message {
    self.count++;
}
@end

static void ignoreRegionEvent(void *context, const char *json) { (void)context; (void)json; }

// Presents to region a raster of its current device-pixel size in the color of the native plane, as the supplier of an image
// region answers the raster size of a placement. Returns false when the region has no raster size or rejects the raster.
static BOOL presentRegionRaster(void *region, uint64_t raster) {
    double size[3] = {0};
    if (!sp_region_raster(region, size) || size[0] < 1 || size[1] < 1) return NO;
    size_t width = (size_t)size[0], height = (size_t)size[1];
    IOSurfaceRef surface = IOSurfaceCreate((CFDictionaryRef)@{
        (id)kIOSurfaceWidth: @(width), (id)kIOSurfaceHeight: @(height),
        (id)kIOSurfaceBytesPerElement: @4, (id)kIOSurfacePixelFormat: @(kCVPixelFormatType_32BGRA),
    });
    if (!surface) return NO;
    unsigned char nonce[16];
    arc4random_buf(nonce, sizeof nonce);
    IOSurfaceSetValue(surface, CFSTR("soksak.frame"), [NSData dataWithBytes:nonce length:sizeof nonce]);
    IOSurfaceLock(surface, 0, NULL);
    uint8_t *base = IOSurfaceGetBaseAddress(surface);
    size_t stride = IOSurfaceGetBytesPerRow(surface);
    for (size_t y = 0; y < height; y++) {
        for (size_t x = 0; x < width; x++) {
            uint8_t *pixel = base + y * stride + x * 4;
            pixel[0] = 36; pixel[1] = 27; pixel[2] = 25; pixel[3] = 255;
        }
    }
    IOSurfaceUnlock(surface, 0, NULL);
    BOOL presented = sp_region_present(region, IOSurfaceGetID(surface), nonce, width, height, size[2], 1, raster, 1);
    CFRelease(surface);
    return presented;
}

// Dispatches the events of the queue up to a marker that it posts behind them: the turns that a layout commit gives back to the
// start of the queue run before it, and posted events do not wake the run loop source of eventWait.
static void runQueue(void) {
    [NSApp postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined location:NSZeroPoint modifierFlags:0 timestamp:0
        windowNumber:0 context:nil subtype:0x7f18 data1:0 data2:0] atStart:NO];
    for (;;) {
        NSEvent *event = [NSApp nextEventMatchingMask:NSEventMaskAny untilDate:[NSDate distantFuture] inMode:NSDefaultRunLoopMode
            dequeue:YES];
        if (event.type == NSEventTypeApplicationDefined && event.subtype == 0x7f18) return;
        [NSApp sendEvent:event];
    }
}

// A press that comes while a layout of its window prepares waits until that layout reaches the screen and then reaches the view
// under it in that layout, so the web view at the coordinates when the press arrived is not the one that receives it. The host
// attributes the press to the web view that received it (docs/spec/native-surfaces.md#layout-transaction).
static void checkPressAttribution(WKWebViewConfiguration *configuration) {
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(120, 320, 400, 200)
        styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    window.animationBehavior = NSWindowAnimationBehaviorNone;
    WKWebView *main = page(window, configuration, NSMakeRect(0, 0, 400, 200), @"sptest://app/press-main");
    WKWebView *tab = page(window, [[configuration copy] autorelease], NSMakeRect(0, 0, 20, 20), @"sptest://app/press-tab");
    void *composition = sp_window_set_main_webview(window, main);
    void *surface = composition ? sp_surface_create(composition) : NULL;
    check(surface != NULL, @"press attribution: the fixture creates its native surface");
    if (surface == NULL) { [window close]; [window release]; return; }
    webviewSetFrame(surface, 200, 0, 200, 200);
    webviewSetSurfaceHidden(surface, false);
    check(sp_surface_place_view(surface, tab), @"press attribution: the tab web view is placed in the surface");
    __block BOOL listening = NO;
    [tab evaluateJavaScript:@"window.pressed=0;addEventListener('pointerdown',function(){window.pressed++;},true);"
        completionHandler:^(id value, NSError *error) {
            check(error == nil, @"press attribution: the tab page counts its presses"); listening = YES;
        }];
    eventWait(@"the tab page counts its presses", ^BOOL { return listening; });
    [window orderFrontRegardless];
    __block double shown = 0;
    surfaceLayoutAfterSettled(window, surfaceLayoutMainPresentation(main), ^(double at, const char *error) {
        check(error == NULL, @"press attribution: the fixture is presented"); shown = at;
    });
    eventWait(@"the settled wait of the press attribution fixture ends", ^BOOL { return shown != 0; });

    surfaceLayoutBegin(window, 401, ^(int allowed) { check(allowed, @"press attribution: the layout of the press starts"); });
    // The web view at the coordinates while the layout prepares is the main page, which does not receive the press.
    char *hit = sp_window_hit(window, composition, 300, 100);
    NSDictionary *read = hit ? [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:hit length:strlen(hit)] options:0 error:nil] : nil;
    free(hit);
    check([read[@"view"] unsignedLongLongValue] == (uintptr_t)main,
        @"press attribution: the main page is at the coordinates while the layout of the press prepares");
    PointerDone press = {NO, SP_INPUT_REJECTED};
    sp_input_pointer_then(window, SP_INPUT_POINTER_MAIN, 300, 100, 1, 0, 0, 0, 1, pointerDone, &press);
    check(surfaceLayoutCommit(window, 401), @"press attribution: the layout of the press commits");
    // The commit gives the held press back through the start of the event queue, so the queue runs up to a marker behind it.
    runQueue();
    check(press.done, @"press attribution: the held press is answered in its turn of the event queue");
    check(press.result == SP_INPUT_DELIVERED, @"press attribution: the press during the layout is delivered");
    __block id pressed = nil;
    [tab evaluateJavaScript:@"window.pressed" completionHandler:^(id value, NSError *error) { pressed = [value retain] ?: [NSNull.null retain]; }];
    eventWait(@"the tab page answers its press count", ^BOOL { return pressed != nil; });
    check([pressed isEqual:@1], [NSString stringWithFormat:@"press attribution: the tab page received the press (%@)", pressed]);
    [pressed release];
    uintptr_t attributed = (uintptr_t)press.view;
    check(attributed == (uintptr_t)tab, [NSString stringWithFormat:@"press attribution: the press is attributed to the web view "
        "that received it (attributed %#lx, tab %p, main %p)", (unsigned long)attributed, tab, main]);
    PointerDone release = {NO, SP_INPUT_REJECTED};
    sp_input_pointer_then(window, SP_INPUT_POINTER_MAIN, 300, 100, 3, 0, 0, 0, 1, pointerDone, &release);
    eventWait(@"the release after the press attribution is answered", ^BOOL { return release.done; });
    surfaceLayoutCancel(window);
    sp_surface_close(surface);
    [window close];
    [window release];
}

// A drag of the main page through the input path of the host: each move opens a transaction, the page moves its DOM border
// in its pointermove handler, the transaction waits for the presentation of that DOM, commits, and the window is captured one refresh
// of the screen after the commit. The layout trace of each move judges it: its ticket, its begin, its commit and the time it was
// sent to the render server, and its commit path, the presentation of the page that drew the move; the surface host read back at
// its commit judges its clip: the slot of the move, its mask and its native plane. The recording and the captures are evidence of the move and are not judged. The conditions of the application are added one
// at a time (docs/features.md, F752): ownTab gives the joined tab view a web process of its own, as a plugin view has, and
// rasterRefreshes keeps the transaction open for that many refreshes after the presentation callback of the DOM, as the raster
// wait of the image regions keeps it before the host commits; with imageRegion the surface holds an image region whose raster of
// the new size is presented after those refreshes, inside the transaction, as the raster wait of the host ends at that
// presentation.
static void checkCommitFrame(WKWebViewConfiguration *configuration, NSString *variant, BOOL ownTab, int rasterRefreshes,
    BOOL imageRegion) {
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(120, 120, 400, 200)
        styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    window.animationBehavior = NSWindowAnimationBehaviorNone;
    SPCommitDrawn *drawn = [[SPCommitDrawn new] autorelease];
    [configuration.userContentController addScriptMessageHandler:drawn name:@"commitDrawn"];
    WKWebView *main = page(window, configuration, NSMakeRect(0, 0, 400, 200), @"sptest://app/commit-frame");
    WKWebView *tab = page(window, ownTab ? [[configuration copy] autorelease] : configuration, NSMakeRect(0, 0, 20, 20),
        @"sptest://app/commit-frame-tab");
    __block int tabPresented = 0;
    check(sp_window_set_main_webview(window, main), @"the commit frame fixture registers its main DOM");
    void *surface = sp_surface_create(sp_window_set_main_webview(main.window, main));
    check(surface != NULL, @"the commit frame fixture creates its native surface");
    if (surface == NULL) { [window close]; [window release]; return; }
    webviewSetFrame(surface, 40, 40, 260, 120);
    webviewSetSurfaceHidden(surface, false);
    NSView *region = (NSView *)sp_surface_native_plane(surface);
    region.wantsLayer = YES;
    region.layer.backgroundColor = [NSColor colorWithSRGBRed:25.0/255 green:27.0/255 blue:36.0/255 alpha:1].CGColor;
    void *image = imageRegion ? sp_region_create(surface, "commit-frame", ignoreRegionEvent, NULL) : NULL;
    if (imageRegion) {
        check(image != NULL, @"the commit frame image region is created in the surface");
        if (image) sp_region_place(image, 0, 0, 0, 0, true);
        check(image && presentRegionRaster(image, 1), @"the commit frame image region presents its first raster");
    }
    __block BOOL loaded = NO;
    // The page moves its border to the x of each pointer move: the border is the column just right of the surface.
    [main evaluateJavaScript:@"document.head.innerHTML='<style>body{margin:0;isolation:isolate}body::before{content:\"\";position:fixed;inset:0;z-index:-1;background:rgb(25,27,36);clip-path:path(\"M0,0H400V200H0ZM40,40v120h260v-120Z\")}</style>';"
        "document.body.innerHTML='<div id=box style=\"position:absolute;left:39px;top:39px;width:260px;height:120px;border:1px solid rgb(43,46,61)\"></div>';"
        "window.addEventListener('pointermove',function(e){if(e.buttons!==1)return;var w=e.clientX-40;"
        "document.getElementById('box').style.width=w+'px';"
        "document.styleSheets[0].cssRules[1].style.clipPath='path(\"M0,0H400V200H0ZM40,40v120h'+w+'v-120Z\")';"
        "window.webkit.messageHandlers.commitDrawn.postMessage(w);},true);"
        completionHandler:^(id value, NSError *error) {
            check(error == nil, @"the commit frame fixture installs its DOM border"); loaded = YES;
        }];
    eventWait(@"the commit frame fixture installs its DOM border", ^BOOL { return loaded; });
    [window orderFrontRegardless];
    __block double shown = 0;
    surfaceLayoutAfterSettled(main.window, surfaceLayoutMainPresentation(main), ^(double at, const char *error) {
        check(error == NULL, @"the initial commit frame fixture is presented"); shown = at;
    });
    eventWait(@"the settled wait of the initial commit frame fixture ends", ^BOOL { return shown != 0; });
    NSString *folder = temporaryFolder(@"soksak-commit-frame-test-");
    const char *directory = folder.fileSystemRepresentation;
    char *operationError = NULL;
    BOOL opened = sp_capture_open(window.windowNumber, false, &operationError);
    BOOL started = NO;
    if (opened) { free(operationError); operationError = NULL; started = startRecording(window, directory, &operationError); }
    // The recording is evidence: a recording that does not start or ends with an error is reported and not judged.
    if (!started) fprintf(stdout, "%s: the commit frame recording did not start (%s)\n", variant.UTF8String,
        operationError == NULL ? "" : operationError);
    free(operationError);
    // The press starts the drag on the main page, left of the surface.
    PointerDone press = {NO, SP_INPUT_REJECTED};
    sp_input_pointer_then(window, SP_INPUT_POINTER_MAIN, 20, 100, 1, 0, 0, 0, 1, pointerDone, &press);
    eventWait(@"the press of the drag is delivered", ^BOOL { return press.done; });
    BOOL pressed = press.result == SP_INPUT_DELIVERED;
    check(pressed, [NSString stringWithFormat:@"%@: the press of the drag is delivered to the main page (result %d, buttons %llu, "
        "frontmost %d %s, virtual key window %d)", variant, (int)press.result, press.mask, press.pid, press.front,
        (int)sp_input_virtual_any()]);
    double timeline[SURFACE_LAYOUT_TRACE_STAGES] = {0};
    // The moves draw only after a delivered press, so a press that was not delivered ends the variant instead of waiting for them.
    const int moves = pressed ? 4 : 0;
    for (int move = 0; move < moves; move++) {
        double x = 160 + 20 * move;
        uint64_t ticket = 108 + move;
        surfaceLayoutTraceStart();
        double began = CACurrentMediaTime() * 1000;
        surfaceLayoutBegin(window, ticket, ^(int allowed) { check(allowed, @"the commit frame transaction starts"); });
        check(surfaceLayoutJoinView(window, ticket, tab, ^{ tabPresented++; }), @"the commit frame transaction joins the tab view");
        PointerDone drag = {NO, SP_INPUT_REJECTED};
        sp_input_pointer_then(window, SP_INPUT_POINTER_MAIN, x, 100, 2, 0, 0, 0, 1, pointerDone, &drag);
        eventWait(@"the drag move is delivered", ^BOOL { return drag.done; });
        check(drag.result == SP_INPUT_DELIVERED, [NSString stringWithFormat:@"the drag move to x %.0f is delivered", x]);
        webviewSetFrame(surface, 40, 40, x - 40, 120);
        tab.frame = NSMakeRect(0, 0, 20 + move, 20);
        // The page draws the move and posts its message; the presentation wait starts at that message, as the host does.
        eventWait(@"the app DOM draws the moved border", ^BOOL { return drawn.count == move + 1; });
        __block BOOL ready = NO;
        surfaceLayoutAfterPresentation(main, ^{ ready = YES; });
        eventWait(@"the app DOM presents the moved border", ^BOOL { return ready; });
        if (rasterRefreshes > 0) waitFrames(window.screen, rasterRefreshes);
        if (image) check(presentRegionRaster(image, 2 + move), [NSString stringWithFormat:
            @"the image region presents its raster of move %d inside the transaction", move]);
        check(surfaceLayoutCommit(window, ticket), [NSString stringWithFormat:
            @"%@: the commit frame transaction commits after the presentation callback", variant]);
        // The surface host is the clip of the native content of the surface: at the commit that changes its geometry it stands on
        // the slot of the move and masks its content to its bounds, and the native plane, which holds the clip view of each image
        // region, fills it (docs/spec/surface-composition.md#acceptance).
        double placed[4] = {0};
        webviewGetFrame(surface, placed);
        NSView *host = region.superview;
        NSRect clip = image ? ((NSView *)image).superview.frame : region.bounds;
        BOOL onSlot = fabs(placed[0] - 40) < 1e-6 && fabs(placed[1] - 40) < 1e-6 && fabs(placed[2] - (x - 40)) < 1e-6
            && fabs(placed[3] - 120) < 1e-6;
        check(onSlot && host.layer.masksToBounds && NSEqualRects(region.frame, host.bounds) && NSContainsRect(region.bounds, clip),
            [NSString stringWithFormat:@"%@: the surface host of move %d clips its content to the slot of the move at its commit "
                "(frame %.3f,%.3f %.3fx%.3f, slot 40,40 %.0fx120, masks %d, plane %@ in %@, region clip %@)", variant, move,
                placed[0], placed[1], placed[2], placed[3], x - 40, (int)host.layer.masksToBounds, NSStringFromRect(region.frame),
                NSStringFromRect(host.bounds), NSStringFromRect(clip)]);
        eventWait(@"the joined tab view presents before the move is read", ^BOOL { return tabPresented == move + 1; });
        // The commit reaches the screen at the first refresh after it, so the window is captured at that refresh.
        SPFrames *refreshes = [afterFrames(window.screen, 1, nil) retain];
        eventWait(@"the display refreshes once after the commit", ^BOOL { return refreshes.left == 0; });
        [refreshes release];
        double ended = CACurrentMediaTime() * 1000;
        size_t traced = surfaceLayoutTraceStop(timeline, 1);
        check(traced == 1 && timeline[0] == ticket && began <= timeline[1] && timeline[1] <= timeline[3]
                && timeline[3] <= ended, [NSString stringWithFormat:@"%@: the trace records ticket %llu of move %d begun and "
                "committed before the refresh after it (%zu records: ticket %.0f, begun %.3f, committed %.3f within "
                "%.3f..%.3f)", variant, ticket, move, traced, timeline[0], timeline[1], timeline[3], began, ended]);
        check(traced == 1 && timeline[1] <= timeline[7] && timeline[7] <= ended, [NSString stringWithFormat:
            @"%@: the trace records when the commit of move %d was sent to the render server, before the refresh after it "
            "(begun %.3f, flushed %.3f, refreshed by %.3f)", variant, move, timeline[1], timeline[7], ended]);
        // The host commits a ticket only after the page that drew its layout presented: the commit of the presentation, or its
        // deferral to the last joined view. Every other path (a page start, an abandon, a cancel, a press or key) commits without
        // that presentation.
        check(traced == 1 && (timeline[5] == SURFACE_LAYOUT_COMMIT_PRESENT || timeline[5] == SURFACE_LAYOUT_COMMIT_VIEW_JOIN),
            [NSString stringWithFormat:@"%@: move %d commits its native frame with the presentation of the page that drew it "
                "(path %.0f)", variant, move, timeline[5]]);
        NSString *stillPath = [[NSString stringWithUTF8String:directory] stringByAppendingPathComponent:
            [NSString stringWithFormat:@"after-move-%d.png", move]];
        char *stillError = NULL;
        if (!sp_capture_still(window.windowNumber, stillPath.fileSystemRepresentation, 0, &stillError))
            fprintf(stdout, "%s: the capture after move %d failed (%s)\n", variant.UTF8String, move,
                stillError == NULL ? "no error" : stillError);
        free(stillError);
    }
    PointerDone release = {NO, SP_INPUT_REJECTED};
    if (pressed) sp_input_pointer_then(window, SP_INPUT_POINTER_MAIN, 220, 100, 3, 0, 0, 0, 1, pointerDone, &release);
    if (pressed) eventWait(@"the release of the drag is delivered", ^BOOL { return release.done; });
    if (pressed) check(release.result == SP_INPUT_DELIVERED, [NSString stringWithFormat:@"%@: the release of the drag is delivered to the main page "
        "(result %d, buttons %llu, frontmost %d %s, virtual key window %d)", variant, (int)release.result, release.mask, release.pid,
        release.front, (int)sp_input_virtual_any()]);
    if (started) {
        int count = sp_capture_stop(timeline[3], 0);
        const char *captureError = sp_capture_error();
        fprintf(stdout, "%s: commit frame recording of %d frames, error %s\n", variant.UTF8String, count,
            captureError[0] ? captureError : "none");
    }
    [configuration.userContentController removeScriptMessageHandlerForName:@"commitDrawn"];
    if (image) sp_region_close(image);
    sp_surface_close(surface);
    [window close]; [window release];
}


// A root webview whose frame the preparation of a transaction changed, and which presented that frame before its join, ends the
// join with that presentation: the join asks WebKit for no later one, which WebKit would draw only at the display refresh after
// the last commit of the view. The presentation reaches the join in a later turn of the main queue, before a block that the test
// queues after the join, which no presentation that WebKit delivers could precede.
static void checkFrameJoinUsesItsPresentation(WKWebViewConfiguration *configuration) {
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(160, 160, 400, 200)
        styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    window.animationBehavior = NSWindowAnimationBehaviorNone;
    WKWebView *main = page(window, configuration, NSMakeRect(0, 0, 400, 200), @"sptest://app/frame-join");
    void *compositionSurface = sp_surface_create(sp_window_set_main_webview(window, main));
    check(compositionSurface != NULL, @"the frame join fixture creates the native composition");
    if (compositionSurface == NULL) { [window close]; [window release]; return; }
    WKWebView *root = page(window, [[configuration copy] autorelease], NSZeroRect, @"sptest://plugin/frame-join");
    check(SPPlaceSurfaceView(compositionSurface, root), @"the frame join root is placed in its surface");
    webviewSetFrame(compositionSurface, 40, 40, 180, 100);
    webviewSetSurfaceHidden(compositionSurface, false);
    [window orderFrontRegardless];
    __block BOOL shown = NO;
    surfaceLayoutAfterPresentation(root, ^{ shown = YES; });
    eventWait(@"the frame join root presents at its first frame", ^BOOL { return shown; });
    __block BOOL prepared = NO;
    surfaceLayoutBegin(window, 120, ^(int allowed) { prepared = allowed != 0; });
    check(prepared, @"the frame join transaction starts");
    webviewSetFrame(compositionSurface, 40, 40, 240, 100);
    __block BOOL drawn = NO;
    surfaceLayoutAfterPresentation(root, ^{ drawn = YES; });
    eventWait(@"the frame join root presents its new frame", ^BOOL { return drawn; });
    __block BOOL joinPresented = NO;
    __block BOOL presentedFirst = NO;
    __block BOOL queued = NO;
    check(surfaceLayoutJoinView(window, 120, root, ^{ joinPresented = YES; }),
        @"the frame join root joins its open layout transaction");
    dispatch_async(dispatch_get_main_queue(), ^{ presentedFirst = joinPresented; queued = YES; });
    eventWait(@"the frame join ends and the queued block runs", ^BOOL { return joinPresented && queued; });
    check(presentedFirst, @"a join of a view that presented the frame of its preparation ends with that presentation");
    check(surfaceLayoutCommit(window, 120), @"the frame join transaction commits");
    surfaceLayoutCancel(window);
    sp_surface_close(compositionSurface);
    [window close]; [window release];
}

// A loaded root webview is prepared inside an open transaction while its surface is first shown: it joins the transaction, the
// commit waits for both presentation barriers, and the keyboard owner stays, judged by the layout trace of the transaction. The
// pending still and the recording are evidence of the publication and are not judged.
static void checkFirstShowPublication(WKWebViewConfiguration *configuration) {
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(160, 160, 400, 200)
        styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    window.animationBehavior = NSWindowAnimationBehaviorNone;
    WKWebView *main = page(window, configuration, NSMakeRect(0, 0, 400, 200), @"sptest://app/first-show");
    check(sp_window_set_main_webview(window, main), @"the first-show fixture registers its app DOM");
    void *compositionSurface = sp_surface_create(sp_window_set_main_webview(main.window, main));
    check(compositionSurface != NULL, @"the first-show fixture creates the native composition");
    if (compositionSurface == NULL) { [window close]; [window release]; return; }
    // The root starts with no size as sp_document_create makes it, so its only size change is the frame of its surface.
    // A root loaded at its target size would shrink to the empty surface first, and a read right after the frame would
    // reach the page before the second size does.
    WKWebView *root = page(window, [[configuration copy] autorelease], NSZeroRect, @"sptest://plugin/first-show");
    __block BOOL markerLoaded = NO;
    [root evaluateJavaScript:@"document.documentElement.style.cssText='margin:0;width:100%;height:100%';"
        "document.body.style.cssText='margin:0;width:100%;height:100%';"
        "document.body.innerHTML='<div style=\"position:absolute;left:20px;top:20px;width:40px;height:40px;"
        "background:rgb(0,160,210)\"></div>'"
        completionHandler:^(id value, NSError *error) {
            check(error == nil, @"the first-show marker loads before its surface is revealed"); markerLoaded = YES;
        }];
    eventWait(@"the first-show marker loads", ^BOOL { return markerLoaded; });
    check(SPPlaceSurfaceView(compositionSurface, root), @"the first-show root is placed in its hidden surface");
    webviewSetFrame(compositionSurface, 40, 40, 180, 100);
    __block BOOL fixtureStateRead = NO;
    [root evaluateJavaScript:@"({viewport:[innerWidth,innerHeight],marker:(()=>{const r=document.querySelector('div').getBoundingClientRect();"
        "return {rect:[r.x,r.y,r.width,r.height],background:getComputedStyle(document.querySelector('div')).backgroundColor}})()})"
        completionHandler:^(id value, NSError *error) {
            NSDictionary *state = [value isKindOfClass:NSDictionary.class] ? value : @{};
            NSDictionary *marker = [state[@"marker"] isKindOfClass:NSDictionary.class] ? state[@"marker"] : @{};
            check(error == nil && [state[@"viewport"] isEqual:@[@180, @100]]
                    && [marker[@"rect"] isEqual:@[@20, @20, @40, @40]]
                    && [marker[@"background"] isEqual:@"rgb(0, 160, 210)"],
                [NSString stringWithFormat:@"the hidden root reports its target viewport and marker geometry (%@, %@)", value, error]);
            fixtureStateRead = YES;
        }];
    eventWait(@"the script reads the state of the first-show fixture", ^BOOL { return fixtureStateRead; });
    [window makeFirstResponder:main];
    check(window.firstResponder == main, @"the app DOM owns keyboard focus before the first show");
    [window orderFrontRegardless];
    __block double shown = 0;
    surfaceLayoutAfterSettled(main.window, surfaceLayoutMainPresentation(main), ^(double at, const char *error) {
        check(error == NULL, @"the first-show baseline is presented"); shown = at;
    });
    eventWait(@"the settled wait of the first-show baseline ends", ^BOOL { return shown != 0; });
    const char *directory = temporaryFolder(@"soksak-first-show-test-").fileSystemRepresentation;
    char *operationError = NULL;
    BOOL opened = sp_capture_open(window.windowNumber, false, &operationError);
    BOOL started = NO;
    if (opened) { free(operationError); operationError = NULL; started = startRecording(window, directory, &operationError); }
    // The recording is evidence: a recording that does not start or ends with an error is reported and not judged.
    if (!started) fprintf(stdout, "the first-show recording did not start (%s)\n", operationError == NULL ? "" : operationError);
    free(operationError);
    {
        surfaceLayoutTraceStart();
        __block BOOL prepared = NO;
        surfaceLayoutBegin(window, 108, ^(int allowed) { prepared = allowed != 0; });
        check(prepared, @"the first-show layout transaction starts");
        webviewSetFrame(compositionSurface, 40, 40, 180, 100);
        webviewSetSurfaceHidden(compositionSurface, false);
        check(!((NSView *)root.superview).hidden && !root.hidden,
            @"the first-show root is made visible during preparation");
        check(window.firstResponder == main,
            @"the first show does not take keyboard focus from the app DOM");
        __block BOOL rootPresented = NO;
        check(surfaceLayoutJoinView(window, 108, root, ^{ rootPresented = YES; }),
            @"the first-show root joins its open layout transaction");
        __block BOOL appDOMBarrierPending = YES;
        __block BOOL appDOMPresented = NO;
        surfaceLayoutAfterPresentation(main, ^{ appDOMPresented = YES; });
        eventWait(@"the root view and the app DOM present", ^BOOL { return rootPresented && appDOMPresented; });
        untilMarker(main);
        check(appDOMBarrierPending && surfaceLayoutIsPreparing(window),
            @"the controlled app-DOM barrier remains pending after both presentation callbacks");
        check(window.firstResponder == main,
            @"root presentation while the app-DOM barrier is pending keeps the existing keyboard owner");
        NSString *pendingStillPath = [[NSString stringWithUTF8String:directory] stringByAppendingPathComponent:@"pending.png"];
        char *stillError = NULL;
        if (!sp_capture_still(window.windowNumber, pendingStillPath.fileSystemRepresentation, 0, &stillError))
            fprintf(stdout, "the capture of the pending first-show window failed (%s)\n",
                stillError == NULL ? "no error" : stillError);
        free(stillError);
        appDOMBarrierPending = NO;
        check(surfaceLayoutCommit(window, 108), @"the first-show transaction commits after both presentation barriers");
        shown = 0;
        surfaceLayoutAfterSettled(main.window, surfaceLayoutMainPresentation(main), ^(double at, const char *error) {
            check(error == NULL, @"the first-show marker is displayed after commit"); shown = at;
        });
        eventWait(@"the settled wait after the first-show commit ends", ^BOOL { return shown != 0; });
        double ended = CACurrentMediaTime() * 1000;
        if (started) {
            int count = sp_capture_stop(shown, 0);
            const char *captureError = sp_capture_error();
            fprintf(stdout, "first-show recording of %d frames, error %s\n", count, captureError[0] ? captureError : "none");
        }
        double timeline[SURFACE_LAYOUT_TRACE_STAGES] = {0};
        check(surfaceLayoutTraceStop(timeline, 1) == 1 && timeline[0] == 108 && timeline[1] <= timeline[2]
                && timeline[2] <= timeline[3],
            @"the first-show trace orders begin, app-DOM presentation, and commit");
        check(timeline[1] <= timeline[7] && timeline[7] <= ended, [NSString stringWithFormat:@"the first-show trace records "
            "when the commit was sent to the render server, before the marker is displayed (begun %.3f, flushed %.3f, "
            "displayed by %.3f)", timeline[1], timeline[7], ended]);
    }
    sp_surface_unplace_view(root);
    [root removeFromSuperview];
    sp_surface_close(compositionSurface);
    [window close]; [window release];
}

typedef struct {
    NSTimeInterval took;
    BOOL heldAtEnd;
    double requested;
    double finished;
    double displayed;
    double nextRefresh;
} SPWait;

// Holds the web process of busy in a synchronous request that the scheme holds, resizes the main webview, and returns the
// time until the display wait ends, whether busy was still held when that wait ended, and the target time of the refresh
// after the one that ended the wait. The result is decided by order, so it does not depend on machine load. A wait that
// busy does not own ends while busy is held, and the request is answered when the wait ends. When busy owns the wait
// (ownsWait), the wait cannot end while busy is held, so the request is answered at a later event after which a wait that
// did not need busy would have ended: probe, a web view that is not held, presents after the wait started, a block of the
// main queue sent then runs after the blocks that the presentations of that update sent, and the screen refreshes twice
// after it, which is after the refresh at which such a wait ends.
static SPWait waitWhileBusy(WKWebView *main, WKWebView *busy, SPPageScheme *scheme, BOOL ownsWait, WKWebView *probe) {
    __block BOOL released = NO;
    __block BOOL presented = NO;
    [busy evaluateJavaScript:@"{const request = new XMLHttpRequest(); request.open('GET', '/hold', false); request.send();} true"
        completionHandler:^(id value, NSError *error) { (void)value; (void)error; released = YES; }];
    eventWait(@"the busy script holds its web process in its synchronous request", ^BOOL { return scheme.held != nil; });
    NSRect frame = main.frame;
    frame.size.width -= 1;
    main.frame = frame;
    __block NSTimeInterval took = 0;
    __block double displayed = 0;
    __block double finished = 0;
    __block double nextRefresh = 0;
    __block BOOL heldAtEnd = NO;
    // The request, completion, and display times are all measured with the same clock (CACurrentMediaTime).
    double requested = CACurrentMediaTime() * 1000;
    surfaceLayoutAfterSettled(main.window, surfaceLayoutMainPresentation(main), ^(double at, const char *error) {
        check(error == NULL, @"a displayed frame has no DOM error");
        finished = CACurrentMediaTime() * 1000;
        took = (finished - requested) / 1000;
        displayed = at;
        heldAtEnd = scheme.held != nil;
        presented = YES;
        afterFrames(main.window.screen ?: NSScreen.mainScreen, 1, ^(double target) { nextRefresh = target; });
    });
    if (ownsWait) {
        __block BOOL later = NO;
        [probe _doAfterNextPresentationUpdate:^{
            dispatch_async(dispatch_get_main_queue(), ^{
                afterFrames(main.window.screen ?: NSScreen.mainScreen, 2, ^(double target) { (void)target; later = YES; });
            });
        }];
        eventWait(@"two refreshes after a later presentation of a document that is not held", ^BOOL { return later; });
    } else {
        eventWait(@"the settled wait ends while the busy script is held", ^BOOL { return presented; });
    }
    [scheme answerHeld];
    eventWait(@"the busy script ends and the settled wait ends", ^BOOL { return presented && released && nextRefresh != 0; });
    return (SPWait){ took, heldAtEnd, requested, finished, displayed, nextRefresh };
}

// The refresh of a layout trace record is the first refresh of the display at or after the flush of its transaction, on the grid of
// the refresh callback that reads it, so a callback that the main thread delivers late, or one that reports the refresh before the
// flush, names the same refresh as a callback that comes at once.
static void checkTraceRefreshGrid(void) {
    struct { const char *name; double timestamp, target, refreshed, displayed; } cases[] = {
        {"a callback at the first refresh after the flush", 115, 125, 115, 125},
        {"a callback that the main thread delivered two refreshes late", 135, 145, 115, 125},
        {"a callback that reports the refresh before the flush", 105, 115, 115, 125},
        {"a callback at a refresh that coincides with the flush", 112, 122, 112, 122},
    };
    for (size_t i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
        double refreshed = NAN, displayed = NAN;
        surfaceLayoutTraceRefresh(112, cases[i].timestamp, cases[i].target, &refreshed, &displayed);
        check(refreshed == cases[i].refreshed && displayed == cases[i].displayed,
            [NSString stringWithFormat:@"%s: a transaction flushed at 112 ms with the callback timestamp %.0f and target %.0f is "
                "refreshed at %.3f and displayed at %.3f, want %.0f and %.0f", cases[i].name, cases[i].timestamp,
                cases[i].target, refreshed, displayed, cases[i].refreshed, cases[i].displayed]);
    }
}

// A refresh time of the trace that its computation rounded past the time that another callback read for the same refresh names
// that refresh, and the time of the next refresh names a later one.
static void checkRefreshOrder(void) {
    double settled = 37608470.53375;
    check(refreshNotAfter(nextafter(settled, INFINITY), settled, 8.333),
        @"a refresh time rounded past the settled refresh names the settled refresh");
    check(!refreshNotAfter(settled + 8.333, settled, 8.333), @"the refresh after the settled refresh is after it");
}

int main(void) { @autoreleasepool {
    checkTraceRefreshGrid();
    checkRefreshOrder();
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
    [NSApp finishLaunching];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(120, 120, 600, 300)
        styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
    [window setReleasedWhenClosed:NO];
    SPPageScheme *scheme = [[SPPageScheme new] autorelease];
    WKWebViewConfiguration *configuration = [[WKWebViewConfiguration new] autorelease];
    [configuration setURLSchemeHandler:scheme forURLScheme:@"sptest"];
    // Creates documents of the same origin as separate configurations so that each webview uses its own web process.
    WKWebView *main = page(window, configuration, NSMakeRect(0, 0, 200, 300), @"sptest://app/main");
    WKWebView *sameOrigin = page(window, [[configuration copy] autorelease], NSMakeRect(200, 0, 200, 300), @"sptest://app/document");
    WKWebView *external = page(window, [[configuration copy] autorelease], NSMakeRect(400, 0, 200, 300), @"sptest://external/page");
    // A document lives inside a surface of the composition and never directly in the content view.
    NSView *composition = [[[NSView alloc] initWithFrame:window.contentView.bounds] autorelease];
    [window.contentView addSubview:composition];
    [composition addSubview:sameOrigin];
    [composition addSubview:external];
    [window orderBack:nil];
    __block BOOL painted = NO;
    [main _doAfterNextPresentationUpdate:^{ painted = YES; }];
    eventWait(@"the main page presents", ^BOOL { return painted; });

    checkRecordedComposition([[configuration copy] autorelease], YES);
    checkRecordedComposition([[configuration copy] autorelease], NO);
    checkCommitFrame([[configuration copy] autorelease], @"tab of the main process", NO, 0, NO);
    checkCommitFrame([[configuration copy] autorelease], @"tab of its own process", YES, 0, NO);
    checkCommitFrame([[configuration copy] autorelease], @"tab of its own process, two refreshes of raster wait", YES, 2, NO);
    checkCommitFrame([[configuration copy] autorelease], @"tab of its own process, an image region raster after two refreshes",
        YES, 2, YES);
    checkFirstShowPublication([[configuration copy] autorelease]);
    checkFrameJoinUsesItsPresentation([[configuration copy] autorelease]);
    checkPressAttribution([[configuration copy] autorelease]);
    checkSettledWaitsForLayout(window, main);
    checkSettledWaitsForModal(window, main, [[configuration copy] autorelease]);
    checkViewJoin([[configuration copy] autorelease]);
    checkQueuedTicketCancel([[configuration copy] autorelease]);
    checkDrawnPresentation([[configuration copy] autorelease]);
    checkRootViewResizeJoin([[configuration copy] autorelease]);

    // In an open transaction, the new layout confirmation of the web process must also complete before the wait can
    // occur before the commit. The diagnostic trace records the start of this transaction, the app DOM display
    // confirmation, and the commit time on the same clock as the recorded frames.
    surfaceLayoutTraceStart();
    double traceBegan = CACurrentMediaTime() * 1000;
    __block BOOL prepared = NO;
    __block BOOL mainReady = NO;
    surfaceLayoutBegin(window, 103, ^(int allowed) { prepared = allowed; });
    check(prepared, @"a presentation preparation starts");
    sameOrigin.frame = NSMakeRect(180, 0, 220, 300);
    [main evaluateJavaScript:@"document.body.style.width='180px'" completionHandler:^(id value, NSError *error) {
        check(error == nil, @"the main DOM changes during preparation");
        surfaceLayoutAfterPresentation(main, ^{ mainReady = YES; });
    }];
    eventWait(@"the app DOM presents its new layout", ^BOOL { return mainReady; });
    check(surfaceLayoutCommit(window, 103), @"the app DOM confirms its new layout before native commit");
    // The commit of the hold sends nothing to the render server while another transaction of the thread is open; the flush
    // sends the transaction that carries it.
    [CATransaction flush];
    double traceEnded = CACurrentMediaTime() * 1000;
    double trace[4 * SURFACE_LAYOUT_TRACE_STAGES];
    size_t traced = surfaceLayoutTraceStop(trace, 4);
    check(traced == 1 && trace[0] == 103 && traceBegan <= trace[1] && trace[1] <= trace[4] && trace[4] <= trace[2] &&
        trace[2] <= trace[3] && trace[3] <= traceEnded,
        [NSString stringWithFormat:@"the trace records ticket 103 begun <= requested <= presented <= committed within the "
            "transaction (%zu records: ticket %.0f, begun %.3f, requested %.3f, presented %.3f, committed %.3f within %.3f..%.3f)",
            traced, trace[0], trace[1], trace[4], trace[2], trace[3], traceBegan, traceEnded]);
    check(traced == 1 && trace[5] == SURFACE_LAYOUT_COMMIT_PRESENT && trace[6] == 0,
        [NSString stringWithFormat:@"the trace names the presentation commit of ticket 103 with no other pair open "
            "(path %.0f, open %.0f)", trace[5], trace[6]]);
    // A commit that is the outermost transaction sends it inside the commit, so its flushed time is not later than the
    // committed time, which is taken when the commit returns.
    check(traced == 1 && trace[2] <= trace[7] && trace[7] <= traceEnded,
        [NSString stringWithFormat:@"the trace records when the transaction that carried the commit of ticket 103 was sent to "
            "the render server, after the presentation and by the flush (presented %.3f, committed %.3f, flushed %.3f, "
            "flush ended %.3f)", trace[2], trace[3], trace[7], traceEnded]);
    // A transaction whose presentation is checked again after the first check was answered records the presentation of its last
    // request: until that request is answered, its presented stays unrecorded, so presented never precedes requested (F1953).
    surfaceLayoutTraceStart();
    surfaceLayoutBegin(window, 112, ^(int allowed) {});
    uint64_t firstRequest = surfaceLayoutTraceRequested();
    surfaceLayoutTracePresented(firstRequest);
    uint64_t secondRequest = surfaceLayoutTraceRequested();
    check(surfaceLayoutCommit(window, 112), @"the transaction checked twice commits");
    size_t repeatTraced = surfaceLayoutTraceStop(trace, 4);
    check(firstRequest != secondRequest && repeatTraced == 1 && trace[0] == 112 && !isnan(trace[4]) &&
        (isnan(trace[2]) || trace[4] <= trace[2]),
        [NSString stringWithFormat:@"a second request without its presentation leaves presented unrecorded rather than before "
            "it (%zu records: ticket %.0f, requested %.3f, presented %.3f)", repeatTraced, trace[0], trace[4], trace[2]]);
    // Two requests answered in their order record the answer of the second, after the second request.
    surfaceLayoutTraceStart();
    surfaceLayoutBegin(window, 113, ^(int allowed) {});
    uint64_t earlier = surfaceLayoutTraceRequested();
    uint64_t later = surfaceLayoutTraceRequested();
    surfaceLayoutTracePresented(earlier);
    double betweenAnswers = CACurrentMediaTime() * 1000;
    surfaceLayoutTracePresented(later);
    check(surfaceLayoutCommit(window, 113), @"the transaction with two answered requests commits");
    size_t pairedTraced = surfaceLayoutTraceStop(trace, 4);
    check(pairedTraced == 1 && trace[0] == 113 && trace[4] <= trace[2] && betweenAnswers <= trace[2],
        [NSString stringWithFormat:@"two answered requests record the answer of the later request (%zu records: ticket %.0f, "
            "requested %.3f, presented %.3f, first answer before %.3f)", pairedTraced, trace[0], trace[4], trace[2],
            betweenAnswers]);
    surfaceLayoutBegin(window, 104, ^(int allowed) {});
    check(surfaceLayoutCommit(window, 104) && surfaceLayoutTraceStop(trace, 4) == 0,
        @"a stopped trace records nothing");

    // While the class frame stores its trace events, the end of a transaction stores its parts as native.layout.commit on the
    // clock of sp_mono_ns: the call, the commit of the hold, the flush, and the CPU and runnable time over the call (F1954).
    const int8_t frameTrace[SP_CLASS_COUNT] = {SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_TRACE};
    const int8_t errorsOnly[SP_CLASS_COUNT] = {SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR};
    check(sp_event_set_policy(frameTrace), @"the fixture stores the frame trace events");
    __block BOOL partsCommitted = NO;
    __block uint64_t partsBefore = 0, partsAfter = 0;
    NSArray<NSDictionary *> *partEvents = capturedEvents(^{
        surfaceLayoutBegin(window, 114, ^(int allowed) {});
        partsBefore = sp_mono_ns();
        partsCommitted = surfaceLayoutCommit(window, 114);
        partsAfter = sp_mono_ns();
    });
    check(sp_event_set_policy(errorsOnly), @"the fixture restores the default error-only event policy");
    NSDictionary *parts = nil;
    for (NSDictionary *event in partEvents) {
        if ([event[@"name"] isEqual:@"native.layout.commit"] && [event[@"fields"][@"ticket"] isEqual:@114]) parts = event[@"fields"];
    }
    uint64_t (^ns)(NSString *) = ^uint64_t(NSString *key) {
        id value = parts[key];
        return [value isKindOfClass:NSString.class] ? strtoull([value UTF8String], NULL, 10) : 0;
    };
    uint64_t partsEntered = ns(@"entered_ns"), partsCommit = ns(@"commit_ns"), partsCommittedAt = ns(@"committed_ns"),
        partsFlush = ns(@"flush_ns"), partsFlushed = ns(@"flushed_ns"), partsReturned = ns(@"returned_ns");
    check(partsCommitted && parts && [parts[@"path"] isEqual:@"present"] && partsBefore <= partsEntered &&
        partsEntered <= partsCommit && partsCommit <= partsCommittedAt && partsCommittedAt <= partsFlush &&
        partsFlush <= partsFlushed && partsFlushed <= partsReturned && partsReturned <= partsAfter &&
        [parts[@"cpu_ns"] isKindOfClass:NSString.class] && ns(@"cpu_ns") <= partsReturned - partsEntered &&
        ns(@"commit_cpu_ns") <= partsCommittedAt - partsCommit && [parts[@"runnable_ns"] isKindOfClass:NSString.class],
        [NSString stringWithFormat:@"the end of a transaction stores its parts in their order on the clock of sp_mono_ns (%@)",
            parts]);
    // A layer change outside every explicit transaction opens the implicit transaction of the thread, as a drawable that presents
    // with the transaction does, and the system commits that transaction at a later update of the display. The hold that opens
    // after it nests in it, so the commit of the layout sends the implicit transaction at once.
    surfaceLayoutTraceStart();
    sameOrigin.layer.opacity = 0.99f;
    surfaceLayoutBegin(window, 110, ^(int allowed) {});
    check(surfaceLayoutCommit(window, 110), @"the layout that opened inside the implicit transaction commits");
    double implicitEnded = CACurrentMediaTime() * 1000;
    size_t implicitTraced = surfaceLayoutTraceStop(trace, 4);
    check(implicitTraced == 1 && trace[0] == 110 && trace[3] <= trace[7] && trace[7] <= implicitEnded,
        [NSString stringWithFormat:@"the commit of a layout that opened inside the implicit transaction of the thread sends that "
            "transaction before the commit returns (%zu records: ticket %.0f, committed %.3f, flushed %.3f, returned %.3f)",
            implicitTraced, trace[0], trace[3], trace[7], implicitEnded]);
    sameOrigin.layer.opacity = 1;
    [CATransaction flush];
    surfaceLayoutTraceStart();
    surfaceLayoutBegin(window, 105, ^(int allowed) {});
    check(surfaceLayoutCommit(window, 105), @"the first capacity fixture commits");
    surfaceLayoutBegin(window, 106, ^(int allowed) {});
    check(surfaceLayoutCommit(window, 106), @"the second capacity fixture commits");
    size_t capacityCount = surfaceLayoutTraceStop(trace, 1);
    check(capacityCount == 2, [NSString stringWithFormat:
        @"the trace reports all records when output capacity is exceeded (got %zu, expected 2)", capacityCount]);
    // A layout transaction that commits inside another CATransaction pair of this code records that pair as open.
    surfaceLayoutTraceStart();
    surfaceLayoutBegin(window, 109, ^(int allowed) {});
    surfaceTransactionBegin();
    BOOL nestedCommitted = surfaceLayoutCommit(window, 109);
    double outerClosed = CACurrentMediaTime() * 1000;
    surfaceTransactionCommit();
    [CATransaction flush];
    size_t nestedCount = surfaceLayoutTraceStop(trace, 4);
    check(nestedCommitted && nestedCount == 1 && trace[0] == 109 && trace[5] == SURFACE_LAYOUT_COMMIT_PRESENT && trace[6] == 1,
        [NSString stringWithFormat:@"the trace records one other pair open at a nested commit (%zu records: ticket %.0f, "
            "path %.0f, open %.0f)", nestedCount, trace[0], trace[5], trace[6]]);
    // A nested commit reaches the render server only with the outermost transaction, so its record tells the two apart.
    check(nestedCount == 1 && trace[3] < outerClosed && outerClosed <= trace[7],
        [NSString stringWithFormat:@"the trace records a nested commit as sent to the render server when the outer pair "
            "closes, not at the commit (committed %.3f, outer pair closed at %.3f, flushed %.3f)", trace[3], outerClosed,
            trace[7]]);
    // A preparation that starts in the open transaction of its window takes the earlier one over: the earlier ticket no longer
    // commits by itself, and the commit of the later ticket sends the changes of both, so the trace records it for both.
    surfaceLayoutTraceStart();
    surfaceLayoutBegin(window, 110, ^(int allowed) {});
    surfaceLayoutBegin(window, 111, ^(int allowed) {});
    BOOL takenOverCommits = surfaceLayoutCommit(window, 110);
    BOOL carrierCommits = surfaceLayoutCommit(window, 111);
    [CATransaction flush];
    size_t carriedCount = surfaceLayoutTraceStop(trace, 4);
    const size_t next = SURFACE_LAYOUT_TRACE_STAGES;
    check(!takenOverCommits && carrierCommits && carriedCount == 2 && trace[0] == 110 && trace[next] == 111 &&
        trace[5] == SURFACE_LAYOUT_COMMIT_PRESENT && trace[next + 5] == SURFACE_LAYOUT_COMMIT_PRESENT &&
        !isnan(trace[3]) && !isnan(trace[7]) && !isnan(trace[next + 3]) && !isnan(trace[next + 7]),
        [NSString stringWithFormat:@"the commit of ticket 111 is recorded for ticket 110, which it took over (%zu records: ticket "
            "%.0f path %.0f committed %.3f flushed %.3f, ticket %.0f path %.0f committed %.3f flushed %.3f; the taken-over ticket "
            "commits by itself: %d)", carriedCount, trace[0], trace[5], trace[3], trace[7], trace[next], trace[next + 5],
            trace[next + 3], trace[next + 7], takenOverCommits]);

    SPWait externalWait = waitWhileBusy(main, external, scheme, NO, nil);
    check(externalWait.heldAtEnd,
        [NSString stringWithFormat:@"a busy external document does not delay the presentation wait (%.3fs)", externalWait.took]);

    SPWait visibleWait = waitWhileBusy(main, sameOrigin, scheme, NO, nil);
    check(visibleWait.heldAtEnd,
        [NSString stringWithFormat:@"a same-origin document does not own the app DOM presentation wait (%.3fs)", visibleWait.took]);
    // The display time is later than the request and is not later than the target time of the first refresh after the wait
    // ended, so it is the refresh that ended the wait. The display time is the target time of a display link tick. If the
    // main thread is late, the tick arrives after its target time, so the display time can precede the completion time.
    // Being later than the completion is not guaranteed.
    check(visibleWait.displayed > visibleWait.requested && visibleWait.displayed <= visibleWait.nextRefresh,
        [NSString stringWithFormat:@"the wait reports the display time of the presented frame (requested %.1fms, finished %.1fms, "
            "displayed %.1fms, next refresh %.1fms)", visibleWait.requested, visibleWait.finished, visibleWait.displayed,
            visibleWait.nextRefresh]);

    sameOrigin.hidden = YES;
    SPWait hiddenWait = waitWhileBusy(main, sameOrigin, scheme, NO, nil);
    check(hiddenWait.heldAtEnd,
        [NSString stringWithFormat:@"a hidden document of the main origin does not delay the wait (%.3fs)", hiddenWait.took]);

    SPWait mainWait = waitWhileBusy(main, main, scheme, YES, external);
    check(!mainWait.heldAtEnd, @"the app DOM must still confirm its own presentation");

    [window close];
    [window release];
    return failures ? 1 : 0;
}}
