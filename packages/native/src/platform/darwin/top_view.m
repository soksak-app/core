// The top layer of a gpuikit window on macOS (top_view.h).
#import <Cocoa/Cocoa.h>
#import <objc/message.h>
#import <objc/runtime.h>
#include <stdlib.h>
#include <string.h>
#import "top_view.h"

// The key of the items of an adopted view, an NSData of doubles, five for each item.
static char itemsKey;

// Writes the reason of a refusal to *error, which the caller frees with free.
static int refused(char **error, const char *reason) {
    if (error) *error = strdup(reason);
    return 0;
}

// Whether the point x, y lies in the item at, five numbers x, y, width, height and radius, by the hit rule of the top layer.
static BOOL holds(const double *at, double x, double y) {
    double left = at[0], top = at[1], width = at[2], height = at[3];
    // default: a point outside the bounds of the item is not held by it; NO is the answer, not an error.
    if (x < left || y < top || x >= left + width || y >= top + height) return NO;
    double radius = fmin(at[4], fmin(width, height) / 2.0);
    double cx, cy;
    if (x < left + radius) cx = left + radius;
    else if (x >= left + width - radius) cx = left + width - radius;
    else return YES;
    if (y < top + radius) cy = top + radius;
    else if (y >= top + height - radius) cy = top + height - radius;
    else return YES;
    return (x - cx) * (x - cx) + (y - cy) * (y - cy) <= radius * radius;
}

// Makes the answer of an override from previous, the implementation that the class answered by before.
typedef id (^Override)(IMP previous);

// Gives the stated class of object the override for selector, in place and once. The object keeps its runtime class: key-value
// observing finds an observer by the class that the object had at its registration, and AppKit registers observers on a window
// before the adoption (the forwarded observer of _windowLayerContext) and after it (those of a title bar), so whichever class the
// object had at its dealloc, -[NSWindow dealloc] would fail to remove one of them and raise NSRangeException, which aborts the GPUI
// window, whose dealloc is extern "C" (F2182). A runtime class that key-value observing makes above the stated class, before or
// after the adoption, inherits the override. Every object of the class and of its subclasses runs the override, so it passes each
// object that takes no part in an adoption on to previous.
static void overrideMethod(id object, SEL selector, Override override) {
    Class class = [object class];
    // The classes that hold the override, for each selector; it lives as long as the process, as the classes do.
    static NSMutableSet *made;
    if (!made) made = [[NSMutableSet alloc] init];
    NSString *name = [NSString stringWithFormat:@"%p %s", (void *)class, sel_getName(selector)];
    if ([made containsObject:name]) return;
    Method method = class_getInstanceMethod(class, selector);
    class_replaceMethod(class, selector, imp_implementationWithBlock(override(method_getImplementation(method))), method_getTypeEncoding(method));
    [made addObject:name];
}

// The key of the mark of a view that takes the hit rule, which the adoption or the first items set and the removal clears.
static char layerKey;

// Gives the class of view the hit test of an adopted view: the view of the framework for a point of one of its items, and no view
// for any other point. A view without the mark of the adoption answers as before, such as the main web view of a tauri window,
// which shares the class of wry with the layer web view (F2158).
static void overrideHitTest(NSView *view) {
    overrideMethod(view, @selector(hitTest:), ^id(IMP previous) {
        return [[^NSView *(NSView *self, NSPoint point) {
            NSView *(*answer)(NSView *, SEL, NSPoint) = (void *)previous;
            if (!objc_getAssociatedObject(self, &layerKey)) return answer(self, @selector(hitTest:), point);
            NSView *superview = self.superview;
            NSPoint local = superview ? [self convertPoint:point fromView:superview] : point;
            double y = self.isFlipped ? local.y : self.bounds.size.height - local.y;
            NSData *items = objc_getAssociatedObject(self, &itemsKey);
            const double *numbers = items.bytes;
            size_t count = items.length / (5 * sizeof(double));
            for (size_t index = 0; index < count; index++) {
                if (holds(numbers + 5 * index, local.x, y)) return answer(self, @selector(hitTest:), point);
            }
            return nil;
        } copy] autorelease];
    });
}

// The key of the adoption on the window of the layer, and of the window of the layer on the adopted view.
static char adoptionKey, ownKey;

// The adoption of a view, which the window of the layer holds, and which holds the view while it lies in another window. It ends
// with the removal of the view or with the window of the layer; a window that ends first leaves its view no window of the layer.
@interface SPTopViewAdoption : NSObject
@property(nonatomic, retain) NSView *view;
@end

@implementation SPTopViewAdoption
- (void)dealloc {
    objc_setAssociatedObject(_view, &ownKey, nil, OBJC_ASSOCIATION_ASSIGN);
    [_view release];
    [super dealloc];
}
@end

// The adopted view of own, the window of the layer, while the view lies in another window, else nil.
static NSView *adoptedOf(NSWindow *own) {
    NSView *view = ((SPTopViewAdoption *)objc_getAssociatedObject(own, &adoptionKey)).view;
    return view.window && view.window != own ? view : nil;
}

// Gives the class of own, the window of the layer, the answers of the window that holds the adopted view: the adopted view as its
// content view, and the occlusion, the screen, the scale and the pointer of that window. GPUI draws the view only while the window
// of its state is visible and measures it there (gpui-pre-macos 0.3.15 window.rs, start_display_link, content_size,
// get_scale_factor, mouse_position), and the window of the layer is never shown. A window without an adopted view answers as before.
static void overrideWindow(NSWindow *own) {
    overrideMethod(own, @selector(contentView), ^id(IMP previous) {
        return [[^NSView *(NSWindow *self) {
            NSView *view = adoptedOf(self);
            return view ?: ((NSView *(*)(NSWindow *, SEL))previous)(self, @selector(contentView));
        } copy] autorelease];
    });
    overrideMethod(own, @selector(occlusionState), ^id(IMP previous) {
        return [[^NSWindowOcclusionState(NSWindow *self) {
            NSView *view = adoptedOf(self);
            return view ? view.window.occlusionState : ((NSWindowOcclusionState(*)(NSWindow *, SEL))previous)(self, @selector(occlusionState));
        } copy] autorelease];
    });
    overrideMethod(own, @selector(screen), ^id(IMP previous) {
        return [[^NSScreen *(NSWindow *self) {
            NSView *view = adoptedOf(self);
            return view ? view.window.screen : ((NSScreen *(*)(NSWindow *, SEL))previous)(self, @selector(screen));
        } copy] autorelease];
    });
    overrideMethod(own, @selector(backingScaleFactor), ^id(IMP previous) {
        return [[^CGFloat(NSWindow *self) {
            NSView *view = adoptedOf(self);
            return view ? view.window.backingScaleFactor : ((CGFloat(*)(NSWindow *, SEL))previous)(self, @selector(backingScaleFactor));
        } copy] autorelease];
    });
    overrideMethod(own, @selector(mouseLocationOutsideOfEventStream), ^id(IMP previous) {
        return [[^NSPoint(NSWindow *self) {
            NSView *view = adoptedOf(self);
            return view ? view.window.mouseLocationOutsideOfEventStream
                        : ((NSPoint(*)(NSWindow *, SEL))previous)(self, @selector(mouseLocationOutsideOfEventStream));
        } copy] autorelease];
    });
}

// The keys of the window of the layer whose values the start and the end of an adoption change.
static NSArray<NSString *> *adoptionKeys(void) { return @[@"contentView", @"occlusionState", @"screen", @"backingScaleFactor"]; }

// Runs change, which starts or ends the adoption of own, the window of the layer, and notifies the observers of the values that it
// changes: key-value observing follows a key path through the window, and an unstated change of contentView makes the removal of
// such an observer raise NSRangeException.
static void changeAdoption(NSWindow *own, void (^change)(void)) {
    NSArray<NSString *> *keys = adoptionKeys();
    for (NSString *key in keys) [own willChangeValueForKey:key];
    change();
    for (NSString *key in keys.reverseObjectEnumerator) [own didChangeValueForKey:key];
}

int sp_top_view_adopt(void *window, void *view, char **error) {
    NSCAssert(NSThread.isMainThread, @"the top layer belongs to the UI thread");
    if (error) *error = NULL;
    id object = (id)window;
    if (![object isKindOfClass:NSWindow.class]) return refused(error, "the top layer names no window");
    NSView *content = ((NSWindow *)object).contentView;
    if (!content) return refused(error, "the window has no content view for the top layer");
    id layer = (id)view;
    if (![layer isKindOfClass:NSView.class]) return refused(error, "the top layer names no view");
    NSView *top = (NSView *)layer;
    if (top == content) return refused(error, "the top layer is the content view of the window");
    NSWindow *own = top.window;
    overrideHitTest(top);
    objc_setAssociatedObject(top, &layerKey, @YES, OBJC_ASSOCIATION_RETAIN);
    if (!objc_getAssociatedObject(top, &itemsKey)) objc_setAssociatedObject(top, &itemsKey, [NSData data], OBJC_ASSOCIATION_RETAIN);
    void (^move)(void) = ^{
        if (top.superview == content && content.subviews.lastObject == top) return;
        [top retain];
        [top removeFromSuperview];
        [content addSubview:top positioned:NSWindowAbove relativeTo:nil];
        [top release];
    };
    if (own && own != object) {
        overrideWindow(own);
        changeAdoption(own, ^{
            move();
            SPTopViewAdoption *adoption = [[[SPTopViewAdoption alloc] init] autorelease];
            adoption.view = top;
            objc_setAssociatedObject(own, &adoptionKey, adoption, OBJC_ASSOCIATION_RETAIN);
            objc_setAssociatedObject(top, &ownKey, own, OBJC_ASSOCIATION_ASSIGN);
        });
    } else {
        move();
    }
    top.frame = content.bounds;
    top.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    // The display of the view draws its first frame in the window, and GPUI then starts its display link, as the window of the layer
    // now states the occlusion of the window.
    top.needsDisplay = YES;
    return 1;
}

int sp_top_view_set_items(void *view, const double *items, size_t count) {
    NSCAssert(NSThread.isMainThread, @"the top layer belongs to the UI thread");
    if (!objc_getAssociatedObject((id)view, &layerKey)) {
        overrideHitTest((NSView *)view);
        objc_setAssociatedObject((id)view, &layerKey, @YES, OBJC_ASSOCIATION_RETAIN);
    }
    NSData *data = count == 0 ? [NSData data] : [NSData dataWithBytes:items length:count * 5 * sizeof(double)];
    objc_setAssociatedObject((id)view, &itemsKey, data, OBJC_ASSOCIATION_RETAIN);
    return 1;
}

void sp_top_view_remove(void *view) {
    NSCAssert(NSThread.isMainThread, @"the top layer belongs to the UI thread");
    NSView *top = (NSView *)view;
    NSWindow *own = objc_getAssociatedObject(top, &ownKey);
    // The adoption holds the view until the end of this function, which still uses it.
    [[top retain] autorelease];
    if (own) changeAdoption(own, ^{ objc_setAssociatedObject(own, &adoptionKey, nil, OBJC_ASSOCIATION_RETAIN); });
    [top removeFromSuperview];
    objc_setAssociatedObject(top, &layerKey, nil, OBJC_ASSOCIATION_RETAIN);
}
