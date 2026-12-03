// Checks that the end of the mouse handling of WebKit for a receipt wait, which WebKit reports after the input registration of the
// view ended and the view was released, touches nothing that was released with them: the receipts of the view go with its
// registration and its content controller, and a wait that the late report ends must not read them. The test runs with
// MallocScribble, so the memory of released receipts holds no object that a read could still find.
#import <Cocoa/Cocoa.h>
#import <stdlib.h>
#import <unistd.h>
#import "webview_input.h"
#import "support/event_wait.h"

static int failures;
static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

// A web view that keeps the end of its mouse handling, which the test runs at the moment it chooses.
@interface SPLateDrainView : WKWebView
@property(nonatomic, copy) void (^held)(void);
@end
@implementation SPLateDrainView
- (void)_doAfterProcessingAllPendingMouseEvents:(void (^)(void))done {
    self.held = done;
}
- (void)dealloc { [_held release]; [super dealloc]; }
@end

int main(int argc, char **argv) { @autoreleasepool {
    // MallocScribble applies to a process from its start, so the test starts itself again with it.
    if (!getenv("MallocScribble")) {
        setenv("MallocScribble", "1", 1);
        execv(argv[0], argv);
        fprintf(stderr, "FAIL: the test cannot start itself again with MallocScribble\n");
        return 1;
    }
    [NSApplication sharedApplication];
    __block int completed = 0;
    __block BOOL received = YES;
    void (^held)(void) = nil;
    @autoreleasepool {
        SPLateDrainView *view = [[SPLateDrainView alloc] initWithFrame:NSMakeRect(0, 0, 300, 200)];
        check(webviewInputRegister(view), @"the view registers for pointer input");
        webviewInputReceiveThenDrain(view, @"pointerdown", ^(BOOL value) { received = value; completed++; });
        eventWait(@"WebKit is asked for the end of its mouse handling", ^BOOL { return view.held != nil; });
        held = [view.held copy];
        view.held = nil;
        // The end of the registration ends the wait, and the release of the view, as at the close of its document, releases the
        // receipts of the view with its content controller.
        webviewInputUnregister(view);
        [view release];
    }
    check(completed == 1 && !received, @"the end of the registration completes the wait once");
    // WebKit reports the end of its mouse handling after the view and its receipts were released.
    @autoreleasepool { held(); }
    [held release];
    check(completed == 1, [NSString stringWithFormat:@"the late end of the mouse handling completes no wait again (%d)", completed]);
    return failures ? 1 : 0;
}}
