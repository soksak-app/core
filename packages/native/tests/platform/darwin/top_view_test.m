// The top layer of a gpuikit window on macOS (packages/native/src/platform/darwin/top_view.h,
// docs/spec/native-surfaces.md#top-layer). The content view of a window of the check stands for the view of GPUI, and a second
// flipped view stands for the content view of the GPUI window of the layer. The windows are not put on screen.
#import <Cocoa/Cocoa.h>
#import <objc/runtime.h>
#include <stdlib.h>
#import "composition_view.h"
#import "top_view.h"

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

// The stand-in for the view of the GPUI window of the layer, flipped as the view of GPUI is.
@interface SPLayerView : SPGpuiView
@end
@implementation SPLayerView
- (BOOL)isFlipped { return YES; }
@end

// The view that a press at x, y from the top left of the content view of window goes to.
static NSView *hit(NSWindow *window, double x, double y) {
    NSView *content = window.contentView;
    NSPoint point = NSMakePoint(x, content.isFlipped ? y : content.bounds.size.height - y);
    return [content hitTest:[content convertPoint:point toView:content.superview]];
}

static void checkTopView(void) {
    SPGpuiView *gpui = [[[SPGpuiView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease];
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 400, 300) styleMask:NSWindowStyleMaskTitled
        backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    window.contentView = gpui;
    char *error = NULL;
    NSView *composition = (NSView *)sp_composition_view_open(window, &error);
    check(composition != nil, @"the composition opens");
    free(error);
    error = NULL;
    SPLayerView *layer = [[[SPLayerView alloc] initWithFrame:NSMakeRect(0, 0, 10, 10)] autorelease];
    check(sp_top_view_adopt(window, layer, &error) == 1 && error == NULL,
        [NSString stringWithFormat:@"the layer is adopted (%s)", error ? error : "no error"]);
    free(error);
    check(layer.superview == gpui && gpui.subviews.lastObject == layer, @"the layer lies above the composition");
    check(NSEqualRects(layer.frame, gpui.bounds), @"the layer has the bounds of the content view");
    check(hit(window, 50, 50) != layer, @"a layer of no item takes no press");

    // A toast of 100 by 40 at 20, 30 with the radius 8, and a card of no radius.
    double items[] = {20, 30, 100, 40, 8, 200, 100, 50, 50, 0};
    sp_top_view_set_items(layer, items, 2);
    check(hit(window, 60, 50) == layer, @"a point inside an item goes to the layer");
    check(hit(window, 20, 50) == layer, @"the left edge of an item is inside");
    check(hit(window, 120, 50) != layer, @"the right edge of an item is outside");
    check(hit(window, 20.5, 30.5) != layer, @"a point of a corner square outside the radius goes below");
    check(hit(window, 26, 36) == layer, @"a point of a corner square within the radius goes to the layer");
    check(hit(window, 200, 100) == layer, @"the corner of an item of no radius is inside");
    check(hit(window, 150, 200) != layer, @"a point of no item goes below the layer");

    // The view keeps the bounds of the content view as the window resizes.
    [window setContentSize:NSMakeSize(500, 350)];
    check(NSEqualRects(layer.frame, gpui.bounds), @"the layer follows the size of the content view");

    // A second adoption keeps the layer above the composition, and the removal takes it out.
    check(sp_top_view_adopt(window, layer, NULL) == 1 && gpui.subviews.lastObject == layer, @"a second adoption keeps the layer");
    sp_top_view_remove(layer);
    check(layer.superview == nil, @"the removal takes the layer out of the window");

    // The modal web view of a menu is not adopted: it keeps its frame, and takes a press on its card and none on the shadow around it.
    SPLayerView *menu = [[[SPLayerView alloc] initWithFrame:NSMakeRect(100, 100, 200, 100)] autorelease];
    [gpui addSubview:menu];
    double top = gpui.bounds.size.height - 200;
    check(hit(window, 105, top + 5) == menu, @"a view without items takes a press on every point of it");
    double card[] = {16, 10, 160, 60, 8};
    check(sp_top_view_set_items(menu, card, 1) == 1, @"a view that is not adopted takes its items");
    check(NSEqualRects(menu.frame, NSMakeRect(100, 100, 200, 100)) && menu.superview == gpui, @"the items move no view");
    check(hit(window, 150, top + 40) == menu, @"a press on the card goes to the menu");
    check(hit(window, 105, top + 40) != menu, @"a press on the shadow beside the card goes below the menu");
    check(hit(window, 150, top + 80) != menu, @"a press on the shadow below the card goes below the menu");
    [menu removeFromSuperview];

    check(sp_top_view_adopt(window, gpui, &error) == 0 && error != NULL, @"the content view is no layer");
    free(error);
    [window close];
    [window release];
}

// The view of the layer is the content view of the GPUI window of the layer, which is never shown: GPUI draws the view only while
// that window states the occlusion Visible, and reads the size, the screen, the scale and the pointer of the view from that window.
// Once adopted, the window of the layer states those of the window that holds the view, and the view needs display, so GPUI draws its
// first frame there and starts its display link.
static void checkLayerWindow(void) {
    SPGpuiView *gpui = [[[SPGpuiView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease];
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 400, 300) styleMask:NSWindowStyleMaskTitled
        backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    window.contentView = gpui;
    NSWindow *own = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 10, 10) styleMask:NSWindowStyleMaskBorderless
        backing:NSBackingStoreBuffered defer:NO];
    own.releasedWhenClosed = NO;
    SPLayerView *layer = [[[SPLayerView alloc] initWithFrame:NSMakeRect(0, 0, 10, 10)] autorelease];
    own.contentView = layer;
    char *error = NULL;
    check(sp_top_view_adopt(window, layer, &error) == 1, @"the content view of the window of the layer is adopted");
    free(error);
    check(layer.window == window, @"the view of the layer lies in the window");
    check(own.contentView == layer, @"the window of the layer states the adopted view as its content view");
    check(NSEqualSizes(own.contentView.frame.size, gpui.bounds.size), @"the window of the layer states the size of the content view");
    check(own.occlusionState == window.occlusionState, @"the window of the layer states the occlusion of the window");
    check(own.screen == window.screen, @"the window of the layer states the screen of the window");
    check(own.backingScaleFactor == window.backingScaleFactor, @"the window of the layer states the scale of the window");
    NSPoint ownPointer = own.mouseLocationOutsideOfEventStream, pointer = window.mouseLocationOutsideOfEventStream;
    check(NSEqualPoints(ownPointer, pointer), @"the window of the layer states the pointer in the window");
    check(layer.needsDisplay, @"the adoption asks the view of the layer for a frame");
    sp_top_view_remove(layer);
    check(own.contentView != layer, @"after the removal the window of the layer states its own content view");
    [own close];
    [own release];
    [window close];
    [window release];
}

// An observer of the title of a window, which counts the changes it hears.
@interface SPTitleObserver : NSObject
@property NSUInteger heard;
@end

@implementation SPTitleObserver
- (void)observeValueForKeyPath:(NSString *)keyPath ofObject:(id)object change:(NSDictionary *)change context:(void *)context {
    self.heard += 1;
}
@end

// A window of the layer that key-value observing already subclassed: the adoption keeps the notifications and the forwarding, and the
// removal leaves the runtime class of each window and view as it found it.
static void checkObservedLayerWindow(void) {
    SPGpuiView *gpui = [[[SPGpuiView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease];
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 400, 300) styleMask:NSWindowStyleMaskTitled
        backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    window.contentView = gpui;
    NSWindow *own = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 10, 10) styleMask:NSWindowStyleMaskBorderless
        backing:NSBackingStoreBuffered defer:NO];
    own.releasedWhenClosed = NO;
    SPLayerView *layer = [[[SPLayerView alloc] initWithFrame:NSMakeRect(0, 0, 10, 10)] autorelease];
    own.contentView = layer;
    SPTitleObserver *observer = [[[SPTitleObserver alloc] init] autorelease];
    [own addObserver:observer forKeyPath:@"title" options:0 context:NULL];
    Class observed = object_getClass(own), viewClass = object_getClass(layer);
    check(observed != own.class, @"key-value observing gives the window of the layer its own runtime class");
    char *error = NULL;
    check(sp_top_view_adopt(window, layer, &error) == 1, @"the observed window of the layer is adopted");
    free(error);
    check(own.contentView == layer, @"the observed window of the layer states the adopted view as its content view");
    check(own.occlusionState == window.occlusionState, @"the observed window of the layer states the occlusion of the window");
    own.title = @"changed";
    check(observer.heard == 1, @"the observed window of the layer still notifies its observer");
    sp_top_view_remove(layer);
    check(own.contentView != layer, @"after the removal the observed window states its own content view");
    own.title = @"again";
    check(observer.heard == 2, @"after the removal the observed window still notifies its observer");
    [own removeObserver:observer forKeyPath:@"title"];
    check(object_getClass(layer) == viewClass, @"the adoption and the removal keep the runtime class of the view of the layer");
    NSWindow *plain = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 10, 10) styleMask:NSWindowStyleMaskBorderless
        backing:NSBackingStoreBuffered defer:NO];
    plain.releasedWhenClosed = NO;
    SPLayerView *second = [[[SPLayerView alloc] initWithFrame:NSMakeRect(0, 0, 10, 10)] autorelease];
    plain.contentView = second;
    Class plainClass = object_getClass(plain);
    check(sp_top_view_adopt(window, second, &error) == 1, @"the plain window of the layer is adopted");
    free(error);
    check(plain.contentView == second, @"the plain window of the layer states the adopted view as its content view");
    check(object_getClass(plain) == plainClass, @"the adoption keeps the runtime class of the plain window of the layer");
    sp_top_view_remove(second);
    check(object_getClass(plain) == plainClass, @"the removal keeps the runtime class of the plain window of the layer");
    [plain close];
    [plain release];
    [own close];
    [own release];
    [window close];
    [window release];
}

int main(void) { @autoreleasepool {
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
    checkTopView();
    checkLayerWindow();
    checkObservedLayerWindow();
    return failures == 0 ? 0 : 1;
} }
