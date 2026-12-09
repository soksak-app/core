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

// The hit test of an adopted view: the view of the framework for a point of one of its items, and no view for any other point.
static NSView *topHitTest(NSView *self, SEL selector, NSPoint point) {
    NSView *superview = self.superview;
    NSPoint local = superview ? [self convertPoint:point fromView:superview] : point;
    double y = self.isFlipped ? local.y : self.bounds.size.height - local.y;
    NSData *items = objc_getAssociatedObject(self, &itemsKey);
    const double *numbers = items.bytes;
    size_t count = items.length / (5 * sizeof(double));
    for (size_t index = 0; index < count; index++) {
        if (holds(numbers + 5 * index, local.x, y)) {
            struct objc_super parent = { self, class_getSuperclass(object_getClass(self)) };
            NSView *(*send)(struct objc_super *, SEL, NSPoint) = (void *)objc_msgSendSuper;
            return send(&parent, selector, point);
        }
    }
    return nil;
}

// The subclass of the class of view whose hit test is topHitTest, made once for each class.
static Class topClassOf(NSView *view) {
    Class original = object_getClass(view);
    if (class_getMethodImplementation(original, @selector(hitTest:)) == (IMP)topHitTest) return original;
    NSString *name = [NSString stringWithFormat:@"SPTopView_%s", class_getName(original)];
    Class made = objc_getClass(name.UTF8String);
    if (made) return made;
    made = objc_allocateClassPair(original, name.UTF8String, 0);
    if (!made) return Nil;
    Method method = class_getInstanceMethod(NSView.class, @selector(hitTest:));
    class_addMethod(made, @selector(hitTest:), (IMP)topHitTest, method_getTypeEncoding(method));
    objc_registerClassPair(made);
    return made;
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
    Class made = topClassOf(top);
    if (!made) return refused(error, "the view of the top layer takes no hit test of its items");
    object_setClass(top, made);
    if (!objc_getAssociatedObject(top, &itemsKey)) objc_setAssociatedObject(top, &itemsKey, [NSData data], OBJC_ASSOCIATION_RETAIN);
    if (top.superview != content || content.subviews.lastObject != top) {
        [top retain];
        [top removeFromSuperview];
        [content addSubview:top positioned:NSWindowAbove relativeTo:nil];
        [top release];
    }
    top.frame = content.bounds;
    top.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    return 1;
}

void sp_top_view_set_items(void *view, const double *items, size_t count) {
    NSCAssert(NSThread.isMainThread, @"the top layer belongs to the UI thread");
    NSData *data = count == 0 ? [NSData data] : [NSData dataWithBytes:items length:count * 5 * sizeof(double)];
    objc_setAssociatedObject((id)view, &itemsKey, data, OBJC_ASSOCIATION_RETAIN);
}

void sp_top_view_remove(void *view) {
    NSCAssert(NSThread.isMainThread, @"the top layer belongs to the UI thread");
    [(NSView *)view removeFromSuperview];
}
