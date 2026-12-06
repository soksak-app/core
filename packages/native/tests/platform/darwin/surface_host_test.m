// A logical surface does not add an app DOM webview and owns only native content.
#import <Cocoa/Cocoa.h>
#import <QuartzCore/QuartzCore.h>
#import <WebKit/WebKit.h>
#import <objc/runtime.h>
#import "input_virtual.h"
#import "webview_geometry.h"
#import "window_facts.h"

static int failures;

// +[NSEvent pressedMouseButtons] while a person holds the left button: a press of the person on the shared machine during the check.
static NSUInteger personHoldsLeftButton(id self, SEL selector) {
    (void)self;
    (void)selector;
    return 1;
}
static void check(BOOL ok, const char *message) {
    fprintf(ok ? stdout : stderr, "%s: %s\n", ok ? "PASS" : "FAIL", message);
    if (!ok) failures++;
}
static NSUInteger webviews(NSView *view) {
    NSUInteger count = [view isKindOfClass:WKWebView.class] ? 1 : 0;
    for (NSView *child in view.subviews) count += webviews(child);
    return count;
}

int main(void) { @autoreleasepool {
    [NSApplication sharedApplication];
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 800, 500)
        styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    NSView *host = [[NSView alloc] initWithFrame:window.contentView.bounds];
    host.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    host.autoresizesSubviews = YES;
    [window.contentView addSubview:host];
    WKWebView *main = [[WKWebView alloc] initWithFrame:host.bounds];
    // TaoView resizes the WKWebView directly, so the webview may have no autoresizing mask when the shared compositor
    // wraps it.
    main.autoresizingMask = NSViewNotSizable;
    [host addSubview:main];
    void *registered = sp_window_set_main_webview(window, main);
    check(registered != NULL && registered == main.superview, "the registration returns the window composition around the main web view");
    check(sp_window_composition(window) == registered, "the window composition of the window is the composition of the registration");
    check(sp_window_set_main_webview(window, main) == registered, "a second registration returns the same composition");
    check(sp_surface_create(window) == NULL, "a window is rejected instead of being treated as a webview");
    void *surfaces[3];
    for (int i = 0; i < 3; i++) {
        surfaces[i] = sp_surface_create(registered);
        check(surfaces[i] != NULL, "a logical surface is created");
        webviewSetFrame(surfaces[i], 20 + i * 240, 50, 220, 300.5);
        webviewSetSurfaceHidden(surfaces[i], false);
    }
    NSView *composition = main.superview;
    [host setFrameSize:NSMakeSize(1200, 500)];
    check(composition.frame.size.width == host.bounds.size.width,
        [[NSString stringWithFormat:@"the window compositor follows a host resize from 800 to %@ points",
            @(host.bounds.size.width)] UTF8String]);
    NSView *wideHit = [host hitTest:NSMakePoint(1100, 250)];
    check(wideHit == main || [wideHit isDescendantOf:main],
        [[NSString stringWithFormat:@"the main page keeps input ownership at x=1100 after resize (hit %@)",
            NSStringFromClass(wideHit.class)] UTF8String]);
    check(main.underPageBackgroundColor.alphaComponent == 0 && ![[main valueForKey:@"drawsBackground"] boolValue],
        "the app DOM webview does not paint an opaque backing over native regions");
    check(webviews(window.contentView) == 1, "three surfaces use one app DOM webview");
    // A view placed in a surface that is already shown draws no opaque backing from its first frame; the reveal of a hidden
    // surface is not the only place that sets the backing.
    WKWebView *placed = [[WKWebView alloc] initWithFrame:NSMakeRect(0, 0, 100, 40)];
    check(sp_surface_place_view(surfaces[0], placed), "a view is placed in a shown surface");
    check(placed.underPageBackgroundColor.alphaComponent == 0 && ![[placed valueForKey:@"drawsBackground"] boolValue]
            && placed.layer != nil && !placed.layer.opaque,
        [[NSString stringWithFormat:@"a view placed in a shown surface paints no opaque backing (draws %@, under-page alpha %@)",
            [placed valueForKey:@"drawsBackground"], @(placed.underPageBackgroundColor.alphaComponent)] UTF8String]);
    sp_surface_unplace_view(placed);
    [placed removeFromSuperview];
    [placed release];
    char *factsJSON = sp_window_facts(window, sp_window_composition(window));
    NSDictionary *facts = [NSJSONSerialization JSONObjectWithData:
        [NSData dataWithBytes:factsJSON length:strlen(factsJSON)] options:0 error:nil];
    sp_facts_free(factsJSON);
    check([facts[@"appDomWebviews"] unsignedIntegerValue] == 1 && [facts[@"documentWebviews"] unsignedIntegerValue] == 0,
        "window facts measure one app DOM and no external document views");
    check([facts[@"nativeSurfaces"] count] == 3, "window facts report all logical surface containers");
    WKWebView *documents[2];
    for (int i = 0; i < 2; i++) {
        documents[i] = [[WKWebView alloc] initWithFrame:NSMakeRect(0, 0, 100, 40)];
        [(NSView *)sp_surface_native_plane(surfaces[i + 1]) addSubview:documents[i]];
    }
    factsJSON = sp_window_facts(window, sp_window_composition(window));
    facts = [NSJSONSerialization JSONObjectWithData:
        [NSData dataWithBytes:factsJSON length:strlen(factsJSON)] options:0 error:nil];
    sp_facts_free(factsJSON);
    check([facts[@"appDomWebviews"] unsignedIntegerValue] == 1 && [facts[@"documentWebviews"] unsignedIntegerValue] == 2,
        "two external documents do not increase the app DOM webview count");
    BOOL hasExternalWebview = NO;
    for (NSDictionary *webview in facts[@"webviews"]) {
        if (![webview[@"main"] boolValue]) { hasExternalWebview = YES; break; }
    }
    check(hasExternalWebview, "the app DOM identity is not inferred from drawing order");
    check(sp_window_main_webview(window) == main, "registered app DOM identity survives native document creation");
    char *hitJSON = sp_window_hit(window, sp_window_composition(window), 790, 490);
    NSDictionary *mainHit = [NSJSONSerialization JSONObjectWithData:
        [NSData dataWithBytes:hitJSON length:strlen(hitJSON)] options:0 error:nil];
    sp_facts_free(hitJSON);
    check([mainHit[@"main"] boolValue], "main input identity is independent of external document drawing order");
    for (int i = 0; i < 2; i++) { [documents[i] removeFromSuperview]; [documents[i] release]; }
    check(main.pageZoom == 1, "logical surfaces do not change app DOM zoom");
    NSView *surface = (NSView *)surfaces[0];
    check(surface.layer.masksToBounds, "surface clips native descendants");
    // contract: view.composition.dom-removed
    check(sp_surface_main_webview(surface) == NULL, "a surface without a view has no app DOM of its own; the hybrid composition is removed");
    NSView *plane = (NSView *)sp_surface_native_plane(surface);
    check(plane.superview == surface, "native plane belongs to its logical surface");
    NSView *coordinates = surface.superview;
    check(coordinates.superview == main.superview, "native coordinates and app DOM share a compositor");
    check([main.superview.subviews indexOfObject:coordinates] > [main.superview.subviews indexOfObject:main],
        "native content is placed in the compositor above the transparent app DOM backing");
    double rect[4] = {0};
    webviewGetFrame(surface, rect);
    check(rect[0] == 20 && rect[1] == 50 && rect[2] == 220,
        "surface placement preserves window coordinates");
    check(NSEqualRects(plane.frame, surface.bounds), "native plane fills its surface");
    NSTextField *field = [[[NSTextField alloc] initWithFrame:NSMakeRect(0, 0, 100, 40)] autorelease];
    [plane addSubview:field];
    NSPoint fieldPoint = [field convertPoint:NSMakePoint(10, 10) toView:window.contentView.superview];
    NSView *hit = [window.contentView hitTest:fieldPoint];
    check(hit == field || [hit isDescendantOf:field], "native content receives input through the app DOM");
    double overlay[5] = {0, 0, 0, 0, 1};
    webviewSetSurfaceOverlays(surface, overlay, 1);
    hit = [window.contentView hitTest:fieldPoint];
    check(hit == main || [hit isDescendantOf:main], "declared DOM overlay owns input above native content");
    webviewSetSurfaceOverlays(surface, NULL, 0);
    double modal[5] = {0, 0, 800, 500, 0};
    sp_surface_set_window_overlays(window, modal, 1);
    hit = [window.contentView hitTest:fieldPoint];
    check(hit == main || [hit isDescendantOf:main], "window DOM modal blocks native document input");
    sp_surface_set_window_overlays(window, NULL, 0);
    hit = [window.contentView hitTest:fieldPoint];
    check(hit == field || [hit isDescendantOf:field], "closing a DOM modal restores native input");
    check(coordinates.layer.mask == nil, "an overlay without a cut leaves the container of the surface hosts whole");
    // An error toast of the page is a window overlay with cut: the container of the surface hosts leaves it out, so the main web view
    // shows through at the toast and takes the pointer there (docs/spec/native-modals.md#toast-overlay).
    NSRect fieldInMain = [field convertRect:field.bounds toView:main];
    double toast[5] = {NSMinX(fieldInMain), NSMinY(fieldInMain), 40, 20, 1};
    sp_surface_set_window_overlays(window, toast, 1);
    CAShapeLayer *cut = (CAShapeLayer *)coordinates.layer.mask;
    check([cut isKindOfClass:CAShapeLayer.class], "a cut overlay masks the container of the surface hosts");
    NSPoint inToast = [coordinates convertPointToLayer:[coordinates convertPoint:NSMakePoint(NSMinX(fieldInMain) + 5, NSMinY(fieldInMain) + 5) fromView:main]];
    NSPoint besideToast = [coordinates convertPointToLayer:[coordinates convertPoint:NSMakePoint(NSMinX(fieldInMain) + 60, NSMinY(fieldInMain) + 5) fromView:main]];
    check(!CGPathContainsPoint(cut.path, NULL, inToast, true), "the mask leaves out the rectangle of the cut");
    check(CGPathContainsPoint(cut.path, NULL, besideToast, true), "the mask keeps the container beside the cut");
    hit = [window.contentView hitTest:[main convertPoint:NSMakePoint(NSMinX(fieldInMain) + 5, NSMinY(fieldInMain) + 5) toView:window.contentView.superview]];
    check(hit == main || [hit isDescendantOf:main], "the main web view takes the pointer at a cut");
    sp_surface_set_window_overlays(window, NULL, 0);
    check(coordinates.layer.mask == nil, "removing the cut removes the mask");
    NSPoint outside = [surface convertPoint:NSMakePoint(-1, 10) toView:window.contentView.superview];
    hit = [window.contentView hitTest:outside];
    check(hit != field && ![hit isDescendantOf:field], "native input cannot cross the surface boundary");
    // Layout preparation hides the surface until the DOM is drawn and shows it again. The keyboard owner must not
    // change in between. The return of the keyboard waits for the release of a press that a person holds, which the machine reports for
    // every application, so a person who held the left button during the check failed it. The check holds such a press itself and
    // makes its window the virtual key window, which reads no press of the person, so it judges the keyboard of its own window and not
    // the mouse or the front application of the machine.
    Method pressed = class_getClassMethod(NSEvent.class, @selector(pressedMouseButtons));
    IMP machineButtons = method_setImplementation(pressed, (IMP)personHoldsLeftButton);
    check(sp_input_virtual_enter((__bridge void *)window), "the test window becomes the virtual key window");
    WKWebView *focusedDocument = [[[WKWebView alloc] initWithFrame:NSMakeRect(0, 0, 100, 40)] autorelease];
    [plane addSubview:focusedDocument];
    check([window makeFirstResponder:focusedDocument], "a document in the surface takes keyboard focus");
    webviewSetSurfaceHidden(surface, true);
    webviewSetSurfaceHidden(surface, false);
    check(window.firstResponder == focusedDocument,
        [[NSString stringWithFormat:@"a transient surface hide keeps the document's keyboard focus: %@",
            NSStringFromClass(window.firstResponder.class)] UTF8String]);
    webviewSetSurfaceHidden(surface, true);
    [window makeFirstResponder:main];
    webviewSetSurfaceHidden(surface, false);
    check(window.firstResponder == main, "a focus change while the surface is hidden is not replaced on show");
    sp_input_virtual_end("the keyboard checks of a hidden surface ended");
    method_setImplementation(pressed, machineButtons);
    [focusedDocument removeFromSuperview];
    webviewSetSurfaceAlpha(surface, 0.5);
    check(surface.alphaValue == 0.5, "dimming applies to the logical surface");
    webviewSetSurfaceHidden(surface, true);
    check(surface.hidden, "hiding a surface hides its native descendants");
    check(!main.hidden, "hiding one surface does not hide the app DOM");
    for (int i = 0; i < 3; i++) sp_surface_close(surfaces[i]);
    check(coordinates.subviews.count == 0, "closing all surfaces releases native containers");
    check(webviews(window.contentView) == 1, "surface closure preserves the app DOM");
    [main release];
    [window close];
    [window release];
    return failures ? 1 : 0;
} }
