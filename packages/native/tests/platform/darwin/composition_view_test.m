// The window composition of a gpuikit window on macOS (packages/native/src/platform/darwin/composition_view.h,
// docs/spec/hosts.md#gpuikit-decisions, K2). The content view of a window of the check stands for the view of GPUI: a layer-backed
// view that takes the first responder, as the view of GPUI does. The library puts the native view of the window above it, and a
// web view in a surface host stands for a view. The windows are not put on screen.
#import <Cocoa/Cocoa.h>
#import <QuartzCore/QuartzCore.h>
#import <WebKit/WebKit.h>
#include <stdlib.h>
#import "composition_view.h"
#import "webview_geometry.h"
#import "window_facts.h"

static int failures;

static void check(BOOL ok, NSString *message) {
    fprintf(ok ? stdout : stderr, "%s: %s\n", ok ? "PASS" : "FAIL", message.UTF8String);
    if (!ok) failures++;
}

// The stand-in for the view of GPUI: it draws in a layer of its own and takes the first responder.
@interface SPGpuiView : NSView
@end
@implementation SPGpuiView
- (instancetype)initWithFrame:(NSRect)frame {
    if (!(self = [super initWithFrame:frame])) return nil;
    self.wantsLayer = YES;
    return self;
}
- (BOOL)acceptsFirstResponder { return YES; }
@end

static NSDictionary *parsed(char *json) {
    if (!json) return nil;
    NSDictionary *value = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:json length:strlen(json)] options:0 error:nil];
    sp_facts_free(json);
    return value;
}

// A window of 400 by 300 points whose content view is content.
static NSWindow *makeWindow(NSView *content) {
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 400, 300) styleMask:NSWindowStyleMaskTitled
        backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    window.animationBehavior = NSWindowAnimationBehaviorNone;
    if (content) window.contentView = content;
    return window;
}

static void closeWindow(NSWindow *window) {
    [window close];
    [window release];
}

// The open names the reason of a refusal, which the caller frees, and leaves the window without a composition.
static void checkRefused(void *handle, NSWindow *window, NSString *name) {
    NSUInteger before = window.contentView.subviews.count;
    char *error = NULL;
    void *view = sp_composition_view_open(handle, &error);
    check(view == NULL && error != NULL && error[0] != '\0',
        [NSString stringWithFormat:@"%@ is refused with its reason (%s)", name, error ? error : "none"]);
    if (window) {
        check(window.contentView.subviews.count == before && sp_window_composition(window) == NULL,
            [NSString stringWithFormat:@"%@ leaves the window without a composition", name]);
    }
    free(error);
}

static void checkRefusals(void) {
    checkRefused(NULL, nil, @"a missing window");
    NSView *notWindow = [[[NSView alloc] initWithFrame:NSZeroRect] autorelease];
    checkRefused(notWindow, nil, @"a handle that is no window");

    // A content view that takes no first responder leaves no view of the framework for the keyboard of the workbench.
    NSWindow *plain = makeWindow([[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease]);
    checkRefused(plain, plain, @"a window whose content view takes no first responder");
    closeWindow(plain);

    // A window with a registered main web view already holds its surface hosts in the composition of that web view.
    SPGpuiView *gpui = [[[SPGpuiView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease];
    NSWindow *paged = makeWindow(gpui);
    WKWebView *main = [[[WKWebView alloc] initWithFrame:gpui.bounds] autorelease];
    [gpui addSubview:main];
    NSView *pageComposition = (NSView *)sp_window_set_main_webview(paged, main);
    check(pageComposition != nil, @"the fixture registers a main web view");
    char *error = NULL;
    check(sp_composition_view_open(paged, &error) == NULL && error != NULL,
        [NSString stringWithFormat:@"a window with a main web view is refused (%s)", error ? error : "none"]);
    check(sp_window_composition(paged) == pageComposition, @"the window keeps the composition of its main web view");
    free(error);
    closeWindow(paged);
}

// The container of the surface hosts in view.
static NSView *containerOf(NSView *view) {
    Class coordinates = NSClassFromString(@"SPSurfaceCoordinates");
    for (NSView *child in view.subviews) {
        if ([child isKindOfClass:coordinates]) return child;
    }
    return nil;
}

static void checkComposition(void) {
    SPGpuiView *gpui = [[[SPGpuiView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease];
    NSWindow *window = makeWindow(gpui);
    char *error = NULL;
    NSView *composition = (NSView *)sp_composition_view_open(window, &error);
    check(composition != nil && error == NULL, [NSString stringWithFormat:@"the composition opens (%s)", error ? error : "no error"]);
    free(error);
    if (!composition) {
        closeWindow(window);
        return;
    }
    check(composition == sp_window_native_view(window) && composition == sp_window_composition(window),
        @"the composition is the native view of the window and holds its surface hosts");
    check(composition.superview == gpui && gpui.subviews.lastObject == composition,
        @"the composition lies in the content view of GPUI above its other views");
    check(NSEqualRects(composition.frame, gpui.bounds),
        [NSString stringWithFormat:@"the composition has the bounds of the content view (%@)", NSStringFromRect(composition.frame)]);
    check(!composition.acceptsFirstResponder, @"the composition takes no first responder");
    check(!window.movableByWindowBackground, @"the window moves only through its drag regions");

    // A view that came after the open lies below the composition after the next open, which gives the same view.
    NSView *later = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 10, 10)] autorelease];
    [gpui addSubview:later];
    error = NULL;
    check(sp_composition_view_open(window, &error) == composition && error == NULL, @"a second open gives the same composition");
    free(error);
    NSUInteger held = 0;
    for (NSView *child in gpui.subviews) held += child == composition;
    check(held == 1 && gpui.subviews.lastObject == composition, @"a second open raises the composition above a later view");
    [later removeFromSuperview];

    [window setContentSize:NSMakeSize(500, 350)];
    check(NSEqualRects(composition.frame, gpui.bounds) && NSWidth(composition.frame) == 500 && NSHeight(composition.frame) == 350,
        [NSString stringWithFormat:@"the composition follows the size of the window (%@)", NSStringFromRect(composition.frame)]);
    [window setContentSize:NSMakeSize(400, 300)];

    // A surface host on the right half holds a web view, which stands for a view.
    void *surface = sp_surface_create(composition);
    check(surface != NULL, @"a surface host is created in the composition");
    if (!surface) {
        closeWindow(window);
        return;
    }
    webviewSetFrame(surface, 200, 0, 200, 300);
    webviewSetSurfaceHidden(surface, false);
    WKWebView *web = [[[WKWebView alloc] initWithFrame:NSZeroRect] autorelease];
    check(sp_surface_place_view(surface, web), @"the web view of the view is placed in its surface host");

    NSDictionary *workbench = parsed(sp_window_hit(window, composition, 100, 150));
    check([workbench[@"main"] boolValue] && [workbench[@"view"] unsignedLongLongValue] == 0
            && [workbench[@"hit"][@"class"] isEqual:@"SPGpuiView"],
        [NSString stringWithFormat:@"a point outside every surface host goes to the view of GPUI and is the workbench (%@)", workbench]);
    NSDictionary *view = parsed(sp_window_hit(window, composition, 300, 150));
    check(![view[@"main"] boolValue] && [view[@"view"] unsignedLongLongValue] == (uintptr_t)web,
        [NSString stringWithFormat:@"a point on a view goes to its web view (%@)", view]);

    // A window overlay over the view, as a menu of the workbench is, gives its point to the view of GPUI; its cut leaves it out of the
    // container, so the drawing of GPUI shows there.
    const double overlays[] = {250, 100, 50, 50, 1};
    sp_surface_set_window_overlays(window, overlays, 1);
    NSDictionary *overlay = parsed(sp_window_hit(window, composition, 275, 125));
    check([overlay[@"main"] boolValue] && [overlay[@"hit"][@"class"] isEqual:@"SPGpuiView"],
        [NSString stringWithFormat:@"a point inside a window overlay goes to the view of GPUI (%@)", overlay]);
    NSDictionary *beside = parsed(sp_window_hit(window, composition, 320, 125));
    check(![beside[@"main"] boolValue] && [beside[@"view"] unsignedLongLongValue] == (uintptr_t)web,
        [NSString stringWithFormat:@"a point of the view beside the overlay stays with the view (%@)", beside]);
    NSView *container = containerOf(composition);
    CAShapeLayer *mask = (CAShapeLayer *)container.layer.mask;
    BOOL cut = NO, kept = NO;
    if ([mask isKindOfClass:CAShapeLayer.class] && mask.path) {
        // The page point (275, 125) lies inside the cut and (320, 125) beside it; the composition is not flipped.
        NSPoint inside = [container convertPointToLayer:[container convertPoint:NSMakePoint(275, NSHeight(composition.bounds) - 125)
            fromView:composition]];
        NSPoint outside = [container convertPointToLayer:[container convertPoint:NSMakePoint(320, NSHeight(composition.bounds) - 125)
            fromView:composition]];
        cut = !CGPathContainsPoint(mask.path, NULL, NSPointToCGPoint(inside), true);
        kept = CGPathContainsPoint(mask.path, NULL, NSPointToCGPoint(outside), true);
    }
    check(cut && kept, @"the cut of an overlay leaves its rectangle out of the container of the surface hosts and keeps the rest");
    sp_surface_set_window_overlays(window, NULL, 0);
    check(container.layer.mask == nil, @"no cut removes the mask of the container");

    // The keyboard moves between a view and the workbench through the first responder of the window.
    check([window makeFirstResponder:web] && window.firstResponder != gpui, @"a view takes the keyboard");
    sp_window_focus_workbench(window);
    check(window.firstResponder == gpui, @"the keyboard of the workbench goes to the view of GPUI below the composition");

    sp_surface_unplace_view(web);
    [web removeFromSuperview];
    sp_surface_close(surface);
    closeWindow(window);
}

// A framework that puts the native view below its own view, as mygo does, keeps the hit of the view that holds the surface hosts in
// a hole of its view: only the open marks the native view as lying above the view of the framework.
static void checkNativeViewBelowFramework(void) {
    NSWindow *window = makeWindow([[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease]);
    NSView *native = (NSView *)sp_window_native_view(window);
    [window.contentView addSubview:native];
    native.frame = window.contentView.bounds;
    NSView *workbench = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 200, 300)] autorelease];
    [window.contentView addSubview:workbench positioned:NSWindowAbove relativeTo:native];
    NSDictionary *hole = parsed(sp_window_hit(window, native, 300, 150));
    check(![hole[@"main"] boolValue], [NSString stringWithFormat:@"a hole of a framework view above the native view is no workbench (%@)", hole]);
    const double overlays[] = {250, 100, 50, 50, 0};
    sp_surface_set_window_overlays(window, overlays, 1);
    NSDictionary *drawn = parsed(sp_window_hit(window, native, 100, 150));
    check([drawn[@"main"] boolValue], [NSString stringWithFormat:@"the framework view above the native view is the workbench (%@)", drawn]);
    [native removeFromSuperview];
    closeWindow(window);
}

int main(void) { @autoreleasepool {
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
    checkRefusals();
    checkComposition();
    checkNativeViewBelowFramework();
    return failures == 0 ? 0 : 1;
} }
