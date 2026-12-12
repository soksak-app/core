#import <Cocoa/Cocoa.h>
#import <QuartzCore/QuartzCore.h>
#import <CoreImage/CoreImage.h>
#import <objc/runtime.h>
#import "private/appkit.h"
#import "input_inject.h"
#import "input_virtual.h"
#import "application_log.h"
#import "json_write.h"
#import "event_ring.h"
#import "input_press_context.h"
#import "observe_objc.h"
#import "webview_geometry.h"
#import "surface_layout.h"
#import "window_objects_objc.h"
#import "window_facts.h"
#import "private/webkit.h"


@interface SPSurfaceCoordinates : NSView
@property CGFloat scale;
@end

static void normalizeCoordinateBounds(SPSurfaceCoordinates *coordinates) {
    NSSize size = coordinates.frame.size;
    NSRect expected = NSMakeRect(0, 0, size.width, size.height);
    if (!NSEqualRects(coordinates.bounds, expected)) coordinates.bounds = expected;
}

// The DOM hit of a web view for a point of the view `from`. The web view takes the point in its superview coordinates. A hidden web view has no DOM hit.
static NSView *domHit(WKWebView *web, NSView *from, NSPoint point) {
    if (!web || web.hidden) return nil;
    return [web hitTest:[web.superview convertPoint:point fromView:from]];
}

// When the view layout of a window changes, AppKit asks the view under the pointer with cursorUpdate: to set the
// cursor for the current position. WKWebView does not handle this message, so the default behavior of the window sets the
// arrow and overwrites the cursor that the page set (the resize cursor of a divider, the hand of an icon). WebKit
// receives the pointer position as mouseMoved: of the tracking area owner and computes the page cursor, and after layout
// it recomputes with a move at the same position by itself. Therefore the real pointer position is passed to that entry
// of the document under the pointer in root. It is not passed while a button is pressed, because that is a drag.
static void sendPointerMove(NSView *root) {
    NSWindow *window = root.window;
    if (!window || sp_input_person_buttons() != 0) return;
    // A page of a virtual key window hears only injected positions, so without one nothing is sent.
    NSPoint location = window.mouseLocationOutsideOfEventStream;
    if (sp_input_virtual_is((__bridge void *)window)) {
        double x = 0, y = 0;
        if (!sp_input_virtual_point((__bridge void *)window, &x, &y)) return;
        location = NSMakePoint(x, y);
    }
    NSView *hit = [root hitTest:[root.superview convertPoint:location fromView:nil]];
    while (hit && ![hit isKindOfClass:WKWebView.class]) hit = hit.superview;
    if (!hit) return;
    NSEvent *moved = [NSEvent mouseEventWithType:NSEventTypeMouseMoved location:location
        modifierFlags:NSEvent.modifierFlags timestamp:NSProcessInfo.processInfo.systemUptime
        windowNumber:window.windowNumber context:nil eventNumber:0 clickCount:0 pressure:0];
    for (NSTrackingArea *area in hit.trackingAreas) {
        // The tracking area of WebKit is the whole visible rect (NSTrackingInVisibleRect), so the rect is not compared. The view was already chosen
        // by the hit test at the pointer position.
        if ((area.options & NSTrackingMouseMoved) && [area.owner respondsToSelector:@selector(mouseMoved:)]) {
            [area.owner mouseMoved:moved];
            return;
        }
    }
}

// Native-owned boundary, one per surface. Only this view has the outer surface frame, and it clips and moves
// all native regions and DOM web views together.
@interface SPSurfaceNativePlane : NSView
@end

@implementation SPSurfaceNativePlane
- (BOOL)isFlipped { return YES; }
- (NSView *)hitTest:(NSPoint)point {
    NSView *hit = [super hitTest:point];
    return hit == self ? nil : hit;
}
@end

// A person types about 10 keys in a second, so this is about 25 seconds of keys before a region shows.
static const NSUInteger kKeptKeysLimit = 256;

static void recordKeys(const char *name, uint8_t level, NSUInteger count, const char *reason) {
    NSString *fields = reason ? [NSString stringWithFormat:@"{\"count\":%lu,\"reason\":\"%s\"}", (unsigned long)count, reason]
        : [NSString stringWithFormat:@"{\"count\":%lu}", (unsigned long)count];
    // events: native.surface.key_kept, native.surface.keys_delivered, native.surface.keys_dropped
    sp_event(SP_CLASS_INPUT, level, name, fields.UTF8String);
}

@interface SPSurfaceHost : NSView {
    id _keyboardOwner;
}
@property(nonatomic, assign) WKWebView *webview;
@property(retain) SPSurfaceNativePlane *nativePlane;
@property(nonatomic, copy) NSArray<NSValue *> *domOverlays;
// The view of the surface that last held the first responder of the window. A closed region leaves it empty.
@property(nonatomic, assign) NSView *keyboardOwner;
// The surface landed on its web view and gives the keyboard to the first image region that shows.
@property(nonatomic) BOOL keyboardWanted;
// The surface declared an image region that has not shown: the surface itself takes the keyboard instead of its page and keeps
// the keys for the region.
@property(nonatomic) BOOL awaitsRegion;
// The keys that wait for the region, oldest first. A surface holds at most kKeptKeysLimit of them.
@property(nonatomic, retain) NSMutableArray<NSEvent *> *keptKeys;
// The keys over the limit since the last delivery.
@property(nonatomic) NSUInteger droppedKeys;
// The layer of the seat of the surface, 10, 20 or 30, and 0 before the host gives one (sp_surface_set_layer). The layer 30 is the
// layer of a dialog.
@property(nonatomic) int seatLayer;
// The number of the turn in which the host took its layer or was raised: of two hosts of one layer, the later one stands above.
@property(nonatomic) unsigned long long layerTurn;
// The shadow host of a host of layer 20, which stands directly below it in the container, or nil.
@property(nonatomic, assign) NSView *shadowHost;
- (void)placeShadow;
@end

// The shadow host of a host of layer 20: a view of the container directly below its host that draws the shadow of the frame of a layer of
// canvas 9 of Main.dc.html, 0 14px 40px rgba(20, 24, 40, 0.28), around the rounded rectangle of the host, and takes no pointer
// (docs/spec/native-surfaces.md#surface-host-container).
@interface SPSurfaceShadow : NSView
@property(nonatomic, assign) SPSurfaceHost *host;
@end

// The reach of the shadow around its host in points: the blur of 40 points moved down by the offset of 14.
static const CGFloat kShadowSide = 40, kShadowTop = 26, kShadowBottom = 54;
// The radius of the corners of the host of a layer in points.
static const CGFloat kLayerCorner = 10;
// The layer of a layer seat, whose host draws the frame of a layer.
static const int kLayerSeat = 20;

// A surface places native regions below its view WebView. CSS transparency does not turn off the native opaque
// backing of WebKit, so every WebView above the native plane must use the same transparent backing rule.
static void configureWebViewTransparency(WKWebView *view) {
    view.underPageBackgroundColor = NSColor.clearColor;
    [view setValue:@NO forKey:@"drawsBackground"];
    view.wantsLayer = YES;
    view.layer.opaque = NO;
    view.layer.backgroundColor = NSColor.clearColor.CGColor;
}

// The only native drag target of a window. It receives files dragged from another application and reports them to the host
// with the drop point, and the host sends them to the page. The native view is placed above the DOM, so the page decides how to handle a
// dropped file from the DOM element at that point. It accepts only file URLs and returns no view in the hit test, so pointers and other drags go to the view below.
@interface SPFileDropView : NSView
@property(nonatomic, assign) sp_file_drop_event event;
@property(nonatomic, assign) sp_file_drop_release releaseContext;
@property(nonatomic, assign) void *context;
- (void)receive:(sp_file_drop_event)event release:(sp_file_drop_release)release context:(void *)context;
@end

@implementation SPFileDropView
- (BOOL)isFlipped { return YES; }
// The receiver of the host must stay alive while this view uses it, and the host must release it afterwards. release
// returns the replaced receiver and the receiver that ends together with the view.
- (void)receive:(sp_file_drop_event)event release:(sp_file_drop_release)release context:(void *)context {
    sp_file_drop_release previous = self.releaseContext;
    void *previousContext = self.context;
    self.event = event;
    self.releaseContext = release;
    self.context = context;
    if (previous) previous(previousContext);
}
- (void)dealloc {
    if (_releaseContext) _releaseContext(_context);
    [super dealloc];
}
- (NSView *)hitTest:(NSPoint)point { return nil; }
- (NSArray<NSURL *> *)fileURLs:(id<NSDraggingInfo>)sender {
    return [sender.draggingPasteboard readObjectsForClasses:@[NSURL.class]
        options:@{NSPasteboardURLReadingFileURLsOnlyKey: @YES}] ?: @[];
}
- (NSDragOperation)draggingEntered:(id<NSDraggingInfo>)sender {
    return self.event && [self fileURLs:sender].count > 0 ? NSDragOperationCopy : NSDragOperationNone;
}
- (NSDragOperation)draggingUpdated:(id<NSDraggingInfo>)sender {
    return [self draggingEntered:sender];
}
- (BOOL)performDragOperation:(id<NSDraggingInfo>)sender {
    NSArray<NSURL *> *urls = [self fileURLs:sender];
    if (!self.event || urls.count == 0) {
        sp_log_error("file drop", "the drop was refused: the view has no receiver or the pasteboard holds no file URL");
        return NO;
    }
    NSPoint point = [self convertPoint:sender.draggingLocation fromView:nil];
    NSMutableArray<NSString *> *strings = [NSMutableArray arrayWithCapacity:urls.count];
    // The file manager provides a file reference URL (file:///.file/id=...). The page and the surface use paths, so it is converted to a path URL.
    for (NSURL *url in urls) {
        NSURL *path = url.filePathURL;
        if (!path) {
            sp_log_error("file drop", [NSString stringWithFormat:@"the drop was refused: %@ is not a file path URL", url.absoluteString].UTF8String);
            return NO;
        }
        [strings addObject:path.absoluteString];
    }
    NSString *reason = nil;
    NSData *json = sp_json_data(@{@"urls": strings, @"x": @(point.x), @"y": @(point.y)}, 0, &reason);
    if (!json) {
        sp_log_error("file drop", [@"the drop was refused: the drop could not be serialized: " stringByAppendingString:reason].UTF8String);
        return NO;
    }
    NSString *text = [[[NSString alloc] initWithData:json encoding:NSUTF8StringEncoding] autorelease];
    self.event(self.context, text.UTF8String);
    return YES;
}
@end

// The drag destination at the top of a composition that lies above the view of the framework (sp_window_native_view_forward_drops).
// It registers the dragged types of the drag destination of the framework, its view or its window, and passes each dragging message
// with its information to it, so the framework takes every drag over the window as if the composition were absent. It returns no
// view from hit testing. It does not retain the destination, whose window holds the composition.
@interface SPDropForwardView : NSView
@property(nonatomic, assign) id target;
@end

@implementation SPDropForwardView
- (NSView *)hitTest:(NSPoint)point { return nil; }
- (NSDragOperation)draggingEntered:(id<NSDraggingInfo>)sender {
    id target = self.target;
    return [target respondsToSelector:@selector(draggingEntered:)] ? [target draggingEntered:sender] : NSDragOperationNone;
}
- (NSDragOperation)draggingUpdated:(id<NSDraggingInfo>)sender {
    id target = self.target;
    return [target respondsToSelector:@selector(draggingUpdated:)] ? [target draggingUpdated:sender] : NSDragOperationNone;
}
- (void)draggingExited:(id<NSDraggingInfo>)sender {
    id target = self.target;
    if ([target respondsToSelector:@selector(draggingExited:)]) [target draggingExited:sender];
}
- (BOOL)prepareForDragOperation:(id<NSDraggingInfo>)sender {
    id target = self.target;
    // AppKit takes YES from a destination that does not implement the preparation.
    return [target respondsToSelector:@selector(prepareForDragOperation:)] ? [target prepareForDragOperation:sender] : YES;
}
- (BOOL)performDragOperation:(id<NSDraggingInfo>)sender {
    id target = self.target;
    return [target respondsToSelector:@selector(performDragOperation:)] ? [target performDragOperation:sender] : NO;
}
- (void)concludeDragOperation:(id<NSDraggingInfo>)sender {
    id target = self.target;
    if ([target respondsToSelector:@selector(concludeDragOperation:)]) [target concludeDragOperation:sender];
}
- (void)draggingEnded:(id<NSDraggingInfo>)sender {
    id target = self.target;
    if ([target respondsToSelector:@selector(draggingEnded:)]) [target draggingEnded:sender];
}
@end

// The view at the bottom of a composition above the view of the framework that blurs the drawing of the framework behind it while a
// dialog is open (sp_window_dialog_background). It takes no pointer.
@interface SPBackdropBlurView : NSView
@end

@implementation SPBackdropBlurView
- (NSView *)hitTest:(NSPoint)point { return nil; }
@end

// Selects the input ownership of one app DOM and the native plane below it. The native view of a window without a main web view
// (sp_window_native_view) is a composition without a main web view: its overlays and cuts are in the coordinates of its container of
// the surface hosts, which are the page coordinates of the window.
@interface SPWindowComposition : NSView
@property(nonatomic, retain) WKWebView *mainWebview;
// The composition lies above the view of the framework that draws the workbench (composition_view.h), so a point that no shown
// surface host takes passes to that view.
@property(nonatomic, assign) BOOL aboveFramework;
@property(nonatomic, assign) SPSurfaceCoordinates *coordinates;
@property(nonatomic, retain) NSArray<NSValue *> *overlays;
// The overlays that the container of the surface hosts leaves out, so the main web view below shows through them: the error
// toasts of the page, which are the topmost layer of the window (docs/spec/native-modals.md#toast-overlay).
@property(nonatomic, retain) NSArray<NSValue *> *cuts;
@property(nonatomic, assign) SPFileDropView *fileDrop;
@property(nonatomic, assign) SPDropForwardView *dropForward;
// The blur view at the bottom of a composition above the view of the framework while the dialog state of the window is open
// (sp_window_dialog_background).
@property(nonatomic, assign) NSView *dialogBlur;
- (void)applyCuts;
@end

@implementation SPWindowComposition
- (id)initWithFrame:(NSRect)frame {
    if (!(self = [super initWithFrame:frame])) return nil;
    sp_window_object_change(SP_WINDOW_OBJECT_COMPOSITION, 1);
    self.wantsLayer = YES;
    self.layer.opaque = NO;
    self.layer.backgroundColor = NSColor.clearColor.CGColor;
    return self;
}
- (void)dealloc {
    sp_window_object_change(SP_WINDOW_OBJECT_COMPOSITION, -1);
    [_mainWebview release];
    [_overlays release];
    [_cuts release];
    [super dealloc];
}
// Masks the container of the surface hosts with its bounds minus each cut, in the coordinates of the main web view, which are
// the coordinates of the container. No cut removes the mask.
- (void)applyCuts {
    NSView *container = self.coordinates;
    if (!container.layer) return;
    if (self.cuts.count == 0) {
        container.layer.mask = nil;
        return;
    }
    CAShapeLayer *mask = [CAShapeLayer layer];
    mask.frame = container.layer.bounds;
    mask.fillRule = kCAFillRuleEvenOdd;
    CGMutablePathRef path = CGPathCreateMutable();
    CGPathAddRect(path, NULL, container.layer.bounds);
    for (NSValue *value in self.cuts) {
        // A composition without a main web view takes its cuts in the coordinates of its container.
        NSRect inContainer = self.mainWebview ? [container convertRect:value.rectValue fromView:self.mainWebview] : value.rectValue;
        CGPathAddRect(path, NULL, [container convertRectToLayer:inContainer]);
    }
    mask.path = path;
    CGPathRelease(path);
    container.layer.mask = mask;
}
// The file drop view is placed at the top of the composite view. The page receives a dropped file even when a view was added later.
// The drop forward view of a composition above the view of the framework stays at the top in the same way.
- (void)didAddSubview:(NSView *)subview {
    [super didAddSubview:subview];
    NSView *top = self.fileDrop ?: self.dropForward;
    if (top && subview != top && self.subviews.lastObject != top) {
        [top retain];
        [top removeFromSuperview];
        [super addSubview:top positioned:NSWindowAbove relativeTo:nil];
        [top release];
    }
}
- (void)cursorUpdate:(NSEvent *)event { sendPointerMove(self); }
- (NSView *)hitTest:(NSPoint)point {
    if (self.hidden || self.alphaValue <= 0) return nil;
    NSPoint local = [self convertPoint:point fromView:self.superview];
    if (!NSPointInRect(local, self.bounds)) return nil;
    // The overlays are in the coordinates of the main web view, or of the container of a composition without one.
    NSPoint domPoint = self.mainWebview ? [self.mainWebview convertPoint:local fromView:self]
        : [self.coordinates convertPoint:local fromView:self];
    for (NSValue *overlay in self.overlays) {
        if (!NSPointInRect(domPoint, overlay.rectValue)) continue;
        // Without a main web view the view below the composition draws the workbench there and takes the point.
        return self.mainWebview ? domHit(self.mainWebview, self, local) : nil;
    }
    NSView *native = [self.coordinates hitTest:local];
    if (native) return native;
    NSView *hit = [super hitTest:point];
    // Above the view of the framework a point outside every shown surface host passes to that view.
    return (hit == self && self.aboveFramework) ? nil : hit;
}
@end

typedef struct {
    double left, top, right, bottom;
    BOOL visible;
} SPDOMOverlay;

static void notifyScale(NSView *view) {
    if ([view respondsToSelector:@selector(surfaceScaleChanged)]) [view performSelector:@selector(surfaceScaleChanged)];
    for (NSView *child in view.subviews) notifyScale(child);
}

@implementation SPSurfaceShadow
- (id)initWithFrame:(NSRect)frame {
    if (!(self = [super initWithFrame:frame])) return nil;
    self.wantsLayer = YES;
    self.layer.backgroundColor = NSColor.clearColor.CGColor;
    CGColorRef color = CGColorCreateSRGB(20 / 255.0, 24 / 255.0, 40 / 255.0, 1);
    self.layer.shadowColor = color;
    CGColorRelease(color);
    self.layer.shadowOpacity = 0.28f;
    // CSS draws a blur of 40 pixels as a Gaussian of half that deviation, which is the shadow radius of Core Animation.
    self.layer.shadowRadius = 20;
    // The layer of this view is not flipped, so a shadow that falls down has a negative offset.
    self.layer.shadowOffset = CGSizeMake(0, -14);
    return self;
}
- (NSView *)hitTest:(NSPoint)point {
    (void)point;
    return nil;
}
// Shapes the shadow as the rounded rectangle of the host, which lies inside this view at the reach of the shadow.
- (void)shapeShadow {
    NSRect inside = NSMakeRect(kShadowSide, kShadowBottom, MAX(NSWidth(self.bounds) - 2 * kShadowSide, 0),
        MAX(NSHeight(self.bounds) - kShadowTop - kShadowBottom, 0));
    CGPathRef path = CGPathCreateWithRoundedRect(inside, kLayerCorner, kLayerCorner, NULL);
    self.layer.shadowPath = path;
    CGPathRelease(path);
}
@end

@implementation SPSurfaceHost
- (id)initWithFrame:(NSRect)frame {
    if (!(self = [super initWithFrame:frame])) return nil;
    sp_window_object_change(SP_WINDOW_OBJECT_SURFACE_HOST, 1);
    self.wantsLayer = YES;
    self.layer.masksToBounds = YES;
    self.nativePlane = [[[SPSurfaceNativePlane alloc] initWithFrame:self.bounds] autorelease];
    self.domOverlays = @[];
    self.nativePlane.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    [self addSubview:self.nativePlane];
    return self;
}
- (void)dealloc {
    sp_window_object_change(SP_WINDOW_OBJECT_SURFACE_HOST, -1);
    objc_storeWeak(&_keyboardOwner, nil);
    [_keptKeys release];
    [_nativePlane release];
    [_domOverlays release];
    [super dealloc];
}
- (NSView *)keyboardOwner { return objc_loadWeak(&_keyboardOwner); }
- (void)setKeyboardOwner:(NSView *)owner { objc_storeWeak(&_keyboardOwner, owner); }
- (BOOL)acceptsFirstResponder { return self.awaitsRegion; }
- (void)keyDown:(NSEvent *)event {
    // Only the keys that come to the surface while it holds the keyboard for its region wait for that region. A key that a shown
    // region or a page did not handle reaches the surface through the responder chain: it was delivered to its responder, waits
    // for no region, and ends here, as it ended before it was kept.
    if (!self.awaitsRegion || self.window.firstResponder != self) return;
    if (!self.keptKeys) self.keptKeys = [NSMutableArray array];
    if (self.keptKeys.count >= kKeptKeysLimit) {
        self.droppedKeys++;
        if (self.droppedKeys == 1) recordKeys("native.surface.keys_dropped", SP_EVENT_WARN, 1, "full");
        return;
    }
    [self.keptKeys addObject:event];
    recordKeys("native.surface.key_kept", SP_EVENT_DEBUG, self.keptKeys.count, NULL);
}
// The release of a kept key belongs to no view: the region reads presses only.
- (void)keyUp:(NSEvent *)event { (void)event; }
- (BOOL)isFlipped { return YES; }
// The shadow host follows the frame, the visibility and the opacity of its host.
- (void)placeShadow {
    SPSurfaceShadow *shadow = (SPSurfaceShadow *)self.shadowHost;
    if (!shadow) return;
    NSRect frame = self.frame;
    // The container is flipped, so the top of the frame is its smallest y.
    shadow.frame = NSMakeRect(NSMinX(frame) - kShadowSide, NSMinY(frame) - kShadowTop, NSWidth(frame) + 2 * kShadowSide,
        NSHeight(frame) + kShadowTop + kShadowBottom);
    [shadow shapeShadow];
    shadow.hidden = self.hidden;
    shadow.alphaValue = self.alphaValue;
    // AppKit clears a layer-backed view's shadow when a surface is shown. Reapply it after each visibility update so the layer host
    // keeps its shadow while visible.
    shadow.layer.shadowOpacity = 0.28f;
}
- (void)setFrame:(NSRect)frame {
    [super setFrame:frame];
    [self placeShadow];
}
- (void)setFrameOrigin:(NSPoint)origin {
    [super setFrameOrigin:origin];
    [self placeShadow];
}
- (void)setHidden:(BOOL)hidden {
    [super setHidden:hidden];
    [self placeShadow];
}
- (void)setAlphaValue:(CGFloat)alpha {
    [super setAlphaValue:alpha];
    [self placeShadow];
}
// Rectangles of the visible declared overlays (host coordinates). The hit test and the native mask use the same
// rectangles. Surface DOM coordinates are CSS/AppKit points. A document region can use a different pageZoom, but it is
// a subview of the native plane in the same point space, so the overlay rectangle must not be scaled.
- (NSArray<NSValue *> *)visibleOverlayRects {
    CGFloat zoom = self.webview.pageZoom > 0 ? self.webview.pageZoom : 1;
    NSMutableArray<NSValue *> *rects = [NSMutableArray array];
    for (NSValue *value in self.domOverlays) {
        SPDOMOverlay overlay;
        [value getValue:&overlay size:sizeof(overlay)];
        if (!overlay.visible) continue;
        NSRect rect = NSMakeRect(overlay.left * zoom, overlay.top * zoom,
            MAX(NSWidth(self.bounds) - (overlay.left + overlay.right) * zoom, 0),
            MAX(NSHeight(self.bounds) - (overlay.top + overlay.bottom) * zoom, 0));
        [rects addObject:[NSValue valueWithRect:rect]];
    }
    return rects;
}
// The native plane is composited above the DOM backing, so the native pixels below a visible overlay must be cut out for
// the DOM of the logically upper overlay to show (docs/spec/surface-composition.md). The plane is clipped to the shape of the whole plane minus the overlay rectangles.
- (void)applyOverlayMask {
    NSView *plane = self.nativePlane;
    if (!plane.layer) return;
    NSArray<NSValue *> *rects = [self visibleOverlayRects];
    if (rects.count == 0) {
        plane.layer.mask = nil;
        return;
    }
    CAShapeLayer *mask = [CAShapeLayer layer];
    mask.frame = plane.layer.bounds;
    mask.fillRule = kCAFillRuleEvenOdd;
    CGMutablePathRef path = CGPathCreateMutable();
    CGPathAddRect(path, NULL, plane.layer.bounds);
    for (NSValue *value in rects) {
        NSRect inPlane = [plane convertRect:value.rectValue fromView:self];
        CGPathAddRect(path, NULL, [plane convertRectToLayer:inPlane]);
    }
    mask.path = path;
    CGPathRelease(path);
    plane.layer.mask = mask;
}
- (void)setDomOverlays:(NSArray<NSValue *> *)overlays {
    if (_domOverlays == overlays) return;
    [_domOverlays release];
    _domOverlays = [overlays copy];
    [self applyOverlayMask];
}
- (void)setBounds:(NSRect)bounds {
    NSSize frameSize = self.frame.size;
    if (frameSize.width > 0 && frameSize.height > 0) {
        bounds.size = frameSize;
    }
    [super setBounds:bounds];
    self.nativePlane.frame = self.bounds;
    if (self.webview && self.webview.superview == self) self.webview.frame = self.bounds;
    [self applyOverlayMask];
}
- (NSView *)hitTest:(NSPoint)superviewPoint {
    // AppKit passes the point in the superview coordinates, and the overlay rectangles are in the local coordinates of the surface.
    NSPoint point = [self convertPoint:superviewPoint fromView:self.superview];
    if (self.hidden || self.alphaValue <= 0 || !NSPointInRect(point, self.bounds)) return nil;
    if (surfaceLayoutIsPreparing(self.window)) return nil;
    for (NSValue *rectValue in [[self visibleOverlayRects] reverseObjectEnumerator]) {
        NSRect rect = rectValue.rectValue;
        if (!NSPointInRect(point, rect)) continue;
        // A point inside a visible overlay never reaches the native plane. The DOM of a view draws its own overlays, so the
        // input under them goes to the view web view. A surface without a view web view passes the input on.
        return domHit(self.webview, self, point);
    }
    NSPoint nativePoint = [self.nativePlane convertPoint:point fromView:self];
    NSView *native = [self.nativePlane hitTest:nativePoint];
    if (native) return native;
    return domHit(self.webview, self, point);
}
- (void)setFrameSize:(NSSize)size {
    surfaceTransactionBegin();
    [CATransaction setDisableActions:YES];
    [super setFrameSize:size];
    self.nativePlane.frame = self.bounds;
    if (self.webview && self.webview.superview == self) self.webview.frame = self.bounds;
    notifyScale(self.nativePlane);
    [self applyOverlayMask];
    [self placeShadow];
    surfaceTransactionCommit();
}
@end

@implementation SPSurfaceCoordinates
- (id)initWithFrame:(NSRect)frame {
    if (!(self = [super initWithFrame:frame])) return nil;
    self.wantsLayer = YES;
    self.layer.opaque = NO;
    self.layer.backgroundColor = NSColor.clearColor.CGColor;
    return self;
}
- (BOOL)isFlipped { return YES; }
- (void)setBounds:(NSRect)bounds {
    // When a hidden surface returns, AppKit can change the size of the flipped container to backing-pixel coordinates.
    // The frame and bounds of the container are both AppKit points, and if they differ, every subview layout is scaled.
    NSSize frameSize = self.frame.size;
    if (frameSize.width > 0 && frameSize.height > 0) {
        bounds.size = frameSize;
    }
    [super setBounds:bounds];
}
- (NSView *)hitTest:(NSPoint)point {
    if (self.hidden || self.alphaValue <= 0 || NSWidth(self.frame) <= 0 || NSHeight(self.frame) <= 0) return nil;
    // AppKit passes the point in the coordinates of the parent to the hitTest: of a child. This container has a different axis
    // direction from its parent and its bounds are larger by the device scale, so the two are converted explicitly from the
    // offset of the point from the frame origin, which the container does not have at the origin of its parent.
    CGFloat x = NSMinX(self.bounds) + (point.x - NSMinX(self.frame)) * NSWidth(self.bounds) / NSWidth(self.frame);
    CGFloat yFraction = (point.y - NSMinY(self.frame)) / NSHeight(self.frame);
    if (self.isFlipped != self.superview.isFlipped) yFraction = 1 - yFraction;
    NSPoint local = NSMakePoint(x, NSMinY(self.bounds) + yFraction * NSHeight(self.bounds));
    if (!NSPointInRect(local, self.bounds)) return nil;
    // Asks the topmost host first, and a gap between hosts passes through to the main web view below.
    // The children are placed in the local coordinates of this view, which is the superview coordinate system of each child.
    for (NSView *child in [self.subviews reverseObjectEnumerator]) {
        NSView *hit = [child hitTest:local];
        if (hit) return hit;
    }
    return nil;
}
- (void)setFrameSize:(NSSize)size {
    surfaceTransactionBegin();
    [CATransaction setDisableActions:YES];
    [super setFrameSize:size];
    // NSView geometry is expressed in AppKit points. The backing scale belongs to the raster size and not to frame or bounds coordinates.
    self.bounds = NSMakeRect(0, 0, size.width, size.height);
    // The mask of the cuts covers the bounds of this container, so it follows the new size.
    if ([self.superview isKindOfClass:SPWindowComposition.class]) [(SPWindowComposition *)self.superview applyCuts];
    surfaceTransactionCommit();
}
// A web view of a surface host passes cursorUpdate: up its superviews to this container, and the view that holds the
// container decides by its hit test which view the pointer is over.
- (void)cursorUpdate:(NSEvent *)event { sendPointerMove(self.superview); }
- (void)updateScale {
    if (!self.window) return;
    CGFloat scale = self.window.backingScaleFactor;
    // A bounds change raises the backing property notification again, so the same scale is not updated.
    if (scale == self.scale) return;
    self.scale = scale;
    self.bounds = NSMakeRect(0, 0, self.frame.size.width, self.frame.size.height);
    for (SPSurfaceHost *host in self.subviews) {
        if (![host isKindOfClass:SPSurfaceHost.class]) continue;
        // The AppKit frame and the CSS size are both points. The backing scale changes only the raster density. Zooming the
        // document would halve the CSS viewport on a 2x display.
        host.webview.pageZoom = 1;
        [host.webview _setOverrideDeviceScaleFactor:scale];
        notifyScale(host.nativePlane);
    }
}
- (void)viewDidMoveToWindow { [super viewDidMoveToWindow]; [self updateScale]; }
- (void)viewDidChangeBackingProperties { [super viewDidChangeBackingProperties]; [self updateScale]; }
@end

static SPSurfaceHost *surfaceHost(NSView *view) {
    if ([view isKindOfClass:SPSurfaceHost.class]) return (SPSurfaceHost *)view;
    for (NSView *parent = view.superview; parent; parent = parent.superview) {
        if ([parent isKindOfClass:SPSurfaceHost.class]) return (SPSurfaceHost *)parent;
    }
    return nil;
}

// The container of the surface hosts in view. Created above the other subviews when view holds none.
static SPSurfaceCoordinates *surfaceContainer(NSView *view) {
    for (NSView *child in view.subviews) {
        if ([child isKindOfClass:SPSurfaceCoordinates.class]) return (SPSurfaceCoordinates *)child;
    }
    SPSurfaceCoordinates *coordinates = [[[SPSurfaceCoordinates alloc] initWithFrame:view.bounds] autorelease];
    coordinates.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    coordinates.autoresizesSubviews = NO;
    [view addSubview:coordinates positioned:NSWindowAbove relativeTo:nil];
    return coordinates;
}

void *sp_webview_window_composition(void *mainHandle) {
    NSCAssert(NSThread.isMainThread, @"window composition requires the UI thread");
    WKWebView *main = (WKWebView *)mainHandle;
    if (![main isKindOfClass:WKWebView.class] || !main.window || !main.superview) return NULL;
    if ([main.superview isKindOfClass:SPWindowComposition.class]) return main.superview;
    if (main == main.window.contentView) {
        sp_log_error("surface", "the main web view is the content view of its window, so no composition can wrap it");
        return NULL;
    }
    configureWebViewTransparency(main);
    NSView *parent = main.superview;
    // The platform host can resize the app WebView directly without depending on AppKit autoresizing. The compositor wraps
    // that WebView and must still fill its parent so that native hit testing covers the whole window content area. It takes the
    // bounds of the parent and not the frame of the web view: a host may register a web view that it has not sized yet, such
    // as a child web view of wry at its default frame of 200 by 200 points, and AppKit hit-tests a press only within the frame
    // of each ancestor, so a smaller composition would hand every press outside it to the view behind it (F1798-457).
    SPWindowComposition *composition = [[[SPWindowComposition alloc] initWithFrame:parent.bounds] autorelease];
    composition.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    composition.mainWebview = main;
    [main retain];
    [parent replaceSubview:main with:composition];
    main.frame = composition.bounds;
    main.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    [composition addSubview:main];
    [main release];
    composition.coordinates = surfaceContainer(composition);
    // The window cursor is set by WebKit, which draws the page, through its tracking areas. When the window content view has cursor rects
    // (tao of Tauri places an arrow rect on the whole content), AppKit overwrites the cursor that the page set with the arrow each time it reapplies the rects
    // (docs/features.md F95). This window does not use cursor rects, so that management is turned off.
    [main.window disableCursorRects];
    // The window moves only through its declared drag regions, which start the move with performWindowDragWithEvent:, and never
    // by its background. In a window that moves by its background, each frame size change of a view that does not move the
    // window, such as a web view, makes AppKit send the drag shape of the window to the window server at the next commit, which
    // ties each layout commit to a window-server transaction whose fence the commit waits for
    // (docs/spec/native-surfaces.md#layout-transaction).
    main.window.movableByWindowBackground = NO;
    return composition;
}

static const char nativeViewKey;

void *sp_window_composition(void *window) {
    NSCAssert(NSThread.isMainThread, @"window composition requires the UI thread");
    NSView *parent = ((WKWebView *)sp_window_main_webview(window)).superview;
    if ([parent isKindOfClass:SPWindowComposition.class]) return parent;
    NSView *native = objc_getAssociatedObject((NSWindow *)window, &nativeViewKey);
    return native.window ? native : NULL;
}

void *sp_window_native_view(void *window) {
    NSCAssert(NSThread.isMainThread, @"native view requires the UI thread");
    NSView *native = objc_getAssociatedObject((NSWindow *)window, &nativeViewKey);
    if (!native) {
        // A composition without a main web view, which holds the window overlays of the window and their cuts.
        SPWindowComposition *composition = [[[SPWindowComposition alloc] initWithFrame:NSZeroRect] autorelease];
        composition.coordinates = surfaceContainer(composition);
        native = composition;
        objc_setAssociatedObject((NSWindow *)window, &nativeViewKey, native, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
    }
    return native;
}

bool sp_window_native_view_lies_above(void *view) {
    NSCAssert(NSThread.isMainThread, @"native view requires the UI thread");
    SPWindowComposition *composition = (SPWindowComposition *)view;
    if (![composition isKindOfClass:SPWindowComposition.class] || composition.mainWebview) return false;
    composition.aboveFramework = YES;
    return true;
}

bool sp_window_native_view_forward_drops(void *view, void *target) {
    NSCAssert(NSThread.isMainThread, @"native view requires the UI thread");
    SPWindowComposition *composition = (SPWindowComposition *)view;
    id framework = (id)target;
    if (![composition isKindOfClass:SPWindowComposition.class] || !composition.aboveFramework || composition.mainWebview
        || !([framework isKindOfClass:NSView.class] || [framework isKindOfClass:NSWindow.class])) {
        return false;
    }
    SPDropForwardView *forward = composition.dropForward;
    if (!forward) {
        forward = [[[SPDropForwardView alloc] initWithFrame:composition.bounds] autorelease];
        forward.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
        composition.dropForward = forward;
        [composition addSubview:forward positioned:NSWindowAbove relativeTo:nil];
    }
    forward.target = framework;
    [forward unregisterDraggedTypes];
    // NSWindow declares no public reader of its dragged types (private/appkit.h).
    NSArray<NSPasteboardType> *types = [framework registeredDraggedTypes];
    if (types.count > 0) [forward registerForDraggedTypes:types];
    return true;
}

bool sp_window_dialog_background(void *window, bool enabled, double radius) {
    NSCAssert(NSThread.isMainThread, @"native view requires the UI thread");
    SPWindowComposition *composition = window ? objc_getAssociatedObject((NSWindow *)window, &nativeViewKey) : nil;
    if (![composition isKindOfClass:SPWindowComposition.class] || !composition.aboveFramework || composition.mainWebview) return false;
    if (!enabled) {
        [composition.dialogBlur removeFromSuperview];
        composition.dialogBlur = nil;
        return true;
    }
    // The radius in points that the host gives, scrim-blur of the design that the workbench reported (setDialogBackground).
    CIFilter *filter = [CIFilter filterWithName:@"CIGaussianBlur"];
    [filter setValue:@(radius) forKey:kCIInputRadiusKey];
    if (composition.dialogBlur) {
        composition.dialogBlur.layer.backgroundFilters = @[ filter ];
        return true;
    }
    SPBackdropBlurView *blur = [[[SPBackdropBlurView alloc] initWithFrame:composition.bounds] autorelease];
    blur.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    blur.wantsLayer = YES;
    blur.layerUsesCoreImageFilters = YES;
    blur.layer.backgroundFilters = @[ filter ];
    // Below the container of the surface hosts, so only the drawing of the framework behind the composition is blurred.
    [composition addSubview:blur positioned:NSWindowBelow relativeTo:nil];
    composition.dialogBlur = blur;
    return true;
}

bool sp_window_file_drop(void *mainHandle, sp_file_drop_event event, sp_file_drop_release release, void *context) {
    NSCAssert(NSThread.isMainThread, @"file drop requires the UI thread");
    NSView *parent = ((WKWebView *)mainHandle).superview;
    if (![parent isKindOfClass:SPWindowComposition.class] || !event) {
        sp_log_error("file drop", "the window has no composition or the receiver is missing");
        return false;
    }
    SPWindowComposition *composition = (SPWindowComposition *)parent;
    SPFileDropView *view = composition.fileDrop;
    if (!view) {
        view = [[[SPFileDropView alloc] initWithFrame:composition.bounds] autorelease];
        view.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
        [view registerForDraggedTypes:@[NSPasteboardTypeFileURL]];
        [composition addSubview:view positioned:NSWindowAbove relativeTo:nil];
        composition.fileDrop = view;
    }
    [view receive:event release:release context:context];
    return true;
}

static void observeKeyboardWindowClose(void);
static SPSurfaceHost *surfaceHost(NSView *view);

// SPKeyboardMove is the last move of the keyboard of a window that a host asked for: a surface, or the workbench for nil. The
// close of a modal returns the keyboard to it (docs/spec/exposure.md#the-keyboard-follows-the-focus-ring).
@interface SPKeyboardMove : NSObject
@property(nonatomic, retain) NSView *surface;
@property(nonatomic, assign) BOOL awaitsRegion;
@end
@implementation SPKeyboardMove
- (void)dealloc { [_surface release]; [super dealloc]; }
@end

static char keyboardMoveKey;

// Whether view holds the view of a surface, outside the web views, whose documents hold no surface.
static BOOL holdsSurface(NSView *view) {
    for (NSView *child in view.subviews) {
        if ([child isKindOfClass:SPSurfaceHost.class]) return YES;
        if (![child isKindOfClass:WKWebView.class] && holdsSurface(child)) return YES;
    }
    // silent: a view without a surface is the answer of this question, not a failure.
    return NO;
}

// A press on the workbench: a press in the content view of a window that holds a surface, outside the views of its surfaces and
// outside its modal web views (docs/spec/native-surfaces.md#keyboard-of-a-surface). A modal web view is a web view of the content
// view other than the main web view; it takes the keyboard itself, and its document owes no decision of the workbench
// (docs/spec/native-modals.md#keyboard). The press belongs to the view that AppKit gives it, which -[NSWindow sendEvent:] hits from
// the frame view of the window: a press on the title bar belongs to the title bar, also where the content runs under it, and the title
// bar tracks it, moves or zooms the window and asks the workbench no decision.
static bool pressOnWorkbench(void *owner, double x, double y) {
    NSView *content = ((NSWindow *)owner).contentView;
    NSView *frame = content.superview;
    if (!content || !frame || !holdsSurface(content)) return false;
    // The frame view has no superview, so the point in the window is the point of its hit test.
    NSView *hit = [frame hitTest:NSMakePoint(x, y)];
    if (!hit || ![hit isDescendantOf:content] || surfaceHost(hit)) return false;
    NSView *page = hit;
    while (page && ![page isKindOfClass:WKWebView.class]) page = page.superview;
    return !page || page == (NSView *)sp_window_main_webview(owner);
}

bool sp_surface_is_host(void *view) {
    NSCAssert(NSThread.isMainThread, @"surface hosts belong to the main thread");
    return [(id)view isKindOfClass:SPSurfaceHost.class];
}

void *sp_surface_create(void *handle) {
    NSCAssert(NSThread.isMainThread, @"surface creation requires the UI thread");
    NSView *view = (NSView *)handle;
    if (![view isKindOfClass:NSView.class] || !view.window) {
        sp_log_error("surface", "the view that holds the surface container is missing or is not in a window");
        return NULL;
    }
    observeKeyboardWindowClose();
    surfaceLayoutObserveWorkbench(^bool(void *window, double x, double y) { return pressOnWorkbench(window, x, y); });
    SPSurfaceHost *surface = [[SPSurfaceHost alloc] initWithFrame:NSZeroRect];
    surface.hidden = YES;
    // A new host stands on top, hidden, until the host gives it its layer with sp_surface_set_layer right after the creation
    // (docs/spec/native-surfaces.md#surface-host-container).
    [surfaceContainer(view) addSubview:surface];
    return surface;
}

// The last turn that a host took with its layer or a raise; each takes the next one.
static unsigned long long layerTurns;

// The host that orders view in the container: the host itself, or the host of a shadow host.
static SPSurfaceHost *orderingHost(NSView *view) {
    if ([view isKindOfClass:SPSurfaceShadow.class]) return ((SPSurfaceShadow *)view).host;
    return (SPSurfaceHost *)view;
}

// The order of two views of the container of the surface hosts, the lower first: by layer, in one layer by the turn in which the host
// took it or was raised, and a shadow host directly below its host. The container holds only surface hosts and their shadow hosts.
static NSComparisonResult compareLayers(__kindof NSView *first, __kindof NSView *second, void *context) {
    (void)context;
    SPSurfaceHost *a = orderingHost(first), *b = orderingHost(second);
    if (a.seatLayer != b.seatLayer) return a.seatLayer < b.seatLayer ? NSOrderedAscending : NSOrderedDescending;
    if (a.layerTurn != b.layerTurn) return a.layerTurn < b.layerTurn ? NSOrderedAscending : NSOrderedDescending;
    BOOL firstShadow = first != a, secondShadow = second != b;
    if (firstShadow != secondShadow) return firstShadow ? NSOrderedAscending : NSOrderedDescending;
    return NSOrderedSame;
}

// Gives a host of layer 20 its corners and its shadow host, and takes both from a host of another layer.
static void frameLayerHost(SPSurfaceHost *host) {
    BOOL framed = host.seatLayer == kLayerSeat;
    host.layer.cornerRadius = framed ? kLayerCorner : 0;
    if (framed && !host.shadowHost && host.superview) {
        SPSurfaceShadow *shadow = [[[SPSurfaceShadow alloc] initWithFrame:NSZeroRect] autorelease];
        shadow.host = host;
        [host.superview addSubview:shadow positioned:NSWindowBelow relativeTo:host];
        host.shadowHost = shadow;
        [host placeShadow];
    } else if (!framed && host.shadowHost) {
        [host.shadowHost removeFromSuperview];
        host.shadowHost = nil;
    }
}

void sp_surface_set_layer(void *handle, int layer) {
    NSCAssert(NSThread.isMainThread, @"surface hosts belong to the main thread");
    SPSurfaceHost *host = (SPSurfaceHost *)handle;
    if (![host isKindOfClass:SPSurfaceHost.class]) {
        sp_log_error("surface", "the layer names no surface host");
        return;
    }
    if (host.seatLayer == layer) return;
    host.seatLayer = layer;
    host.layerTurn = ++layerTurns;
    frameLayerHost(host);
    // The sort reorders the subviews in place and removes none, so no web view of a host loses the keyboard.
    [host.superview sortSubviewsUsingFunction:compareLayers context:NULL];
}

void sp_surface_raise(void *handle) {
    NSCAssert(NSThread.isMainThread, @"surface hosts belong to the main thread");
    SPSurfaceHost *host = (SPSurfaceHost *)handle;
    if (![host isKindOfClass:SPSurfaceHost.class]) {
        sp_log_error("surface", "the raise names no surface host");
        return;
    }
    host.layerTurn = ++layerTurns;
    [host.superview sortSubviewsUsingFunction:compareLayers context:NULL];
}

static NSView *frameworkKeyView(NSView *view);

// The view that draws the content behind a surface host: the main web view of the window or the view that draws its workbench.
static NSView *behindSurface(SPSurfaceHost *host) {
    NSWindow *window = host.window;
    return (NSView *)sp_window_main_webview(window) ?: frameworkKeyView(window.contentView);
}

bool sp_surface_pass_unused_wheel(void *webviewHandle, void *eventHandle) {
    NSCAssert(NSThread.isMainThread, @"surface hosts belong to the main thread");
    NSView *source = (NSView *)webviewHandle;
    NSEvent *event = (NSEvent *)eventHandle;
    SPSurfaceHost *host = surfaceHost(source);
    if (!host || host.seatLayer == 30) return false;
    NSView *target = source != host.webview && host.webview ? host.webview : behindSurface(host);
    if (!target) {
        sp_log_error("surface wheel", "the surface host has no view behind it that takes an unused wheel");
        return false;
    }
    [target scrollWheel:event];
    return true;
}

void sp_surface_set_clip(void *handle, bool clipped, double x, double y, double width, double height) {
    NSCAssert(NSThread.isMainThread, @"surface hosts belong to the main thread");
    SPSurfaceHost *host = (SPSurfaceHost *)handle;
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    if (!clipped) {
        host.layer.mask = nil;
    } else {
        CALayer *mask = host.layer.mask;
        if (!mask) {
            mask = [CALayer layer];
            mask.backgroundColor = NSColor.blackColor.CGColor;
            host.layer.mask = mask;
        }
        // The rectangle has its origin at the top left of the host, and the layer of the host follows the view geometry.
        NSRect rect = NSMakeRect(x, host.isFlipped ? y : NSHeight(host.bounds) - y - height, width, height);
        mask.frame = [host convertRectToLayer:rect];
    }
    [CATransaction commit];
}

void sp_view_give_up_keyboard(void *handle) {
    NSCAssert(NSThread.isMainThread, @"the keyboard belongs to the main thread");
    NSView *view = (NSView *)handle;
    NSWindow *window = view.window;
    NSResponder *first = window.firstResponder;
    if ([first isKindOfClass:NSView.class] && [(NSView *)first isDescendantOf:view]) [window makeFirstResponder:window.contentView];
}

static void giveUpHiddenKeyboard(NSView *surface, NSWindow *window);

void sp_surface_close(void *handle) {
    NSCAssert(NSThread.isMainThread, @"surface closure requires the UI thread");
    SPSurfaceHost *surface = (SPSurfaceHost *)handle;
    // The first key over the limit recorded itself, so the counts of these events add up to the keys dropped.
    NSUInteger dropped = surface.keptKeys.count + (surface.droppedKeys ? surface.droppedKeys - 1 : 0);
    if (dropped) recordKeys("native.surface.keys_dropped", SP_EVENT_WARN, dropped, "closed");
    NSWindow *window = surface.window;
    SPKeyboardMove *move = window ? objc_getAssociatedObject(window, &keyboardMoveKey) : nil;
    if (move.surface == surface) move.surface = nil;
    sp_view_give_up_keyboard(surface);
    if (window) giveUpHiddenKeyboard(surface, window);
    [surface.shadowHost removeFromSuperview];
    surface.shadowHost = nil;
    [surface removeFromSuperview];
    [surface release];
}

void *sp_surface_native_plane(void *handle) {
    return surfaceHost((NSView *)handle).nativePlane;
}

// The left press of the window that is open: a physical press that AppKit reports, or a diagnostic press of sp_input_pointer.
static BOOL leftPressOpen(NSWindow *window) {
    return (sp_input_person_buttons() & 1) != 0 || sp_input_press_open(window, 0);
}

static char keyboardPendingKey, keyboardMonitorKey, keyboardElsewhereKey, keyboardTrackingKey, keyboardTrackingArmedKey,
    keyboardClosedKey;

// Ends the wait for the release of the press of window and returns the keyboard move that waited.
static void (^takeKeyboardWait(NSWindow *window))(void) {
    const void *monitors[] = {&keyboardMonitorKey, &keyboardElsewhereKey};
    for (size_t i = 0; i < sizeof monitors / sizeof monitors[0]; i++) {
        id monitor = objc_getAssociatedObject(window, monitors[i]);
        if (!monitor) continue;
        [NSEvent removeMonitor:monitor];
        objc_setAssociatedObject(window, monitors[i], nil, OBJC_ASSOCIATION_RETAIN);
    }
    id tracking = objc_getAssociatedObject(window, &keyboardTrackingKey);
    if (tracking) {
        CFRunLoopObserverInvalidate((CFRunLoopObserverRef)tracking);
        objc_setAssociatedObject(window, &keyboardTrackingKey, nil, OBJC_ASSOCIATION_RETAIN);
    }
    objc_setAssociatedObject(window, &keyboardTrackingArmedKey, nil, OBJC_ASSOCIATION_RETAIN);
    void (^give)(void) = [[objc_getAssociatedObject(window, &keyboardPendingKey) retain] autorelease];
    objc_setAssociatedObject(window, &keyboardPendingKey, nil, OBJC_ASSOCIATION_COPY);
    return give;
}

// Runs the keyboard move that waits for the release of the press of window.
void sp_surface_press_released(void *handle) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a window belongs to the UI thread");
    void (^give)(void) = takeKeyboardWait((NSWindow *)handle);
    if (give) give();
}

// A window that closes gets no key, and the release of its press may never come. The views of its surfaces outlive the close
// until the host closes them, so a call could still follow the owner of a surface into the window. It drops what waits, which
// also holds the window.
static void observeKeyboardWindowClose(void) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        sp_observe_notification("webview_geometry.window_close", SP_OBSERVE_RECORD, NSWindowWillCloseNotification, nil, nil,
            ^(NSNotification *note) {
                objc_setAssociatedObject(note.object, &keyboardClosedKey, @YES, OBJC_ASSOCIATION_RETAIN);
                takeKeyboardWait(note.object);
            });
    });
}

// A first responder that moves during a press ends the press in the view that holds it (a framework that draws the workbench
// ends a pressed control when its view resigns), so the move waits for the release. The last move that waits replaces an earlier one.
static void giveKeyboardAfterPress(NSWindow *window, void (^give)(void)) {
    if (objc_getAssociatedObject(window, &keyboardClosedKey) && !window.isVisible) return;
    if (!leftPressOpen(window)) {
        objc_setAssociatedObject(window, &keyboardPendingKey, nil, OBJC_ASSOCIATION_COPY);
        give();
        return;
    }
    // The moves that wait run at the release in the order they came: the last one decides where the keyboard stays, and an earlier one
    // still runs, because a later call for a surface leaves the keyboard where it is inside that surface, such as the region that
    // the press on the page of the surface asked for (docs/spec/native-surfaces.md#keyboard-of-a-surface).
    void (^earlier)(void) = objc_getAssociatedObject(window, &keyboardPendingKey);
    void (^ordered)(void) = earlier ? ^{
        earlier();
        give();
    } : give;
    objc_setAssociatedObject(window, &keyboardPendingKey, ordered, OBJC_ASSOCIATION_COPY);
    if ((sp_input_person_buttons() & 1) == 0 || objc_getAssociatedObject(window, &keyboardMonitorKey)) return;
    // The wait of a person's press ends with the first of three events, each of which AppKit gives once for the release
    // (docs/spec/native-surfaces.md#keyboard-of-a-surface). The first is the release that the application dispatches.
    id monitor = sp_observe_local_monitor("webview_geometry.press_release", SP_OBSERVE_RECORD, NSEventMaskLeftMouseUp, ^NSEvent *(NSEvent *event) {
        // It runs after AppKit delivered this release to the view.
        dispatch_async(dispatch_get_main_queue(), ^{ sp_surface_press_released(window); });
        return event;
    });
    objc_setAssociatedObject(window, &keyboardMonitorKey, monitor, OBJC_ASSOCIATION_RETAIN);
    // The second is the release that another application receives after the application lost the press to it.
    id elsewhere = sp_observe_global_monitor("webview_geometry.press_release_elsewhere", SP_OBSERVE_RECORD, NSEventMaskLeftMouseUp,
        ^(NSEvent *event) {
            (void)event;
            dispatch_async(dispatch_get_main_queue(), ^{ sp_surface_press_released(window); });
        });
    objc_setAssociatedObject(window, &keyboardElsewhereKey, elsewhere, OBJC_ASSOCIATION_RETAIN);
    // The third is the end of an event tracking loop that took the release out of the queue without dispatching it, as the buttons
    // of the title bar, a control and a text view do while they track their press: no monitor sees that release. A tracking loop
    // runs the main run loop in the event tracking mode, so its entry in that mode arms one block of the default mode, which runs at
    // the first turn of the default mode after the loop ended. That turn is the end of the tracking loop, an event that comes once
    // for each loop; the block reads the button there and ends the wait when the button is up. A press whose button is still down
    // then waits on for its release, and a later tracking loop arms the block again. Nothing runs while the loop tracks, and no
    // turn is polled.
    CFRunLoopObserverRef tracking = sp_observe_run_loop("webview_geometry.press_tracking", SP_OBSERVE_COUNT, CFRunLoopGetMain(),
        kCFRunLoopEntry, true, 0, ^{
            CFStringRef mode = CFRunLoopCopyCurrentMode(CFRunLoopGetMain());
            BOOL tracks = mode && CFEqual(mode, (CFStringRef)NSEventTrackingRunLoopMode);
            if (mode) CFRelease(mode);
            if (!tracks || objc_getAssociatedObject(window, &keyboardTrackingArmedKey)) return;
            objc_setAssociatedObject(window, &keyboardTrackingArmedKey, @YES, OBJC_ASSOCIATION_RETAIN);
            CFRunLoopPerformBlock(CFRunLoopGetMain(), kCFRunLoopDefaultMode, ^{
                if (!objc_getAssociatedObject(window, &keyboardTrackingArmedKey)) return;
                objc_setAssociatedObject(window, &keyboardTrackingArmedKey, nil, OBJC_ASSOCIATION_RETAIN);
                if (!leftPressOpen(window)) sp_surface_press_released(window);
            });
        });
    if (tracking) {
        objc_setAssociatedObject(window, &keyboardTrackingKey, (id)tracking, OBJC_ASSOCIATION_RETAIN);
        CFRelease(tracking);
    }
}

// The first image region in view that shows: a view that takes the first responder and is no web view, whose document holds
// its own keyboard.
static NSView *shownInputRegion(NSView *view) {
    for (NSView *child in view.subviews) {
        if ([child isKindOfClass:WKWebView.class] || child.isHiddenOrHasHiddenAncestor) continue;
        if (child.acceptsFirstResponder) return child;
        NSView *inside = shownInputRegion(child);
        if (inside) return inside;
    }
    return nil;
}

// Gives the keys that the surface kept to its region, in the order they came.
static void deliverKeptKeys(SPSurfaceHost *host, NSView *region) {
    // The first key over the limit recorded itself, so the counts of these events add up to the keys dropped.
    if (host.droppedKeys > 1) recordKeys("native.surface.keys_dropped", SP_EVENT_WARN, host.droppedKeys - 1, "full");
    host.droppedKeys = 0;
    NSArray<NSEvent *> *keys = [[host.keptKeys copy] autorelease];
    if (keys.count == 0) return;
    [host.keptKeys removeAllObjects];
    for (NSEvent *key in keys) [region keyDown:key];
    recordKeys("native.surface.keys_delivered", SP_EVENT_INFO, keys.count, NULL);
}

static void giveKeyboardToSurface(NSView *view) {
    SPSurfaceHost *host = surfaceHost(view);
    NSView *surface = host ?: view;
    NSWindow *window = surface.window;
    if (!window) {
        sp_log_error("surface keyboard", "the surface that takes the keyboard is not in a window");
        return;
    }
    NSResponder *first = window.firstResponder;
    // A page that holds the keyboard for want of a region holds it only until a region shows.
    if (!host.keyboardWanted && [first isKindOfClass:NSView.class] && [(NSView *)first isDescendantOf:surface]) return;
    NSView *owner = host.keyboardOwner;
    // The surface holds the keyboard only for want of a region, so it is not a view that kept the keyboard.
    NSView *target = owner && owner != host && [owner isDescendantOf:surface] && !owner.isHiddenOrHasHiddenAncestor ? owner : nil;
    if (!target && host) target = shownInputRegion(host.nativePlane);
    BOOL landed = !target;
    if (!target && host.awaitsRegion) target = host;
    // A surface without a web view of its own is a surface module of the main web view.
    if (!target) target = host.webview ?: sp_window_main_webview(window);
    if (!target) {
        sp_log_error("surface keyboard", "the surface has no view that takes the keyboard");
        return;
    }
    if (![window makeFirstResponder:target]) {
        sp_log_error("surface keyboard", [NSString stringWithFormat:@"%@ refused the keyboard", NSStringFromClass(target.class)].UTF8String);
        return;
    }
    host.keyboardWanted = landed;
    // The page took the keyboard for want of a region: nothing chose it, so it does not keep the keyboard from a region later.
    if (landed) host.keyboardOwner = nil;
    else if (target != host.webview) deliverKeptKeys(host, target);
}

static void focusWorkbenchNow(NSWindow *window);

// Whether a modal web view holds the keyboard of window or the keys wait for one to take it. A modal web view is a web view of the
// window outside its surfaces other than the main web view; closing is a modal that closes and keeps the keyboard no longer.
static BOOL modalKeepsKeyboard(NSWindow *window, NSView *closing) {
    if (surfaceLayoutKeysModalWaits(window)) return YES;
    NSResponder *first = window.firstResponder;
    // silent: a first responder that is no view of the window is in no modal, which is the answer and not a failure.
    if (![first isKindOfClass:NSView.class] || ((NSView *)first).window != window) return NO;
    NSView *page = (NSView *)first;
    while (page && ![page isKindOfClass:WKWebView.class]) page = page.superview;
    // silent: a first responder outside a web view, in the main web view or in a surface is in no modal, which is the answer.
    if (!page || page == (NSView *)sp_window_main_webview(window) || surfaceHost(page)) return NO;
    return !(closing && [page isDescendantOf:closing]);
}

// Runs the move of the keyboard of window that move names, after the release of an open press.
static void runKeyboardMove(NSWindow *window, SPKeyboardMove *move) {
    NSView *surface = [[move.surface retain] autorelease];
    BOOL awaitsRegion = move.awaitsRegion;
    if (surface && surface.window == window) {
        giveKeyboardAfterPress(window, ^{
            // The surface can close while the move waits for the release; the keyboard then stays with the workbench, as for a
            // surface that left the window before the move.
            if (surface.window != window) {
                focusWorkbenchNow(window);
                return;
            }
            surfaceHost(surface).awaitsRegion = awaitsRegion;
            giveKeyboardToSurface(surface);
        });
    } else {
        // A surface that left the window since the move leaves the keyboard with the workbench.
        giveKeyboardAfterPress(window, ^{ focusWorkbenchNow(window); });
    }
}

// Records the move of the keyboard of window and runs it, unless a modal keeps the keyboard: then the close of the modal runs it.
static void moveKeyboard(NSWindow *window, NSView *surface, BOOL awaitsRegion) {
    SPKeyboardMove *move = [[[SPKeyboardMove alloc] init] autorelease];
    move.surface = surface;
    move.awaitsRegion = awaitsRegion;
    objc_setAssociatedObject(window, &keyboardMoveKey, move, OBJC_ASSOCIATION_RETAIN);
    if (modalKeepsKeyboard(window, nil)) return;
    runKeyboardMove(window, move);
}

static void focusSurface(NSView *view, BOOL awaitsRegion) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a surface belongs to the UI thread");
    NSWindow *window = view.window;
    if (!window) {
        sp_log_error("surface keyboard", "the surface that the host focuses is not in a window");
        return;
    }
    moveKeyboard(window, view, awaitsRegion);
}

void sp_surface_focus(void *handle) {
    focusSurface((NSView *)handle, NO);
}

void sp_surface_focus_for_region(void *handle) {
    focusSurface((NSView *)handle, YES);
}

void sp_surface_region_shown(void *handle) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a surface belongs to the UI thread");
    NSView *region = (NSView *)handle;
    SPSurfaceHost *host = surfaceHost(region);
    NSWindow *window = region.window;
    if (!window || region.isHiddenOrHasHiddenAncestor) return;
    NSResponder *holder = window.firstResponder;
    // The page or the surface holds the keyboard for want of a region, or AppKit gave it to the window when this region hid.
    if (!(host.keyboardWanted && (holder == host.webview || holder == host)) && !(host.keyboardOwner == region && holder == window)) {
        // The keyboard went elsewhere. The keys were typed into this surface, so its region still reads them.
        deliverKeptKeys(host, region);
        return;
    }
    // A geometry change shows a region again and again, and it does not replace a call that waits for the release.
    if (leftPressOpen(window) && objc_getAssociatedObject(window, &keyboardPendingKey)) return;
    // A press can give the region the keyboard before its release, and the region reads the kept keys all the same.
    giveKeyboardAfterPress(window, ^{
        if (window.firstResponder == holder) [window makeFirstResponder:region];
        deliverKeptKeys(host, region);
    });
}

void sp_surface_region_focus(void *handle) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a surface belongs to the UI thread");
    NSView *region = (NSView *)handle;
    NSWindow *window = region.window;
    if (!window) return;
    giveKeyboardAfterPress(window, ^{
        if (region.window == window && [window makeFirstResponder:region]) deliverKeptKeys(surfaceHost(region), region);
    });
}

void sp_surface_responder_moved(void *from, void *to) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a surface belongs to the UI thread");
    id entered = (id)to, left = (id)from;
    SPSurfaceHost *into = [entered isKindOfClass:NSView.class] ? surfaceHost(entered) : nil;
    if (into) {
        into.keyboardOwner = entered;
        if (entered != into.webview && entered != into) into.keyboardWanted = NO;
    }
    SPSurfaceHost *outOf = [left isKindOfClass:NSView.class] ? surfaceHost(left) : nil;
    if (outOf && outOf != into) outOf.keyboardWanted = NO;
}

// The view that draws the workbench of a window without a main web view: the first view in view that takes the first responder,
// outside the container of the surface hosts.
static NSView *frameworkKeyView(NSView *view) {
    if (view.acceptsFirstResponder) return view;
    for (NSView *child in view.subviews) {
        if ([child isKindOfClass:SPSurfaceCoordinates.class]) continue;
        NSView *inside = frameworkKeyView(child);
        if (inside) return inside;
    }
    return nil;
}

void *sp_window_framework_key_view(void *window) {
    NSCAssert(NSThread.isMainThread, @"native view requires the UI thread");
    NSWindow *object = (NSWindow *)window;
    return [object isKindOfClass:NSWindow.class] ? frameworkKeyView(object.contentView) : NULL;
}

static void focusWorkbenchNow(NSWindow *window) {
    NSView *target = (NSView *)sp_window_main_webview(window) ?: frameworkKeyView(window.contentView);
    // A framework that draws the workbench may remove its view when the window closes, while the window still shows; the
    // workbench of a closing window takes no keyboard, and that is no error.
    if (!target && objc_getAssociatedObject(window, &keyboardClosedKey)) return;
    if (!target) {
        sp_log_error("surface keyboard", "the window has no view of the workbench that takes the keyboard");
        return;
    }
    if (![window makeFirstResponder:target]) {
        sp_log_error("surface keyboard", [NSString stringWithFormat:@"%@ refused the keyboard", NSStringFromClass(target.class)].UTF8String);
    }
}

void sp_window_focus_workbench(void *handle) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a window belongs to the UI thread");
    moveKeyboard((NSWindow *)handle, nil, NO);
}

void sp_window_keys_decided(void *handle) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a window belongs to the UI thread");
    surfaceLayoutKeysDecided(handle);
}

void sp_window_keys_page_ended(void *handle) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a window belongs to the UI thread");
    surfaceLayoutKeysDecided(handle);
}

void sp_window_modal_hold(void *handle) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a window belongs to the UI thread");
    surfaceLayoutKeysWaitForModal(handle);
}

void sp_window_modal_hold_end(void *handle) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a window belongs to the UI thread");
    NSWindow *window = (NSWindow *)handle;
    BOOL waited = surfaceLayoutKeysModalWaits(window);
    surfaceLayoutKeysModalEnded(window);
    // A modal that closed or failed before it took the keyboard leaves it to the last move that came while the modal waited.
    SPKeyboardMove *move = objc_getAssociatedObject(window, &keyboardMoveKey);
    if (waited && move && !modalKeepsKeyboard(window, nil)) runKeyboardMove(window, move);
}

bool sp_window_keyboard_after_modal(void *handle, void *closing) {
    NSCAssert(NSThread.isMainThread, @"the keyboard of a window belongs to the UI thread");
    NSWindow *window = (NSWindow *)handle;
    if (!window || modalKeepsKeyboard(window, (NSView *)closing)) return false;
    SPKeyboardMove *move = objc_getAssociatedObject(window, &keyboardMoveKey);
    if (move) runKeyboardMove(window, move);
    else giveKeyboardAfterPress(window, ^{ focusWorkbenchNow(window); });
    return true;
}

void *sp_surface_main_webview(void *handle) {
    SPSurfaceHost *host = surfaceHost((NSView *)handle);
    return host.webview;
}

double sp_surface_scale(void *handle) {
    for (NSView *view = (NSView *)handle; view; view = view.superview) {
        if ([view isKindOfClass:SPSurfaceCoordinates.class]) {
            // The window is the reference. A hidden surface receives no view backing notification and can move between backing-scale
            // contexts. Using the cached coordinate scale then multiplies every native region by the scale of the earlier display when it is restored.
            NSWindow *window = view.window;
            CGFloat current = window ? window.backingScaleFactor : 0;
            if (current > 0) return current;
            return ((SPSurfaceCoordinates *)view).scale > 0
                ? ((SPSurfaceCoordinates *)view).scale : 1;
        }
    }
    return 1;
}

void sp_surface_set_window_overlays(void *window, const double *rects, size_t count) {
    NSCAssert(NSThread.isMainThread, @"surface input belongs to the UI thread");
    NSView *view = [(id)window isKindOfClass:NSWindow.class] ? sp_window_composition(window) : nil;
    if (![view isKindOfClass:SPWindowComposition.class]) {
        sp_log_error("surface", "the window overlays name a window without a window composition");
        return;
    }
    SPWindowComposition *composition = (SPWindowComposition *)view;
    NSMutableArray<NSValue *> *overlays = [NSMutableArray arrayWithCapacity:count];
    NSMutableArray<NSValue *> *cuts = [NSMutableArray array];
    for (size_t index = 0; index < count; index++) {
        // Each overlay is x, y, width, height and cut, which is 1 for an overlay that the container of the surface hosts leaves out.
        const double *rect = rects + index * 5;
        NSValue *value = [NSValue valueWithRect:NSMakeRect(rect[0], rect[1], rect[2], rect[3])];
        [overlays addObject:value];
        if (rect[4] != 0) [cuts addObject:value];
    }
    composition.overlays = overlays;
    if (![composition.cuts isEqualToArray:cuts]) {
        composition.cuts = cuts;
        [CATransaction begin];
        [CATransaction setDisableActions:YES];
        [composition applyCuts];
        [CATransaction commit];
    }
}

void *webviewSurfaceNativePlane(void *handle) {
    NSCAssert(NSThread.isMainThread, @"webview geometry requires the UI thread");
    return surfaceHost((NSView *)handle).nativePlane;
}

void webviewSetFrame(void *handle, double x, double y, double width, double height) {
    NSView *view = (NSView *)handle;
    NSWindow *window = view.window;
    if (!window) return;
    NSRect frame = NSMakeRect(x, window.contentView.bounds.size.height - y - height, width, height);
    // The surface frame is a logical AppKit point. Aligning every edge inward to backing pixels would shrink the surface by
    // one device pixel at a divider at a fractional position, and a stale DOM edge would show next to a native region. The native plane
    // clips the region, so preserving the declared logical frame is the safe boundary. The image layer performs the raster conversion at that frame.
    SPSurfaceHost *host = surfaceHost(view);
    NSView *placedView = host ?: view;
    if ([placedView.superview isKindOfClass:SPSurfaceCoordinates.class]) {
        normalizeCoordinateBounds((SPSurfaceCoordinates *)placedView.superview);
    }
    NSRect placed = [placedView.superview convertRect:frame fromView:window.contentView];
    BOOL moved = !NSEqualRects(placedView.frame, placed);
    surfaceTransactionBegin();
    [CATransaction setDisableActions:YES];
    placedView.frame = placed;
    // Setting the host frame directly does not guarantee that setFrameSize: is called. The native plane and the surface web view are placed
    // in the same coordinate space before the subordinate image region measures the raster.
    if (host) {
        host.bounds = NSMakeRect(0, 0, placed.size.width, placed.size.height);
        host.nativePlane.frame = host.bounds;
        if (view != host) view.frame = host.bounds;
        // The composition layout may have run before the host received the restored logical frame. The native regions are applied
        // again after the host and the plane are settled. Otherwise the image region keeps the earlier scale and size until the next resize.
        notifyScale(host.nativePlane);
    }
    surfaceTransactionCommit();
    // A join of the view in the open layout transaction ends with the first presentation of this frame.
    WKWebView *drawn = host ? host.webview : ([view isKindOfClass:WKWebView.class] ? (WKWebView *)view : nil);
    if (moved && drawn) surfaceLayoutViewFrameChanged(window, drawn);
}

void webviewGetFrame(void *handle, double *out) {
    NSView *view = (NSView *)handle;
    SPSurfaceHost *host = surfaceHost(view);
    if (host) view = host;
    NSView *content = view.window.contentView;
    if (!content) return;
    NSRect frame = [view convertRect:view.bounds toView:content];
    out[0] = frame.origin.x;
    out[1] = content.bounds.size.height - NSMaxY(frame);
    out[2] = frame.size.width;
    out[3] = frame.size.height;
}

// When a view that holds the first responder is hidden, AppKit moves the first responder to another view or window. The layout hides the surface only until the DOM
// is drawn, so a hidden surface records the keyboard owner and the responder that AppKit chose instead. The record does not keep the
// owner: a document that closes while its surface is hidden is released with its web content process, and the surface gives nothing back.
@interface SPHiddenResponder : NSObject {
    id _owner;
}
@property(nonatomic, assign) NSView *owner;
@property(nonatomic, assign) NSResponder *replacement;
@property(nonatomic, assign) BOOL landed;
@end
@implementation SPHiddenResponder
- (NSView *)owner { return objc_loadWeak(&_owner); }
- (void)setOwner:(NSView *)owner { objc_storeWeak(&_owner, owner); }
- (void)dealloc {
    objc_storeWeak(&_owner, nil);
    [super dealloc];
}
@end

static const char hiddenResponderKey;

// A hide that left the first responder of a surface in a hidden view leaves the keyboard with the window, where a key is delivered to
// no view, and the surface takes it back when it shows. A close ends that surface, so the workbench takes the keyboard in that turn,
// unless a move waits for the release of a press, which decides where the keyboard goes.
static void giveUpHiddenKeyboard(NSView *surface, NSWindow *window) {
    SPHiddenResponder *held = objc_getAssociatedObject(surface, &hiddenResponderKey);
    if (!held || window.firstResponder != window) return;
    objc_setAssociatedObject(surface, &hiddenResponderKey, nil, OBJC_ASSOCIATION_RETAIN);
    if (objc_getAssociatedObject(window, &keyboardPendingKey)) return;
    giveKeyboardAfterPress(window, ^{ focusWorkbenchNow(window); });
}

// Records a visibility change of a surface that held the keyboard or that moved the keyboard as native.surface.hidden: whether the
// surface was hidden before, the classes of the first responder before and after the change, of the view of the handle and of the
// surface, whether the first responder was inside the surface, whether the host waited for a region and whether the host took the
// keyboard back, so a key that reaches no view after a hide is located from the record.
static void recordHiddenKeyboard(bool hidden, BOOL was, NSResponder *before, NSResponder *after, NSView *view, NSView *surface,
    SPSurfaceHost *host, BOOL inside, BOOL restored) {
    if (!sp_event_gate(SP_CLASS_INPUT, SP_EVENT_DEBUG)) return;
    NSString *fields = [NSString stringWithFormat:
        @"{\"hidden\":%s,\"was\":%s,\"before\":\"%@\",\"after\":\"%@\",\"view\":\"%@\",\"surface\":\"%@\",\"inside\":%s,"
        "\"host\":%s,\"awaitsRegion\":%s,\"wanted\":%s,\"restored\":%s}",
        hidden ? "true" : "false", was ? "true" : "false", before ? NSStringFromClass(before.class) : @"",
        after ? NSStringFromClass(after.class) : @"", NSStringFromClass(view.class), NSStringFromClass(surface.class),
        inside ? "true" : "false", host ? "true" : "false", host.awaitsRegion ? "true" : "false",
        host.keyboardWanted ? "true" : "false", restored ? "true" : "false"];
    sp_event(SP_CLASS_INPUT, SP_EVENT_DEBUG, "native.surface.hidden", fields.UTF8String);
}

// Runs a change of the visibility of views of window; without a window it only runs the change. AppKit gives the keyboard to the window when a hide leaves the first responder
// in a hidden view, the hide of another view included. A host that holds the keyboard itself for its region keeps the keys for that
// region while it is hidden, so the host takes the keyboard back instead of leaving it with the window, where a key reaches no view;
// the move to the window ended the want of the region, which the return restores (docs/spec/native-surfaces.md#keyboard-of-a-surface).
// Returns whether the host took the keyboard back.
static BOOL keepSurfaceKeyboard(NSWindow *window, void (^change)(void)) {
    NSResponder *first = window.firstResponder;
    // A host that holds the keyboard for its region, also while it is hidden because the decided call of a press gives it the keyboard
    // before the placement that shows it.
    SPSurfaceHost *holding = [first isKindOfClass:SPSurfaceHost.class] && ((SPSurfaceHost *)first).awaitsRegion ? (SPSurfaceHost *)first : nil;
    BOOL wanted = holding.keyboardWanted;
    change();
    if (!holding || window.firstResponder == holding) return NO;
    if (![window makeFirstResponder:holding]) {
        sp_log_error("surface keyboard", [NSString stringWithFormat:@"%@ refused the keyboard back after a hide",
            NSStringFromClass(holding.class)].UTF8String);
        return NO;
    }
    holding.keyboardWanted = wanted;
    return YES;
}

void sp_view_set_hidden(NSView *view, bool hidden) {
    NSCAssert(NSThread.isMainThread, @"webview geometry requires the UI thread");
    if (view.hidden != hidden) keepSurfaceKeyboard(view.window, ^{ view.hidden = hidden; });
}

void webviewSetSurfaceHidden(void *handle, bool hidden) {
    NSCAssert(NSThread.isMainThread, @"webview geometry requires the UI thread");
    NSView *view = (NSView *)handle;
    SPSurfaceHost *host = surfaceHost(view);
    NSView *surface = host ?: view;
    NSWindow *window = surface.window;
    NSResponder *first = window.firstResponder;
    BOOL was = surface.hidden;
    BOOL held = [first isKindOfClass:NSView.class] && [(NSView *)first isDescendantOf:surface];
    NSView *owner = hidden && !surface.hidden && [first isKindOfClass:NSView.class]
        && [(NSView *)first isDescendantOf:surface] ? (NSView *)first : nil;
    // The move of the first responder that the hide causes ends the wait of the page for a region.
    BOOL landed = host.keyboardWanted;
    // Native regions inspect the superview chain of the surface while applying geometry. The superview chain is settled
    // before applying again. Otherwise, after the surface is restored, that document stays hidden even after the host became visible.
    BOOL restored = keepSurfaceKeyboard(window, ^{
        surface.hidden = hidden;
        view.hidden = hidden;
    });
    // A view that is hidden or shown draws again, so its join asks for its next presentation.
    if (was != (BOOL)hidden) {
        WKWebView *drawn = host ? host.webview : ([view isKindOfClass:WKWebView.class] ? (WKWebView *)view : nil);
        if (drawn) surfaceLayoutViewShownChanged(window, drawn);
    }
    if (restored && owner == window.firstResponder) owner = nil;
    if (held || window.firstResponder != first) recordHiddenKeyboard(hidden, was, first, window.firstResponder, view, surface, host, held, restored);
    if (owner) {
        SPHiddenResponder *held = [[SPHiddenResponder new] autorelease];
        held.owner = owner;
        held.replacement = window.firstResponder;
        held.landed = landed;
        objc_setAssociatedObject(surface, &hiddenResponderKey, held, OBJC_ASSOCIATION_RETAIN);
    }
    if (!hidden) {
        // Focus is restored only when it was not moved while hidden and the owner is still inside the surface.
        SPHiddenResponder *held = objc_getAssociatedObject(surface, &hiddenResponderKey);
        if (held) {
            NSView *owner = held.owner;
            NSResponder *replacement = held.replacement;
            BOOL heldLanded = held.landed;
            // A call that waits for the release of a press was asked for later than this restore.
            if (window && !(leftPressOpen(window) && objc_getAssociatedObject(window, &keyboardPendingKey))) {
                giveKeyboardAfterPress(window, ^{
                    // A surface that closed while the return waited for the release takes no keyboard.
                    if (surface.window != window || window.firstResponder != replacement || ![owner isDescendantOf:surface]) return;
                    // Nothing chose the page that held the keyboard for want of a region, so the return lands again.
                    if (heldLanded) giveKeyboardToSurface(surface);
                    else [window makeFirstResponder:owner];
                });
            }
            objc_setAssociatedObject(surface, &hiddenResponderKey, nil, OBJC_ASSOCIATION_RETAIN);
        }
        // A hidden surface can miss frame/backing notifications. Reapply the view and native regions after revealing the host;
        // the view is a sibling of the native plane and may have been placed while the host was hidden.
        notifyScale(host);
    }
}

void webviewSetSurfaceAlpha(void *handle, double alpha) {
    NSCAssert(NSThread.isMainThread, @"webview geometry requires the UI thread");
    NSView *view = (NSView *)handle;
    SPSurfaceHost *host = surfaceHost(view);
    (host ?: view).alphaValue = alpha;
    if (view != host) view.alphaValue = 1;
}

void sp_webview_log_process_end(void *handle, const char *kind) {
    WKWebView *view = (WKWebView *)handle;
    sp_log_error(kind, [NSString stringWithFormat:@"web content process terminated: %@", view.URL.absoluteString ?: @"(no address)"].UTF8String);
}

bool sp_webview_collect_garbage(void *handle) {
    NSCAssert(NSThread.isMainThread, @"garbage collection requests require the UI thread");
    WKWebView *view = (WKWebView *)handle;
    // The deprecation notice of WKProcessPool means that creating several pools has no effect. The collection for testing exists only in this class, so it is requested on the one pool that the web view uses.
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    WKProcessPool *pool = view.configuration.processPool;
    if (!view || ![pool respondsToSelector:@selector(_garbageCollectJavaScriptObjectsForTesting)]) {
        sp_log_error("webview process", "_garbageCollectJavaScriptObjectsForTesting is unavailable");
        return false;
    }
    [pool _garbageCollectJavaScriptObjectsForTesting];
#pragma clang diagnostic pop
    return true;
}

// The script of sp_webview_count_objects: the elements of the main document with the elements of every open shadow root in
// it, nested ones too, because a surface draws in the open shadow root of its host; and the documents of the page, which are
// the document and its frames.
#define SP_COUNT_ELEMENTS @"(() => { const count = (root) => { let total = 0; for (const element of root.querySelectorAll('*')) " \
    @"total += 1 + (element.shadowRoot ? count(element.shadowRoot) : 0); return total; }; return count(document); })()"
static NSString *const kCountObjectsScript = @"[" SP_COUNT_ELEMENTS @", 1 + window.frames.length]";

void sp_webview_count_objects(void *handle, bool document, sp_page_objects_done done, void *context) {
    NSCAssert(NSThread.isMainThread, @"object count requests require the UI thread");
    WKWebView *view = (WKWebView *)handle;
    WKContentWorld *world = document ? [WKContentWorld worldWithName:@"soksak-document"] : WKContentWorld.pageWorld;
    [view evaluateJavaScript:kCountObjectsScript inFrame:nil inContentWorld:world completionHandler:^(id value, NSError *error) {
        if (error) {
            done(context, 0, 0, error.localizedDescription.UTF8String);
            return;
        }
        NSArray *counts = [value isKindOfClass:NSArray.class] ? value : nil;
        BOOL numbers = counts.count == 2;
        for (NSUInteger index = 0; numbers && index < 2; index++) numbers = [counts[index] isKindOfClass:NSNumber.class];
        if (!numbers) {
            done(context, 0, 0, "the page did not return the element and document counts");
            return;
        }
        done(context, [counts[0] longValue], [counts[1] longValue], NULL);
    }];
}

bool sp_webview_render_occluded(void *webview, bool render) {
    NSCAssert(NSThread.isMainThread, @"webview geometry requires the UI thread");
    WKWebView *view = (WKWebView *)webview;
    if (![view respondsToSelector:@selector(_setWindowOcclusionDetectionEnabled:)]) {
        sp_log_error("webview rendering", "_setWindowOcclusionDetectionEnabled: is unavailable");
        return false;
    }
    if (view._windowOcclusionDetectionEnabled == !render) return true;
    view._windowOcclusionDetectionEnabled = !render;
    // WebKit reads the setting only when it computes the visibility of the view again, at a change of the occlusion of the
    // window or of the hidden state of the view, so a change of a shown view in a window that is already occluded would wait
    // for the next such change (packages/native/tests/platform/darwin/document_draw_covered_test.m). viewDidUnhide makes the web view compute
    // its visibility now. A hidden view computes it when it is shown.
    if (view.window && !view.isHiddenOrHasHiddenAncestor) [view viewDidUnhide];
    return true;
}

bool sp_surface_place_view(void *surfaceHandle, void *viewHandle) {
    NSCAssert(NSThread.isMainThread, @"webview geometry requires the UI thread");
    SPSurfaceHost *host = surfaceHost((NSView *)surfaceHandle);
    if (!host || !host.nativePlane) {
        sp_log_error("surface", "the surface to place a view in is missing or has no native plane");
        return false;
    }
    WKWebView *view = (WKWebView *)viewHandle;
    // Surface captures and paint acknowledgements wait for the rendering of the view, so they must finish in an occluded
    // window too.
    if (!sp_webview_render_occluded(view, true)) {
        sp_log_error("surface", "the view cannot render while its window is occluded");
        return false;
    }
    view.frame = host.bounds;
    view.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    // The view draws no opaque backing from its first frame, also in a surface that is already shown.
    configureWebViewTransparency(view);
    host.webview = view;
    [host addSubview:view positioned:NSWindowBelow relativeTo:host.nativePlane];
    return true;
}

void sp_surface_unplace_view(void *viewHandle) {
    NSCAssert(NSThread.isMainThread, @"webview geometry requires the UI thread");
    SPSurfaceHost *host = surfaceHost((NSView *)viewHandle);
    // Not a surface view: the view is not the web view of its surface host, so the host keeps its state.
    if (host && host.webview == (WKWebView *)viewHandle) host.webview = nil;
}

void webviewSetSurfaceOverlays(void *handle, const double *values, size_t count) {
    NSCAssert(NSThread.isMainThread, @"webview geometry requires the UI thread");
    SPSurfaceHost *host = surfaceHost((NSView *)handle);
    if (!host) return;
    NSMutableArray<NSValue *> *overlays = [NSMutableArray arrayWithCapacity:count];
    for (size_t index = 0; index < count; index++) {
        const double *item = values + index * 5;
        SPDOMOverlay overlay = { item[0], item[1], item[2], item[3], item[4] != 0 };
        [overlays addObject:[NSValue valueWithBytes:&overlay objCType:@encode(SPDOMOverlay)]];
    }
    host.domOverlays = overlays;
}
