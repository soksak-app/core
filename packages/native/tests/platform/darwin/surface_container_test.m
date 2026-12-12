// The container of the surface hosts lives in any NSView: sp_surface_create makes it in the view that it is given, and no
// main web view is needed for the placement, the backing scale or the pointer of the web views in it.
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#import "private/webkit.h"
#import "webview_geometry.h"
#import "window_facts.h"
#import "input_virtual.h"

static int failures;

static void check(BOOL ok, NSString *message) {
    fprintf(ok ? stdout : stderr, "%s: %s\n", ok ? "PASS" : "FAIL", message.UTF8String);
    if (!ok) failures++;
}

// A window whose backing scale the check chooses.
@interface SPScaledWindow : NSWindow
@property(nonatomic, assign) CGFloat chosenScale;
@end
@implementation SPScaledWindow
- (CGFloat)backingScaleFactor { return self.chosenScale; }
@end

// A web view that records the device scale that it receives.
@interface SPScaleRecordingView : WKWebView
@property(nonatomic, assign) double recordedScale;
@end
@implementation SPScaleRecordingView
- (void)_setOverrideDeviceScaleFactor:(double)scale {
    self.recordedScale = scale;
    [super _setOverrideDeviceScaleFactor:scale];
}
@end

// The owner of a tracking area. It counts the pointer moves that it receives.
@interface SPPointerOwner : NSObject
@property(nonatomic, assign) int moves;
@property(nonatomic, assign) NSPoint location;
@end
@implementation SPPointerOwner
- (void)mouseMoved:(NSEvent *)event {
    self.moves++;
    self.location = event.locationInWindow;
}
@end

static NSDictionary *parsed(char *json) {
    if (!json) return nil;
    NSDictionary *value = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:json length:strlen(json)] options:0 error:nil];
    sp_facts_free(json);
    return value;
}

static SPScaledWindow *makeWindow(NSRect frame, CGFloat scale) {
    SPScaledWindow *window = [[SPScaledWindow alloc] initWithContentRect:frame styleMask:NSWindowStyleMaskBorderless
        backing:NSBackingStoreBuffered defer:NO];
    window.chosenScale = scale;
    window.releasedWhenClosed = NO;
    window.animationBehavior = NSWindowAnimationBehaviorNone;
    return window;
}

// The window is not put on screen, and the view that holds the container has an origin of its own in the content view.
static void checkPlacement(void) {
    SPScaledWindow *window = makeWindow(NSMakeRect(0, 0, 400, 300), 2);
    NSView *holder = [[[NSView alloc] initWithFrame:NSMakeRect(30, 20, 360, 270)] autorelease];
    [window.contentView addSubview:holder];
    void *surface = sp_surface_create(holder);
    check(surface != NULL, @"a surface host is created in an NSView that is not a web view");
    if (surface == NULL) { [window release]; return; }
    NSView *host = (NSView *)surface;
    NSView *container = host.superview;
    check(container.superview == holder && NSEqualRects(container.frame, holder.bounds),
        [NSString stringWithFormat:@"the container fills the view that holds it (superview %@, frame %@)",
            container.superview, NSStringFromRect(container.frame)]);
    void *second = sp_surface_create(holder);
    check(((NSView *)second).superview == container && holder.subviews.count == 1,
        @"a second surface host uses the container that the view already holds");
    webviewSetFrame(surface, 50, 60, 200, 100);
    webviewSetSurfaceHidden(surface, false);
    double rect[4] = {0};
    webviewGetFrame(surface, rect);
    check(rect[0] == 50 && rect[1] == 60 && rect[2] == 200 && rect[3] == 100,
        [NSString stringWithFormat:@"a surface host is placed from window content coordinates (%g, %g, %g, %g)",
            rect[0], rect[1], rect[2], rect[3]]);
    [holder setFrameSize:NSMakeSize(300, 200)];
    check(NSEqualRects(container.frame, holder.bounds), @"the container follows the size of the view that holds it");
    check(sp_surface_create(window) == NULL, @"a window is rejected: it is not the view that holds the container");
    check(sp_surface_create(NULL) == NULL, @"a missing view is rejected");
    NSView *outside = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 10, 10)] autorelease];
    check(sp_surface_create(outside) == NULL && outside.subviews.count == 0,
        @"a view outside a window is rejected and gets no container");
    NSDictionary *facts = parsed(sp_window_facts(window, holder));
    check([facts[@"nativeSurfaces"] count] == 2, [NSString stringWithFormat:@"the window facts of a window without a main web view report its surface hosts (%@)", facts[@"nativeSurfaces"]]);
    check([facts[@"pageProcess"] intValue] == 0, @"a window without a main web view has no page process");
    check(sp_window_facts(window, NULL) == NULL, @"the window facts refuse a missing view");
    check(sp_window_facts(window, outside) == NULL, @"the window facts refuse a view of no window");
    check(sp_window_hit(window, NULL, 10, 10) == NULL, @"the hit test refuses a missing view");
    check(sp_window_hit(window, outside, 10, 10) == NULL, @"the hit test refuses a view of no window");
    sp_surface_close(second);
    sp_surface_close(surface);
    [window close];
    [window release];
}

// The composition wraps the main web view in the content view, so a web view that is the content view cannot be registered.
static void checkContentViewIsRefused(void) {
    SPScaledWindow *window = makeWindow(NSMakeRect(0, 0, 400, 300), 2);
    WKWebView *main = [[[WKWebView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease];
    window.contentView = main;
    check(sp_window_set_main_webview(window, main) == NULL && sp_window_main_webview(window) == NULL && window.contentView == main,
        @"a main web view that is the content view is refused and stays in its window");
    [window close];
    [window release];
}

// wry makes a child web view at its default frame of 200 by 200 points at the top of its parent, and a host may register it as
// the main web view before it sizes it. The composition that wraps it fills the content view all the same, so a press anywhere
// in the content area reaches the main web view and not the view behind the composition (F1798-457).
static void checkCompositionFillsContentView(void) {
    SPScaledWindow *window = makeWindow(NSMakeRect(0, 0, 400, 300), 2);
    NSView *content = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease];
    window.contentView = content;
    WKWebView *main = [[[WKWebView alloc] initWithFrame:NSMakeRect(0, 100, 200, 200)] autorelease];
    [content addSubview:main];
    NSView *composition = (NSView *)sp_window_set_main_webview(window, main);
    check(composition != nil && NSEqualRects(composition.frame, content.bounds),
        [NSString stringWithFormat:@"the composition of a main web view of 200 by 200 points fills the content view (%@)",
            composition ? NSStringFromRect(composition.frame) : @"none"]);
    check(NSEqualRects(main.frame, composition.bounds), @"the main web view fills its composition");
    NSView *hit = [content hitTest:NSMakePoint(350, 50)];
    check(hit != nil && [hit isDescendantOf:main],
        [NSString stringWithFormat:@"a press outside the first frame of the main web view reaches it (%@)", hit.className]);
    [window close];
    [window release];
}

// The container applies the backing scale of its window to the web views of its surface hosts.
static void checkScale(void) {
    SPScaledWindow *first = makeWindow(NSMakeRect(0, 0, 400, 300), 1);
    SPScaledWindow *second = makeWindow(NSMakeRect(0, 0, 400, 300), 3);
    NSView *holder = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease];
    [first.contentView addSubview:holder];
    void *surface = sp_surface_create(holder);
    check(surface != NULL, @"the scale fixture creates its surface host");
    if (surface == NULL) { [first release]; [second release]; return; }
    SPScaleRecordingView *web = [[[SPScaleRecordingView alloc] initWithFrame:NSZeroRect] autorelease];
    check(sp_surface_place_view(surface, web), @"the scale fixture places its web view");
    web.pageZoom = 2;
    [second.contentView addSubview:holder];
    check(web.recordedScale == 3 && web.pageZoom == 1,
        [NSString stringWithFormat:@"the web view of a surface host takes the backing scale of the window of the container (scale %g, zoom %g)",
            web.recordedScale, web.pageZoom]);
    sp_surface_unplace_view(web);
    [web removeFromSuperview];
    sp_surface_close(surface);
    [first close];
    [second close];
    [first release];
    [second release];
}

// AppKit sends cursorUpdate: to the view under the pointer. The window is placed around the pointer, so the check moves no pointer.
static void checkCursorUpdate(void) {
    NSPoint pointer = NSEvent.mouseLocation;
    SPScaledWindow *window = makeWindow(NSMakeRect(pointer.x - 200, pointer.y - 150, 400, 300), 2);
    NSView *holder = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease];
    [window.contentView addSubview:holder];
    void *surface = sp_surface_create(holder);
    check(surface != NULL, @"the pointer fixture creates its surface host");
    if (surface == NULL) { [window release]; return; }
    webviewSetFrame(surface, 0, 0, 400, 300);
    webviewSetSurfaceHidden(surface, false);
    WKWebView *web = [[[WKWebView alloc] initWithFrame:NSZeroRect] autorelease];
    check(sp_surface_place_view(surface, web), @"the pointer fixture places its web view");
    for (NSTrackingArea *area in [[web.trackingAreas copy] autorelease]) [web removeTrackingArea:area];
    NSDictionary *hit = parsed(sp_window_hit(window, holder, 200, 150));
    check([hit[@"view"] unsignedLongLongValue] == (uintptr_t)web && ![hit[@"main"] boolValue],
        [NSString stringWithFormat:@"the hit test of a window without a main web view finds the web view of a surface host (%@)", hit]);
    SPPointerOwner *owner = [[SPPointerOwner new] autorelease];
    NSTrackingArea *area = [[[NSTrackingArea alloc] initWithRect:NSZeroRect
        options:NSTrackingMouseMoved | NSTrackingActiveAlways | NSTrackingInVisibleRect owner:owner userInfo:nil] autorelease];
    [web addTrackingArea:area];
    NSPoint location = window.mouseLocationOutsideOfEventStream;
    NSEvent *update = [NSEvent enterExitEventWithType:NSEventTypeCursorUpdate location:location modifierFlags:0
        timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:window.windowNumber context:nil eventNumber:0
        trackingNumber:0 userData:NULL];
    if (NSEvent.pressedMouseButtons != 0) {
        check(NO, @"the pointer check needs no pressed mouse button");
    } else {
        [web cursorUpdate:update];
        check(owner.moves == 1 && NSEqualPoints(owner.location, location),
            [NSString stringWithFormat:@"a cursorUpdate: of a web view of a surface host reaches the tracking area owner of that web view as a pointer move at the current position (%d moves at %@, pointer %@)",
                owner.moves, NSStringFromPoint(owner.location), NSStringFromPoint(location)]);
    }
    sp_surface_unplace_view(web);
    [web removeFromSuperview];
    sp_surface_close(surface);
    [window close];
    [window release];
}

// A window without a main web view has its native view as the view of its surface hosts: one view for the life of the window, and
// a frame in the content coordinates of the window lands there.
static void checkNativeView(void) {
    SPScaledWindow *window = makeWindow(NSMakeRect(0, 0, 400, 300), 2);
    check(sp_window_composition(window) == NULL, @"a window without a native view has no view for its surface hosts");
    NSView *native = (NSView *)sp_window_native_view(window);
    check(native != nil && sp_window_native_view(window) == native, @"a window has one native view");
    check(native.window == nil, @"the framework puts the native view in the window");
    [window.contentView addSubview:native];
    native.frame = window.contentView.bounds;
    check(sp_window_composition(window) == native, @"the native view holds the surface hosts of the window");
    void *surface = sp_surface_create(sp_window_composition(window));
    check(surface != NULL, @"a surface host is created in the native view");
    webviewSetFrame(surface, 10, 20, 100, 50);
    NSRect placed = [((NSView *)surface).superview convertRect:((NSView *)surface).frame toView:nil];
    check(NSEqualRects(placed, NSMakeRect(10, 230, 100, 50)),
        [NSString stringWithFormat:@"the frame is in the content coordinates of the window (%@)", NSStringFromRect(placed)]);
    sp_surface_close(surface);
    [native removeFromSuperview];
    [window close];
    [window release];
}

// A window without a main web view draws its workbench in the views outside the view that holds its surface hosts: a hit there is the
// workbench, and a hit on a surface host or on the view that holds them is not (docs/spec/native-surfaces.md#surface-host-container).
static void checkWorkbenchHit(void) {
    SPScaledWindow *window = makeWindow(NSMakeRect(0, 0, 400, 300), 2);
    NSView *native = (NSView *)sp_window_native_view(window);
    [window.contentView addSubview:native];
    native.frame = window.contentView.bounds;
    // The view of the workbench stands over the native view and leaves the right half to it, as a hole over a surface does.
    NSView *workbench = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 200, 300)] autorelease];
    [window.contentView addSubview:workbench positioned:NSWindowAbove relativeTo:native];
    void *surface = sp_surface_create(native);
    check(surface != NULL, @"the workbench hit fixture creates its surface host");
    if (surface == NULL) { [native removeFromSuperview]; [window close]; [window release]; return; }
    webviewSetFrame(surface, 300, 0, 100, 300);
    webviewSetSurfaceHidden(surface, false);
    WKWebView *web = [[[WKWebView alloc] initWithFrame:NSZeroRect] autorelease];
    check(sp_surface_place_view(surface, web), @"the workbench hit fixture places its web view");
    NSDictionary *drawn = parsed(sp_window_hit(window, native, 100, 150));
    check([drawn[@"main"] boolValue] && [drawn[@"view"] unsignedLongLongValue] == 0,
        [NSString stringWithFormat:@"a hit on the workbench of a window without a main web view is the workbench (%@)", drawn]);
    NSDictionary *document = parsed(sp_window_hit(window, native, 350, 150));
    check(![document[@"main"] boolValue] && [document[@"view"] unsignedLongLongValue] == (uintptr_t)web,
        [NSString stringWithFormat:@"a hit on the web view of a surface host is not the workbench (%@)", document]);
    NSDictionary *hole = parsed(sp_window_hit(window, native, 250, 150));
    check(![hole[@"main"] boolValue],
        [NSString stringWithFormat:@"a hit on the view that holds the surface hosts is not the workbench (%@)", hole]);
    sp_surface_unplace_view(web);
    [web removeFromSuperview];
    sp_surface_close(surface);
    [workbench removeFromSuperview];
    [native removeFromSuperview];
    [window close];
    [window release];
}

// The surface hosts of a container from the lowest, without the shadow hosts.
static NSArray<NSView *> *surfaceHostsOf(NSView *container) {
    NSMutableArray<NSView *> *hosts = [NSMutableArray array];
    for (NSView *view in container.subviews) {
        if (sp_surface_is_host(view)) [hosts addObject:view];
    }
    return hosts;
}

// contract: surface-host.hosts-stand-in-the-order-of-their-layers
// The surface hosts of a container stand in the order of their layers, and the hosts of one layer in the order in which they took it:
// a host created while a host of a higher layer exists stands below it, a change of layer puts a host at the top of its new layer, the
// same layer again moves nothing, and the reorder keeps the keyboard in the web view of a host
// (docs/spec/native-surfaces.md#surface-host-container).
static void checkLayerOrder(void) {
    SPScaledWindow *window = makeWindow(NSMakeRect(0, 0, 400, 300), 2);
    check(sp_input_virtual_enter((__bridge void *)window), @"the layer-order check owns a virtual key window");
    NSView *holder = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease];
    [window.contentView addSubview:holder];
    NSView *card = (NSView *)sp_surface_create(holder);
    sp_surface_set_layer(card, 10);
    NSView *dialog = (NSView *)sp_surface_create(holder);
    sp_surface_set_layer(dialog, 30);
    NSView *sidebar = (NSView *)sp_surface_create(holder);
    sp_surface_set_layer(sidebar, 10);
    NSView *layer = (NSView *)sp_surface_create(holder);
    sp_surface_set_layer(layer, 20);
    NSArray<NSView *> *order = surfaceHostsOf(dialog.superview);
    check([order isEqualToArray:@[card, sidebar, layer, dialog]],
        [NSString stringWithFormat:@"the hosts stand by their layers and a host made after the dialog host stands below it (order %@)", order]);
    WKWebView *web = [[[WKWebView alloc] initWithFrame:NSMakeRect(0, 0, 100, 100)] autorelease];
    check(sp_surface_place_view(card, web), @"the layer check places a web view in the card host");
    webviewSetSurfaceHidden(card, false);
    [window makeFirstResponder:web];
    sp_surface_set_layer(card, 20);
    order = surfaceHostsOf(dialog.superview);
    check([order isEqualToArray:@[sidebar, layer, card, dialog]],
        [NSString stringWithFormat:@"a host that takes a higher layer stands at the top of that layer (order %@)", order]);
    check(card.superview == dialog.superview && [(NSView *)window.firstResponder isDescendantOf:web],
        [NSString stringWithFormat:@"the reorder keeps the host in its container and the keyboard in its web view (%@)", window.firstResponder]);
    sp_surface_set_layer(layer, 20);
    order = surfaceHostsOf(dialog.superview);
    check([order isEqualToArray:@[sidebar, layer, card, dialog]],
        [NSString stringWithFormat:@"the layer that a host holds moves it nowhere (order %@)", order]);
    sp_surface_set_layer(dialog, 10);
    order = surfaceHostsOf(card.superview);
    check([order isEqualToArray:@[sidebar, dialog, layer, card]],
        [NSString stringWithFormat:@"a host that takes a lower layer stands at the top of that layer (order %@)", order]);
    sp_surface_unplace_view(web);
    sp_surface_close(card);
    sp_surface_close(dialog);
    sp_surface_close(sidebar);
    sp_surface_close(layer);
    sp_input_virtual_end("the layer ordering check ended");
    [window close];
    [window release];
}

// contract: surface-host.a-raise-puts-a-host-at-the-top-of-its-layer
// A raise puts a host at the top of its layer and above no host of a higher layer, and keeps the keyboard in the web view of the host
// (docs/spec/native-surfaces.md#surface-host-container).
static void checkLayerRaise(void) {
    SPScaledWindow *window = makeWindow(NSMakeRect(0, 0, 400, 300), 2);
    NSView *holder = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease];
    [window.contentView addSubview:holder];
    NSView *card = (NSView *)sp_surface_create(holder);
    sp_surface_set_layer(card, 10);
    NSView *first = (NSView *)sp_surface_create(holder);
    sp_surface_set_layer(first, 20);
    NSView *second = (NSView *)sp_surface_create(holder);
    sp_surface_set_layer(second, 20);
    NSView *dialog = (NSView *)sp_surface_create(holder);
    sp_surface_set_layer(dialog, 30);
    WKWebView *web = [[[WKWebView alloc] initWithFrame:NSMakeRect(0, 0, 100, 100)] autorelease];
    check(sp_surface_place_view(first, web), @"the raise check places a web view in the first layer host");
    webviewSetSurfaceHidden(first, false);
    [window makeFirstResponder:web];
    sp_surface_raise(first);
    NSArray<NSView *> *hosts = surfaceHostsOf(card.superview);
    check([hosts isEqualToArray:@[card, second, first, dialog]],
        [NSString stringWithFormat:@"a raised host stands at the top of its layer and below the dialog host (order %@)", hosts]);
    check([(NSView *)window.firstResponder isDescendantOf:web],
        [NSString stringWithFormat:@"the raise keeps the keyboard in the web view of the host (%@)", window.firstResponder]);
    sp_surface_raise(card);
    hosts = surfaceHostsOf(card.superview);
    check([hosts isEqualToArray:@[card, second, first, dialog]],
        [NSString stringWithFormat:@"the raise of the only host of a layer stands it nowhere else (order %@)", hosts]);
    sp_surface_unplace_view(web);
    for (NSView *host in @[card, first, second, dialog]) sp_surface_close(host);
    [window close];
    [window release];
}

// contract: surface-host.a-layer-host-has-rounded-corners-and-a-shadow-host
// A host of layer 20 cuts its corners to 10 points and has a shadow host directly below it that takes no pointer, draws the shadow of
// canvas 9 and follows the frame, the visibility and the order of its host; a host that leaves layer 20 and a closed host leave no
// shadow host (docs/spec/native-surfaces.md#surface-host-container).
static void checkLayerShadow(void) {
    SPScaledWindow *window = makeWindow(NSMakeRect(0, 0, 400, 300), 2);
    NSView *holder = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease];
    [window.contentView addSubview:holder];
    NSView *card = (NSView *)sp_surface_create(holder);
    sp_surface_set_layer(card, 10);
    NSView *layer = (NSView *)sp_surface_create(holder);
    sp_surface_set_layer(layer, 20);
    layer.frame = NSMakeRect(60, 50, 200, 120);
    webviewSetSurfaceHidden(layer, false);
    NSArray<NSView *> *views = card.superview.subviews;
    check(views.count == 3 && views[0] == card && views[2] == layer && ![views[1] isKindOfClass:layer.class],
        [NSString stringWithFormat:@"a shadow host stands directly below the host of layer 20 (views %@)", views]);
    NSView *shadow = views.count == 3 ? views[1] : nil;
    check(NSEqualRects(shadow.frame, NSMakeRect(20, 24, 280, 200)),
        [NSString stringWithFormat:@"the shadow host is the frame of its host widened by 40, 26 and 54 points (frame %@)",
            NSStringFromRect(shadow.frame)]);
    check([shadow hitTest:NSMakePoint(100, 100)] == nil, @"the shadow host takes no pointer");
    CALayer *drawn = shadow.layer;
    CGFloat red = 0, green = 0, blue = 0, alpha = 0;
    [[NSColor colorWithCGColor:drawn.shadowColor] getRed:&red green:&green blue:&blue alpha:&alpha];
    check(drawn.shadowPath != NULL && fabs(drawn.shadowOpacity - 0.28) < 1e-6 && drawn.shadowRadius == 20 &&
            fabs(red * 255 - 20) < 0.5 && fabs(green * 255 - 24) < 0.5 && fabs(blue * 255 - 40) < 0.5,
        [NSString stringWithFormat:@"the shadow host draws the shadow 0 14px 40px rgba(20, 24, 40, 0.28) (opacity %f radius %f color %@ hidden %@)",
            drawn.shadowOpacity, drawn.shadowRadius, drawn.shadowColor, @(shadow.hidden)]);
    check(layer.layer.cornerRadius == 10 && layer.layer.masksToBounds,
        [NSString stringWithFormat:@"the host of layer 20 cuts its corners to 10 points (radius %f)", layer.layer.cornerRadius]);
    layer.frame = NSMakeRect(100, 80, 240, 160);
    check(NSEqualRects(shadow.frame, NSMakeRect(60, 54, 320, 240)),
        [NSString stringWithFormat:@"the shadow host follows the frame of its host (frame %@)", NSStringFromRect(shadow.frame)]);
    layer.hidden = YES;
    check(shadow.hidden, @"the shadow host hides with its host");
    layer.hidden = NO;
    check(!shadow.hidden, @"the shadow host shows with its host");
    NSView *later = (NSView *)sp_surface_create(holder);
    sp_surface_set_layer(later, 20);
    sp_surface_raise(layer);
    views = card.superview.subviews;
    NSUInteger at = [views indexOfObject:layer];
    check(at != NSNotFound && at > 0 && views[at - 1] == shadow && at == views.count - 1,
        [NSString stringWithFormat:@"a raise takes the shadow host with its host (views %@)", views]);
    sp_surface_set_layer(layer, 10);
    check(shadow.superview == nil && layer.layer.cornerRadius == 0,
        @"a host that leaves layer 20 loses its shadow host and its corners");
    sp_surface_set_layer(layer, 20);
    sp_surface_close(later);
    sp_surface_close(layer);
    views = card.superview.subviews;
    check([views isEqualToArray:@[card]], [NSString stringWithFormat:@"a closed layer host leaves no shadow host (views %@)", views]);
    sp_surface_close(card);
    [window close];
    [window release];
}

int main(void) { @autoreleasepool {
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
    checkPlacement();
    checkContentViewIsRefused();
    checkCompositionFillsContentView();
    checkScale();
    checkCursorUpdate();
    checkNativeView();
    checkWorkbenchHit();
    checkLayerOrder();
    checkLayerRaise();
    checkLayerShadow();
    return failures == 0 ? 0 : 1;
} }
