// Checks that a pointer of a page answers after an action of a person ended its gesture (docs/spec/exposure.md#named-pointers):
// in the virtual key window, a press and a drag of the pointer main on a registered page, then the press, the move or the scroll of a
// person, refuse the next drag with the interruption, and the next press and release of the pointer are delivered to the page. The
// actions of the person are dispatched in this process through sp_input_person, as diagnostics.input.person dispatches them, and
// the application is never active.
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#import "input_inject.h"
#import "input_person.h"
#import "input_virtual.h"
#import "support/event_wait.h"
#import "support/records.h"
#import "event_ring.h"
#import "webview_geometry.h"
#import "webview_input.h"
#import "window_facts.h"

static int failures = 0;

static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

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

// Sends phase of the pointer main at x, y and returns its answer, or the state at the limit of the wait as a rejected answer: a
// request that never answers fails the check instead of holding it.
static SPAnswer input(NSWindow *window, double x, double y, int phase, NSString *what) {
    __block SPAnswer answer = {NO, SP_INPUT_REJECTED, ""};
    sp_input_pointer_then(window, "main", x, y, phase, 0, 0, 0, 1, answered, &answer);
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

int main(void) { @autoreleasepool {
    // The failure of a press names the records of the native library, which the default policy partly refuses (docs/spec/logging.md#policy).
    const int8_t everything[SP_CLASS_COUNT] = {SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE};
    check(sp_event_set_policy(everything), @"the policy stores every level of every class");
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
    [NSApp finishLaunching];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];

    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(160, 160, 420, 300) styleMask:NSWindowStyleMaskTitled
        backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    window.contentView = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 420, 300)] autorelease];
    WKWebView *view = [[[WKWebView alloc] initWithFrame:NSMakeRect(0, 0, 420, 300)] autorelease];
    [window.contentView addSubview:view];
    check(sp_window_set_main_webview(window, view) != NULL, @"the page is the main web view of its window");
    check(webviewInputRegister(view), @"the page registers for pointer input");
    SPPageLoad *load = [[SPPageLoad new] autorelease];
    view.navigationDelegate = load;
    [view loadHTMLString:@"<!doctype html><style>html,body{margin:0;height:100%}</style><body>page</body>" baseURL:nil];
    [window orderBack:nil];
    eventWait(@"the page loads", ^BOOL { return load.finished; });
    view.navigationDelegate = nil;

    __block SPActivation activation = {NO, SP_ACTIVATE_REJECTED};
    sp_input_activate(window, activated, &activation);
    eventWait(@"the activation answers", ^BOOL { return activation.done; });
    check(activation.result == SP_ACTIVATE_DONE && sp_input_virtual_is(window),
        [NSString stringWithFormat:@"the window is the virtual key window (%d)", (int)activation.result]);

    const double x = 210, y = 150;
    NSArray<NSString *> *actions = @[ @"press", @"move", @"scroll" ];
    for (NSString *action in actions) {
        SPAnswer down = input(window, x, y, 1, [action stringByAppendingString:@": the press of the gesture answers"]);
        SPAnswer drag = input(window, x + 2, y, 2, [action stringByAppendingString:@": the drag of the gesture answers"]);
        check(down.result == SP_INPUT_DELIVERED && drag.result == SP_INPUT_DELIVERED,
            [NSString stringWithFormat:@"%@: the press and the drag of the gesture are delivered (%d %s, %d %s)", action,
                (int)down.result, down.reason, (int)drag.result, drag.reason]);
        char *error = NULL;
        check(sp_input_person((__bridge void *)window, action.UTF8String, x + 20, y + 10, &error),
            [NSString stringWithFormat:@"%@: the action of the person is dispatched (%s)", action, error ?: ""]);
        free(error);
        SPAnswer refused = input(window, x + 4, y, 2, [action stringByAppendingString:@": the drag after the action answers"]);
        check(refused.result == SP_INPUT_INTERRUPTED,
            [NSString stringWithFormat:@"%@: the drag after the action of the person answers the interruption (%d %s)", action,
                (int)refused.result, refused.reason]);
        __block SPAnswer press, release;
        NSString *records = capturedRecords(^{
            press = input(window, x, y, 1, [action stringByAppendingString:@": the next press answers"]);
            release = input(window, x, y, 3, [action stringByAppendingString:@": the next release answers"]);
        });
        check(press.result == SP_INPUT_DELIVERED && release.result == SP_INPUT_DELIVERED,
            [NSString stringWithFormat:@"%@: the next press and release of the pointer are delivered (%d %s, %d %s); records:\n%@", action,
                (int)press.result, press.reason, (int)release.result, release.reason, records]);
    }
    [window close];
    [window release];
    if (failures) fprintf(stderr, "%d failures\n", failures);
    return failures ? 1 : 0;
}}
