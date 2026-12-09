// The top layer of a gpuikit window on macOS (packages/native/src/platform/darwin/top_view.h,
// docs/spec/native-surfaces.md#top-layer). The content view of a window of the check stands for the view of GPUI, and a second
// flipped view stands for the content view of the GPUI window of the layer. The windows are not put on screen.
#import <Cocoa/Cocoa.h>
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
    check(sp_top_view_adopt(window, gpui, &error) == 0 && error != NULL, @"the content view is no layer");
    free(error);
    [window close];
    [window release];
}

int main(void) { @autoreleasepool {
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
    checkTopView();
    return failures == 0 ? 0 : 1;
} }
