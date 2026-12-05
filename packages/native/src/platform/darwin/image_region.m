// An image region placed on a surface.
//
// The layer presents a host-owned IOSurface copy of each accepted frame, so the compositor matches its colors; a CGImage would
// make Core Animation convert every frame on the CPU at commit. The layer uses device pixel coordinates, so
// the layer scale is the number of device pixels that one unit covers. The pointer passes through (hitTest → nil).

#import <Carbon/Carbon.h>
#import <objc/runtime.h>
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#import <IOSurface/IOSurface.h>
#import <CoreImage/CoreImage.h>
#import <QuartzCore/QuartzCore.h>
#include <math.h>
#include <stdlib.h>
#import "application_log.h"
#import "input_virtual.h"
#import "input_inject.h"
#import "declared_color_space.h"
#import "event_ring.h"
#import "image_region.h"
#import "input_press_context.h"
#import "webview_input.h"
#import "observe_objc.h"
#import "webview_geometry.h"
#import "surface_layout.h"

static BOOL inputRangeFitsLength(NSRange range, NSUInteger length) {
    return range.location != NSNotFound && range.location <= length && range.length <= length - range.location;
}

@class SPImageRegion;

@interface SPImageClipView : NSClipView
@end

@implementation SPImageClipView
- (NSView *)hitTest:(NSPoint)point {
    NSPoint childPoint = [self.documentView convertPoint:point fromView:self];
    return [self.documentView hitTest:childPoint];
}
@end

// The time in seconds without a frame after which a region releases its spare copy (sp_region_set_spare_delay).
static NSTimeInterval spareDelay = 1;

// The running spare delay of a region. The delay holds this token and not the region, so a closed region is released before
// its delay ends.
@interface SPSpareDelay : NSObject
@property(assign) SPImageRegion *region;
@end

@implementation SPSpareDelay
@end

// Image region implementation.
// SPRegionFrame receives the one display frame that a region requested (docs/spec/native-surfaces.md#copy-path-frames).
@interface SPRegionFrame : NSObject
@property(assign) SPImageRegion *region;
- (void)tick:(CADisplayLink *)link;
@end

// The surfaces that a region keeps for the frames of its current generation and raster revision
// (docs/spec/native-surfaces.md#darwin): a supplier draws one raster into a small pool of surfaces.
enum { SPKeptSurfaceCount = 16 };

typedef struct {
    IOSurfaceRef surface;      // Retained while kept, so that its identifier names no other surface; NULL when free.
    IOSurfaceID identifier;
    unsigned char nonce[16];  // The nonce that the surface carried at its lookup.
    uint64_t presented;        // The present count of the region at the last present of the surface.
} SPKeptSurface;

@interface SPImageRegion : NSView <NSTextInputClient> {
@public
    SPKeptSurface kept[SPKeptSurfaceCount];
    uint64_t keptGeneration;
    uint64_t keptRaster;
    uint64_t presents;
}
@property sp_region_event event;
@property void *context;
@property(retain) CALayer *imageLayer;
@property (nonatomic) CGFloat shownPixelsPerUnit;
@property(assign) IOSurfaceRef presented;  // The surface that the layer shows: the host-owned copy, or in the lease mode the held surface of the supplier.
@property sp_region_released released;      // Set in the lease mode; reports each held surface that the region stops holding.
@property void *releasedContext;
@property(assign) IOSurfaceRef spare;      // The earlier presentation copy, reused for the next frame when the compositor released it.
@property(retain) SPSpareDelay *runningSpareDelay;  // Set while the release of the spare copy waits for the spare delay.
@property CFTimeInterval lastSpareTime;     // When the last copy became the spare, in CACurrentMediaTime.
@property size_t presentedWidth;
@property size_t presentedHeight;
@property double presentedScale;
@property uint64_t presentedGeneration;
@property uint64_t presentedRaster;
@property int presentedSequence;
@property(copy) NSString *presentationError;
@property(retain) NSTextInputContext *givenInputContext;  // The context of sp_region_set_input_context, or nil.
@property(retain) NSTextInputContext *regionInputContext;  // The context of the region, made when it is first asked for.
@property(assign) NSView *webSurface;  // The logical surface view. Not owned by this object.
@property NSEdgeInsets insets;
@property NSPoint caretPos;
@property double caretWidth;
@property double caretHeight;
@property(copy) NSString *accessibilityText;
@property(assign) NSView *observedSurface;
@property BOOL wanted;
@property(retain) CADisplayLink *frameLink;  // The display link of the requested display frame, or nil when no frame is requested.
@property BOOL placed;
@property BOOL closed;
@property BOOL hasFocus;
// The keyboard focus that the region reported last: the first responder of a key window (docs/spec/native-surfaces.md#image-regions).
@property BOOL reportedFocus;
@property(assign) NSWindow *observedWindow;
@property(copy) NSString *reportedPreedit;  // The composition string reported last.
@property(retain) NSMutableAttributedString *markedTextBuffer;
@property NSRange inputSelection;
@property BOOL unmarking;
@property BOOL hasReportedCompositionState;
@property NSRange reportedMarkedRange;
@property NSRange reportedSelectedRange;
@property BOOL reportedHasMarkedText;
@property NSUInteger reports;               // The number of reports sent. Used to check whether the input context answered a key.
@property(copy) NSString *activeCid;        // The correlation identifier of the input being processed; nil outside one.
@property(retain) NSMutableArray *inputActions;
@property(retain) NSMutableArray *inputErrors;
@property(retain) NSDictionary *inputPreedit;
@property(copy) NSString *inputFailureReason;
@property(copy) NSString *lastValidPreeditJSON;
@property UInt32 virtualDeadKeyState;   // The dead key state of the keyboard layout that types in a virtual key window.
- (void)applyInsets;
- (void)applyInsetsInTransaction;
- (void)applyInsetsNow;
- (void)report:(const char *)json;
- (void)reportFrame;
- (void)reject:(NSString *)reason;
- (NSString *)jsonRange:(NSRange)range;
- (NSString *)jsonEscapedString:(NSString *)string;
- (NSString *)inputState;
- (NSString *)preeditSnapshotJSON:(BOOL *)changed;
- (void)reportInsert:(NSString *)text;
- (void)logInput:(NSString *)call fields:(NSString *)fields before:(NSString *)before;
- (BOOL)enterInput;
- (void)leaveInput:(BOOL)opened;
- (void)publishInput;
- (void)deliverReport:(NSString *)json cid:(NSString *)cid;
- (NSString *)currentCid;
- (void)emitInput:(const char *)name fields:(NSString *)fields;
- (void)handleKeyDown:(NSEvent *)event;
- (BOOL)handleBecomeFirstResponder;
- (BOOL)handleResignFirstResponder;
- (void)handleReportPreedit;
- (BOOL)rejectCallbackAfterInputFailure:(NSString *)call fields:(NSString *)fields before:(NSString *)before;
- (void)passToInputMethod:(NSEvent *)event;
- (void)typeInVirtualKeyWindow:(NSEvent *)event;
- (TISInputSourceRef)copyVirtualInputSource;
- (void)failInput:(NSString *)reason where:(const char *)where text:(NSString *)text;
- (void)handleCommand:(SEL)selector;
- (void)handleInsertText:(id)string replacementRange:(NSRange)range;
- (void)handleSetMarkedText:(id)string selectedRange:(NSRange)selectedRange replacementRange:(NSRange)replacementRange;
- (void)surfaceScaleChanged;
- (void)observeSurface:(NSView *)surface;
@end

// The logical surface geometry is owned by the surface host. The weak import allows the existing WKWebView test
// surface to be used even while that owner is linked.
extern double sp_surface_scale(void *surface) __attribute__((weak_import));
extern void *sp_surface_main_webview(void *surface) __attribute__((weak_import));
extern void *sp_surface_native_plane(void *surface) __attribute__((weak_import));
extern void sp_surface_region_shown(void *region) __attribute__((weak_import));
extern void sp_surface_region_focus(void *region) __attribute__((weak_import));

static WKWebView *surfaceWebView(NSView *surface) {
    if (sp_surface_main_webview) return (WKWebView *)sp_surface_main_webview(surface);
    if ([surface isKindOfClass:WKWebView.class]) return (WKWebView *)surface;
    for (NSView *view = surface; view; view = view.superview) {
        if ([view isKindOfClass:WKWebView.class]) return (WKWebView *)view;
    }
    return nil;
}

static double surfaceScale(NSView *surface) {
    if (sp_surface_scale) {
        double scale = sp_surface_scale(surface);
        if (scale > 0) return scale;
    }
    WKWebView *webView = surfaceWebView(surface);
    return webView.pageZoom > 0 ? webView.pageZoom : 1;
}

static NSView *surfaceNativePlane(NSView *surface) {
    if (sp_surface_native_plane) return (NSView *)sp_surface_native_plane(surface);
    return (NSView *)webviewSurfaceNativePlane(surface);
}

static NSString *controlCharacterForANSIKeyCode(unsigned short keyCode) {
    static const unsigned short letterKeyCodes[] = {
        0, 11, 8, 2, 14, 3, 5, 4, 34, 38, 40, 37, 46,
        45, 31, 35, 12, 15, 1, 17, 32, 9, 13, 7, 16, 6,
    };
    static const char letters[] = "abcdefghijklmnopqrstuvwxyz";
    for (NSUInteger index = 0; index < sizeof(letterKeyCodes) / sizeof(letterKeyCodes[0]); index++) {
        if (keyCode == letterKeyCodes[index]) {
            return [NSString stringWithFormat:@"%c", letters[index]];
        }
    }
    switch (keyCode) {
        case 33: return @"[";
        case 42: return @"\\";
        case 30: return @"]";
        case 49: return @" ";
        default: return nil;
    }
}

// The name of a numeric keypad key. It is nil for a key that is not on the keypad. The sidecar decides the encoding
// of the application keypad mode (ESC =),
// so a keypad key is reported by name without passing through the input method.
static NSString *keypadKeyName(unsigned short keyCode) {
    switch (keyCode) {
        case 82: return @"Keypad0";
        case 83: return @"Keypad1";
        case 84: return @"Keypad2";
        case 85: return @"Keypad3";
        case 86: return @"Keypad4";
        case 87: return @"Keypad5";
        case 88: return @"Keypad6";
        case 89: return @"Keypad7";
        case 91: return @"Keypad8";
        case 92: return @"Keypad9";
        case 65: return @"KeypadDecimal";
        case 67: return @"KeypadMultiply";
        case 69: return @"KeypadPlus";
        case 75: return @"KeypadDivide";
        case 76: return @"KeypadEnter";
        case 78: return @"KeypadMinus";
        case 81: return @"KeypadEquals";
        default: return nil;
    }
}

// The registry of live image regions (weak references). A closed region disappears when it is deallocated. Every
// region operation is
// on the main thread.
static NSHashTable *spLiveRegions = nil;
static id spPressOriginMonitor = nil;
static NSUInteger spOpenRegionCount = 0;

// Whether a press at a point of the window reaches region. A region that does not show takes no press: a surface that hides keeps
// the frame of its last placement, and that frame can lie under a press elsewhere in the window.
static BOOL spRegionShowsPoint(SPImageRegion *region, NSPoint windowPoint) {
    return !region.isHiddenOrHasHiddenAncestor && NSPointInRect([region convertPoint:windowPoint fromView:nil], region.bounds);
}

// Is the original point of a mouse press inside a live image region of the same window? Returns that region (including
// the region itself, nil if none). A paired drag or release is classified by its press origin.
static SPImageRegion *spRegionUnderPress(SPImageRegion *view) {
    double x = 0, y = 0;
    NSPoint windowPoint;
    if (sp_input_press_context_point(view.window, &x, &y)) {
        windowPoint = NSMakePoint(x, y);
    } else {
        NSEvent *event = NSApp.currentEvent;
        if (!event || event.window != view.window) return nil;
        switch (event.type) {
            case NSEventTypeLeftMouseDown:
            case NSEventTypeRightMouseDown:
            case NSEventTypeOtherMouseDown:
                windowPoint = event.locationInWindow;
                break;
            case NSEventTypeLeftMouseDragged:
            case NSEventTypeRightMouseDragged:
            case NSEventTypeOtherMouseDragged:
            case NSEventTypeLeftMouseUp:
            case NSEventTypeRightMouseUp:
            case NSEventTypeOtherMouseUp:
                if (!sp_input_press_origin_point(view.window, (int)event.buttonNumber, &x, &y, NULL)) return nil;
                windowPoint = NSMakePoint(x, y);
                break;
            default:
                return nil;
        }
    }
    if (spRegionShowsPoint(view, windowPoint)) return view;
    for (SPImageRegion *other in spLiveRegions) {
        if (other == view || !other.window || other.window != view.window || other.closed) continue;
        if (spRegionShowsPoint(other, windowPoint)) return other;
    }
    return nil;
}

static SPImageRegion *spRegionAtWindowPoint(NSWindow *window, NSPoint windowPoint) {
    for (SPImageRegion *region in spLiveRegions) {
        if (!region.closed && region.window == window && spRegionShowsPoint(region, windowPoint)) return region;
    }
    return nil;
}

// The tokens of the press origins of a window whose press reached the page of the image region under it, by button. A region
// does not take the pointer (its hitTest: is nil), so a press inside its bounds reaches its page only where no other view
// takes the press first, as a boundary drawn over the edge of the region does.
static char spPagePressesKey;

// The web view that the press at windowPoint of window reaches: AppKit sends the press to the view that the content view
// hit-tests there, and the page is the web view that contains that view.
static WKWebView *spPressedPage(NSWindow *window, NSPoint windowPoint) {
    NSView *content = window.contentView;
    NSView *hit = [content hitTest:content.superview ? [content.superview convertPoint:windowPoint fromView:nil] : windowPoint];
    while (hit && ![hit isKindOfClass:WKWebView.class]) hit = hit.superview;
    return (WKWebView *)hit;
}

// Records whether the press of the origin token reached the page of the region at its point, for its release.
static void spRecordPagePress(NSWindow *window, int button, uint64_t token, NSPoint windowPoint) {
    NSMutableDictionary *presses = objc_getAssociatedObject(window, &spPagePressesKey);
    if (!presses) {
        presses = [NSMutableDictionary dictionary];
        objc_setAssociatedObject(window, &spPagePressesKey, presses, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
    }
    SPImageRegion *region = spRegionAtWindowPoint(window, windowPoint);
    WKWebView *page = region.webSurface ? surfaceWebView(region.webSurface) : nil;
    if (page && spPressedPage(window, windowPoint) == page) presses[@(button)] = @(token);
    else [presses removeObjectForKey:@(button)];
}

// Whether the press of the origin token reached the page of the region at its point. It forgets the press.
static BOOL spTakePagePress(NSWindow *window, int button, uint64_t token) {
    NSMutableDictionary *presses = objc_getAssociatedObject(window, &spPagePressesKey);
    NSNumber *recorded = presses[@(button)];
    // silent: NO answers that the press did not reach the page of a region; nothing failed, so nothing is recorded.
    if (!recorded || recorded.unsignedLongLongValue != token) return NO;
    [presses removeObjectForKey:@(button)];
    return YES;
}

static void spEnsurePressOriginMonitor(void) {
    if (spPressOriginMonitor) return;
    NSEventMask mask = NSEventMaskLeftMouseDown | NSEventMaskRightMouseDown | NSEventMaskOtherMouseDown
        | NSEventMaskLeftMouseUp | NSEventMaskRightMouseUp | NSEventMaskOtherMouseUp;
    spPressOriginMonitor = sp_observe_local_monitor("image_region.press_origin", SP_OBSERVE_COUNT, mask,
        ^NSEvent *(NSEvent *event) {
            NSWindow *window = event.window;
            if (!window) return event;
            int button = (int)event.buttonNumber;
            if (event.type == NSEventTypeLeftMouseDown || event.type == NSEventTypeRightMouseDown
                || event.type == NSEventTypeOtherMouseDown) {
                uint64_t token = sp_input_press_origin_set(window, button, event.locationInWindow.x, event.locationInWindow.y);
                spRecordPagePress(window, button, token, event.locationInWindow);
            } else {
                double x = 0, y = 0;
                uint64_t token = 0;
                if (!sp_input_press_origin_point(window, button, &x, &y, &token)) return event;
                BOOL pagePress = spTakePagePress(window, button, token);
                SPImageRegion *region = spRegionAtWindowPoint(window, NSMakePoint(x, y));
                if (region && region.webSurface) {
                    WKWebView *webView = surfaceWebView(region.webSurface);
                    if (!webView) {
                        sp_log_error("image region", "the press-origin surface has no page webview for release receipt");
                        sp_input_press_origin_clear(window, button, token);
                    } else if (!pagePress) {
                        // The press reached another view, as a boundary over the edge of the region: the page receives
                        // neither the press nor its release, so no receipt of the release is awaited.
                        dispatch_async(dispatch_get_main_queue(), ^{
                            sp_input_press_origin_clear(window, button, token);
                        });
                    } else {
                        bool active = false, key = false, virtualKey = false;
                        sp_input_press_origin_state(window, button, &active, &key, &virtualKey);
                        webviewInputReceiveThenDrain(webView, @"pointerup", ^(BOOL received) {
                            if (!received) {
                                NSString *text = [NSString stringWithFormat:
                                    @"the paired pointer release was not received before press-origin cleanup: button %d, "
                                    @"application active at the press: %s, window key at the press: %s, "
                                    @"virtual key window at the press: %s",
                                    button, active ? "yes" : "no", key ? "yes" : "no", virtualKey ? "yes" : "no"];
                                sp_log_error("image region", text.UTF8String);
                            }
                            sp_input_press_origin_clear(window, button, token);
                        });
                    }
                } else {
                    dispatch_async(dispatch_get_main_queue(), ^{
                        sp_input_press_origin_clear(window, button, token);
                    });
                }
            }
            return event;
        });
}

// The context of an image region. A client whose document states document access receives each key as committed text, which
// the input method reads back to compose it. The region holds only its marked buffer, so the input method would lose the first
// syllable. The input method reads the property when the document first activates, so the property leaves the document at its
// creation, and every key then arrives as marked text. AppKit gives no public access to the document of a context that is not
// active.
@interface SPRegionInputContext : NSTextInputContext
@end

@implementation SPRegionInputContext

- (instancetype)initWithClient:(id<NSTextInputClient>)client {
    self = [super initWithClient:client];
    if (!self) return nil;
    Ivar ivar = class_getInstanceVariable(NSTextInputContext.class, "_documentID");
    OSStatus status = ivar
        ? TSMRemoveDocumentProperty(*(TSMDocumentID *)((char *)self + ivar_getOffset(ivar)), kTSMDocumentSupportDocumentAccessPropertyTag)
        : paramErr;
    // A document that does not state document access already has what the removal asks for.
    if (status != noErr && status != tsmDocPropertyNotFoundErr) {
        NSString *reason = [NSString stringWithFormat:@"the input document keeps document access (status %d)", (int)status];
        [(SPImageRegion *)client failInput:reason where:"input method" text:reason];
    }
    return self;
}

@end

@implementation SPRegionFrame
- (void)tick:(CADisplayLink *)link {
    [link invalidate];
    SPImageRegion *region = self.region;
    region.frameLink = nil;
    [region reportFrame];
}
@end

@implementation SPImageRegion

- (void)drawRect:(NSRect)dirtyRect {
    // TextKit state belongs to input only; the sidecar image is rendered by the child image layer.
}

- (id)initWithFrame:(NSRect)frame {
    self = [super initWithFrame:frame];
    if (!self) return nil;
    if (!spLiveRegions) spLiveRegions = [[NSHashTable alloc] initWithOptions:NSPointerFunctionsWeakMemory capacity:0];
    [spLiveRegions addObject:self];
    self.markedTextBuffer = [[[NSMutableAttributedString alloc] initWithString:@""] autorelease];
    self.inputSelection = NSMakeRange(0, 0);
    self.reportedPreedit = @"";
    self.lastValidPreeditJSON = @"{\"text\":\"\",\"markedRange\":null,\"selectedRange\":{\"location\":0,\"length\":0},\"replacementRange\":null,\"attributed\":false}";
    sp_observe_notification_selector("image_region.input_source", SP_OBSERVE_RECORD, self, @selector(inputSourceChanged:),
        NSTextInputContextKeyboardSelectionDidChangeNotification, nil);
    self.wantsLayer = YES;
    self.layerUsesCoreImageFilters = YES;
    self.imageLayer = [[[CALayer alloc] init] autorelease];
    [self.layer addSublayer:self.imageLayer];
    self.imageLayer.contentsScale = 1;
    // Raster pixels are neither enlarged nor reduced. After a raster that matches the new geometry is ready,
    // the outer surface transaction shows it on screen together with the DOM.
    self.imageLayer.contentsGravity = kCAGravityTopLeft;
    self.imageLayer.magnificationFilter = kCAFilterNearest;
    self.presented = NULL;
    self.spare = NULL;
    return self;
}

// A supplier that stops sending frames sends no event, so the end of the frames has no event source: one delay runs from the
// first frame, and when it ends while frames still arrive it runs again for the rest. A region at rest has no delay running.
- (void)waitForSpareDelay:(NSTimeInterval)seconds {
    SPSpareDelay *delay = [[SPSpareDelay new] autorelease];
    delay.region = self;
    self.runningSpareDelay = delay;
    // timer after a frame: a supplier that stops sending frames sends no event, so the end of this delay is the end of the
    // frames.
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(seconds * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
        SPImageRegion *region = delay.region;
        if (!region) return;
        delay.region = nil;
        region.runningSpareDelay = nil;
        [region spareDelayEnded];
    });
}

- (void)spareDelayEnded {
    if (!self.spare) return;
    NSTimeInterval rest = self.lastSpareTime + spareDelay - CACurrentMediaTime();
    if (rest > 0) {
        [self waitForSpareDelay:rest];
        return;
    }
    IOSurfaceRef spare = self.spare;
    self.spare = NULL;
    char fields[64];
    snprintf(fields, sizeof fields, "{\"bytes\":%zu}", IOSurfaceGetAllocSize(spare));
    CFRelease(spare);
    sp_event(SP_CLASS_LIFECYCLE, SP_EVENT_DEBUG, "native.image.spare_released", fields);
}

- (void)dealloc {
    [NSNotificationCenter.defaultCenter removeObserver:self];
    _runningSpareDelay.region = nil;
    [_runningSpareDelay release];
    [_reportedPreedit release];
    [_inputActions release];
    [_inputErrors release];
    [_inputPreedit release];
    [_inputFailureReason release];
    [_lastValidPreeditJSON release];
    [_markedTextBuffer release];
    // Releases the presentation copies after the contents of the layer are cleared.
    self.imageLayer.contents = nil;
    if (_presented) CFRelease(_presented);
    if (_spare) CFRelease(_spare);
    [_imageLayer release];
    [_presentationError release];
    [_accessibilityText release];
    [_givenInputContext release];
    [_regionInputContext release];
    [super dealloc];
}

// The keys of the region go to the supplied diagnostic context when present, and otherwise to the context of the region.
- (NSTextInputContext *)inputContext {
    if (self.givenInputContext) return self.givenInputContext;
    if (!self.regionInputContext) self.regionInputContext = [[[SPRegionInputContext alloc] initWithClient:self] autorelease];
    return self.regionInputContext;
}

- (BOOL)acceptsFirstResponder {
    return YES;
}

- (NSView *)hitTest:(NSPoint)point {
    return nil;
}

// The image region is not a pointer hit target, so no cursor tracking area is needed.
- (void)updateTrackingAreas {
    [super updateTrackingAreas];
    for (NSTrackingArea *area in [[self.trackingAreas copy] autorelease]) {
        if (area.options & NSTrackingCursorUpdate) [self removeTrackingArea:area];
    }
}


// The Paste of the Edit menu notifies the page so that it runs the declared paste command. The paste of NSTextView
// puts the text into the input document,
// which is the workspace of the input method, so it is not used (docs/spec/persistent-services.md).
- (void)paste:(id)sender {
    [self report:"{\"type\":\"action\",\"name\":\"paste\"}"];
}

- (void)pasteAsPlainText:(id)sender {
    [self paste:sender];
}

// The Copy of the Edit menu makes the page run its copy command. The command copies the selection that the
// sidecar holds.
// The copy of NSTextView uses the selection of the input document and clears the pasteboard for an empty selection.
- (void)copy:(id)sender {
    [self report:"{\"type\":\"action\",\"name\":\"copy\"}"];
}

// The Edit actions that edit the input document are turned off because they are unrelated to the image region content.
- (BOOL)validateUserInterfaceItem:(id<NSValidatedUserInterfaceItem>)item {
    SEL action = item.action;
    if (action == @selector(paste:) || action == @selector(pasteAsPlainText:) || action == @selector(copy:)) return YES;
    if (action == @selector(cut:) || action == @selector(selectAll:) || action == @selector(delete:)) return NO; // silent: a turned-off Edit action is the answer of the menu validation, which AppKit shows as a disabled item
    return YES;
}

- (BOOL)validateMenuItem:(NSMenuItem *)item {
    return [self validateUserInterfaceItem:item];
}

// Keeps the Services menu from reading or changing the input document. The input document is the workspace of the
// input method, not the image region content.
- (id)validRequestorForSendType:(NSPasteboardType)sendType returnType:(NSPasteboardType)returnType {
    return nil;
}

- (void)applyInsetsInTransaction {
    NSView *clipView = self.superview;
    if (!clipView) return;
    NSView *surface = self.webSurface;
    if (!surface) return;

    NSView *nativePlane = clipView.superview;
    if (!nativePlane) return;
    NSSize planeFrameSize = nativePlane.frame.size;
    if (planeFrameSize.width > 0 && planeFrameSize.height > 0) {
        nativePlane.bounds = NSMakeRect(0, 0, planeFrameSize.width, planeFrameSize.height);
    }
    NSRect surfaceBounds = nativePlane.bounds;
    NSEdgeInsets insets = self.insets;

    // The surface geometry is expressed in AppKit points. The backing scale belongs to the image layer and
    // the raster size, not to the region frame or inset coordinates.
    // coordinates.
    CGFloat width = NSWidth(surfaceBounds) - (insets.left + insets.right);
    CGFloat height = NSHeight(surfaceBounds) - (insets.top + insets.bottom);

    // Clip view position: computed in the coordinate system of the superview of the surface
    CGFloat clipX = NSMinX(surfaceBounds) + insets.left;
    CGFloat clipTop = insets.top;
    CGFloat clipY = nativePlane.isFlipped ? NSMinY(surfaceBounds) + clipTop : NSMaxY(surfaceBounds) - clipTop - height;

    NSRect clipFrame = NSMakeRect(clipX, clipY, MAX(width, 0), MAX(height, 0));
    clipView.frame = clipFrame;

    // The region view occupies its bounds inside the clip view. Geometry changes occur on every frame
    // during a drag, so Core Animation must not interpolate between the old and new positions.
    self.frame = NSMakeRect(0, 0, MAX(width, 0), MAX(height, 0));
    self.imageLayer.frame = self.bounds;
    [self updateContentsScale];

    // The hiding of the surface is handled by the parent view hierarchy. If the child region also stored that state
    // in its own hidden
    // flag, the region would stay hidden permanently in a transition where showing the surface again
    // does not call applyInsets again.
    sp_view_set_hidden(self, !self.wanted || width < 1 || height < 1);
    if (!self.hidden && sp_surface_region_shown) sp_surface_region_shown(self);
}

- (void)applyInsetsNow {
    surfaceTransactionBegin();
    [CATransaction setDisableActions:YES];
    [self applyInsetsInTransaction];
    surfaceTransactionCommit();
}

// Applies the prepared geometry. The outer surface transaction owns the presentation of this change.
- (void)applyInsets {
    [self applyInsetsNow];
}


- (void)surfaceScaleChanged {
    if (self.placed) [self applyInsets];
}

- (void)viewWillMoveToSuperview:(NSView *)superview {
    [self observeSurface:nil];
    [super viewWillMoveToSuperview:superview];
}

- (void)observeSurface:(NSView *)surface {
    if (self.observedSurface == surface) return;
    if (self.observedSurface) {
        [NSNotificationCenter.defaultCenter removeObserver:self name:NSViewFrameDidChangeNotification object:self.observedSurface];
    }
    self.observedSurface = surface;
    if (!surface) return;
    surface.postsFrameChangedNotifications = YES;
    sp_observe_notification_selector("image_region.resized", SP_OBSERVE_COUNT, self, @selector(surfaceResized:),
        NSViewFrameDidChangeNotification, surface);
}

- (void)viewWillMoveToWindow:(NSWindow *)window {
    [self observeWindow:nil];
    [super viewWillMoveToWindow:window];
}

- (void)viewDidMoveToWindow {
    [super viewDidMoveToWindow];
    [self observeWindow:self.window];
    [self reportFocusState];
}

// Follows the key status of the window, which decides the keyboard focus that the region reports, as a terminal reports focus
// to its program when its window loses or gains the keyboard.
- (void)observeWindow:(NSWindow *)window {
    if (self.observedWindow == window) return;
    if (self.observedWindow) {
        [NSNotificationCenter.defaultCenter removeObserver:self name:NSWindowDidBecomeKeyNotification object:self.observedWindow];
        [NSNotificationCenter.defaultCenter removeObserver:self name:NSWindowDidResignKeyNotification object:self.observedWindow];
    }
    self.observedWindow = window;
    if (!window) return;
    sp_observe_notification_selector("image_region.window_key", SP_OBSERVE_COUNT, self, @selector(windowKeyChanged:),
        NSWindowDidBecomeKeyNotification, window);
    sp_observe_notification_selector("image_region.window_key", SP_OBSERVE_COUNT, self, @selector(windowKeyChanged:),
        NSWindowDidResignKeyNotification, window);
}

- (void)windowKeyChanged:(NSNotification *)notification {
    (void)notification;
    sp_observe_delivered("image_region.window_key");
    [self reportFocusState];
}

// Reports the keyboard focus when it changes: the region has it while it is the first responder of a key window. The page
// receives focus only as an action of an input transaction, so a change outside a callback of an input, such as the key
// status of the window, opens one input for its report.
- (void)reportFocusState {
    BOOL focused = self.hasFocus && !self.closed && self.window.isKeyWindow;
    if (focused == self.reportedFocus) return;
    self.reportedFocus = focused;
    BOOL opened = [self enterInput];
    @try {
        [self report:focused ? "{\"type\":\"focus\",\"focused\":true}" : "{\"type\":\"focus\",\"focused\":false}"];
    } @finally {
        [self leaveInput:opened];
    }
}

- (void)viewDidMoveToSuperview {
    [super viewDidMoveToSuperview];
    NSView *clipView = self.superview;
    [self observeSurface:clipView && clipView.superview ? clipView.superview : nil];
}

// The number of device pixels that one layer unit covers. The view hierarchy that holds the surface can have its own
// bounds scale
// (the webview container of one host has 0.5pt per unit), so AppKit is asked instead of assuming point units.
// Setting this value as contentsScale presents one pixel of the image as one device pixel.
- (CGFloat)backingPixelsPerUnit {
    NSRect bounds = self.bounds;
    if (NSWidth(bounds) <= 0) return 0;
    return NSWidth([self convertRectToBacking:bounds]) / NSWidth(bounds);
}

// A shown image keeps the density it was drawn at. After a backing scale change its pixels would otherwise cover half or
// twice the region until a frame of the new raster replaces it.
- (void)updateContentsScale {
    CGFloat pixels = self.imageLayer.contents ? self.shownPixelsPerUnit : [self backingPixelsPerUnit];
    if (pixels > 0) self.imageLayer.contentsScale = pixels;
}

- (void)viewDidChangeBackingProperties {
    [super viewDidChangeBackingProperties];
    [self updateContentsScale];
}

- (void)surfaceResized:(NSNotification *)notification {
    sp_observe_delivered("image_region.resized");
    if (self.placed) [self applyInsets];
}

// The correlation identifier of the input that the region is processing, or the next identifier when no input is open.
// Without an identifier (the boot identifier of the run is not set) it is nil, and the record that follows has none, which
// the audit of the logs refuses.
- (NSString *)currentCid {
    if (self.activeCid) return self.activeCid;
    char buffer[96];
    if (!sp_cid_new(buffer, sizeof buffer)) {
        sp_log_error("input method", "no correlation identifier can be assigned: the boot identifier of the run is not set");
        return nil;
    }
    return @(buffer);
}

// Opens one input for the callbacks that follow: they and the reports they cause take one identifier. It returns YES when
// this call opened the input, and the caller closes it with leaveInput. A call inside an open input joins that input.
- (BOOL)enterInput {
    BOOL opens = self.activeCid == nil;
    if (opens) {
        self.activeCid = [self currentCid];
        if (self.activeCid) {
            self.inputActions = [NSMutableArray array];
            self.inputErrors = [NSMutableArray array];
            self.inputPreedit = nil;
            self.inputFailureReason = nil;
        }
    }
    return opens && self.activeCid != nil;
}

- (void)leaveInput:(BOOL)opened {
    if (!opened) return;
    @try {
        [self publishInput];
    } @finally {
        self.activeCid = nil;
        self.inputActions = nil;
        self.inputErrors = nil;
        self.inputPreedit = nil;
        self.inputFailureReason = nil;
    }
}

- (void)publishInput {
    if (self.inputActions.count == 0 && self.inputErrors.count == 0
        && !self.inputPreedit) return;
    NSDictionary *preedit = self.inputPreedit;
    if (!preedit) {
        NSData *data = [self.lastValidPreeditJSON dataUsingEncoding:NSUTF8StringEncoding];
        NSError *error = nil;
        preedit = [NSJSONSerialization JSONObjectWithData:data options:0 error:&error];
        if (error) sp_log_error("input transaction", [NSString stringWithFormat:
            @"the stored preedit snapshot is invalid: %@", error.localizedDescription].UTF8String);
    }
    if (![preedit isKindOfClass:NSDictionary.class]) {
        NSString *reason = @"the final preedit snapshot is not a JSON object";
        sp_log_error("input transaction", reason.UTF8String);
        return;
    }
    NSDictionary *transaction = @{
        @"type": @"input",
        @"actions": self.inputActions ?: @[],
        @"preedit": preedit,
        @"errors": self.inputErrors ?: @[],
        @"cids": @[self.activeCid],
    };
    NSError *error = nil;
    NSData *data = [NSJSONSerialization dataWithJSONObject:transaction options:0 error:&error];
    if (!data) {
        sp_log_error("input transaction", [NSString stringWithFormat:
            @"the native input transaction could not be serialized: %@", error.localizedDescription ?: @"serialization failed"].UTF8String);
        return;
    }
    NSString *json = [[[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding] autorelease];
    [self deliverReport:json cid:self.activeCid];
}

- (void)deliverReport:(NSString *)json cid:(NSString *)cid {
    NSError *error = nil;
    id parsed = [NSJSONSerialization JSONObjectWithData:[json dataUsingEncoding:NSUTF8StringEncoding]
        options:NSJSONReadingMutableContainers error:&error];
    if (error || ![parsed isKindOfClass:NSDictionary.class]) {
        sp_log_error("input transaction", [NSString stringWithFormat:
            @"native input report cannot be delivered as a JSON object: %@", error.localizedDescription ?: @"invalid JSON object"].UTF8String);
        return;
    }
    NSMutableDictionary *payload = [parsed mutableCopy];
    if (cid && !payload[@"cids"]) [payload setObject:@[cid] forKey:@"cids"];
    NSData *payloadData = [NSJSONSerialization dataWithJSONObject:payload options:0 error:&error];
    [payload release];
    if (!payloadData) {
        sp_log_error("input transaction", [NSString stringWithFormat:
            @"native input report cannot be serialized: %@", error.localizedDescription ?: @"serialization failed"].UTF8String);
        return;
    }
    NSString *report = [[[NSString alloc] initWithData:payloadData encoding:NSUTF8StringEncoding] autorelease];
    NSDictionary *record = @{ @"report": report, @"dropped": @((BOOL)(self.closed || !self.event)) };
    NSData *recorded = [NSJSONSerialization dataWithJSONObject:record options:0 error:NULL];
    NSString *fields = [[[NSString alloc] initWithData:recorded encoding:NSUTF8StringEncoding] autorelease];
    sp_event_cids(SP_CLASS_INPUT, SP_EVENT_INFO, "native.input.report", cid.UTF8String ?: "", fields.UTF8String);
    if (self.closed || !self.event) return;
    self.event(self.context, report.UTF8String);
}

// Stores one event of the input class with the correlation identifier of the input being processed.
- (void)emitInput:(const char *)name fields:(NSString *)fields {
    NSString *cid = [self currentCid];
    // events: native.input.key_down, native.input.callback
    sp_event_cids(SP_CLASS_INPUT, SP_EVENT_INFO, name, cid.UTF8String ?: "", fields.UTF8String);
}

- (BOOL)rejectCallbackAfterInputFailure:(NSString *)call fields:(NSString *)fields before:(NSString *)before {
    if (!self.inputFailureReason) return NO; // silent: NO means the input scope is still valid and the caller should continue.
    NSString *prefix = fields.length ? [fields stringByAppendingString:@","] : @"";
    NSString *record = [NSString stringWithFormat:
        @"%@\"dropped\":\"input scope already failed\",\"failure\":\"%@\"",
        prefix, [self jsonEscapedString:self.inputFailureReason]];
    [self logInput:call fields:record before:before];
    return YES;
}

// Reports the requested display frame with the refresh rate of the screen that shows the window at that frame, or null when the
// window is on no screen. The frame is no input, so it carries no correlation identifier and no input record.
- (void)reportFrame {
    if (self.closed || !self.event) return;
    NSScreen *screen = self.window.screen;
    NSString *report = screen
        ? [NSString stringWithFormat:@"{\"type\":\"frame\",\"refreshRate\":%ld}", (long)screen.maximumFramesPerSecond]
        : @"{\"type\":\"frame\",\"refreshRate\":null}";
    self.event(self.context, report.UTF8String);
}

// Records a report to the page as the event `native.input.report`, and sends it with the correlation identifier of the input
// as the member `cids`. A report that is dropped is recorded as dropped.
- (void)report:(const char *)json {
    NSString *cid = [self currentCid];
    self.reports++;
    NSString *text = @(json);
    if (self.activeCid && self.inputActions && self.inputErrors) {
        NSData *data = [text dataUsingEncoding:NSUTF8StringEncoding];
        NSError *parseError = nil;
        NSDictionary *value = [NSJSONSerialization JSONObjectWithData:data options:0 error:&parseError];
        if (parseError) {
            NSString *reason = [NSString stringWithFormat:@"native input report is invalid JSON: %@", parseError.localizedDescription];
            sp_log_error("input transaction", reason.UTF8String);
            [self.inputErrors addObject:@{ @"reason": reason }];
            if (!self.inputFailureReason) self.inputFailureReason = reason;
            return;
        }
        NSString *type = [value isKindOfClass:NSDictionary.class] ? value[@"type"] : nil;
        if ([type isEqual:@"compose"]) {
            NSMutableDictionary *snapshot = [value mutableCopy];
            [snapshot removeObjectForKey:@"type"];
            [snapshot removeObjectForKey:@"cids"];
            self.inputPreedit = [snapshot autorelease];
            return;
        }
        if ([type isEqual:@"insert"]) {
            NSDictionary *snapshot = value[@"preedit"];
            if ([snapshot isKindOfClass:NSDictionary.class]) self.inputPreedit = snapshot;
            NSMutableDictionary *action = [value mutableCopy];
            [action removeObjectForKey:@"type"];
            [action removeObjectForKey:@"cids"];
            [action removeObjectForKey:@"preedit"];
            [action setObject:type forKey:@"type"];
            [self.inputActions addObject:action];
            [action release];
            return;
        }
        if ([type isEqual:@"error"]) {
            NSString *reason = value[@"reason"] ?: @"input callback failed";
            [self.inputErrors addObject:@{ @"reason": reason }];
            if (!self.inputFailureReason) self.inputFailureReason = reason;
            return;
        }
        if ([type isEqual:@"key"] || [type isEqual:@"command"] || [type isEqual:@"focus"]) {
            NSMutableDictionary *action = [value mutableCopy];
            [action removeObjectForKey:@"type"];
            [action removeObjectForKey:@"cids"];
            [action setObject:type forKey:@"type"];
            [self.inputActions addObject:action];
            [action release];
            return;
        }
        sp_log_error("input transaction", [NSString stringWithFormat:@"unsupported report type %@ in input scope",
            type ?: @"<invalid JSON>"].UTF8String);
        NSString *reason = @"native input scope emitted an unsupported report";
        [self.inputErrors addObject:@{ @"reason": reason }];
        if (!self.inputFailureReason) self.inputFailureReason = reason;
        return;
    }
    [self deliverReport:text cid:cid];
}

// Records a failure of the input as the event `native.record.error` with the correlation identifier of the input, so the
// chain of the input ends at the error (docs/spec/logging.md#catalog), and reports the reason to the page as an error.
- (void)failInput:(NSString *)reason where:(const char *)where text:(NSString *)text {
    NSString *cid = [self currentCid];
    NSData *recorded = [NSJSONSerialization dataWithJSONObject:@{ @"where": @(where), @"text": text } options:0 error:NULL];
    NSString *fields = [[[NSString alloc] initWithData:recorded encoding:NSUTF8StringEncoding] autorelease];
    sp_event_cids(SP_CLASS_LIFECYCLE, SP_EVENT_ERROR, "native.record.error", cid.UTF8String ?: "", fields.UTF8String);
    NSData *data = [NSJSONSerialization dataWithJSONObject:@{ @"type": @"error", @"reason": reason } options:0 error:NULL];
    [self report:[[[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding] autorelease].UTF8String];
}

- (void)reject:(NSString *)reason {
    self.presentationError = reason;
    [self failInput:reason where:"image region" text:[NSString stringWithFormat:@"%@ (state %@)", reason, [self inputState]]];
}

- (BOOL)becomeFirstResponder {
    BOOL opened = [self enterInput];
    BOOL result = NO;
    @try {
        result = [self handleBecomeFirstResponder];
    } @finally {
        [self leaveInput:opened];
    }
    return result;
}

- (BOOL)handleBecomeFirstResponder {
    NSString *before = [self inputState];
    BOOL result = [super becomeFirstResponder];
    [self logInput:@"becomeFirstResponder" fields:[NSString stringWithFormat:@"\"result\":%@", result ? @"true" : @"false"] before:before];
    if (result && !self.hasFocus) {
        self.hasFocus = YES;
        [self reportFocusState];
    }
    return result;
}

- (BOOL)resignFirstResponder {
    BOOL opened = [self enterInput];
    BOOL result = NO;
    @try {
        result = [self handleResignFirstResponder];
    } @finally {
        [self leaveInput:opened];
    }
    return result;
}

// Takes back the first responder that the press passthrough gave the page web view while this region kept its focus. It runs in
// the main queue turn after the resignation, and earlier when the focus command of the page arrives before that turn.
- (BOOL)takeBackPassthroughResponder {
    if (self.closed || !self.window || self.window.firstResponder == self || !self.hasFocus) return NO; // silent: a closed or detached region, a region that holds the responder or a region without focus has no responder to take back, and sp_region_focus then gives the keyboard through the surface
    return [self.window makeFirstResponder:self];
}

- (BOOL)handleResignFirstResponder {
    NSString *before = [self inputState];
    [self commitPending];
    BOOL result = [super resignFirstResponder];
    [self logInput:@"resignFirstResponder" fields:[NSString stringWithFormat:@"\"result\":%@", result ? @"true" : @"false"] before:before];
    if (result && self.hasFocus) {
        SPImageRegion *pressed = spRegionUnderPress(self);
        if (pressed == self) {
            // While the press passthrough makes the webview the first responder, no focus report is sent. Without a
            // report, the focus
            // command of the page also believes focus is already there and returns as a no-op, so this view takes the
            // responder back
            // itself. It runs right after the same event handling so that keyboard input is not delivered to the
            // page.
            dispatch_async(dispatch_get_main_queue(), ^{ [self takeBackPassthroughResponder]; });
            return result;
        }
        if (pressed != nil) {
            // The press is inside another image region, so the focus moves for real from this region to that region.
            // It reports the loss and hands the responder to the pressed region. If a window remains whose responder
            // is
            // the page webview, the page gets keyboard focus and focus fires again on the address bar that is the
            // activeElement
            // (V5-114). It hands over right after the same event handling.
            self.hasFocus = NO;
            [self reportFocusState];
            dispatch_async(dispatch_get_main_queue(), ^{
                if (!pressed.closed && pressed.window && pressed.window.firstResponder != (NSResponder *)pressed) {
                    [pressed.window makeFirstResponder:(NSResponder *)pressed];
                }
            });
            return result;
        }
        self.hasFocus = NO;
        [self reportFocusState];
    }
    return result;
}

// A key is one input: the layer that first sees it assigns its correlation identifier, and every callback of the input method
// and every report that the key causes carries it (docs/spec/logging.md#correlation-identifier).
- (void)keyDown:(NSEvent *)event {
    BOOL opened = [self enterInput];
    [self handleKeyDown:event];
    [self leaveInput:opened];
}

- (void)handleKeyDown:(NSEvent *)event {
    // The event holds the whole key: the key code, the characters with and without the modifiers, the modifier flags,
    // the repeat flag and the time of the key, and the state of the input document.
    NSString *state = [self inputState];
    [self emitInput:"native.input.key_down" fields:[NSString stringWithFormat:
        @"{\"keyCode\":%hu,\"characters\":\"%@\",\"charactersIgnoringModifiers\":\"%@\",\"modifierFlags\":%lu,\"isARepeat\":%@,\"timestamp\":%.6f,\"before\":%@,\"after\":%@}",
        event.keyCode, [self jsonEscapedString:event.characters ?: @""],
        [self jsonEscapedString:event.charactersIgnoringModifiers ?: @""], (unsigned long)event.modifierFlags,
        event.isARepeat ? @"true" : @"false", event.timestamp, state, state]];
    // A Command combination is not reported but handed to the menu.
    if (event.modifierFlags & NSEventModifierFlagCommand) {
        [super keyDown:event];
        return;
    }

    // A marked buffer remains owned by this client until the input method commits or cancels it.
    if ([self hasMarkedText]) {
        [self passToInputMethod:event];
        return;
    }

    // Checks whether the key is a special key or a Ctrl/Option combination.
    NSString *characters = event.charactersIgnoringModifiers;
    if (characters.length == 0) {
        [super keyDown:event];
        return;
    }

    unichar ch = [characters characterAtIndex:0];
    NSEventModifierFlags flags = event.modifierFlags;
    BOOL hasCtrlOrOption = (flags & NSEventModifierFlagControl) || (flags & NSEventModifierFlagOption);

    NSString *keypad = keypadKeyName(event.keyCode);
    if (keypad) {
        NSString *json = [NSString stringWithFormat:@"{\"type\":\"key\",\"key\":\"%@\",\"shift\":%s,\"alt\":%s,\"ctrl\":%s}",
            keypad,
            (flags & NSEventModifierFlagShift) ? "true" : "false",
            (flags & NSEventModifierFlagOption) ? "true" : "false",
            (flags & NSEventModifierFlagControl) ? "true" : "false"];
        [self commitPending];
        [self report:json.UTF8String];
        return;
    }

    // Special key decision: function keys and specific character codes
    BOOL isSpecialKey = NO;
    NSString *keyName = nil;

    // Function keys
    if (ch == NSUpArrowFunctionKey) {
        isSpecialKey = YES;
        keyName = @"Up";
    } else if (ch == NSDownArrowFunctionKey) {
        isSpecialKey = YES;
        keyName = @"Down";
    } else if (ch == NSLeftArrowFunctionKey) {
        isSpecialKey = YES;
        keyName = @"Left";
    } else if (ch == NSRightArrowFunctionKey) {
        isSpecialKey = YES;
        keyName = @"Right";
    } else if (ch == NSHomeFunctionKey) {
        isSpecialKey = YES;
        keyName = @"Home";
    } else if (ch == NSEndFunctionKey) {
        isSpecialKey = YES;
        keyName = @"End";
    } else if (ch == NSPageUpFunctionKey) {
        isSpecialKey = YES;
        keyName = @"PageUp";
    } else if (ch == NSPageDownFunctionKey) {
        isSpecialKey = YES;
        keyName = @"PageDown";
    } else if (ch == NSDeleteFunctionKey) {  // forward delete
        isSpecialKey = YES;
        keyName = @"Delete";
    } else if (ch == NSInsertFunctionKey) {
        isSpecialKey = YES;
        keyName = @"Insert";
    } else if (ch >= NSF1FunctionKey && ch <= NSF12FunctionKey) {
        isSpecialKey = YES;
        NSUInteger fNum = ch - NSF1FunctionKey + 1;
        keyName = [NSString stringWithFormat:@"F%lu", (unsigned long)fNum];
    }
    // Specific characters
    else if (ch == '\r' || ch == NSEnterCharacter) {
        isSpecialKey = YES;
        keyName = @"Enter";
    } else if (ch == '\t') {
        isSpecialKey = YES;
        keyName = @"Tab";
    } else if (ch == NSBackTabCharacter) {
        isSpecialKey = YES;
        keyName = @"Tab";
    } else if (ch == 0x7f) {  // Backspace
        isSpecialKey = YES;
        keyName = @"Backspace";
    } else if (ch == 0x1b) {  // Escape
        isSpecialKey = YES;
        keyName = @"Escape";
    }

    // A special key or a Ctrl/Option combination reports a key event.
    if (isSpecialKey || hasCtrlOrOption) {
        BOOL shift = (flags & NSEventModifierFlagShift) != 0;
        BOOL alt = (flags & NSEventModifierFlagOption) != 0;
        BOOL ctrl = (flags & NSEventModifierFlagControl) != 0;

        // BackTab is reported as shift:true.
        if (ch == NSBackTabCharacter) {
            shift = YES;
        }

        NSString *json;
        if (isSpecialKey) {
            json = [NSString stringWithFormat:@"{\"type\":\"key\",\"key\":\"%@\",\"shift\":%s,\"alt\":%s,\"ctrl\":%s}",
                keyName,
                shift ? "true" : "false",
                alt ? "true" : "false",
                ctrl ? "true" : "false"];
        } else {
            // Ctrl/Option combination character
            NSString *keyCharacter = (flags & NSEventModifierFlagControl)
                ? controlCharacterForANSIKeyCode(event.keyCode)
                : nil;
            if ((flags & NSEventModifierFlagControl) && keyCharacter.length == 0) {
                NSString *reason = [NSString stringWithFormat:
                    @"unsupported Ctrl character: native keyCode=%hu, character=U+%04X",
                    event.keyCode, ch];
                [self failInput:reason where:"image region" text:reason];
                return;
            }
            unichar reportedCharacter = keyCharacter.length > 0 ? [keyCharacter characterAtIndex:0] : ch;
            NSString *textChar = [[NSString stringWithCharacters:&reportedCharacter length:1] stringByReplacingOccurrencesOfString:@"\\" withString:@"\\\\"];
            textChar = [textChar stringByReplacingOccurrencesOfString:@"\"" withString:@"\\\""];
            json = [NSString stringWithFormat:@"{\"type\":\"key\",\"key\":\"Char\",\"text\":\"%@\",\"shift\":%s,\"alt\":%s,\"ctrl\":%s}",
                textChar,
                shift ? "true" : "false",
                alt ? "true" : "false",
                ctrl ? "true" : "false"];
        }
        [self commitPending];
        [self report:json.UTF8String];
        return;
    }

    // A normal character is passed to the input method.
    [self passToInputMethod:event];
}

// The input method answers only the key window of the active application. After the application has been activated once,
// the input context receives a key sent to another window but inserts no character, so no answer is reported as an error.
// A virtual key window passes no key to it (docs/spec/exposure.md#virtual-key-window).
- (void)passToInputMethod:(NSEvent *)event {
    if (sp_input_virtual_is(self.window)) {
        [self typeInVirtualKeyWindow:event];
        return;
    }
    NSUInteger before = self.reports;
    [self interpretKeyEvents:@[event]];
    if (self.reports == before && !(sp_input_virtual_real_active() && sp_input_virtual_real_key((__bridge void *)self.window))) {
        NSString *reason = [NSString stringWithFormat:
            @"input method did not answer native keyCode=%hu outside the key window of the active application",
            event.keyCode];
        [self failInput:reason where:"input method" text:[NSString stringWithFormat:@"%@: state %@", reason, [self inputState]]];
    }
}

// The input source that types a key of the virtual key window: the current keyboard input source of the system, which the
// region does not change. The caller releases it.
- (TISInputSourceRef)copyVirtualInputSource {
    return TISCopyCurrentKeyboardInputSource();
}

// Types a character key of the virtual key window, whose application the system does not hold as active, so that the input
// method does not answer it (docs/spec/exposure.md#virtual-key-window). A key whose text the caller stated types that text. Any
// other key types what the keyboard layout of the current input source makes of it, with the dead key state of that layout; an
// input method composes only in the key window of the active application, so its key is refused with the source named.
- (void)typeInVirtualKeyWindow:(NSEvent *)event {
    NSString *before = [self inputState];
    if (CGEventGetIntegerValueField(event.CGEvent, kCGEventSourceUserData) == SP_INPUT_STATED_TEXT) {
        self.virtualDeadKeyState = 0;
        [self logInput:@"virtualKeyText" fields:[NSString stringWithFormat:@"\"source\":\"stated\",\"text\":\"%@\"",
            [self jsonEscapedString:event.characters ?: @""]] before:before];
        [self handleInsertText:event.characters ?: @"" replacementRange:NSMakeRange(NSNotFound, 0)];
        return;
    }
    TISInputSourceRef source = [self copyVirtualInputSource];
    NSString *identifier = source ? (NSString *)TISGetInputSourceProperty(source, kTISPropertyInputSourceID) : nil;
    NSString *type = source ? (NSString *)TISGetInputSourceProperty(source, kTISPropertyInputSourceType) : nil;
    CFDataRef layout = source && [type isEqual:(NSString *)kTISTypeKeyboardLayout]
        ? (CFDataRef)TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData) : NULL;
    NSString *name = [[identifier copy] autorelease] ?: @"none";
    NSString *refusal = nil;
    UniChar typed[8];
    UniCharCount length = 0;
    if (!layout) {
        refusal = [NSString stringWithFormat:@"the input source %@ is not a keyboard layout: an input method composes only in "
            @"the key window of the active application, and a virtual key window types with a keyboard layout or stated text", name];
    } else {
        UInt32 modifiers = 0;
        NSEventModifierFlags flags = event.modifierFlags;
        if (flags & NSEventModifierFlagShift) modifiers |= shiftKey;
        if (flags & NSEventModifierFlagCapsLock) modifiers |= alphaLock;
        UInt32 deadKeyState = self.virtualDeadKeyState;
        OSStatus status = UCKeyTranslate((const UCKeyboardLayout *)CFDataGetBytePtr(layout), event.keyCode, kUCKeyActionDown,
            (modifiers >> 8) & 0xFF, LMGetKbdType(), 0, &deadKeyState, sizeof typed / sizeof typed[0], &length, typed);
        if (status != noErr) {
            refusal = [NSString stringWithFormat:@"the keyboard layout %@ did not translate native keyCode=%hu (status %d)",
                name, event.keyCode, (int)status];
        } else {
            self.virtualDeadKeyState = deadKeyState;
        }
    }
    if (source) CFRelease(source);
    if (refusal) {
        [self failInput:refusal where:"input method" text:[NSString stringWithFormat:@"%@: state %@", refusal, before]];
        return;
    }
    NSString *text = [NSString stringWithCharacters:typed length:length];
    [self logInput:@"virtualKeyText" fields:[NSString stringWithFormat:
        @"\"source\":\"%@\",\"text\":\"%@\",\"deadKey\":%s", [self jsonEscapedString:name],
        [self jsonEscapedString:text], length == 0 && self.virtualDeadKeyState != 0 ? "true" : "false"] before:before];
    // A dead key types nothing until the key that completes it.
    if (length > 0) [self handleInsertText:text replacementRange:NSMakeRange(NSNotFound, 0)];
}

- (void)doCommandBySelector:(SEL)selector {
    BOOL opened = [self enterInput];
    [self handleCommand:selector];
    [self leaveInput:opened];
}

- (void)handleCommand:(SEL)selector {
    if (self.inputFailureReason) {
        NSString *fields = [NSString stringWithFormat:@"\"selector\":\"%@\"",
            [self jsonEscapedString:NSStringFromSelector(selector)]];
        [self rejectCallbackAfterInputFailure:@"doCommandBySelector" fields:fields before:[self inputState]];
        return;
    }
    // A noop: command is dropped below, and the record says so.
    BOOL dropped = selector == @selector(noop:);
    [self logInput:@"doCommandBySelector" fields:[NSString stringWithFormat:@"\"selector\":\"%@\"%@",
        [self jsonEscapedString:NSStringFromSelector(selector)], dropped ? @",\"dropped\":\"noop\"" : @""] before:nil];
    // The standard key bindings of AppKit send noop: for input that performs no action.
    // Passing it to the sidecar would make a selector that is not a key input a sidecar error.
    if (selector == @selector(noop:)) return;
    // NSTextInputClient commands are part of the input stream. Discarding them would lose IME actions
    // such as cancel, delete, and accept.
    [self commitPending];
    NSString *name = NSStringFromSelector(selector);
    NSString *json = [NSString stringWithFormat:@"{\"type\":\"command\",\"selector\":\"%@\"}",
        [self jsonEscapedString:name]];
    [self report:json.UTF8String];
}

// The client owns only the current marked text. A commit emits the resolved replacement once and clears that buffer;
// terminal output, including previously committed text, is not an editable client document.
- (void)insertText:(id)string replacementRange:(NSRange)range {
    BOOL opened = [self enterInput];
    [self handleInsertText:string replacementRange:range];
    [self leaveInput:opened];
}

- (void)handleInsertText:(id)string replacementRange:(NSRange)range {
    BOOL attributed = [string isKindOfClass:NSAttributedString.class];
    NSString *text = attributed ? [(NSAttributedString *)string string]
        : ([string isKindOfClass:NSString.class] ? (NSString *)string : nil);
    NSString *before = [self inputState];
    NSString *fields = [NSString stringWithFormat:@"\"text\":%@,\"attributed\":%@,\"replacementRange\":%@",
        text ? [NSString stringWithFormat:@"\"%@\"", [self jsonEscapedString:text]] : @"null",
        attributed ? @"true" : @"false", [self jsonRange:range]];
    if ([self rejectCallbackAfterInputFailure:@"insertText" fields:fields before:before]) return;
    if (!text) {
        [self logInput:@"insertText" fields:[fields stringByAppendingString:@",\"dropped\":\"not text\""] before:before];
        return;
    }
    if (range.location != NSNotFound && !inputRangeFitsLength(range, self.markedTextBuffer.length)) {
        NSString *reason = [NSString stringWithFormat:@"replacement range %@ is outside the marked buffer of length %lu",
            [self jsonRange:range], (unsigned long)self.markedTextBuffer.length];
        [self failInput:reason where:"input method" text:[NSString stringWithFormat:
            @"%@: text \"%@\" replacement %@ state %@", reason, [self jsonEscapedString:text],
            [self jsonRange:range], [self inputState]]];
        [self logInput:@"insertText" fields:[fields stringByAppendingFormat:
            @",\"dropped\":\"invalid replacement range\",\"reason\":\"%@\"", [self jsonEscapedString:reason]] before:before];
        return;
    }
    NSString *committed = text;
    if (range.location != NSNotFound) {
        NSMutableString *replacement = [NSMutableString stringWithString:self.markedTextBuffer.string];
        [replacement replaceCharactersInRange:range withString:text];
        committed = replacement;
    }
    self.markedTextBuffer = [[[NSMutableAttributedString alloc] initWithString:@""] autorelease];
    self.inputSelection = NSMakeRange(0, 0);
    [self reportInsert:committed];
    [self logInput:@"insertText" fields:fields before:before];
}

- (void)setMarkedText:(id)string selectedRange:(NSRange)selectedRange replacementRange:(NSRange)replacementRange {
    BOOL opened = [self enterInput];
    [self handleSetMarkedText:string selectedRange:selectedRange replacementRange:replacementRange];
    [self leaveInput:opened];
}

- (void)handleSetMarkedText:(id)string selectedRange:(NSRange)selectedRange replacementRange:(NSRange)replacementRange {
    BOOL attributed = [string isKindOfClass:NSAttributedString.class];
    NSString *text = attributed ? [(NSAttributedString *)string string]
        : ([string isKindOfClass:NSString.class] ? (NSString *)string : nil);
    NSString *before = [self inputState];
    NSString *fields = [NSString stringWithFormat:
        @"\"text\":%@,\"attributed\":%@,\"selectedRange\":%@,\"replacementRange\":%@",
        text ? [NSString stringWithFormat:@"\"%@\"", [self jsonEscapedString:text]] : @"null",
        attributed ? @"true" : @"false", [self jsonRange:selectedRange], [self jsonRange:replacementRange]];
    if ([self rejectCallbackAfterInputFailure:@"setMarkedText" fields:fields before:before]) return;
    if (!text) {
        [self logInput:@"setMarkedText" fields:[fields stringByAppendingString:@",\"dropped\":\"not text\""] before:before];
        return;
    }
    if (text.length == 0) {
        self.markedTextBuffer = [[[NSMutableAttributedString alloc] initWithString:@""] autorelease];
        self.inputSelection = NSMakeRange(0, 0);
        [self reportPreedit];
        [self logInput:@"setMarkedText" fields:fields before:before];
        return;
    }
    BOOL selectedValid = selectedRange.location == NSNotFound
        ? selectedRange.length == 0 : inputRangeFitsLength(selectedRange, text.length);
    if (!selectedValid) {
        NSString *reason = [NSString stringWithFormat:@"selected range %@ is outside marked text of length %lu",
            [self jsonRange:selectedRange], (unsigned long)text.length];
        [self failInput:reason where:"input method" text:[NSString stringWithFormat:
            @"%@: text \"%@\" selected %@ state %@", reason, [self jsonEscapedString:text],
            [self jsonRange:selectedRange], [self inputState]]];
        [self logInput:@"setMarkedText" fields:[fields stringByAppendingFormat:
            @",\"dropped\":\"invalid selected range\",\"reason\":\"%@\"", [self jsonEscapedString:reason]] before:before];
        return;
    }
    BOOL replacementValid = replacementRange.location == NSNotFound
        || inputRangeFitsLength(replacementRange, self.markedTextBuffer.length);
    if (!replacementValid) {
        NSString *reason = [NSString stringWithFormat:@"replacement range %@ is outside marked buffer of length %lu",
            [self jsonRange:replacementRange], (unsigned long)self.markedTextBuffer.length];
        [self failInput:reason where:"input method" text:[NSString stringWithFormat:
            @"%@: text \"%@\" replacement %@ state %@", reason, [self jsonEscapedString:text],
            [self jsonRange:replacementRange], [self inputState]]];
        [self logInput:@"setMarkedText" fields:[fields stringByAppendingFormat:
            @",\"dropped\":\"unsupported replacement range\",\"reason\":\"%@\"", [self jsonEscapedString:reason]] before:before];
        return;
    }
    NSMutableString *replacement = [NSMutableString stringWithString:self.markedTextBuffer.string];
    NSUInteger insertionLocation = replacementRange.location == NSNotFound ? 0 : replacementRange.location;
    NSRange mutationRange = replacementRange.location == NSNotFound
        ? NSMakeRange(0, replacement.length) : replacementRange;
    [replacement replaceCharactersInRange:mutationRange withString:text];
    self.markedTextBuffer = [[[NSMutableAttributedString alloc] initWithString:replacement] autorelease];
    self.inputSelection = selectedRange.location == NSNotFound
        ? NSMakeRange(NSNotFound, 0) : NSMakeRange(insertionLocation + selectedRange.location, selectedRange.length);
    [self reportPreedit];
    [self logInput:@"setMarkedText" fields:fields before:before];
}

- (void)unmarkText {
    BOOL opened = [self enterInput];
    NSString *before = [self inputState];
    if (![self rejectCallbackAfterInputFailure:@"unmarkText" fields:@"" before:before]) {
        NSString *committed = [[self.markedTextBuffer.string copy] autorelease];
        self.markedTextBuffer = [[[NSMutableAttributedString alloc] initWithString:@""] autorelease];
        self.inputSelection = NSMakeRange(0, 0);
        if (committed.length) [self reportInsert:committed];
        else [self reportPreedit];
        [self logInput:@"unmarkText" fields:@"" before:before];
    }
    [self leaveInput:opened];
}

- (BOOL)hasMarkedText {
    BOOL marked = self.markedTextBuffer.length > 0;
    [self logQuery:@"hasMarkedText" fields:^NSString * { return [NSString stringWithFormat:@"\"answer\":%@", marked ? @"true" : @"false"]; }];
    return marked;
}

- (NSRange)markedRange {
    NSRange range = self.markedTextBuffer.length ? NSMakeRange(0, self.markedTextBuffer.length) : NSMakeRange(NSNotFound, 0);
    [self logQuery:@"markedRange" fields:^NSString * { return [NSString stringWithFormat:@"\"answer\":%@", [self jsonRange:range]]; }];
    return range;
}

- (NSRange)selectedRange {
    NSRange range = self.inputSelection;
    [self logQuery:@"selectedRange" fields:^NSString * { return [NSString stringWithFormat:@"\"answer\":%@", [self jsonRange:range]]; }];
    return range;
}

- (NSArray<NSAttributedStringKey> *)validAttributesForMarkedText {
    return @[];
}

- (NSAttributedString *)attributedSubstringForProposedRange:(NSRange)range actualRange:(NSRangePointer)actualRange {
    if (!inputRangeFitsLength(range, self.markedTextBuffer.length)) {
        if (actualRange) *actualRange = NSMakeRange(NSNotFound, 0);
        return nil;
    }
    if (actualRange) *actualRange = range;
    return [[[NSAttributedString alloc] initWithAttributedString:
        [self.markedTextBuffer attributedSubstringFromRange:range]] autorelease];
}

- (NSString *)preeditSnapshotJSON:(BOOL *)changedOut {
    NSString *preedit = self.markedTextBuffer.string;
    BOOL hasMarkedText = preedit.length > 0;
    NSRange localMarked = hasMarkedText ? NSMakeRange(0, preedit.length) : NSMakeRange(NSNotFound, 0);
    NSRange selected = self.inputSelection;
    BOOL selectedValid = selected.location == NSNotFound
        ? selected.length == 0 : inputRangeFitsLength(selected, preedit.length);
    if (!selectedValid) {
        NSString *reason = [NSString stringWithFormat:@"selected range %@ is outside marked text of length %lu",
            [self jsonRange:selected], (unsigned long)preedit.length];
        [self failInput:reason where:"composition range" text:[NSString stringWithFormat:@"%@ (state %@)", reason, [self inputState]]];
        return nil;
    }
    NSRange localSelected = selected;
    BOOL changed = !self.hasReportedCompositionState
        || ![preedit isEqualToString:self.reportedPreedit]
        || hasMarkedText != self.reportedHasMarkedText
        || !NSEqualRanges(localMarked, self.reportedMarkedRange)
        || !NSEqualRanges(localSelected, self.reportedSelectedRange);
    if (changedOut) *changedOut = changed;
    self.reportedPreedit = preedit;
    self.hasReportedCompositionState = YES;
    self.reportedHasMarkedText = hasMarkedText;
    self.reportedMarkedRange = localMarked;
    self.reportedSelectedRange = localSelected;
    [self logInput:@"reportPreedit" fields:[NSString stringWithFormat:@"\"preedit\":\"%@\",\"changed\":%@",
        [self jsonEscapedString:preedit], changed ? @"true" : @"false"] before:nil];
    NSString *snapshot = [NSString stringWithFormat:@"{\"text\":\"%@\",\"markedRange\":%@,\"selectedRange\":%@,\"replacementRange\":null,\"attributed\":false}",
        [self jsonEscapedString:preedit], [self jsonRange:localMarked], [self jsonRange:localSelected]];
    self.lastValidPreeditJSON = snapshot;
    return snapshot;
}

- (void)reportPreedit {
    BOOL opened = [self enterInput];
    @try {
        [self handleReportPreedit];
    } @finally {
        [self leaveInput:opened];
    }
}

- (void)handleReportPreedit {
    BOOL changed = NO;
    NSString *snapshot = [self preeditSnapshotJSON:&changed];
    if (!snapshot || !changed) return;
    NSString *json = [NSString stringWithFormat:@"{\"type\":\"compose\",\"text\":\"%@\",\"markedRange\":%@,\"selectedRange\":%@,\"replacementRange\":null,\"attributed\":false}",
        [self jsonEscapedString:self.reportedPreedit], [self jsonRange:self.reportedMarkedRange],
        [self jsonRange:self.reportedSelectedRange]];
    [self report:json.UTF8String];
}

- (void)reportInsert:(NSString *)text {
    BOOL changed = NO;
    NSString *snapshot = [self preeditSnapshotJSON:&changed];
    if (!snapshot) return;
    NSString *json = [NSString stringWithFormat:@"{\"type\":\"insert\",\"text\":\"%@\",\"replacementRange\":null,\"attributed\":false,\"preedit\":%@}",
        [self jsonEscapedString:text], snapshot];
    [self report:json.UTF8String];
}

// Finalizes pending input before a command, focus transition, source change, or close. The input context may call
// unmarkText during a commit; the empty buffer prevents a duplicate action.
- (void)commitPending {
    NSString *pending = [[self.markedTextBuffer.string copy] autorelease];
    if (pending.length == 0) {
        [self logInput:@"commitPending" fields:@"\"committed\":false" before:nil];
        return;
    }
    self.markedTextBuffer = [[[NSMutableAttributedString alloc] initWithString:@""] autorelease];
    self.inputSelection = NSMakeRange(0, 0);
    [self reportInsert:pending];
    [self logInput:@"commitPending" fields:@"\"committed\":true" before:nil];
}

- (void)inputSourceChanged:(NSNotification *)notification {
    sp_observe_delivered("image_region.input_source");
    // The change itself is the event `native.input.source_changed` of the activity observers; this region only reacts to it.
    if (notification.object == self.inputContext) {
        BOOL opened = [self enterInput];
        [self commitPending];
        [self leaveInput:opened];
    }
}

// One query of the input method as the event `native.input.query` at the level debug: the name of the query, its arguments
// and its answer (fields builds `"name":value,…`). The queries arrive while a syllable is composed, so they are not records of
// the state of the document. The gate is asked first: the fields of an event that the policy does not store are not built, and the
// gate counts the query.
- (void)logQuery:(NSString *)call fields:(NSString * (^)(void))fields {
    if (!sp_event_gate(SP_CLASS_INPUT, SP_EVENT_DEBUG)) return;
    NSString *arguments = fields();
    NSString *json = [NSString stringWithFormat:@"{\"call\":\"%@\",%@\"focus\":%@}", call,
        arguments.length ? [arguments stringByAppendingString:@","] : @"", self.hasFocus ? @"true" : @"false"];
    sp_event(SP_CLASS_INPUT, SP_EVENT_DEBUG, "native.input.query", json.UTF8String);
}

- (NSRect)firstRectForCharacterRange:(NSRange)range actualRange:(NSRangePointer)actualRange {
    if (actualRange) *actualRange = NSMakeRange(NSNotFound, 0);

    NSWindow *window = self.window;
    NSRect answer = NSZeroRect;
    if (window) {
        NSRect caretRect = NSMakeRect(self.caretPos.x, self.caretPos.y,
            self.caretWidth, self.caretHeight);
        NSRect converted = [self convertRect:caretRect toView:window.contentView];
        answer = [window convertRectToScreen:converted];
    }
    [self logQuery:@"firstRectForCharacterRange" fields:^NSString * {
        return [NSString stringWithFormat:@"\"range\":%@,\"answer\":{\"x\":%.1f,\"y\":%.1f,\"width\":%.1f,\"height\":%.1f}", [self jsonRange:range],
            answer.origin.x, answer.origin.y, answer.size.width, answer.size.height];
    }];
    return answer;
}

- (NSUInteger)characterIndexForPoint:(NSPoint)point {
    [self logQuery:@"characterIndexForPoint" fields:^NSString * { return [NSString stringWithFormat:@"\"x\":%.1f,\"y\":%.1f,\"answer\":null", point.x, point.y]; }];
    return NSNotFound;
}

- (NSString *)jsonRange:(NSRange)range {
    if (range.location == NSNotFound) return @"null";
    return [NSString stringWithFormat:@"{\"location\":%lu,\"length\":%lu}",
        (unsigned long)range.location, (unsigned long)range.length];
}

- (NSString *)jsonEscapedString:(NSString *)string {
    NSMutableString *escaped = [[[NSMutableString alloc] init] autorelease];
    for (NSUInteger i = 0; i < string.length; i++) {
        unichar ch = [string characterAtIndex:i];
        switch (ch) {
            case '"': [escaped appendString:@"\\\""]; break;
            case '\\': [escaped appendString:@"\\\\"]; break;
            case '\n': [escaped appendString:@"\\n"]; break;
            case '\r': [escaped appendString:@"\\r"]; break;
            case '\t': [escaped appendString:@"\\t"]; break;
            default:
                if (ch < 0x20 || ch >= 0x7F) {
                    [escaped appendFormat:@"\\u%04x", ch];
                } else {
                    [escaped appendFormat:@"%c", (char)ch];
                }
        }
    }
    return escaped;
}

// The state of the marked buffer, its selection, the selected input source and focus. Every input record includes this
// state so callback behavior can be diagnosed from the trace.
- (NSString *)inputState {
    NSString *source = self.inputContext.selectedKeyboardInputSource;
    return [NSString stringWithFormat:
        @"{\"markedText\":\"%@\",\"marked\":%@,\"selected\":%@,\"reportedPreedit\":\"%@\","
        @"\"source\":%@,\"focus\":%@,\"closed\":%@,\"reports\":%lu,\"active\":%@,\"keyWindow\":%@}",
        [self jsonEscapedString:self.markedTextBuffer.string],
        [self hasMarkedText] ? [self jsonRange:self.markedRange] : @"null", [self jsonRange:self.selectedRange],
        [self jsonEscapedString:self.reportedPreedit ?: @""],
        source ? [NSString stringWithFormat:@"\"%@\"", [self jsonEscapedString:source]] : @"null",
        self.hasFocus ? @"true" : @"false", self.closed ? @"true" : @"false", (unsigned long)self.reports,
        NSApp.isActive ? @"true" : @"false", self.window.isKeyWindow ? @"true" : @"false"];
}

// One record of a callback of the input method: its name, its arguments (fields is `"name":value,…` or empty), the
// state of the document before the call (before, or the state now when nil) and the state after it.
- (void)logInput:(NSString *)call fields:(NSString *)fields before:(NSString *)before {
    NSString *after = [self inputState];
    NSString *json = [NSString stringWithFormat:@"{\"call\":\"%@\",%@\"before\":%@,\"after\":%@}",
        call, fields.length ? [fields stringByAppendingString:@","] : @"", before ?: after, after];
    [self emitInput:"native.input.callback" fields:json];
}

- (NSAccessibilityRole)accessibilityRole {
    return NSAccessibilityTextAreaRole;
}

- (id)accessibilityValue {
    return self.accessibilityText ?: @"";
}

@end

static IOSurfaceRef lookupSurface(unsigned int surface_id) {
    return IOSurfaceLookup(surface_id);
}

// Releases every kept surface of the region.
static void dropKeptSurfaces(SPImageRegion *view) {
    for (int index = 0; index < SPKeptSurfaceCount; index++) {
        if (view->kept[index].surface) CFRelease(view->kept[index].surface);
        view->kept[index] = (SPKeptSurface){0};
    }
}

// The kept surface of the identifier and nonce, retained for the caller, or NULL when the region keeps none for this
// generation and raster revision.
static IOSurfaceRef takeKeptSurface(SPImageRegion *view, IOSurfaceID identifier, const unsigned char *nonce,
    uint64_t generation, uint64_t raster) {
    if (generation != view->keptGeneration || raster != view->keptRaster) return NULL;
    for (int index = 0; index < SPKeptSurfaceCount; index++) {
        SPKeptSurface *entry = &view->kept[index];
        if (entry->surface && entry->identifier == identifier && memcmp(entry->nonce, nonce, 16) == 0) {
            return (IOSurfaceRef)CFRetain(entry->surface);
        }
    }
    return NULL;
}

// Keeps the surface of an accepted frame: a frame of another generation or raster revision drops the kept surfaces of
// the earlier pool first, and the surface replaces the entry of its identifier, a free entry or the one presented
// least recently.
static void keepSurface(SPImageRegion *view, IOSurfaceRef surface, const unsigned char *nonce, uint64_t generation,
    uint64_t raster) {
    if (generation != view->keptGeneration || raster != view->keptRaster) {
        dropKeptSurfaces(view);
        view->keptGeneration = generation;
        view->keptRaster = raster;
    }
    IOSurfaceID identifier = IOSurfaceGetID(surface);
    SPKeptSurface *slot = NULL;
    for (int index = 0; !slot && index < SPKeptSurfaceCount; index++) {
        if (view->kept[index].surface && view->kept[index].identifier == identifier) slot = &view->kept[index];
    }
    for (int index = 0; !slot && index < SPKeptSurfaceCount; index++) {
        if (!view->kept[index].surface) slot = &view->kept[index];
    }
    if (!slot) {
        slot = &view->kept[0];
        for (int index = 1; index < SPKeptSurfaceCount; index++) {
            if (view->kept[index].presented < slot->presented) slot = &view->kept[index];
        }
    }
    CFRetain(surface);
    if (slot->surface) CFRelease(slot->surface);
    slot->surface = surface;
    slot->identifier = identifier;
    memcpy(slot->nonce, nonce, 16);
    slot->presented = view->presents;
}

// The color space that the kIOSurfaceColorSpace property of a frame declares, or NULL after the error that names the
// property and the type of its value is recorded.
static CGColorSpaceRef createDeclaredColorSpace(CFPropertyListRef properties) {
    CFStringRef error = NULL;
    CGColorSpaceRef colors = sp_declared_color_space_create(properties, &error);
    if (!colors) {
        sp_log_error("image region", ((NSString *)error).UTF8String);
        CFRelease(error);
    }
    return colors;
}

// Allocates the BGRA presentation storage shared by ordinary and diagnostic copies.
static IOSurfaceRef createPresentationSurface(size_t width, size_t height) {
    return IOSurfaceCreate((CFDictionaryRef)@{
        (id)kIOSurfaceWidth: @(width),
        (id)kIOSurfaceHeight: @(height),
        (id)kIOSurfaceBytesPerElement: @4,
        (id)kIOSurfacePixelFormat: @(kCVPixelFormatType_32BGRA),
    });
}

// Copies validated source pixels/color metadata, reusing only an available matching spare.
static IOSurfaceRef copyPresentation(SPImageRegion *view, IOSurfaceRef source, char *declaredColorSpaceName, size_t nameCapacity) {
    size_t width = IOSurfaceGetWidth(source);
    size_t height = IOSurfaceGetHeight(source);
    CFPropertyListRef colorProperties = IOSurfaceCopyValue(source, kIOSurfaceColorSpace);
    if (colorProperties) {
        CGColorSpaceRef colors = createDeclaredColorSpace(colorProperties);
        if (!colors) {
            CFRelease(colorProperties);
            return NULL;
        }
        CFStringRef name = CGColorSpaceGetName(colors);
        if (declaredColorSpaceName && nameCapacity &&
            (!name || !CFStringGetCString(name, declaredColorSpaceName, nameCapacity, kCFStringEncodingUTF8)))
            declaredColorSpaceName[0] = '\0';
        CGColorSpaceRelease(colors);
    }
    IOSurfaceRef copy = NULL;
    IOSurfaceRef spare = view.spare;
    if (spare && IOSurfaceGetWidth(spare) == width && IOSurfaceGetHeight(spare) == height && !IOSurfaceIsInUse(spare)) {
        copy = spare;
        view.spare = NULL;
    } else {
        copy = createPresentationSurface(width, height);
    }
    if (!copy) {
        if (colorProperties) CFRelease(colorProperties);
        return NULL;
    }
    if (colorProperties) {
        IOSurfaceSetValue(copy, kIOSurfaceColorSpace, colorProperties);
        CFRelease(colorProperties);
    } else {
        IOSurfaceRemoveValue(copy, kIOSurfaceColorSpace);
    }
    if (IOSurfaceLock(source, kIOSurfaceLockReadOnly, NULL) != kIOReturnSuccess) {
        CFRelease(copy);
        return NULL;
    }
    if (IOSurfaceLock(copy, 0, NULL) != kIOReturnSuccess) {
        IOSurfaceUnlock(source, kIOSurfaceLockReadOnly, NULL);
        CFRelease(copy);
        return NULL;
    }
    const char *from = IOSurfaceGetBaseAddress(source);
    char *to = IOSurfaceGetBaseAddress(copy);
    size_t fromRow = IOSurfaceGetBytesPerRow(source);
    size_t toRow = IOSurfaceGetBytesPerRow(copy);
    for (size_t row = 0; row < height; row++) memcpy(to + row * toRow, from + row * fromRow, width * 4);
    IOSurfaceUnlock(copy, 0, NULL);
    IOSurfaceUnlock(source, kIOSurfaceLockReadOnly, NULL);
    return copy;
}

// Returns the accepted surface retained for the lease mode after the check of its declared color space, which the copy mode
// makes in copyPresentation, or NULL when the declaration cannot be decoded.
static IOSurfaceRef leasePresentation(IOSurfaceRef surface, char *declaredColorSpaceName, size_t nameCapacity) {
    CFPropertyListRef colorProperties = IOSurfaceCopyValue(surface, kIOSurfaceColorSpace);
    if (colorProperties) {
        CGColorSpaceRef colors = createDeclaredColorSpace(colorProperties);
        CFRelease(colorProperties);
        if (!colors) return NULL;
        CFStringRef name = CGColorSpaceGetName(colors);
        if (declaredColorSpaceName && nameCapacity &&
            (!name || !CFStringGetCString(name, declaredColorSpaceName, nameCapacity, kCFStringEncodingUTF8)))
            declaredColorSpaceName[0] = '\0';
        CGColorSpaceRelease(colors);
    }
    return (IOSurfaceRef)CFRetain(surface);
}

void *sp_region_create(void *surfaceHandle, const char *name, sp_region_event event, void *context) {
    NSCAssert(NSThread.isMainThread, @"image regions belong to the main thread");
    NSView *surface = (NSView *)surfaceHandle;
    if (!surface || !name || !event || !surface.window) return NULL;

    SPImageRegion *view = [[SPImageRegion alloc] initWithFrame:NSZeroRect];
    view.event = event;
    view.context = context;
    view.webSurface = surface;
    view.hidden = YES;

    NSView *nativePlane = surfaceNativePlane(surface);
    if (!nativePlane) { [view release]; return NULL; }
    spEnsurePressOriginMonitor();
    spOpenRegionCount++;
    NSClipView *clipView = [[SPImageClipView alloc] initWithFrame:NSZeroRect];
    clipView.drawsBackground = NO;
    [clipView addSubview:view];
    [nativePlane addSubview:clipView];
    [clipView release];

    return view;
}

void sp_region_place(void *handle, double left, double top, double right, double bottom, bool visible) {
    NSCAssert(NSThread.isMainThread, @"image regions belong to the main thread");
    SPImageRegion *view = (SPImageRegion *)handle;
    view.insets = NSEdgeInsetsMake(top, left, bottom, right);
    view.wanted = visible;
    view.placed = YES;

    // Registers the surface frame change notification only once. Placement is called on every layout frame, so
    // registering at the call site directly would accumulate observers on the same surface.
    NSView *clipView = view.superview;
    [view observeSurface:clipView && clipView.superview ? clipView.superview : nil];

    [view applyInsets];
}

bool sp_region_raster(void *handle, double *out) {
    NSCAssert(NSThread.isMainThread, @"image regions belong to the main thread");
    SPImageRegion *view = (SPImageRegion *)handle;
    if (!view || !out || !view.placed) return false;
    NSRect backing = [view convertRectToBacking:view.bounds];
    CGFloat scale = surfaceScale(view.webSurface);
    if (NSWidth(backing) < 1 || NSHeight(backing) < 1 || scale <= 0) return false;
    out[0] = round(NSWidth(backing));
    out[1] = round(NSHeight(backing));
    out[2] = scale;
    return true;
}

bool sp_region_surface_placed(void *handle) {
    NSCAssert(NSThread.isMainThread, @"image regions belong to the main thread");
    SPImageRegion *view = (SPImageRegion *)handle;
    // The region is inside the clip view, and the clip view is inside the native plane of the surface.
    NSView *nativePlane = view.superview.superview;
    return nativePlane && NSWidth(nativePlane.bounds) > 0 && NSHeight(nativePlane.bounds) > 0;
}

void sp_region_lease(void *handle, sp_region_released released, void *context) {
    NSCAssert(NSThread.isMainThread, @"image regions belong to the main thread");
    SPImageRegion *view = (SPImageRegion *)handle;
    view.released = released;
    view.releasedContext = context;
}

bool sp_region_present(void *handle, unsigned int token_id, const unsigned char *nonce, double width, double height,
    double scale, uint64_t generation, uint64_t raster, int sequence) {
    NSCAssert(NSThread.isMainThread, @"image regions belong to the main thread");
    uint64_t started = sp_mono_ns();
    SPImageRegion *view = (SPImageRegion *)handle;
    if (!nonce) return false;

    // A kept surface of the same identifier and nonce needs no lookup (docs/spec/native-surfaces.md#darwin).
    IOSurfaceRef surface = takeKeptSurface(view, token_id, nonce, generation, raster);
    BOOL cached = surface != NULL;
    BOOL nonceMatches = cached;
    if (!cached) {
        surface = lookupSurface(token_id);
        if (!surface) {
            [view reject:@"notFound"];
            return false;
        }
        // Copy transfers ownership even without an explicit retained annotation in the SDK header.
        CFTypeRef nonceRef = IOSurfaceCopyValue(surface, CFSTR("soksak.frame"));
        if (nonceRef && CFGetTypeID(nonceRef) == CFDataGetTypeID()) {
            CFDataRef nonceData = (CFDataRef)nonceRef;
            if (CFDataGetLength(nonceData) == 16) {
                nonceMatches = memcmp(nonce, CFDataGetBytePtr(nonceData), 16) == 0;
            }
        }
        if (nonceRef) CFRelease(nonceRef);
    }
    uint64_t looked = sp_mono_ns();

    if (!nonceMatches) {
        [view reject:@"forbidden"];
        CFRelease(surface);
        return false;
    }

    size_t surfaceWidth = IOSurfaceGetWidth(surface);
    size_t surfaceHeight = IOSurfaceGetHeight(surface);
    if ((int)width != (int)surfaceWidth || (int)height != (int)surfaceHeight) {
        [view reject:@"size"];
        CFRelease(surface);
        return false;
    }

    if (IOSurfaceGetBytesPerElement(surface) != 4 ||
        IOSurfaceGetPixelFormat(surface) != kCVPixelFormatType_32BGRA ||
        IOSurfaceGetBytesPerRow(surface) < surfaceWidth * 4) {
        [view reject:@"unsupported"];
        CFRelease(surface);
        return false;
    }

    // scale must be positive.
    if (scale <= 0) {
        [view reject:@"scale"];
        CFRelease(surface);
        return false;
    }

    double expected[3] = {0};
    if (!sp_region_raster(view, expected) || (int)width != (int)expected[0] ||
        (int)height != (int)expected[1]) {
        [view reject:@"size"];
        CFRelease(surface);
        return false;
    }

    if (fabs(scale - expected[2]) > 0.000001) {
        [view reject:@"scale"];
        CFRelease(surface);
        return false;
    }

    // The image must be drawn at the scale of the window. A different scale distorts the text size, so it is not
    // shown.
    if (!view.window || fabs(scale - view.window.backingScaleFactor) > 0.001) {
        [view reject:@"scale"];
        CFRelease(surface);
        return false;
    }

    char declaredColorSpaceName[256] = {0};
    BOOL leased = view.released != NULL;
    uint64_t checked = sp_mono_ns();
    // In the lease mode the layer presents the retained surface of the supplier; otherwise a host-owned copy.
    IOSurfaceRef presentation = view.released ? leasePresentation(surface, declaredColorSpaceName, sizeof(declaredColorSpaceName))
        : copyPresentation(view, surface, declaredColorSpaceName, sizeof(declaredColorSpaceName));
    if (!presentation) {
        CFRelease(surface);
        [view reject:@"presentFailed"];
        return false;
    }
    view->presents++;
    keepSurface(view, surface, nonce, generation, raster);
    CFRelease(surface);

    id displayContents = (__bridge id)presentation;

    // The previous presentation is replaced only after all validation and copying are done. In the copy mode the layer never
    // points at the IOSurface that the provider rewrites, and the previous copy becomes the spare of the next frame. In the
    // lease mode the previous surface is released to its supplier after the swap.
    IOSurfaceRef previous = view.presented;
    uint64_t previousGeneration = view.presentedGeneration, previousRaster = view.presentedRaster;
    int previousSequence = view.presentedSequence;
    uint64_t copied = sp_mono_ns();
    surfaceTransactionBegin();
    [CATransaction setDisableActions:YES];
    [view applyInsetsInTransaction];
    view.imageLayer.contents = displayContents;
    view.shownPixelsPerUnit = [view backingPixelsPerUnit];
    [view updateContentsScale];
    uint64_t swapped = sp_mono_ns();
    surfaceTransactionCommit();
    uint64_t committed = sp_mono_ns();
    view.presented = presentation;
    view.presentedWidth = surfaceWidth;
    view.presentedHeight = surfaceHeight;
    view.presentedScale = scale;
    view.presentedGeneration = generation;
    view.presentedRaster = raster;
    view.presentedSequence = sequence;
    view.presentationError = nil;
    if (previous && view.released) {
        // The lease of the replaced surface ends with the committed swap; a surface sent again while held is not released.
        if (previous != presentation) view.released(view.releasedContext, previousGeneration, previousRaster, previousSequence);
        CFRelease(previous);
    } else if (previous) {
        if (view.spare) CFRelease(view.spare);
        view.spare = previous;
        view.lastSpareTime = CACurrentMediaTime();
        if (!view.runningSpareDelay) [view waitForSpareDelay:spareDelay];
    }
    // The steps of an accepted present (docs/spec/events.json, native.image.present): the lookup of the surface and of its nonce,
    // the other checks of the frame, the copy into
    // host-owned storage or the retain of the lease, the swap of the layer contents and the commit of its transaction.
    if (sp_event_gate(SP_CLASS_FRAME, SP_EVENT_DEBUG)) {
        char fields[320];
        snprintf(fields, sizeof fields,
            "{\"mode\":\"%s\",\"surface\":%u,\"width\":%zu,\"height\":%zu,\"bytes\":%zu,\"lookup_ns\":%llu,\"cached\":%s,\"check_ns\":%llu,"
            "\"copy_ns\":%llu,"
            "\"swap_ns\":%llu,\"commit_ns\":%llu,\"total_ns\":%llu}",
            leased ? "lease" : "copy", token_id, surfaceWidth, surfaceHeight, leased ? (size_t)0 : surfaceWidth * surfaceHeight * 4,
            (unsigned long long)(looked - started), cached ? "true" : "false", (unsigned long long)(checked - looked), (unsigned long long)(copied - checked),
            (unsigned long long)(swapped - copied), (unsigned long long)(committed - swapped),
            (unsigned long long)(sp_mono_ns() - started));
        sp_event(SP_CLASS_FRAME, SP_EVENT_DEBUG, "native.image.present", fields);
    }

    return true;
}

bool sp_region_set_spare_delay(double seconds) {
    NSCAssert(NSThread.isMainThread, @"image regions belong to the main thread");
    if (!isfinite(seconds) || seconds <= 0) return false;
    spareDelay = seconds;
    return true;
}

char *sp_region_last_error(void *handle) {
    NSCAssert(NSThread.isMainThread, @"image regions belong to the main thread");
    SPImageRegion *view = (SPImageRegion *)handle;
    if (!view.presentationError) return NULL;
    const char *text = view.presentationError.UTF8String;
    return strdup(text);
}

void sp_region_focus(void *handle) {
    NSCAssert(NSThread.isMainThread, @"image regions belong to the main thread");
    SPImageRegion *view = (SPImageRegion *)handle;
    NSWindow *window = view.window;
    if (!window) return;
    // A region keeps its focus while another view holds the responder only through the press passthrough of its own press
    // (handleResignFirstResponder), so it takes the responder back at once: the wait for the release would leave the keyboard with
    // the page web view until the release.
    if ([view takeBackPassthroughResponder]) return;
    // The keyboard of a surface waits for the release of an open press. A program with regions and no surfaces has no such wait.
    if (sp_surface_region_focus) sp_surface_region_focus(view);
    else [window makeFirstResponder:view];
}

void sp_region_caret(void *handle, double x, double y, double w, double h) {
    NSCAssert(NSThread.isMainThread, @"image regions belong to the main thread");
    SPImageRegion *view = (SPImageRegion *)handle;
    view.caretPos = NSMakePoint(x, y);
    view.caretWidth = w;
    view.caretHeight = h;
}

void sp_region_set_input_context(void *handle, void *context) {
    NSCAssert(NSThread.isMainThread, @"image regions belong to the main thread");
    ((SPImageRegion *)handle).givenInputContext = (NSTextInputContext *)context;
}

void sp_region_text(void *handle, const char *utf8) {
    NSCAssert(NSThread.isMainThread, @"image regions belong to the main thread");
    SPImageRegion *view = (SPImageRegion *)handle;
    if (!utf8) {
        view.accessibilityText = @"";
    } else {
        view.accessibilityText = [NSString stringWithUTF8String:utf8];
    }
}

void sp_region_frame(void *handle, double *out) {
    NSCAssert(NSThread.isMainThread, @"image regions belong to the main thread");
    SPImageRegion *view = (SPImageRegion *)handle;
    NSView *content = view.window.contentView;
    if (!content || !out) return;

    NSRect frame = [view convertRect:view.bounds toView:content];
    out[0] = frame.origin.x;
    out[1] = content.isFlipped ? frame.origin.y : NSHeight(content.bounds) - NSMaxY(frame);
    out[2] = frame.size.width;
    out[3] = frame.size.height;
    out[4] = view.isHiddenOrHasHiddenAncestor ? 0 : 1;
    out[5] = view.hasFocus ? 1 : 0;
}

void sp_region_close(void *handle) {
    NSCAssert(NSThread.isMainThread, @"image regions belong to the main thread");
    SPImageRegion *view = (SPImageRegion *)handle;
    BOOL opened = [view enterInput];
    @try {
        [view commitPending];
        sp_view_give_up_keyboard(view);
        [view.inputContext discardMarkedText];
        view.givenInputContext = nil;
        view.markedTextBuffer = [[[NSMutableAttributedString alloc] initWithString:@""] autorelease];
        view.inputSelection = NSMakeRange(0, 0);
    } @finally {
        [view leaveInput:opened];
    }
    view.closed = YES;
    view.event = NULL;
    dropKeptSurfaces(view);
    [view.frameLink invalidate];
    view.frameLink = nil;
    view.runningSpareDelay.region = nil;
    view.runningSpareDelay = nil;
    if (view.spare) {
        CFRelease(view.spare);
        view.spare = NULL;
    }
    if (view.released && view.presented) {
        // Closing ends the lease of the presented surface: the layer stops presenting it in a committed transaction.
        surfaceTransactionBegin();
        [CATransaction setDisableActions:YES];
        view.imageLayer.contents = nil;
        surfaceTransactionCommit();
        IOSurfaceRef held = view.presented;
        view.presented = NULL;
        view.released(view.releasedContext, view.presentedGeneration, view.presentedRaster, view.presentedSequence);
        CFRelease(held);
    }
    view.released = NULL;
    NSView *clipView = view.superview;  // The clip view that sp_region_create made.
    [view removeFromSuperview];
    [clipView removeFromSuperview];     // Does not leave an empty clip view on the surface.
    [view release];                     // The +1 that the handle held.
    if (spOpenRegionCount) spOpenRegionCount--;
    if (!spOpenRegionCount && spPressOriginMonitor) {
        [NSEvent removeMonitor:spPressOriginMonitor];
        spPressOriginMonitor = nil;
    }
}

void sp_region_want_frame(void *handle) {
    NSCAssert(NSThread.isMainThread, @"image regions belong to the main thread");
    SPImageRegion *view = (SPImageRegion *)handle;
    if (view.closed || view.frameLink) return;
    NSScreen *screen = view.window.screen;
    if (!screen) {
        [view reportFrame];
        return;
    }
    SPRegionFrame *frame = [[SPRegionFrame new] autorelease];
    frame.region = view;
    // A link retains its target until it is invalidated; the tick and the close of the region invalidate it.
    view.frameLink = [screen displayLinkWithTarget:frame selector:@selector(tick:)];
    [view.frameLink addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
}

void sp_region_background(void *handle, bool enabled) {
    NSCAssert(NSThread.isMainThread, @"image regions belong to the main thread");
    SPImageRegion *view = (SPImageRegion *)handle;
    if (!enabled) {
        view.contentFilters = @[];
        return;
    }
    // The radius of sp_document_background. The region has no page zoom: one unit of the view is one CSS pixel of the
    // surface (docs/spec/text-size.md).
    CIFilter *blur = [CIFilter filterWithName:@"CIGaussianBlur"];
    [blur setValue:@3 forKey:kCIInputRadiusKey];
    view.contentFilters = @[ blur ];
}

const char *sp_region_facts(void *handle) {
    NSCAssert(NSThread.isMainThread, @"image regions belong to the main thread");
    SPImageRegion *view = (SPImageRegion *)handle;
    NSView *content = view.window.contentView;
    if (!content) return NULL;

    // Read the frame information
    NSRect frame = [view convertRect:view.bounds toView:content];
    double x = frame.origin.x;
    double y = content.isFlipped ? frame.origin.y : NSHeight(content.bounds) - NSMaxY(frame);
    double width = frame.size.width;
    double height = frame.size.height;
    int visible = view.isHiddenOrHasHiddenAncestor ? 0 : 1;
    int focused = view.hasFocus ? 1 : 0;

    // Read the layer information
    CGRect layerBounds = view.imageLayer.bounds;
    double layerWidth = layerBounds.size.width;
    double layerHeight = layerBounds.size.height;
    double contentsScale = view.imageLayer.contentsScale;

    // Read the IOSurface information (the image currently presented)
    int presentedWidth = 0;
    int presentedHeight = 0;
    double presentedScale = 0;
    BOOL hasPresented = NO;

    if (view.presented != NULL) {
        presentedWidth = (int)view.presentedWidth;
        presentedHeight = (int)view.presentedHeight;
        presentedScale = view.presentedScale;
        hasPresented = YES;
    }

    // Build the JSON (assembled directly as a string, without cJSON)
    NSMutableString *json = [NSMutableString string];
    [json appendString:@"{"];
    [json appendFormat:@"\"frame\":{\"x\":%.1f,\"y\":%.1f,\"width\":%.1f,\"height\":%.1f},", x, y, width, height];
    [json appendFormat:@"\"visible\":%@,", visible ? @"true" : @"false"];
    // The raster size is decided by the backing size of the placed region and the surface scale (sp_region_raster).
    [json appendFormat:@"\"placed\":%@,\"surfaceScale\":%.2f,", view.placed ? @"true" : @"false", surfaceScale(view.webSurface)];
    [json appendFormat:@"\"focused\":%@,", focused ? @"true" : @"false"];
    [json appendFormat:@"\"blurred\":%@,", view.contentFilters.count > 0 ? @"true" : @"false"];
    [json appendFormat:@"\"layer\":{\"bounds\":{\"x\":0,\"y\":0,\"width\":%.1f,\"height\":%.1f},\"contentsScale\":%.2f},",
          layerWidth, layerHeight, contentsScale];

    if (hasPresented) {
        [json appendFormat:@"\"presented\":{\"width\":%d,\"height\":%d,\"scale\":%.1f,\"generation\":%llu,\"raster\":%llu,\"sequence\":%d},",
              presentedWidth, presentedHeight, presentedScale, (unsigned long long)view.presentedGeneration,
              (unsigned long long)view.presentedRaster, view.presentedSequence];
    }

    [json appendFormat:@"\"error\":%@", view.presentationError
        ? [NSString stringWithFormat:@"\"%@\"", view.presentationError] : @"null"];
    [json appendString:@"}"];

    // Return the result in a copy allocated with malloc() (the caller must free it after use)
    const char *result = [json UTF8String];
    char *output = malloc(strlen(result) + 1);
    if (output) {
        strcpy(output, result);
    }
    return output;
}
