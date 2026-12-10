// The window composition of a gpuikit window on macOS (packages/native/src/platform/darwin/composition_view.h,
// docs/spec/hosts.md#gpuikit-decisions, K2). The content view of a window of the check stands for the view of GPUI: a layer-backed
// view that takes the first responder, as the view of GPUI does; checkGpuiLayout lays a window out as GPUI does, with the view of
// GPUI as a subview of a plain content view and the dragged types on the window. The library puts the native view of the window above it, and a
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

// The stand-in for the view of GPUI as a drag destination: it registers file URLs, as the view of GPUI registers file names, and
// records each dragging message with the dragging information it received.
@interface SPDropGpuiView : SPGpuiView
@property(nonatomic, retain) NSMutableArray<NSString *> *messages;
@property(nonatomic, assign) id senders;
@end
@implementation SPDropGpuiView
- (instancetype)initWithFrame:(NSRect)frame {
    if (!(self = [super initWithFrame:frame])) return nil;
    _messages = [[NSMutableArray alloc] init];
    [self registerForDraggedTypes:@[NSPasteboardTypeFileURL]];
    return self;
}
- (void)dealloc {
    [_messages release];
    [super dealloc];
}
- (void)record:(NSString *)message sender:(id)sender {
    [self.messages addObject:sender == self.senders ? message : [message stringByAppendingString:@" with other information"]];
}
- (NSDragOperation)draggingEntered:(id<NSDraggingInfo>)sender {
    [self record:@"entered" sender:sender];
    return NSDragOperationCopy;
}
- (NSDragOperation)draggingUpdated:(id<NSDraggingInfo>)sender {
    [self record:@"updated" sender:sender];
    return NSDragOperationLink;
}
- (void)draggingExited:(id<NSDraggingInfo>)sender { [self record:@"exited" sender:sender]; }
- (BOOL)prepareForDragOperation:(id<NSDraggingInfo>)sender {
    [self record:@"prepared" sender:sender];
    return YES;
}
- (BOOL)performDragOperation:(id<NSDraggingInfo>)sender {
    [self record:@"performed" sender:sender];
    return YES;
}
- (void)concludeDragOperation:(id<NSDraggingInfo>)sender { [self record:@"concluded" sender:sender]; }
@end

// The stand-in for the window of GPUI as a drag destination: GPUI registers its dragged types on its NSWindow and answers the
// dragging messages there, while its view registers none. It records each dragging message with the dragging information it received.
@interface SPDropGpuiWindow : NSWindow
@property(nonatomic, retain) NSMutableArray<NSString *> *messages;
@property(nonatomic, assign) id senders;
@end
@implementation SPDropGpuiWindow
- (instancetype)initWithContentRect:(NSRect)rect styleMask:(NSWindowStyleMask)style backing:(NSBackingStoreType)backing
                              defer:(BOOL)defer {
    if (!(self = [super initWithContentRect:rect styleMask:style backing:backing defer:defer])) return nil;
    _messages = [[NSMutableArray alloc] init];
    [self registerForDraggedTypes:@[NSPasteboardTypeFileURL]];
    return self;
}
- (void)dealloc {
    [_messages release];
    [super dealloc];
}
- (void)record:(NSString *)message sender:(id)sender {
    [self.messages addObject:sender == self.senders ? message : [message stringByAppendingString:@" with other information"]];
}
- (NSDragOperation)draggingEntered:(id<NSDraggingInfo>)sender {
    [self record:@"entered" sender:sender];
    return NSDragOperationCopy;
}
- (NSDragOperation)draggingUpdated:(id<NSDraggingInfo>)sender {
    [self record:@"updated" sender:sender];
    return NSDragOperationLink;
}
- (void)draggingExited:(id<NSDraggingInfo>)sender { [self record:@"exited" sender:sender]; }
- (BOOL)prepareForDragOperation:(id<NSDraggingInfo>)sender {
    [self record:@"prepared" sender:sender];
    return YES;
}
- (BOOL)performDragOperation:(id<NSDraggingInfo>)sender {
    [self record:@"performed" sender:sender];
    return YES;
}
- (void)concludeDragOperation:(id<NSDraggingInfo>)sender { [self record:@"concluded" sender:sender]; }
@end

// The dragging information of a check: a pasteboard and a location in window coordinates.
@interface SPTestDraggingInfo : NSObject
@property(nonatomic, retain) NSPasteboard *draggingPasteboard;
@property(nonatomic, assign) NSPoint draggingLocation;
@end
@implementation SPTestDraggingInfo
- (void)dealloc {
    [_draggingPasteboard release];
    [super dealloc];
}
@end

static NSDictionary *parsed(char *json) {
    if (!json) return nil;
    NSDictionary *value = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:json length:strlen(json)] options:0 error:nil];
    sp_facts_free(json);
    return value;
}

// A window of the class kind of 400 by 300 points whose content view is content.
static NSWindow *makeWindowOf(Class kind, NSView *content) {
    NSWindow *window = [[kind alloc] initWithContentRect:NSMakeRect(0, 0, 400, 300) styleMask:NSWindowStyleMaskTitled
        backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    window.animationBehavior = NSWindowAnimationBehaviorNone;
    if (content) window.contentView = content;
    return window;
}

// A window of 400 by 300 points whose content view is content.
static NSWindow *makeWindow(NSView *content) { return makeWindowOf(NSWindow.class, content); }

// A window of the class kind laid out as GPUI lays out its window: the content view is the plain NSView of AppKit, which takes no
// first responder, and the view of GPUI, gpui, fills it as its subview.
static NSWindow *makeGpuiWindowOf(Class kind, NSView *gpui) {
    NSView *content = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease];
    gpui.frame = content.bounds;
    gpui.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    [content addSubview:gpui];
    return makeWindowOf(kind, content);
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

    // A window in which no view below the content view takes the first responder leaves no view of the framework for the keyboard
    // of the workbench, whether the content view is alone or holds views that take none.
    NSWindow *plain = makeWindow([[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease]);
    checkRefused(plain, plain, @"a window whose content view takes no first responder and holds no view");
    closeWindow(plain);
    NSWindow *nested = makeGpuiWindowOf(NSWindow.class, [[[NSView alloc] initWithFrame:NSZeroRect] autorelease]);
    checkRefused(nested, nested, @"a window in which no view below the content view takes the first responder");
    closeWindow(nested);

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

// The direct subviews of the composition that registered dragged types.
static NSArray<NSView *> *dragDestinations(NSView *composition) {
    return [composition.subviews filteredArrayUsingPredicate:[NSPredicate predicateWithBlock:^BOOL(id view, NSDictionary *bindings) {
        return [view registeredDraggedTypes].count > 0;
    }]];
}

// A file dropped over a view of the composition reaches the view of GPUI below it. AppKit gives a drag to the topmost view under the
// pointer that registered its types, whatever hit testing answers, and the web view of a view registers its own types, so the open
// places a forward view at the top of the composition that registers the types of the content view and passes each dragging message
// to it (docs/spec/native-surfaces.md#input-over-native-views).
// contract: gpuikit.platform.darwin-file-drop-reaches-the-gpui-view
static void checkFileDrop(void) {
    SPDropGpuiView *gpui = [[[SPDropGpuiView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease];
    NSWindow *window = makeWindow(gpui);
    NSView *composition = (NSView *)sp_composition_view_open(window, NULL);
    void *surface = composition ? sp_surface_create(composition) : NULL;
    check(surface != NULL, @"file drop: a surface host is created in the composition");
    if (!surface) {
        closeWindow(window);
        return;
    }
    webviewSetFrame(surface, 200, 0, 200, 300);
    webviewSetSurfaceHidden(surface, false);
    WKWebView *web = [[[WKWebView alloc] initWithFrame:NSZeroRect] autorelease];
    check(sp_surface_place_view(surface, web) && web.registeredDraggedTypes.count > 0,
        @"file drop: the web view of a view registers dragged types of its own");

    NSView *forward = composition.subviews.lastObject;
    NSArray<NSView *> *destinations = dragDestinations(composition);
    check(destinations.count == 1 && destinations[0] == forward,
        [NSString stringWithFormat:@"file drop: the one drag destination among the views of the composition lies at its top (%@)", destinations]);
    check([[NSSet setWithArray:forward.registeredDraggedTypes] isEqualToSet:[NSSet setWithArray:gpui.registeredDraggedTypes]],
        [NSString stringWithFormat:@"file drop: the forward view registers the dragged types of the content view (%@, content %@)",
            forward.registeredDraggedTypes, gpui.registeredDraggedTypes]);
    NSPoint onView = [gpui convertPoint:NSMakePoint(300, 150) fromView:composition];
    check([forward hitTest:onView] == nil && [composition hitTest:onView] != forward,
        @"file drop: hit testing passes the forward view");

    NSView *later = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 10, 10)] autorelease];
    [composition addSubview:later];
    check(composition.subviews.lastObject == forward, @"file drop: the forward view stays above a view added later");
    [later removeFromSuperview];
    check(sp_composition_view_open(window, NULL) == composition && dragDestinations(composition).count == 1,
        @"file drop: a second open keeps one forward view");

    if (destinations.count == 1 && destinations[0] == forward && [forward respondsToSelector:@selector(performDragOperation:)]) {
        NSPasteboard *board = [NSPasteboard pasteboardWithUniqueName];
        [board clearContents];
        [board writeObjects:@[[NSURL fileURLWithPath:@"/"]]];
        SPTestDraggingInfo *info = [[[SPTestDraggingInfo alloc] init] autorelease];
        info.draggingPasteboard = board;
        info.draggingLocation = [composition convertPoint:NSMakePoint(300, 150) toView:nil];
        gpui.senders = info;
        id<NSDraggingDestination> destination = (id<NSDraggingDestination>)forward;
        id<NSDraggingInfo> sender = (id<NSDraggingInfo>)info;
        NSDragOperation entered = [destination draggingEntered:sender];
        NSDragOperation updated = [destination draggingUpdated:sender];
        [destination draggingExited:sender];
        [destination draggingEntered:sender];
        BOOL prepared = [destination prepareForDragOperation:sender];
        BOOL performed = [destination performDragOperation:sender];
        [destination concludeDragOperation:sender];
        NSArray *expected = @[@"entered", @"updated", @"exited", @"entered", @"prepared", @"performed", @"concluded"];
        check([gpui.messages isEqualToArray:expected] && entered == NSDragOperationCopy && updated == NSDragOperationLink
                && prepared && performed,
            [NSString stringWithFormat:@"file drop: each dragging message reaches the view of GPUI with the same information and its "
                "answer comes back (%@, entered %lu, updated %lu)", gpui.messages, (unsigned long)entered, (unsigned long)updated]);
        gpui.senders = nil;
    } else {
        check(NO, @"file drop: no forward view takes the dragging messages");
    }

    sp_surface_unplace_view(web);
    [web removeFromSuperview];
    sp_surface_close(surface);
    closeWindow(window);
}

// Sends the entry, update, exit, a second entry, the preparation, the performance and the conclusion of a drag of a file at the page
// point (300, 150) of composition to forward, whose target records them in messages with senders set to the information, and checks
// that each message reaches the target with the same information and that the answers of the target come back.
static void checkForwardedDrag(NSView *forward, NSView *composition, id recorder, NSString *name) {
    NSPasteboard *board = [NSPasteboard pasteboardWithUniqueName];
    [board clearContents];
    [board writeObjects:@[[NSURL fileURLWithPath:@"/"]]];
    SPTestDraggingInfo *info = [[[SPTestDraggingInfo alloc] init] autorelease];
    info.draggingPasteboard = board;
    info.draggingLocation = [composition convertPoint:NSMakePoint(300, 150) toView:nil];
    [recorder setSenders:info];
    id<NSDraggingDestination> destination = (id<NSDraggingDestination>)forward;
    id<NSDraggingInfo> sender = (id<NSDraggingInfo>)info;
    NSDragOperation entered = [destination draggingEntered:sender];
    NSDragOperation updated = [destination draggingUpdated:sender];
    [destination draggingExited:sender];
    [destination draggingEntered:sender];
    BOOL prepared = [destination prepareForDragOperation:sender];
    BOOL performed = [destination performDragOperation:sender];
    [destination concludeDragOperation:sender];
    NSArray *messages = [recorder messages];
    NSArray *expected = @[@"entered", @"updated", @"exited", @"entered", @"prepared", @"performed", @"concluded"];
    check([messages isEqualToArray:expected] && entered == NSDragOperationCopy && updated == NSDragOperationLink && prepared && performed,
        [NSString stringWithFormat:@"%@: each dragging message reaches the drag destination of GPUI with the same information and its "
            "answer comes back (%@, entered %lu, updated %lu)", name, messages, (unsigned long)entered, (unsigned long)updated]);
    [recorder setSenders:nil];
}

// GPUI keeps the plain content view of AppKit and adds its view as a subview of it. The open finds the view of GPUI below the content
// view, puts the composition into the content view above it, and passes drags to the drag destination of GPUI: the view of GPUI when
// it registered dragged types, or else the window, on which GPUI registers them (docs/spec/hosts.md#gpuikit-decisions).
// contract: gpuikit.platform.darwin-composition-lies-above-the-gpui-view
static void checkGpuiLayout(void) {
    SPDropGpuiView *gpui = [[[SPDropGpuiView alloc] initWithFrame:NSZeroRect] autorelease];
    NSWindow *window = makeGpuiWindowOf(NSWindow.class, gpui);
    NSView *content = window.contentView;
    char *error = NULL;
    NSView *composition = (NSView *)sp_composition_view_open(window, &error);
    check(composition != nil && error == NULL,
        [NSString stringWithFormat:@"GPUI layout: the composition opens over a content view that holds the view of GPUI (%s)",
            error ? error : "no error"]);
    free(error);
    if (!composition) {
        closeWindow(window);
        return;
    }
    check(composition.superview == content && content.subviews.lastObject == composition
            && [content.subviews indexOfObject:gpui] < [content.subviews indexOfObject:composition],
        @"GPUI layout: the composition lies in the content view above the view of GPUI");
    check(NSEqualRects(composition.frame, content.bounds), @"GPUI layout: the composition has the bounds of the content view");
    NSView *forward = composition.subviews.lastObject;
    check([forward valueForKey:@"target"] == gpui
            && [[NSSet setWithArray:forward.registeredDraggedTypes] isEqualToSet:[NSSet setWithArray:gpui.registeredDraggedTypes]],
        [NSString stringWithFormat:@"GPUI layout: the drag forwarding target is the view of GPUI with its types (%@)",
            [forward valueForKey:@"target"]]);
    NSDictionary *workbench = parsed(sp_window_hit(window, composition, 100, 150));
    check([workbench[@"main"] boolValue] && [workbench[@"hit"][@"class"] isEqual:@"SPDropGpuiView"],
        [NSString stringWithFormat:@"GPUI layout: a point outside every surface host goes to the view of GPUI (%@)", workbench]);
    NSView *other = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 10, 10)] autorelease];
    [window makeFirstResponder:nil];
    sp_window_focus_workbench(window);
    check(window.firstResponder == gpui, @"GPUI layout: the keyboard of the workbench goes to the view of GPUI");
    [content addSubview:other];
    check(sp_composition_view_open(window, NULL) == composition && content.subviews.lastObject == composition,
        @"GPUI layout: a second open gives the same composition above a later view");
    [other removeFromSuperview];
    checkForwardedDrag(forward, composition, gpui, @"GPUI layout");
    closeWindow(window);

    // GPUI registers its dragged types on its window and answers the dragging messages there; its view registers none.
    SPGpuiView *plainGpui = [[[SPGpuiView alloc] initWithFrame:NSZeroRect] autorelease];
    SPDropGpuiWindow *gpuiWindow = (SPDropGpuiWindow *)makeGpuiWindowOf(SPDropGpuiWindow.class, plainGpui);
    composition = (NSView *)sp_composition_view_open(gpuiWindow, NULL);
    forward = composition.subviews.lastObject;
    check(composition != nil && [forward valueForKey:@"target"] == gpuiWindow
            && [forward.registeredDraggedTypes isEqualToArray:@[NSPasteboardTypeFileURL]],
        [NSString stringWithFormat:@"GPUI window: the drag forwarding target is the window of GPUI with its types (%@, %@)",
            composition ? [forward valueForKey:@"target"] : nil, composition ? forward.registeredDraggedTypes : nil]);
    if (composition) checkForwardedDrag(forward, composition, gpuiWindow, @"GPUI window");
    closeWindow(gpuiWindow);
}

// The direct subviews of the composition that blur what lies behind them.
static NSArray<NSView *> *blurViews(NSView *composition) {
    return [composition.subviews filteredArrayUsingPredicate:[NSPredicate predicateWithBlock:^BOOL(id view, NSDictionary *bindings) {
        return ((NSView *)view).layer.backgroundFilters.count > 0;
    }]];
}

// The drawing of GPUI is blurred behind a dialog. The composition lies inside the view of GPUI, so a filter of that view would blur
// the composition too: a blur view at the bottom of the composition blurs the drawing behind it with a background filter, and the
// container of the surface hosts above it stays sharp (docs/spec/hosts.md#gpuikit-decisions).
// contract: gpuikit.platform.darwin-dialog-blurs-the-gpui-drawing
static void checkDialogBackground(void) {
    SPDropGpuiView *gpui = [[[SPDropGpuiView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease];
    NSWindow *window = makeWindow(gpui);
    NSView *composition = (NSView *)sp_composition_view_open(window, NULL);
    NSView *container = composition ? containerOf(composition) : nil;
    check(container != nil, @"dialog background: the composition holds the container of the surface hosts");
    if (!container) {
        closeWindow(window);
        return;
    }
    check(sp_window_dialog_background(window, true, 5), @"dialog background: the window blurs the drawing of GPUI");
    NSView *blur = composition.subviews.firstObject;
    NSArray *filters = blur.layer.backgroundFilters;
    id filter = filters.count == 1 ? filters[0] : nil;
    check(blur != container && filter && [[filter valueForKey:@"name"] isEqual:@"CIGaussianBlur"]
            && [[filter valueForKey:@"inputRadius"] doubleValue] == 5,
        [NSString stringWithFormat:@"dialog background: the bottom view of the composition blurs what lies behind it by the radius 5 that the host gives (%@ %@)",
            blur, filters]);
    check(NSEqualRects(blur.frame, composition.bounds) && [blur hitTest:NSMakePoint(100, 100)] == nil,
        [NSString stringWithFormat:@"dialog background: the blur view has the bounds of the composition and takes no pointer (%@)",
            NSStringFromRect(blur.frame)]);
    check([composition.subviews indexOfObject:container] > [composition.subviews indexOfObject:blur]
            && composition.subviews.lastObject.registeredDraggedTypes.count > 0,
        @"dialog background: the container lies above the blur view and the drop forward view stays at the top");
    check(gpui.layer.filters.count == 0 && gpui.contentFilters.count == 0 && composition.layer.filters.count == 0
            && composition.contentFilters.count == 0 && container.layer.filters.count == 0 && container.contentFilters.count == 0,
        @"dialog background: neither the view of GPUI nor the composition nor the container has a filter");
    check(sp_window_dialog_background(window, true, 5) && blurViews(composition).count == 1,
        @"dialog background: a second enable keeps one blur view");
    check(sp_window_dialog_background(window, false, 0) && blurViews(composition).count == 0,
        @"dialog background: the end of the dialog state removes the blur view");
    closeWindow(window);

    // A window with a main web view blurs its page itself.
    SPGpuiView *pagedContent = [[[SPGpuiView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)] autorelease];
    NSWindow *paged = makeWindow(pagedContent);
    WKWebView *main = [[[WKWebView alloc] initWithFrame:pagedContent.bounds] autorelease];
    [pagedContent addSubview:main];
    NSView *pageComposition = (NSView *)sp_window_set_main_webview(paged, main);
    check(pageComposition != nil && !sp_window_dialog_background(paged, true, 5) && blurViews(pageComposition).count == 0,
        @"dialog background: a window with a main web view gets no blur view");
    closeWindow(paged);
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
    checkFileDrop();
    checkGpuiLayout();
    checkDialogBackground();
    checkNativeViewBelowFramework();
    return failures == 0 ? 0 : 1;
} }
