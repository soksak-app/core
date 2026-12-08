// Reads the native values of the window state that the host publishes (host.window, host.screens, host.dock).
#import <Cocoa/Cocoa.h>
#import <sys/sysctl.h>
#import <WebKit/WebKit.h>
#import <objc/runtime.h>
#import <CommonCrypto/CommonDigest.h>
#include <errno.h>
#include <signal.h>
#import "window_facts.h"
#import "window_order.h"
#import "input_virtual.h"
#import "observe_objc.h"
#import "activity_observers.h"
#import "application_log.h"
#import "event_ring.h"
#import "webview_geometry.h"
#import "private/webkit.h"
#import "surface_layout.h"
#import "webview_navigation.h"
#import "webview_dialogs.h"
#import "document_view.h"
#import "input_reference.h"

static const char mainWebviewKey;

void *sp_window_register_main_webview(void *handle, void *mainHandle, const char **failure) {
    NSCAssert(NSThread.isMainThread, @"window registration requires the UI thread");
    NSWindow *window = (NSWindow *)handle;
    WKWebView *main = (WKWebView *)mainHandle;
    if (!window || ![main isKindOfClass:WKWebView.class] || main.window != window) {
        *failure = "the main web view to register is missing or belongs to another window";
        return NULL;
    }
    NSValue *registered = objc_getAssociatedObject(window, &mainWebviewKey);
    if (registered && registered.nonretainedObjectValue != main) {
        *failure = "the window already has another main web view";
        return NULL;
    }
    if (registered) {
        void *composition = sp_webview_window_composition(main);
        if (!composition) *failure = "the registered main web view has no window composition";
        return composition;
    }
    // The layout indicator waits for the next presentation of this web view, so this web view must
    // render at the display refresh rate.
    if (!surfaceLayoutRenderAtDisplayRate(main)) {
        *failure = "the main web view cannot render at the display rate";
        return NULL;
    }
    // The layout transaction waits for the rendering update of this web view that shows the drawing of each preparation
    // (docs/spec/native-surfaces.md#drawing-presentation).
    const char *drawn = surfaceLayoutWatchDrawn(window, main);
    if (drawn) {
        *failure = drawn;
        return NULL;
    }
    // For the same reason this web view renders while the window is occluded, so that the layout indicator of an
    // occluded window and the commands that wait for it finish.
    if (!sp_webview_render_occluded(main, true)) {
        *failure = "the main web view cannot render while its window is occluded";
        return NULL;
    }
    // Open the new document of the main frame in a new process so that a reload and a page change do
    // not keep the previous document.
    if (!sp_webview_replace_documents_in_new_process(main)) {
        *failure = "the main web view cannot open its documents in a new process";
        return NULL;
    }
    // The main web view of a host is registered for input only when its first modal opens, so its dialogs are routed here.
    sp_webview_route_dialogs(main);
    void *composition = sp_webview_window_composition(main);
    if (!composition) {
        *failure = "the main web view is the content view of its window, so no window composition can wrap it";
        return NULL;
    }
    objc_setAssociatedObject(window, &mainWebviewKey, [NSValue valueWithNonretainedObject:main], OBJC_ASSOCIATION_RETAIN);
    return composition;
}

void *sp_window_set_main_webview(void *handle, void *mainHandle) {
    const char *failure = NULL;
    void *composition = sp_window_register_main_webview(handle, mainHandle, &failure);
    if (!composition) sp_log_error("window facts", failure);
    return composition;
}

void *sp_window_main_webview(void *handle) {
    NSWindow *window = (NSWindow *)handle;
    NSValue *registered = objc_getAssociatedObject(window, &mainWebviewKey);
    return registered.nonretainedObjectValue;
}

static WKWebView *mainWebview(NSWindow *window) { return sp_window_main_webview(window); }

static BOOL webviewFocused(NSView *view) {
    NSResponder *responder = view.window.firstResponder;
    if (responder == view) return YES;
    return [responder isKindOfClass:NSView.class] && [(NSView *)responder isDescendantOf:view];
}

// The JSON text of value, which the caller frees with free, or NULL with *error set to the reason, which the caller frees with free.
static char *serializedJSON(id value, char **error) {
    *error = NULL;
    NSData *data = [NSJSONSerialization dataWithJSONObject:value options:0 error:nil];
    if (!data) {
        *error = strdup("the facts could not be serialized");
        return NULL;
    }
    char *text = malloc(data.length + 1);
    memcpy(text, data.bytes, data.length);
    text[data.length] = 0;
    return text;
}

// The JSON text of value for a function without an error channel, which writes the reason of a failure to the application log.
static char *copyJSON(id value) {
    char *error = NULL;
    char *text = serializedJSON(value, &error);
    if (!text) {
        sp_log_error("window facts", error);
        free(error);
    }
    return text;
}

void sp_facts_free(char *text) { free(text); }

static CGFloat primaryTop(void) { return NSMaxY(NSScreen.screens.firstObject.frame); }

static NSDictionary *screenRect(NSRect rect) {
    return @{ @"x": @(rect.origin.x), @"y": @(primaryTop() - NSMaxY(rect)),
        @"width": @(rect.size.width), @"height": @(rect.size.height) };
}

// Converts a rectangle in window base coordinates (origin at the bottom left) to coordinates relative to
// the top left of the content area. The content view is at the origin of the window base coordinates.
static NSDictionary *windowRect(NSWindow *window, NSRect base) {
    CGFloat height = window.contentView.frame.size.height;
    return @{ @"x": @(base.origin.x), @"y": @(height - NSMaxY(base)),
        @"width": @(base.size.width), @"height": @(base.size.height) };
}

static void collectWebViews(NSView *view, NSMutableArray<WKWebView *> *found) {
    // A parent is drawn before its children, and among the subviews of one parent a later one is drawn above.
    if ([view isKindOfClass:WKWebView.class]) [found addObject:(WKWebView *)view];
    for (NSView *child in view.subviews) collectWebViews(child, found);
}

// The WebContent processes that a reading of the window facts saw hold a page of the application, each with whether the process
// pool of its page keeps a process cache. A process stays here while it lives after its last page is gone, so a reading reports it
// as a process without a page until it ends.
static NSMutableDictionary<NSNumber *, NSNumber *> *pageProcesses;

// Whether the process pool of view keeps a process cache. A pool that does not answer the capacity may keep a process. The
// deprecation notice of WKProcessPool means that creating several pools has no effect; the cache capacity exists only in this
// class, so it is read on the pool that the web view uses.
static BOOL poolKeepsCache(WKWebView *view) {
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    WKProcessPool *pool = view.configuration.processPool;
#pragma clang diagnostic pop
    return !pool || ![pool respondsToSelector:@selector(_processCacheCapacity)] || pool._processCacheCapacity > 0;
}

// The WebContent processes that hold a page of a web view in a window of the application now, each with poolKeepsCache of its
// web view.
static NSMutableDictionary<NSNumber *, NSNumber *> *processesWithPages(void) {
    NSMutableDictionary<NSNumber *, NSNumber *> *found = [NSMutableDictionary dictionary];
    for (NSWindow *each in NSApp.windows) {
        NSMutableArray<WKWebView *> *views = [NSMutableArray array];
        if (each.contentView) collectWebViews(each.contentView, views);
        for (WKWebView *view in views) {
            pid_t process = view._webProcessIdentifier;
            if (process > 0) found[@(process)] = @(poolKeepsCache(view));
        }
    }
    return found;
}

// Whether process lives. A process that exits is marked exiting (P_WEXIT) before the system posts its exit and stays a zombie
// until its parent reaps it, and kill answers both as a process, so the state of the process decides: an exiting process and a
// zombie do not live.
static BOOL lives(pid_t process) {
    int name[] = { CTL_KERN, KERN_PROC, KERN_PROC_PID, process };
    struct kinfo_proc info;
    size_t size = sizeof info;
    if (sysctl(name, 4, &info, &size, NULL, 0) != 0) return errno != ESRCH; // silent: a process that the table cannot read for another reason than its absence lives, as kill answers it
    if (size == 0) return NO; // silent: a process that the table no longer holds answers no row, so it does not live
    return info.kp_proc.p_stat != SZOMB && !(info.kp_proc.p_flag & P_WEXIT);
}

// The rows {pid, ending} of the WebContent processes that held a page of the application and hold none now, while they live, in
// the order of their pid. ending is true when the process pool of its last page keeps no process cache (_processCacheCapacity 0):
// WebKit then ends a process whose last page is gone, so its exit is an event that the close of its pages makes. When the pool has
// a cache, a process without a page may stay in it, and ending is false. The pool is the one read while the process held a page,
// so a reading makes no configuration and no pool.
static NSArray *pagelessProcesses(void) {
    NSMutableDictionary<NSNumber *, NSNumber *> *current = processesWithPages();
    if (!pageProcesses) pageProcesses = [[NSMutableDictionary alloc] init];
    NSMutableArray *rows = [NSMutableArray array];
    for (NSNumber *process in [pageProcesses.allKeys sortedArrayUsingSelector:@selector(compare:)]) {
        if (current[process]) continue;
        if (!lives(process.intValue)) {
            [pageProcesses removeObjectForKey:process];
            continue;
        }
        // The fact is a boolean, so it is boxed from a BOOL constant rather than from the negation of a number.
        [rows addObject:@{ @"pid": process, @"ending": [pageProcesses[process] boolValue] ? @NO : @YES }];
    }
    [pageProcesses addEntriesFromDictionary:current];
    return rows;
}

static void collectSurfaces(NSWindow *window, NSView *view, NSMutableArray *found) {
    NSView *plane = sp_surface_native_plane(view);
    if (plane && plane.superview == view) {
        NSMutableDictionary *row = [windowRect(window, [view convertRect:view.bounds toView:nil]) mutableCopy];
        row[@"view"] = @((unsigned long long)(uintptr_t)view);
        row[@"hidden"] = @(view.isHiddenOrHasHiddenAncestor);
        [found addObject:row];
        [row release];
    }
    for (NSView *child in view.subviews) collectSurfaces(window, child, found);
}

// The system pointer in screen coordinates, or the injected position of a virtual key window, which is the position of its pages.
NSDictionary *sp_window_order_in(NSArray<NSDictionary *> *windows, NSInteger number, pid_t pid) {
    NSMutableArray<NSDictionary *> *shown = [NSMutableArray array];
    for (NSDictionary *row in windows) {
        if (row[(id)kCGWindowAlpha] && [row[(id)kCGWindowAlpha] doubleValue] <= 0) continue;
        [shown addObject:row];
    }
    NSUInteger own = NSNotFound;
    for (NSUInteger at = 0; at < shown.count; at++) {
        if ([shown[at][(id)kCGWindowNumber] integerValue] == number) { own = at; break; }
    }
    if (own == NSNotFound) return nil;
    NSInteger layer = [shown[own][(id)kCGWindowLayer] integerValue];
    CGRect bounds = CGRectNull;
    CGRectMakeWithDictionaryRepresentation((CFDictionaryRef)shown[own][(id)kCGWindowBounds], &bounds);
    NSUInteger index = 0, count = 0;
    BOOL otherInFront = NO;
    for (NSUInteger at = 0; at < shown.count; at++) {
        NSDictionary *row = shown[at];
        if ([row[(id)kCGWindowLayer] integerValue] != layer) continue;
        count++;
        if (at >= own) continue;
        index++;
        if ([row[(id)kCGWindowOwnerPID] intValue] == pid) continue;
        CGRect other = CGRectNull;
        CGRectMakeWithDictionaryRepresentation((CFDictionaryRef)row[(id)kCGWindowBounds], &other);
        if (!CGRectIsEmpty(CGRectIntersection(bounds, other))) otherInFront = YES;
    }
    return @{ @"index": @(index), @"count": @(count), @"otherInFront": @(otherInFront) };
}

NSArray<NSDictionary *> *sp_window_in_front_in(NSArray<NSDictionary *> *windows, NSInteger number) {
    NSUInteger own = NSNotFound;
    for (NSUInteger at = 0; at < windows.count; at++) {
        if ([windows[at][(id)kCGWindowNumber] integerValue] == number) { own = at; break; }
    }
    if (own == NSNotFound) return nil;
    CGRect bounds = CGRectNull;
    if (!CGRectMakeWithDictionaryRepresentation((CFDictionaryRef)windows[own][(id)kCGWindowBounds], &bounds)) return nil;
    NSMutableArray<NSDictionary *> *front = [NSMutableArray array];
    for (NSUInteger at = 0; at < own; at++) {
        NSDictionary *row = windows[at];
        if (row[(id)kCGWindowAlpha] && [row[(id)kCGWindowAlpha] doubleValue] <= 0) continue;
        CGRect other = CGRectNull;
        if (!CGRectMakeWithDictionaryRepresentation((CFDictionaryRef)row[(id)kCGWindowBounds], &other)) continue;
        if (CGRectIsEmpty(CGRectIntersection(bounds, other))) continue;
        [front addObject:@{
            @"number": row[(id)kCGWindowNumber] ?: (id)NSNull.null,
            @"owner": row[(id)kCGWindowOwnerName] ?: (id)NSNull.null,
            @"pid": row[(id)kCGWindowOwnerPID] ?: (id)NSNull.null,
            @"layer": row[(id)kCGWindowLayer] ?: (id)NSNull.null,
            @"x": @(CGRectGetMinX(other)), @"y": @(CGRectGetMinY(other)),
            @"width": @(CGRectGetWidth(other)), @"height": @(CGRectGetHeight(other)),
        }];
    }
    return front;
}

NSArray<NSDictionary *> *sp_window_in_front(NSInteger number) {
    NSArray *windows = CFBridgingRelease(CGWindowListCopyWindowInfo(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID));
    return sp_window_in_front_in(windows, number);
}

// The place of window number among the windows on the screen, or null when the window server does not show it or number is 0 (a
// window that AppKit does not show). It reads the window list of the window server, on any thread.
static id orderFact(long number) {
    if (number <= 0) return NSNull.null;
    // Each read of the window list is counted, so a check tells the reads that ask the window server from those that do not.
    static dispatch_once_t once;
    dispatch_once(&once, ^{ sp_observe_counter("window_facts.order", SP_OBSERVE_COUNT, "the reads of the window list for the order of a window"); });
    sp_observe_delivered("window_facts.order");
    NSArray *windows = CFBridgingRelease(CGWindowListCopyWindowInfo(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID));
    return sp_window_order_in(windows, number, getpid()) ?: (id)NSNull.null;
}

// The index of the display of the window in the list of sp_screens, or null when no display holds it.
static id displayFact(NSWindow *window) {
    NSUInteger index = window.screen ? [NSScreen.screens indexOfObject:window.screen] : NSNotFound;
    return index == NSNotFound ? (id)NSNull.null : @(index);
}

static NSDictionary *pointerFact(NSWindow *window) {
    double x = 0, y = 0;
    sp_input_virtual_real_mouse_location(&x, &y);
    NSPoint at = NSMakePoint(x, y);
    if (sp_input_virtual_point((__bridge void *)window, &x, &y)) at = [window convertPointToScreen:NSMakePoint(x, y)];
    return @{ @"x": @(at.x), @"y": @(primaryTop() - at.y) };
}

// The sheet attached to the window: null without one, else its kind and its frame in screen coordinates. An open panel is a save
// panel too, so it is judged first; an alert sheet is the window of an NSAlert, which is its delegate. A panel is the person's,
// and a check answers the dialogs of a window through host.dialog, so the facts carry no folder and no name of a panel.
static id sheetFact(NSWindow *window) {
    NSWindow *sheet = window.attachedSheet;
    if (!sheet) return NSNull.null;
    NSString *kind = [sheet isKindOfClass:NSOpenPanel.class] ? @"open"
        : [sheet isKindOfClass:NSSavePanel.class] ? @"save"
        : [(id)sheet.delegate isKindOfClass:NSAlert.class] ? @"alert"
        : @"other";
    return @{ @"kind": kind, @"frame": screenRect(sheet.frame) };
}

void *sp_window_facts_begin(void *handle, void *surfaceView, long *orderWindow, char **error) {
    NSCAssert(NSThread.isMainThread, @"the window facts read AppKit on the main thread");
    NSWindow *window = (NSWindow *)handle;
    *orderWindow = 0;
    *error = NULL;
    if (!window || !window.contentView || ((NSView *)surfaceView).window != window) {
        *error = strdup("the window has no content view or the view that holds its surfaces is not in it");
        return NULL;
    }
    if (window.isVisible) *orderWindow = window.windowNumber;
    NSView *content = window.contentView;
    NSMutableArray *controls = [NSMutableArray array];
    for (NSUInteger kind = NSWindowCloseButton; kind <= NSWindowZoomButton; kind++) {
        NSButton *button = [window standardWindowButton:kind];
        if (!button) continue;
        NSRect rect = [button convertRect:[button alignmentRectForFrame:button.bounds] toView:nil];
        NSMutableDictionary *row = [windowRect(window, rect) mutableCopy];
        row[@"hidden"] = @(button.isHiddenOrHasHiddenAncestor);
        [controls addObject:row];
        [row release];
    }
    NSMutableArray<WKWebView *> *views = [NSMutableArray array];
    collectWebViews(content, views);
    // The GPU process of WebKit draws the layers of the web views, so the sampler reads its memory through this fact
    // (docs/spec/performance-trace.md). _gpuProcessIdentifier is private (docs/operations/private-native-apis.md) and is 0 while the
    // view has no GPU process; every view of the application names the one GPU process, so the first that names one gives it.
    pid_t graphics = 0;
    for (WKWebView *view in views) {
        if (graphics == 0 && [view respondsToSelector:@selector(_gpuProcessIdentifier)]) graphics = view._gpuProcessIdentifier;
    }
    NSMutableArray *surfaces = [NSMutableArray array];
    collectSurfaces(window, content, surfaces);
    NSMutableArray *webviews = [NSMutableArray array];
    NSUInteger documents = 0;
    for (WKWebView *view in views) {
        NSRect rect = [view convertRect:view.bounds toView:nil];
        NSMutableDictionary *row = [windowRect(window, rect) mutableCopy];
        row[@"view"] = @((unsigned long long)(uintptr_t)view);
        row[@"hidden"] = @(view.isHiddenOrHasHiddenAncestor);
        row[@"focused"] = @(webviewFocused(view));
        // drawsBackground is a private KVC key. See docs/operations/private-native-apis.md.
        row[@"draws"] = [view valueForKey:@"drawsBackground"];
        row[@"alpha"] = @(view.underPageBackgroundColor.alphaComponent);
        row[@"main"] = @((BOOL)(view == mainWebview(window)));
        // _webProcessIdentifier is private (docs/operations/private-native-apis.md): the WebContent process of the view, 0
        // before it has one, so the memory of a document web view is attributed to its surface.
        row[@"process"] = @(view._webProcessIdentifier);
        // A document web view that the host blurs while a dialog is open carries the blur filter (sp_document_background).
        row[@"blurred"] = @((BOOL)(view.contentFilters.count > 0));
        int near60 = surfaceLayoutPrefersNear60FPS(view);
        row[@"near60fps"] = near60 < 0 ? (id)NSNull.null : @(near60 == 1);
        NSView *nativePlane = (NSView *)sp_surface_native_plane(view);
        BOOL document = view != mainWebview(window) && nativePlane && [view isDescendantOf:nativePlane];
        row[@"document"] = @(document);
        if (document) documents++;
        [webviews addObject:row];
        [row release];
    }
    // The first responder and the web view that contains it. Reports where keyboard input goes.
    // surface is the surface view that contains the first responder and uses the same reference as
    // view of nativeSurfaces.
    NSResponder *first = window.firstResponder;
    NSView *owner = [first isKindOfClass:NSView.class] ? (NSView *)first : nil;
    while (owner && ![owner isKindOfClass:WKWebView.class]) owner = owner.superview;
    NSView *surface = [first isKindOfClass:NSView.class] ? (NSView *)first : nil;
    while (surface) {
        NSView *plane = sp_surface_native_plane(surface);
        if (plane && plane.superview == surface) break;
        surface = surface.superview;
    }
    NSDictionary *responder = @{
        @"class": first ? NSStringFromClass(first.class) : @"",
        @"webview": @((unsigned long long)(uintptr_t)owner),
        @"surface": @((unsigned long long)(uintptr_t)surface),
        @"main": owner != nil && owner == mainWebview(window) ? @YES : @NO,
        // The diagnostic input reference is a view of the host outside the workbench (docs/spec/endpoint.md).
        @"reference": @(sp_input_reference_holds(window, first)),
    };
    return [[NSMutableDictionary alloc] initWithDictionary:@{
        @"responder": responder,
        @"frame": screenRect(window.frame),
        @"display": displayFact(window),
        @"pointer": pointerFact(window),
        @"content": @{ @"width": @(content.bounds.size.width), @"height": @(content.bounds.size.height) },
        @"scale": @(window.backingScaleFactor),
        // The refresh rate cannot be determined when the window is on no screen, so it is null.
        @"refreshRate": window.screen ? (id)@(window.screen.maximumFramesPerSecond) : (id)NSNull.null,
        @"key": @(sp_input_virtual_real_key(handle)),
        @"virtualKey": @(sp_input_virtual_is(handle)),
        @"cursor": sp_input_virtual_cursor(handle) ? @(sp_input_virtual_cursor(handle)) : (id)NSNull.null,
        @"zoomed": @(window.isZoomed),
        @"active": @(sp_input_virtual_real_active()),
        @"activationObservation": @{
            @"registered": @(sp_activity_activation_registered()),
            @"count": [NSString stringWithFormat:@"%llu", sp_observe_count("activity.app.activated")],
        },
        // WebKit delays drawing of a window that other windows fully cover, which is a condition
        // of the presentation measurement.
        @"occluded": @((BOOL)((window.occlusionState & NSWindowOcclusionStateVisible) == 0)),
        @"children": @(window.childWindows.count),
        // A sheet is not a child window; it is reported apart.
        @"sheet": sheetFact(window),
        // WebContent process that draws the app page. It is 0 while the page process does not
        // exist yet (private
        // WKWebView property, docs/operations/private-native-apis.md).
        @"pageProcess": @(mainWebview(window) ? mainWebview(window)._webProcessIdentifier : 0),
        @"controls": controls,
        @"webviews": webviews,
        @"nativeSurfaces": surfaces,
        @"pagelessProcesses": pagelessProcesses(),
        @"graphicsProcess": graphics > 0 ? @(graphics) : (id)NSNull.null,
        @"appDomWebviews": @(views.count - documents),
        @"documentWebviews": @(documents),
    }];
}

char *sp_window_facts_finish(void *read, long orderWindow, char **error) {
    *error = NULL;
    if (!read) {
        *error = strdup("there is no read of the window facts to finish");
        return NULL;
    }
    NSMutableDictionary *facts = (NSMutableDictionary *)read;
    facts[@"order"] = orderFact(orderWindow);
    char *text = serializedJSON(facts, error);
    [facts release];
    return text;
}

char *sp_window_facts(void *handle, void *surfaceView) {
    long orderWindow = 0;
    char *error = NULL;
    void *read = sp_window_facts_begin(handle, surfaceView, &orderWindow, &error);
    char *text = read ? sp_window_facts_finish(read, orderWindow, &error) : NULL;
    if (!text) {
        sp_log_error("window facts", error);
        free(error);
    }
    return text;
}

long sp_window_refresh_rate(void *handle) {
    NSWindow *window = (NSWindow *)handle;
    return window.screen ? (long)window.screen.maximumFramesPerSecond : 0;
}

char *sp_window_color_space_facts(void *handle) {
    NSWindow *window = (NSWindow *)handle;
    if (!window) {
        sp_log_error("window color-space facts", "the window is gone");
        return NULL;
    }
    NSColorSpace *colorSpace = window.colorSpace;
    if (!colorSpace) {
        return copyJSON(@{ @"name": NSNull.null, @"iccSHA256": NSNull.null });
    }
    NSString *name = colorSpace.localizedName;
    if (!name) {
        sp_log_error("window color-space facts", "AppKit returned a color space without a localized name");
        return NULL;
    }
    NSData *profile = colorSpace.ICCProfileData;
    id digestValue = NSNull.null;
    if (profile) {
        if (profile.length > UINT32_MAX) {
            sp_log_error("window color-space facts", "the ICC profile exceeds the SHA-256 input limit");
            return NULL;
        }
        unsigned char digest[CC_SHA256_DIGEST_LENGTH];
        CC_SHA256(profile.bytes, (CC_LONG)profile.length, digest);
        NSMutableString *hex = [NSMutableString stringWithCapacity:CC_SHA256_DIGEST_LENGTH * 2];
        for (NSUInteger index = 0; index < CC_SHA256_DIGEST_LENGTH; index++)
            [hex appendFormat:@"%02x", digest[index]];
        digestValue = hex;
    }
    return copyJSON(@{ @"name": name, @"iccSHA256": digestValue });
}

char *sp_window_hit(void *handle, void *surfaceView, double x, double y) {
    NSWindow *window = (NSWindow *)handle;
    NSView *content = window.contentView;
    if (!window || !content || ((NSView *)surfaceView).window != window) {
        sp_log_error("window facts", "the window has no content view or the view that holds its surfaces is not in it for a hit test");
        return NULL;
    }
    NSPoint base = NSMakePoint(x, content.frame.size.height - y);
    NSView *hit = [content hitTest:[content.superview convertPoint:base fromView:nil]];
    NSView *owner = hit;
    while (owner && ![owner isKindOfClass:WKWebView.class]) owner = owner.superview;
    id hitFacts = NSNull.null;
    if (hit) {
        hitFacts = @{
            @"class": NSStringFromClass(hit.class),
            @"frame": windowRect(window, [hit convertRect:hit.bounds toView:nil]),
        };
    }
    // The workbench is the registered main web view; a window without one draws its workbench in the views outside its web views and
    // outside the view that holds its surface hosts.
    WKWebView *registered = mainWebview(window);
    BOOL workbench = registered ? owner != nil && owner == registered
        : hit != nil && owner == nil && ![hit isDescendantOf:(NSView *)surfaceView];
    return copyJSON(@{ @"view": @((unsigned long long)(uintptr_t)owner), @"main": @(workbench),
        @"identifier": hit.identifier ?: @"", @"hit": hitFacts });
}

char *sp_screens(void) {
    NSMutableArray *screens = [NSMutableArray array];
    for (NSScreen *screen in NSScreen.screens) {
        NSMutableDictionary *row = [screenRect(screen.frame) mutableCopy];
        row[@"scale"] = @(screen.backingScaleFactor);
        row[@"visible"] = screenRect(screen.visibleFrame);
        [screens addObject:row];
        [row release];
    }
    return copyJSON(screens);
}

bool sp_window_move(void *handle, double x, double y) {
    NSWindow *window = (NSWindow *)handle;
    if (!window) {
        sp_log_error("window facts", "the window to move is missing");
        return false;
    }
    [window setFrameOrigin:NSMakePoint(x, primaryTop() - y - window.frame.size.height)];
    return true;
}

bool sp_window_raise(void *handle) {
    NSWindow *window = (NSWindow *)handle;
    if (!window || !window.isVisible) {
        sp_log_error("window facts", "the window to raise is missing or not ordered in");
        return false;
    }
    sp_input_virtual_order_front_regardless(window);
    return true;
}

bool sp_window_lower(void *handle) {
    NSWindow *window = (NSWindow *)handle;
    if (!window || !window.isVisible) {
        sp_log_error("window facts", "the window to lower is missing or not ordered in");
        return false;
    }
    [window orderBack:nil];
    return true;
}

static NSMenu *dockMenu(void) {
    id<NSApplicationDelegate> delegate = NSApp.delegate;
    return [delegate respondsToSelector:@selector(applicationDockMenu:)] ? [delegate applicationDockMenu:NSApp] : nil;
}

// Shortcut of a menu item. It is an empty string when the item has no shortcut.
static NSString *menuKey(NSMenuItem *item) {
    if (item.keyEquivalent.length == 0) return @"";
    NSEventModifierFlags mask = item.keyEquivalentModifierMask;
    NSMutableString *key = [NSMutableString string];
    if (mask & NSEventModifierFlagControl) [key appendString:@"ctrl+"];
    if (mask & NSEventModifierFlagOption) [key appendString:@"opt+"];
    if (mask & NSEventModifierFlagShift) [key appendString:@"shift+"];
    if (mask & NSEventModifierFlagCommand) [key appendString:@"cmd+"];
    [key appendString:item.keyEquivalent];
    return key;
}

// Primary tag of the preferred system language (for example "ko", "ja"). The caller's table decides which
// languages are supported, and the caller uses the default language when the tag is not in the table. Free the
// return value with sp_facts_free. It makes the initial menu, before the page sends the settings language,
// follow the system language (Application menu in docs/spec/host-contract.md).
char *sp_preferred_language(void) {
    NSArray<NSString *> *languages = [[NSUserDefaults standardUserDefaults] stringArrayForKey:@"AppleLanguages"];
    NSString *first = languages.firstObject ?: NSLocale.preferredLanguages.firstObject;
    NSString *tag = [[first componentsSeparatedByString:@"-"] firstObject].lowercaseString;
    const char *utf8 = tag.UTF8String ?: "en";
    char *copy = strdup(utf8);
    return copy;
}

bool sp_application_active(void) {
    return sp_input_virtual_real_active();
}

char *sp_menu_items(void) {
    NSMutableArray *menus = [NSMutableArray array];
    for (NSMenuItem *top in NSApp.mainMenu.itemArray) {
        NSMutableArray *items = [NSMutableArray array];
        // AppKit adds system items (for example, start full screen) late, only when the menu is first opened.
        // The item array before opening is incomplete, so read it after confirming it with update.
        [top.submenu update];
        for (NSMenuItem *item in top.submenu.itemArray) {
            if (item.isSeparatorItem) continue;
            [items addObject:@{ @"title": item.title, @"key": menuKey(item) }];
        }
        NSString *title = top.submenu.title.length ? top.submenu.title : top.title;
        [menus addObject:@{ @"title": title, @"items": items }];
    }
    return copyJSON(menus);
}

const char *sp_menu_select(void *handle, const char *menu, const char *title) {
    NSWindow *window = (__bridge NSWindow *)handle;
    if (!window) return "menu action window is missing";
    if (!menu || !title) return "menu or item title is missing";
    NSString *menuTitle = [NSString stringWithUTF8String:menu];
    NSString *itemTitle = [NSString stringWithUTF8String:title];
    if (!menuTitle || !itemTitle) return "menu or item title is not UTF-8";
    for (NSMenuItem *top in NSApp.mainMenu.itemArray) {
        NSString *name = top.submenu.title.length ? top.submenu.title : top.title;
        if (![name isEqualToString:menuTitle]) continue;
        NSInteger index = [top.submenu indexOfItemWithTitle:itemTitle];
        if (index < 0) return "menu item is missing";
        NSMenuItem *item = [top.submenu itemAtIndex:index];
        if (!item.action) return "menu item has no action";
        // Inactive framework callbacks read the same virtual window as injected input.
        // Explicit responder dispatch below remains window-owned even in an active application.
        if (!sp_input_virtual_real_active()) sp_input_virtual_enter(handle);
        // An item without a target goes up the responders of the requested window and then to the application, whose
        // tryToPerform:with: also asks its delegate, so an application action such as terminate: is performed. The key
        // window is never asked.
        BOOL performed = item.target
            ? [NSApp sendAction:item.action to:item.target from:item]
            : [(window.firstResponder ?: window) tryToPerform:item.action with:item]
                || [NSApp tryToPerform:item.action with:item];
        return performed ? NULL : "menu action has no responder";
    }
    return "menu is missing";
}

void *sp_app_main_window(void) {
    if (NSApp.mainWindow) return NSApp.mainWindow;
    // An application that was never activated has no main window. In that case it is the frontmost
    // visible window.
    for (NSWindow *window in NSApp.orderedWindows) {
        if (window.isVisible && window.canBecomeMainWindow) return window;
    }
    return NULL;
}

char *sp_dock_items(void) {
    NSMutableArray *titles = [NSMutableArray array];
    for (NSMenuItem *item in dockMenu().itemArray) [titles addObject:item.title];
    return copyJSON(titles);
}

bool sp_dock_select(const char *title) {
    NSMenu *menu = dockMenu();
    NSInteger index = menu && title ? [menu indexOfItemWithTitle:[NSString stringWithUTF8String:title]] : -1;
    if (index < 0) {
        sp_log_error("window facts", "the dock menu has no item with the requested title");
        return false;
    }
    [menu performActionForItemAtIndex:index];
    return true;
}

// Observation of the occlusion state of one window. It is an associated object of the window, so it is
// released with the window, which ends the observation.
@interface SPOcclusionObserver : NSObject
@property(nonatomic, retain) id token;
@end

@implementation SPOcclusionObserver
- (void)dealloc {
    if (_token) [NSNotificationCenter.defaultCenter removeObserver:_token];
    [_token release];
    [super dealloc];
}
@end

static const char occlusionObserverKey;

bool sp_window_on_screen(void *handle) {
    NSCAssert(NSThread.isMainThread, @"the window state requires the UI thread");
    NSWindow *window = (NSWindow *)handle;
    return window && (window.occlusionState & NSWindowOcclusionStateVisible) != 0;
}

bool sp_window_content_size(void *handle, double *out) {
    NSCAssert(NSThread.isMainThread, @"the window state requires the UI thread");
    NSView *content = ((NSWindow *)handle).contentView;
    if (!content) return false;
    out[0] = content.bounds.size.width;
    out[1] = content.bounds.size.height;
    return true;
}

bool sp_window_observe_occlusion(void *handle, void (^changed)(bool onScreen)) {
    NSCAssert(NSThread.isMainThread, @"occlusion observation requires the UI thread");
    NSWindow *window = (NSWindow *)handle;
    if (!window || !changed) {
        sp_log_error("window facts", "the window or the callback of the occlusion observation is missing");
        return false;
    }
    void (^callback)(bool) = [[changed copy] autorelease];
    SPOcclusionObserver *observer = [[SPOcclusionObserver new] autorelease];
    observer.token = sp_observe_notification("window_facts.occlusion", SP_OBSERVE_RECORD, NSWindowDidChangeOcclusionStateNotification,
        window, NSOperationQueue.mainQueue, ^(NSNotification *notification) { callback(sp_window_on_screen(notification.object)); });
    objc_setAssociatedObject(window, &occlusionObserverKey, observer, OBJC_ASSOCIATION_RETAIN);
    return true;
}

// Observation of the first responder of one window. The window holds it as an associated object, and the caller holds it
// as the observation that sp_window_end_responder_observation ends. It refers to the window weakly, so an end after AppKit
// released the window touches no window; key-value observing unregisters an observer of an object that is released. A later
// observation of the window ends it.
@interface SPResponderObserver : NSObject {
    id _window;
}
@property(nonatomic, copy) void (^changed)(void);
- (instancetype)initWithWindow:(NSWindow *)window;
- (void)end;
@end

static char responderContext;
static const char responderObserverKey;

// The class name of a responder, or an empty name when the change has no responder (KVO reports nil as NSNull).
static NSString *responderClassName(id responder) {
    return [responder isKindOfClass:NSResponder.class] ? NSStringFromClass([responder class]) : @"";
}

// The record names the frames that made the change in callers: key-value observing reports it inside -[NSWindow
// makeFirstResponder:], so the frames above the observer name the code that moved the keyboard, AppKit's own move at the hide or
// the removal of a view included. The frames are read only when the gate stores the record.
static void emitResponderChange(NSInteger windowNumber, id from, id to) {
    if (!sp_event_gate(SP_CLASS_INPUT, SP_EVENT_INFO)) return;
    NSDictionary *fields = @{@"window": @(windowNumber), @"from": responderClassName(from), @"to": responderClassName(to),
        @"callers": sp_log_callers(1, 12)};
    NSError *error = nil;
    NSData *json = [NSJSONSerialization dataWithJSONObject:fields options:0 error:&error];
    if (!json) {
        NSLog(@"window facts event native.window.first_responder cannot be serialized: %@", error);
        return;
    }
    NSString *text = [[NSString alloc] initWithData:json encoding:NSUTF8StringEncoding];
    sp_event(SP_CLASS_INPUT, SP_EVENT_INFO, "native.window.first_responder", text.UTF8String);
    [text release];
}

@implementation SPResponderObserver
- (void)observeValueForKeyPath:(NSString *)keyPath ofObject:(id)object change:(NSDictionary *)change context:(void *)context {
    if (context != &responderContext) {
        [super observeValueForKeyPath:keyPath ofObject:object change:change context:context];
        return;
    }
    id from = change[NSKeyValueChangeOldKey];
    id to = change[NSKeyValueChangeNewKey];
    if (from != to) {
        sp_surface_responder_moved(from == NSNull.null ? nil : from, to == NSNull.null ? nil : to);
        emitResponderChange(((NSWindow *)object).windowNumber, from, to);
    }
    _changed();
}
- (instancetype)initWithWindow:(NSWindow *)window {
    if ((self = [super init])) objc_storeWeak(&_window, window);
    return self;
}
// Ends the observation once; a second end and an end after the window was released do nothing to the window.
- (void)end {
    NSWindow *window = [objc_loadWeak(&_window) retain];
    objc_storeWeak(&_window, nil);
    if (!window) return;
    [window removeObserver:self forKeyPath:@"firstResponder" context:&responderContext];
    if (objc_getAssociatedObject(window, &responderObserverKey) == self) {
        objc_setAssociatedObject(window, &responderObserverKey, nil, OBJC_ASSOCIATION_RETAIN);
    }
    [window release];
}
- (void)dealloc {
    objc_storeWeak(&_window, nil);
    [_changed release];
    [super dealloc];
}
@end

void *sp_window_observe_responder(void *handle, void (^changed)(void)) {
    NSCAssert(NSThread.isMainThread, @"first responder observation requires the UI thread");
    NSWindow *window = (NSWindow *)handle;
    if (!window || !changed) {
        sp_log_error("window facts", "the window or the callback of the first responder observation is missing");
        return NULL;
    }
    [(SPResponderObserver *)objc_getAssociatedObject(window, &responderObserverKey) end];
    SPResponderObserver *observer = [[SPResponderObserver alloc] initWithWindow:window];
    observer.changed = changed;
    if (!sp_observe_key_path("window_facts.responder", SP_OBSERVE_RECORD, window, observer, @"firstResponder", NSKeyValueObservingOptionOld | NSKeyValueObservingOptionNew, &responderContext)) {
        [observer release];
        return NULL;
    }
    objc_setAssociatedObject(window, &responderObserverKey, observer, OBJC_ASSOCIATION_RETAIN);
    return observer;
}

void sp_window_end_responder_observation(void *observation) {
    NSCAssert(NSThread.isMainThread, @"first responder observation requires the UI thread");
    SPResponderObserver *observer = (SPResponderObserver *)observation;
    if (!observer) return;
    [observer end];
    [observer release];
}

// Observation of the sheets of one window. It holds the tokens of the two notifications, whose blocks hold it until its end
// removes them. The notification center does not retain the window that it filters by.
@interface SPSheetObserver : NSObject
@property(nonatomic, retain) id begin;
@property(nonatomic, retain) id end;
- (void)stop;
@end

@implementation SPSheetObserver
- (void)stop {
    if (_begin) [NSNotificationCenter.defaultCenter removeObserver:_begin];
    if (_end) [NSNotificationCenter.defaultCenter removeObserver:_end];
    self.begin = nil;
    self.end = nil;
}
- (void)dealloc {
    [self stop];
    [super dealloc];
}
@end

void *sp_window_observe_sheet(void *handle, void (^changed)(void)) {
    NSCAssert(NSThread.isMainThread, @"sheet observation requires the UI thread");
    NSWindow *window = (NSWindow *)handle;
    if (!window || !changed) {
        sp_log_error("window facts", "the window or the callback of the sheet observation is missing");
        return NULL;
    }
    SPSheetObserver *observer = [[SPSheetObserver alloc] init];
    void (^callback)(void) = [[changed copy] autorelease];
    // AppKit posts the begin before it attaches the sheet, inside the call that begins it, so the change goes to the next turn
    // of the main queue, after that call returned with the sheet attached. A change after the end of the observation is dropped.
    observer.begin = sp_observe_notification("window_facts.sheet_begin", SP_OBSERVE_RECORD, NSWindowWillBeginSheetNotification,
        window, NSOperationQueue.mainQueue, ^(NSNotification *notification) {
            (void)notification;
            dispatch_async(dispatch_get_main_queue(), ^{
                if (observer.begin) callback();
            });
        });
    observer.end = sp_observe_notification("window_facts.sheet_end", SP_OBSERVE_RECORD, NSWindowDidEndSheetNotification,
        window, NSOperationQueue.mainQueue, ^(NSNotification *notification) {
            (void)notification;
            callback();
        });
    if (!observer.begin || !observer.end) {
        [observer stop];
        [observer release];
        return NULL;
    }
    return observer;
}

void sp_window_end_sheet_observation(void *observation) {
    NSCAssert(NSThread.isMainThread, @"sheet observation requires the UI thread");
    SPSheetObserver *observer = (SPSheetObserver *)observation;
    if (!observer) return;
    [observer stop];
    [observer release];
}
