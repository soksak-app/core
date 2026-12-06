#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#include <math.h>
#include <pthread.h>
#include <stdlib.h>
#include <string.h>

#import "framework_window.h"

// Sets *failure to a copy of reason and answers false; a missing failure address is a defect of the caller, which ends the process.
static bool refuse(char **failure, const char *reason) {
    if (!failure) abort();
    *failure = strdup(reason);
    return false;
}

// Answers true after it cleared *failure.
static bool done(char **failure) {
    *failure = NULL;
    return true;
}

// Whether a call may run: a call off the main thread sets *failure to its reason and may not, and a missing failure address is a
// defect of the caller, which ends the process.
static bool admitted(const char *what, char **failure) {
    if (!failure) abort();
    if (!pthread_main_np()) {
        char *reason = NULL;
        if (asprintf(&reason, "%s runs on the main thread", what) < 0) abort();
        *failure = reason;
        return false;
    }
    return true;
}

static void writeRect(NSRect rect, double *out) {
    out[0] = rect.origin.x;
    out[1] = rect.origin.y;
    out[2] = rect.size.width;
    out[3] = rect.size.height;
}

bool sp_framework_window_read(void *handle, sp_framework_window_state *state, char **failure) {
    if (!admitted("the window read", failure)) return false;
    if (!handle) return refuse(failure, "the window is missing");
    if (!state) return refuse(failure, "the window state address is missing");
    NSWindow *window = (NSWindow *)handle;
    NSView *content = window.contentView;
    if (!content) return refuse(failure, "the window has no content view");
    memset(state, 0, sizeof *state);
    writeRect(window.frame, state->frame);
    NSScreen *screen = window.screen ?: NSScreen.mainScreen;
    state->has_screen = screen != nil;
    if (screen) writeRect(screen.frame, state->screen);
    state->content[0] = content.frame.size.width;
    state->content[1] = content.frame.size.height;
    state->scale = window.backingScaleFactor;
    state->key = window.isKeyWindow;
    state->zoomed = window.isZoomed;
    state->fullscreen = (window.styleMask & NSWindowStyleMaskFullScreen) != 0;
    state->minimized = window.isMiniaturized;
    return done(failure);
}

bool sp_framework_window_title(void *handle, char **title, char **failure) {
    if (!admitted("the window title", failure)) return false;
    if (!handle) return refuse(failure, "the window is missing");
    if (!title) return refuse(failure, "the title address is missing");
    const char *text = ((NSWindow *)handle).title.UTF8String;
    *title = strdup(text ? text : "");
    return done(failure);
}

bool sp_framework_window_set_title(void *handle, const char *title, char **failure) {
    if (!admitted("the window title", failure)) return false;
    if (!handle) return refuse(failure, "the window is missing");
    if (!title) return refuse(failure, "the title is missing");
    NSString *text = [NSString stringWithUTF8String:title];
    if (!text) return refuse(failure, "the title is no UTF-8 text");
    ((NSWindow *)handle).title = text;
    return done(failure);
}

bool sp_framework_window_focus(void *handle, char **failure) {
    if (!admitted("the window focus", failure)) return false;
    if (!handle) return refuse(failure, "the window is missing");
    [(NSWindow *)handle makeKeyAndOrderFront:nil];
    if (!NSApp.isActive) [NSApp activate];
    return done(failure);
}

bool sp_framework_window_close(void *handle, char **failure) {
    if (!admitted("the window close", failure)) return false;
    if (!handle) return refuse(failure, "the window is missing");
    [(NSWindow *)handle performClose:nil];
    return done(failure);
}

bool sp_framework_window_set_size(void *handle, double width, double height, char **failure) {
    if (!admitted("the window size", failure)) return false;
    if (!handle) return refuse(failure, "the window is missing");
    if (!isfinite(width) || !isfinite(height) || width < 0 || height < 0) return refuse(failure, "the size is not finite and positive");
    NSWindow *window = (NSWindow *)handle;
    [window setFrame:NSMakeRect(window.frame.origin.x, window.frame.origin.y, width, height) display:YES];
    return done(failure);
}

bool sp_framework_window_set_origin(void *handle, double x, double y, char **failure) {
    if (!admitted("the window origin", failure)) return false;
    if (!handle) return refuse(failure, "the window is missing");
    if (!isfinite(x) || !isfinite(y)) return refuse(failure, "the origin is not finite");
    [(NSWindow *)handle setFrameOrigin:NSMakePoint(x, y)];
    return done(failure);
}

bool sp_framework_window_zoom(void *handle, bool zoomed, char **failure) {
    if (!admitted("the window zoom", failure)) return false;
    if (!handle) return refuse(failure, "the window is missing");
    NSWindow *window = (NSWindow *)handle;
    if (window.isZoomed != zoomed) [window zoom:nil];
    return done(failure);
}

bool sp_framework_window_content_view(void *handle, void **view, char **failure) {
    if (!admitted("the content view", failure)) return false;
    if (!handle) return refuse(failure, "the window is missing");
    if (!view) return refuse(failure, "the view address is missing");
    NSView *content = ((NSWindow *)handle).contentView;
    if (!content) return refuse(failure, "the window has no content view");
    *view = content;
    return done(failure);
}

bool sp_framework_view_window(void *handle, void **window, char **failure) {
    if (!admitted("the window of a view", failure)) return false;
    if (!handle) return refuse(failure, "the view is missing");
    if (!window) return refuse(failure, "the window address is missing");
    NSWindow *owner = ((NSView *)handle).window;
    if (!owner) return refuse(failure, "the view is not in a window");
    *window = [owner retain];
    return done(failure);
}

bool sp_framework_view_autoresize(void *handle, bool resize, char **failure) {
    if (!admitted("the autoresizing of a view", failure)) return false;
    if (!handle) return refuse(failure, "the view is missing");
    ((NSView *)handle).autoresizingMask = resize ? NSViewWidthSizable | NSViewHeightSizable : NSViewNotSizable;
    return done(failure);
}

bool sp_framework_webview_configuration(void *handle, void **configuration, char **failure) {
    if (!admitted("the configuration of a web view", failure)) return false;
    if (!handle) return refuse(failure, "the web view is missing");
    if (!configuration) return refuse(failure, "the configuration address is missing");
    // The configuration property answers a copy of the configuration of the web view, which shares its process pool, its data
    // store and its URL scheme handlers.
    *configuration = [((WKWebView *)handle).configuration retain];
    return done(failure);
}

// The notification of each event, in the order of the event numbers of framework_window.h.
static NSNotificationName notificationOf(int event) {
    switch (event) {
    case SP_FRAMEWORK_WINDOW_RESIZED: return NSWindowDidResizeNotification;
    case SP_FRAMEWORK_WINDOW_MOVED: return NSWindowDidMoveNotification;
    case SP_FRAMEWORK_WINDOW_FOCUSED: return NSWindowDidBecomeKeyNotification;
    case SP_FRAMEWORK_WINDOW_UNFOCUSED: return NSWindowDidResignKeyNotification;
    case SP_FRAMEWORK_WINDOW_CLOSING: return NSWindowWillCloseNotification;
    default: return nil;
    }
}

const char *sp_framework_window_event_notification(int event) {
    NSNotificationName name = notificationOf(event);
    return name ? name.UTF8String : NULL;
}

// Whether the observation of sp_framework_windows_observe exists; it is read and set on the main thread only.
static bool windowsObserved;

bool sp_framework_windows_observe(void (*changed)(void *context, void *window, int event), void *context, char **failure) {
    if (!admitted("the window observation", failure)) return false;
    if (!changed) return refuse(failure, "the function of the window observation is missing");
    if (windowsObserved) return refuse(failure, "the windows are observed already");
    windowsObserved = true;
    NSNotificationCenter *center = NSNotificationCenter.defaultCenter;
    for (int event = SP_FRAMEWORK_WINDOW_RESIZED; event <= SP_FRAMEWORK_WINDOW_CLOSING; event++) {
        // The observer lives as long as the process, so its token is not kept. A notification of a window names that window as its
        // object; without a queue the block runs at the post, on the main thread that posts the window notifications, so the close
        // is reported before the window closes.
        [center addObserverForName:notificationOf(event) object:nil queue:nil usingBlock:^(NSNotification *note) {
            changed(context, note.object, event);
        }];
    }
    return done(failure);
}
