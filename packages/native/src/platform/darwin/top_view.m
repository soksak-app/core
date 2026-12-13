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

// The methods that the top layer gives a class, each a selector and its implementation.
typedef struct { SEL selector; IMP implementation; } Override;

// The parent of the class that holds implementation for selector in the chain of the runtime class of object: the answer an
// override passes on. Key-value observing may subclass the class again after the adoption, so the runtime class is not always the
// class of the override.
static struct objc_super superOf(id object, SEL selector, IMP implementation) {
    Class owner = object_getClass(object);
    while (owner) {
        Class parent = class_getSuperclass(owner);
        if (class_getMethodImplementation(owner, selector) == implementation
            && (!parent || class_getMethodImplementation(parent, selector) != implementation)) {
            return (struct objc_super){ object, parent };
        }
        owner = parent;
    }
    return (struct objc_super){ object, class_getSuperclass(object_getClass(object)) };
}

static void madeDealloc(id self, SEL selector);

// The class of object that answers by the overrides, and whether the object takes it as a new runtime class. A runtime class that
// differs from the stated class was made by another runtime subclass, key-value observing above all: its setters read state of
// that very class (object_getIndexedIvars), so a subclass of it breaks them, and the overrides go into it in place instead. They
// answer as the parent while no view is adopted, so the other objects of that class keep their answers. Any other runtime class
// gets a subclass named prefix_<class>, made once, whose dealloc gives the object back that class first (madeDealloc).
static Class overridingClassOf(id object, const char *prefix, const Override *overrides, size_t count, BOOL *fresh) {
    Class original = object_getClass(object);
    *fresh = NO;
    if (class_getMethodImplementation(original, overrides[0].selector) == overrides[0].implementation) return original;
    Class target = original;
    if (original != [object class]) {
        for (size_t index = 0; index < count; index++) {
            Method method = class_getInstanceMethod(original, overrides[index].selector);
            class_addMethod(original, overrides[index].selector, overrides[index].implementation, method_getTypeEncoding(method));
        }
        return class_getMethodImplementation(original, overrides[0].selector) == overrides[0].implementation ? original : Nil;
    }
    NSString *name = [NSString stringWithFormat:@"%s_%s", prefix, class_getName(original)];
    target = objc_getClass(name.UTF8String);
    if (!target) {
        target = objc_allocateClassPair(original, name.UTF8String, 0);
        if (!target) return Nil;
        for (size_t index = 0; index < count; index++) {
            Method method = class_getInstanceMethod(original, overrides[index].selector);
            class_addMethod(target, overrides[index].selector, overrides[index].implementation, method_getTypeEncoding(method));
        }
        class_addMethod(target, @selector(dealloc), (IMP)madeDealloc, "v@:");
        objc_registerClassPair(target);
    }
    *fresh = YES;
    return target;
}

// The key of the runtime class an object had before the adoption, and of the class the adoption gave it.
static char originalKey, madeKey;

// Gives object the class made, remembering its runtime class, when fresh.
static void takeClass(id object, Class made, BOOL fresh) {
    if (!fresh) return;
    objc_setAssociatedObject(object, &originalKey, object_getClass(object), OBJC_ASSOCIATION_ASSIGN);
    objc_setAssociatedObject(object, &madeKey, made, OBJC_ASSOCIATION_ASSIGN);
    object_setClass(object, made);
}

// Gives object back the runtime class it had before the adoption, while the class of the adoption is still its runtime class; a
// subclass made after the adoption (key-value observing) stays, and its overrides answer as the parent once no view is adopted.
static void restoreClass(id object) {
    Class original = objc_getAssociatedObject(object, &originalKey), made = objc_getAssociatedObject(object, &madeKey);
    if (!original || !made) return;
    if (object_getClass(object) == made) object_setClass(object, original);
    objc_setAssociatedObject(object, &originalKey, nil, OBJC_ASSOCIATION_ASSIGN);
    objc_setAssociatedObject(object, &madeKey, nil, OBJC_ASSOCIATION_ASSIGN);
}

// The key of the mark of a view that takes the hit rule, which the adoption or the first items set and the removal clears.
static char layerKey;

// The hit test of an adopted view: the view of the framework for a point of one of its items, and no view for any other point.
// The override can lie in a runtime class that key-value observing shares with every observed view of the class of the layer, as
// the main web view and the layer web view of a tauri window share the class of wry (F2158), so a view without the mark of the
// adoption answers as the parent.
static NSView *topHitTest(NSView *self, SEL selector, NSPoint point) {
    struct objc_super parent = superOf(self, selector, (IMP)topHitTest);
    NSView *(*send)(struct objc_super *, SEL, NSPoint) = (void *)objc_msgSendSuper;
    if (!objc_getAssociatedObject(self, &layerKey)) return send(&parent, selector, point);
    NSView *superview = self.superview;
    NSPoint local = superview ? [self convertPoint:point fromView:superview] : point;
    double y = self.isFlipped ? local.y : self.bounds.size.height - local.y;
    NSData *items = objc_getAssociatedObject(self, &itemsKey);
    const double *numbers = items.bytes;
    size_t count = items.length / (5 * sizeof(double));
    for (size_t index = 0; index < count; index++) {
        if (holds(numbers + 5 * index, local.x, y)) return send(&parent, selector, point);
    }
    return nil;
}

// The class of view whose hit test is topHitTest (overridingClassOf).
static Class topClassOf(NSView *view, BOOL *fresh) {
    const Override overrides[] = { { @selector(hitTest:), (IMP)topHitTest } };
    return overridingClassOf(view, "SPTopView", overrides, 1, fresh);
}

// The key of the adopted view on the window of the layer, which holds it while it lies in another window, and the key of the window
// of the layer on the adopted view.
static char adoptedKey, ownKey;

// The dealloc of a class that the adoption made: the object takes back the class it had before the adoption, the parent of the made
// class, and deallocates as that class. -[NSWindow dealloc] removes the observers that AppKit registered on the window under the
// class it had then (the forwarded observer of _windowLayerContext), and that removal raises NSRangeException under another class,
// which aborts the GPUI window, whose dealloc is extern "C" (F2182). The release can come while the view is adopted, or after a
// removal that kept the class because key-value observing subclassed the made class meanwhile (restoreClass); a window of the
// layer that ends first leaves its view no window of the layer to restore.
static void madeDealloc(id self, SEL selector) {
    NSView *adopted = objc_getAssociatedObject(self, &adoptedKey);
    if (adopted && objc_getAssociatedObject(adopted, &ownKey) == self) {
        objc_setAssociatedObject(adopted, &ownKey, nil, OBJC_ASSOCIATION_ASSIGN);
    }
    struct objc_super parent = superOf(self, selector, (IMP)madeDealloc);
    object_setClass(self, parent.super_class);
    ((void (*)(id, SEL))objc_msgSend)(self, selector);
}

// The adopted view of own, the window of the layer, while the view lies in another window, else nil.
static NSView *adoptedOf(NSWindow *own) {
    NSView *view = objc_getAssociatedObject(own, &adoptedKey);
    return view.window && view.window != own ? view : nil;
}

// The window of the layer states the adopted view as its content view, and the occlusion, the screen, the scale and the pointer of
// the window that holds the view: GPUI draws the view only while the window of its state is visible and measures it there
// (gpui-pre-macos 0.3.15 window.rs, start_display_link, content_size, get_scale_factor, mouse_position), and that window is never
// shown.
static NSView *ownContentView(NSWindow *self, SEL selector) {
    NSView *view = adoptedOf(self);
    if (view) return view;
    struct objc_super parent = superOf(self, selector, (IMP)ownContentView);
    return ((NSView *(*)(struct objc_super *, SEL))objc_msgSendSuper)(&parent, selector);
}

static NSWindowOcclusionState ownOcclusionState(NSWindow *self, SEL selector) {
    NSView *view = adoptedOf(self);
    if (view) return view.window.occlusionState;
    struct objc_super parent = superOf(self, selector, (IMP)ownOcclusionState);
    return ((NSWindowOcclusionState(*)(struct objc_super *, SEL))objc_msgSendSuper)(&parent, selector);
}

static NSScreen *ownScreen(NSWindow *self, SEL selector) {
    NSView *view = adoptedOf(self);
    if (view) return view.window.screen;
    struct objc_super parent = superOf(self, selector, (IMP)ownScreen);
    return ((NSScreen *(*)(struct objc_super *, SEL))objc_msgSendSuper)(&parent, selector);
}

static CGFloat ownBackingScaleFactor(NSWindow *self, SEL selector) {
    NSView *view = adoptedOf(self);
    if (view) return view.window.backingScaleFactor;
    struct objc_super parent = superOf(self, selector, (IMP)ownBackingScaleFactor);
    return ((CGFloat(*)(struct objc_super *, SEL))objc_msgSendSuper)(&parent, selector);
}

static NSPoint ownMouseLocation(NSWindow *self, SEL selector) {
    NSView *view = adoptedOf(self);
    if (view) return view.window.mouseLocationOutsideOfEventStream;
    struct objc_super parent = superOf(self, selector, (IMP)ownMouseLocation);
    return ((NSPoint(*)(struct objc_super *, SEL))objc_msgSendSuper)(&parent, selector);
}

// The class of own, the window of the layer, that states the window of its adopted view (overridingClassOf).
static Class ownClassOf(NSWindow *own, BOOL *fresh) {
    const Override overrides[] = {
        { @selector(occlusionState), (IMP)ownOcclusionState },
        { @selector(contentView), (IMP)ownContentView },
        { @selector(screen), (IMP)ownScreen },
        { @selector(backingScaleFactor), (IMP)ownBackingScaleFactor },
        { @selector(mouseLocationOutsideOfEventStream), (IMP)ownMouseLocation },
    };
    return overridingClassOf(own, "SPTopWindow", overrides, sizeof overrides / sizeof overrides[0], fresh);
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
    BOOL fresh = NO, ownFresh = NO;
    Class made = topClassOf(top, &fresh);
    if (!made) return refused(error, "the view of the top layer takes no hit test of its items");
    NSWindow *own = top.window;
    Class ownMade = Nil;
    if (own && own != object) {
        ownMade = ownClassOf(own, &ownFresh);
        if (!ownMade) return refused(error, "the window of the top layer states no window of its view");
    }
    takeClass(top, made, fresh);
    objc_setAssociatedObject(top, &layerKey, @YES, OBJC_ASSOCIATION_RETAIN);
    if (!objc_getAssociatedObject(top, &itemsKey)) objc_setAssociatedObject(top, &itemsKey, [NSData data], OBJC_ASSOCIATION_RETAIN);
    if (top.superview != content || content.subviews.lastObject != top) {
        [top retain];
        [top removeFromSuperview];
        [content addSubview:top positioned:NSWindowAbove relativeTo:nil];
        [top release];
    }
    if (ownMade) {
        takeClass(own, ownMade, ownFresh);
        objc_setAssociatedObject(own, &adoptedKey, top, OBJC_ASSOCIATION_RETAIN);
        objc_setAssociatedObject(top, &ownKey, own, OBJC_ASSOCIATION_ASSIGN);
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
        BOOL fresh = NO;
        Class made = topClassOf((NSView *)view, &fresh);
        if (!made) return 0;
        takeClass((id)view, made, fresh);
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
    if (own) {
        objc_setAssociatedObject(own, &adoptedKey, nil, OBJC_ASSOCIATION_RETAIN);
        objc_setAssociatedObject(top, &ownKey, nil, OBJC_ASSOCIATION_ASSIGN);
        restoreClass(own);
    }
    [top removeFromSuperview];
    objc_setAssociatedObject(top, &layerKey, nil, OBJC_ASSOCIATION_RETAIN);
    restoreClass(top);
}
