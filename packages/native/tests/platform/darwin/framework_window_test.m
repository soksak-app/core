// Checks the window functions of the gpuikit framework adapter (framework_window.h) on a window that the check creates and does
// not order front: the state that they read, the title, the frame and the autoresizing that they change, the refusals, and the
// window events of the observation. The check does not activate the application.
#import <Cocoa/Cocoa.h>
#include <math.h>
#import "framework_window.h"

static int failures;
static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

// Whether a call failed with the reason, which it frees.
static bool refusedWith(bool done, char *failure, const char *reason) {
    bool refused = !done && failure && strcmp(failure, reason) == 0;
    free(failure);
    return refused;
}

// The events of the observation, as "<window address> <event>" lines.
static NSMutableArray<NSString *> *events;

static void changed(void *context, void *window, int event) {
    [(NSMutableArray<NSString *> *)context addObject:[NSString stringWithFormat:@"%p %d", window, event]];
}

int main(void) { @autoreleasepool {
    [NSApplication sharedApplication];
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(100, 120, 400, 300)
        styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskResizable
        backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    char *failure = NULL;

    sp_framework_window_state state;
    bool done = sp_framework_window_read(window, &state, &failure);
    check(done && !failure && state.frame[2] == window.frame.size.width && state.frame[3] == window.frame.size.height
        && state.content[0] == 400 && state.content[1] == 300 && state.scale == window.backingScaleFactor && !state.key
        && !state.fullscreen && !state.minimized, @"the read state holds the frame, the content size and the flags of the window");
    check(state.has_screen == (NSScreen.mainScreen != nil), @"the read state has a screen when the system has a main screen");

    done = sp_framework_window_set_title(window, "Framework title", &failure);
    char *title = NULL;
    bool read = done && sp_framework_window_title(window, &title, &failure);
    check(read && title && strcmp(title, "Framework title") == 0 && [window.title isEqual:@"Framework title"],
        @"the title that the adapter sets is the title of the window and the title that it reads");
    free(title);

    done = sp_framework_window_set_size(window, 500, 350, &failure);
    check(done && window.frame.size.width == 500 && window.frame.size.height == 350 && window.frame.origin.x == 100,
        @"a size change keeps the origin of the frame");
    done = sp_framework_window_set_origin(window, 140, 160, &failure);
    check(done && window.frame.origin.x == 140 && window.frame.origin.y == 160, @"an origin change moves the frame");
    check(refusedWith(sp_framework_window_set_size(window, NAN, 10, &failure), failure, "the size is not finite and positive"),
        @"a size that is not finite is refused");
    check(refusedWith(sp_framework_window_read(NULL, &state, &failure), failure, "the window is missing"),
        @"a missing window is refused");

    void *content = NULL;
    done = sp_framework_window_content_view(window, &content, &failure);
    check(done && content == window.contentView, @"the content view is the content view of the window");
    void *owner = NULL;
    done = sp_framework_view_window(content, &owner, &failure);
    check(done && owner == window, @"the window of the content view is the window");
    [(NSWindow *)owner release];
    NSView *loose = [[NSView alloc] initWithFrame:NSZeroRect];
    check(refusedWith(sp_framework_view_window(loose, &owner, &failure), failure, "the view is not in a window"),
        @"a view outside a window has no window");
    done = sp_framework_view_autoresize(loose, true, &failure);
    check(done && loose.autoresizingMask == (NSViewWidthSizable | NSViewHeightSizable),
        @"an autoresizing view follows the width and the height of its superview");
    done = sp_framework_view_autoresize(loose, false, &failure);
    check(done && loose.autoresizingMask == NSViewNotSizable, @"a view without autoresizing follows no size of its superview");
    [loose release];

    const char *names[] = {"NSWindowDidResizeNotification", "NSWindowDidMoveNotification", "NSWindowDidBecomeKeyNotification",
        "NSWindowDidResignKeyNotification", "NSWindowWillCloseNotification"};
    bool named = true;
    for (int event = 0; event < 5; event++) {
        const char *name = sp_framework_window_event_notification(event);
        named = named && name && strcmp(name, names[event]) == 0;
    }
    check(named && sp_framework_window_event_notification(5) == NULL, @"each window event names its notification of AppKit");

    events = [NSMutableArray array];
    done = sp_framework_windows_observe(changed, events, &failure);
    check(done && !failure, @"the observation of the windows starts");
    check(refusedWith(sp_framework_windows_observe(changed, events, &failure), failure, "the windows are observed already"),
        @"a second observation is refused");
    sp_framework_window_set_size(window, 520, 360, &failure);
    NSString *resized = [NSString stringWithFormat:@"%p %d", window, SP_FRAMEWORK_WINDOW_RESIZED];
    check([events containsObject:resized], @"a resize of a window is reported with its window");
    [events removeAllObjects];
    [window close];
    NSString *closing = [NSString stringWithFormat:@"%p %d", window, SP_FRAMEWORK_WINDOW_CLOSING];
    check([events containsObject:closing], @"the close of a window is reported with its window before the call returns");

    __block bool offDone = true;
    __block char *offFailure = NULL;
    sp_framework_window_state *target = &state;
    dispatch_sync(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
        offDone = sp_framework_window_read(window, target, &offFailure);
    });
    check(refusedWith(offDone, offFailure, "the window read runs on the main thread"), @"a call off the main thread is refused");
    [window release];
    return failures == 0 ? 0 : 1;
} }
