// Checks that a pointer answers at once over a page whose web process WebKit suspended (docs/spec/exposure.md#named-pointers): the
// document of a shown document region of a window that another window covers is hidden (docs/spec/native-surfaces.md#document-regions),
// WebKit suspends the web process of a hidden document that does no work, and a suspended process handles no mouse or scroll event,
// so a press that waited for the handling of WebKit never answered. The check covers the window, waits for the key-value change that
// reports the suspension, and requires that the press and the scroll over the region are refused with the suspension as their
// reason, that the suspension ends a wait for the input of the region, that a move, which waits for no handling, is sent, and that the main web view of the window, which renders while covered, still takes a move, a press and a release.
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#import <OSLog/OSLog.h>
#import "input_inject.h"
#import "input_virtual.h"
#import "support/event_wait.h"
#import "support/temporary_folder.h"
#import "document_view.h"
#import "event_ring.h"
#import "private/webkit.h"
#import "webview_geometry.h"
#import "webview_input.h"
#import "window_facts.h"

static int failures = 0;

static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

static const CGFloat kWidth = 420, kHeight = 300;

@interface SPPageLoad : NSObject <WKNavigationDelegate>
@property BOOL finished;
@end
@implementation SPPageLoad
- (void)webView:(WKWebView *)view didFinishNavigation:(WKNavigation *)navigation {
    (void)view;
    (void)navigation;
    self.finished = YES;
}
@end

typedef struct {
    BOOL done;
    sp_input_result result;
    char reason[512];
} SPAnswer;

static void answered(void *context, sp_input_result result, const sp_input_held *held, void *view) {
    (void)view;
    SPAnswer *answer = context;
    answer->result = result;
    snprintf(answer->reason, sizeof answer->reason, "%s", held && held->reason ? held->reason : "");
    answer->done = YES;
    eventWake();
}

// Sends phase of the pointer main at x, y and returns its answer, or the state at the limit of the wait as a rejected answer.
static SPAnswer input(NSWindow *window, double x, double y, int phase, NSString *what) {
    __block SPAnswer answer = {NO, SP_INPUT_REJECTED, ""};
    sp_input_pointer_then(window, "main", x, y, phase, 0, 0, phase == 4 ? 20 : 0, 1, answered, &answer);
    NSString *state = eventWaitUntil(what, 10, ^BOOL { return answer.done; }, ^NSString *{ return @"no answer"; });
    if (state) snprintf(answer.reason, sizeof answer.reason, "no answer: %s", state.UTF8String);
    return answer;
}

typedef struct { BOOL done; sp_activate_result result; } SPActivation;

static void activated(void *context, sp_activate_result result, const char *frontmost) {
    (void)frontmost;
    SPActivation *state = context;
    state->result = result;
    state->done = YES;
    eventWake();
}

static NSString *visibility(WKWebView *view) {
    __block NSString *value = nil;
    [view evaluateJavaScript:@"document.visibilityState" completionHandler:^(id result, NSError *error) {
        value = [(error ? error.localizedDescription : [result description]) copy];
        eventWake();
    }];
    eventWait(@"JavaScript answers", ^BOOL { return value != nil; });
    return [value autorelease];
}

// Wakes the wait of the check at each change of the throttle state of the observed web view.
@interface SPProcessState : NSObject
@end
@implementation SPProcessState
- (void)observeValueForKeyPath:(NSString *)keyPath ofObject:(id)object change:(NSDictionary *)change context:(void *)context {
    (void)keyPath;
    (void)object;
    (void)change;
    (void)context;
    eventWake();
}
@end

static void changed(void *context, const char *text) {
    (void)context;
    (void)text;
}

// Prints the records of WebKit about the throttle of the processes of this application (the category ProcessSuspension), which
// name why WebKit holds an assertion for a process, so a suspension that does not come names its cause in the output of the check.
static void printThrottleRecords(void) {
    NSError *error = nil;
    OSLogStore *store = [OSLogStore storeWithScope:OSLogStoreCurrentProcessIdentifier error:&error];
    if (!store) {
        fprintf(stderr, "  the log of this process cannot be read: %s\n", error.localizedDescription.UTF8String);
        return;
    }
    NSPredicate *predicate = [NSPredicate predicateWithFormat:@"subsystem == 'com.apple.WebKit' AND category == 'ProcessSuspension'"];
    OSLogEnumerator *entries = [store entriesEnumeratorWithOptions:0 position:nil predicate:predicate error:&error];
    if (!entries) {
        fprintf(stderr, "  the WebKit throttle records cannot be read: %s\n", error.localizedDescription.UTF8String);
        return;
    }
    NSArray<OSLogEntry *> *all = entries.allObjects;
    NSUInteger from = all.count > 120 ? all.count - 120 : 0;
    fprintf(stderr, "  the last %lu of %lu WebKit throttle records:\n", (unsigned long)(all.count - from), (unsigned long)all.count);
    for (NSUInteger index = from; index < all.count; index++) fprintf(stderr, "    %s\n", all[index].composedMessage.UTF8String);
}

static NSString *const kPage = @"<!doctype html><style>html,body{margin:0;height:100%}</style><body>page</body>";

int main(void) { @autoreleasepool {
    // On a Mac with at most four processor cores, WebKit holds the web process of a page that stopped being visible in the
    // foreground for the suspension delay of the process pool, 4 minutes by default (WebProcessActivityState::dropVisibleActivity);
    // with more cores it holds it in the background. The delay is registered as 1 s before WebKit reads it, so the region is suspended
    // within the wait of the check whatever the number of cores of the machine.
    [[NSUserDefaults standardUserDefaults] registerDefaults:@{@"DebugWebProcessSuspensionDelay": @1}];
    const int8_t everything[SP_CLASS_COUNT] = {SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE};
    check(sp_event_set_policy(everything), @"the policy stores every level of every class");
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
    [NSApp finishLaunching];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];

    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(160, 160, kWidth, kHeight) styleMask:NSWindowStyleMaskTitled
        backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    window.animationBehavior = NSWindowAnimationBehaviorNone;
    window.contentView = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, kWidth, kHeight)] autorelease];
    WKWebView *main = [[[WKWebView alloc] initWithFrame:window.contentView.bounds] autorelease];
    [window.contentView addSubview:main];
    void *surface = sp_surface_create(sp_window_set_main_webview(window, main));
    check(surface != NULL, @"a surface is created in the window");
    check(webviewInputRegister(main), @"the main web view registers for pointer input");
    webviewSetFrame(surface, 0, 0, kWidth, kHeight);
    webviewSetSurfaceHidden(surface, false);
    SPPageLoad *load = [[SPPageLoad new] autorelease];
    main.navigationDelegate = load;
    [main loadHTMLString:kPage baseURL:nil];
    [window orderBack:nil];
    eventWait(@"the main page loads", ^BOOL { return load.finished; });
    main.navigationDelegate = nil;

    // The region covers the right half of the content; the main web view shows in the left half.
    NSString *store = [temporaryFolder(@"soksak-input-hidden-page-") stringByAppendingPathComponent:@"store"];
    void *document = sp_document_create(surface, store.fileSystemRepresentation, NULL, NULL, NULL, NULL, false, changed, NULL);
    check(document != NULL, [NSString stringWithFormat:@"a document region is created in the surface: %s", sp_document_last_error()]);
    if (!document) return 1;
    sp_document_place(document, kWidth / 2, 0, 0, 0, true);
    WKWebView *region = (WKWebView *)document;
    SPPageLoad *regionLoad = [[SPPageLoad new] autorelease];
    region.navigationDelegate = regionLoad;
    [region loadHTMLString:kPage baseURL:nil];
    eventWait(@"the region page loads", ^BOOL { return regionLoad.finished; });

    __block SPActivation activation = {NO, SP_ACTIVATE_REJECTED};
    sp_input_activate(window, activated, &activation);
    eventWait(@"the activation answers", ^BOOL { return activation.done; });
    check(activation.result == SP_ACTIVATE_DONE && sp_input_virtual_is(window),
        [NSString stringWithFormat:@"the window is the virtual key window (%d)", (int)activation.result]);

    // A wait for the receipt of an input ends at the ends of its web view (webview_input.h); the suspension of the web process is one
    // of them, because a suspended process handles no input until WebKit resumes it, so a wait that the suspension finds would not end.
    __block NSString *regionEnd = nil;
    id regionEndToken = webviewInputObserveEnd(region, ^(NSString *end) {
        regionEnd = [end copy];
        eventWake();
    });

    NSWindow *cover = [[NSWindow alloc] initWithContentRect:NSInsetRect(window.frame, -40, -40) styleMask:NSWindowStyleMaskBorderless
        backing:NSBackingStoreBuffered defer:NO];
    cover.releasedWhenClosed = NO;
    cover.animationBehavior = NSWindowAnimationBehaviorNone;
    cover.backgroundColor = NSColor.blackColor;
    [cover orderWindow:NSWindowAbove relativeTo:window.windowNumber];
    eventWait(@"the cover occludes the window", ^BOOL { return (window.occlusionState & NSWindowOcclusionStateVisible) == 0; });
    eventWait(@"the region document becomes hidden", ^BOOL { return [visibility(region) isEqual:@"hidden"]; });
    check([visibility(region) isEqual:@"hidden"], @"the document of the region of the covered window is hidden");
    SPProcessState *state = [[SPProcessState new] autorelease];
    [region addObserver:state forKeyPath:@"_webProcessState" options:0 context:NULL];
    NSString *suspension = eventWaitUntil(@"WebKit suspends the web process of the hidden region", 60, ^BOOL {
        return region._webProcessState == SPWebProcessStateSuspended;
    }, ^NSString *{ return [NSString stringWithFormat:@"state %ld", (long)region._webProcessState]; });
    check(suspension == nil, [NSString stringWithFormat:@"WebKit suspends the web process of the hidden region (%@)", suspension ?: @""]);
    if (suspension) printThrottleRecords();

    NSString *ended = eventWaitUntil(@"the suspension ends the input wait of the region", 10, ^BOOL { return regionEnd != nil; },
        ^NSString *{ return @"no end"; });
    check(ended == nil && [regionEnd containsString:@"suspended"],
        [NSString stringWithFormat:@"the suspension of the web process ends a wait for the input of the region (%@)", regionEnd ?: ended]);
    if (!regionEnd) webviewInputForgetEnd(regionEndToken);
    [regionEnd release];

    const double regionX = kWidth * 3 / 4, mainX = kWidth / 4, y = kHeight / 2;
    SPAnswer regionMove = input(window, regionX, y, 0, @"the move over the region answers");
    check(regionMove.result == SP_INPUT_DELIVERED, [NSString stringWithFormat:@"the move over the region is sent (%d %s)",
        (int)regionMove.result, regionMove.reason]);
    NSArray<NSArray *> *phases = @[ @[ @1, @"press" ], @[ @4, @"scroll" ] ];
    for (NSArray *entry in phases) {
        int phase = [entry[0] intValue];
        SPAnswer answer = input(window, regionX, y, phase, [NSString stringWithFormat:@"the %@ over the region answers", entry[1]]);
        check(answer.done && answer.result == SP_INPUT_REJECTED && strstr(answer.reason, "suspended") != NULL,
            [NSString stringWithFormat:@"the %@ over the hidden document of the region is refused with the suspension as its reason (%d %s)",
                entry[1], (int)answer.result, answer.reason]);
    }
    SPAnswer move = input(window, mainX, y, 0, @"the move over the main web view answers");
    SPAnswer press = input(window, mainX, y, 1, @"the press over the main web view answers");
    SPAnswer release = input(window, mainX, y, 3, @"the release over the main web view answers");
    check(move.result == SP_INPUT_DELIVERED && press.result == SP_INPUT_DELIVERED && release.result == SP_INPUT_DELIVERED,
        [NSString stringWithFormat:@"the main web view of the covered window takes the move, the press and the release (%d %s, %d %s, %d %s)",
            (int)move.result, move.reason, (int)press.result, press.reason, (int)release.result, release.reason]);

    [region removeObserver:state forKeyPath:@"_webProcessState" context:NULL];
    [cover close];
    [cover release];
    sp_document_close(document);
    sp_surface_close(surface);
    [window close];
    [window release];
    if (failures) fprintf(stderr, "%d failures\n", failures);
    return failures ? 1 : 0;
}}
