// The window composition of a gpuikit window on macOS (composition_view.h).
#import <Cocoa/Cocoa.h>
#include <stdlib.h>
#include <string.h>
#import "composition_view.h"
#import "private/appkit.h"
#import "webview_geometry.h"
#import "window_facts.h"

// Writes the reason of a refusal to *error, which the caller frees with free.
static void *refused(char **error, const char *reason) {
    if (error) *error = strdup(reason);
    return NULL;
}

void *sp_composition_view_open(void *handle, char **error) {
    NSCAssert(NSThread.isMainThread, @"the window composition belongs to the UI thread");
    if (error) *error = NULL;
    id object = (id)handle;
    if (![object isKindOfClass:NSWindow.class]) return refused(error, "the window composition names no window");
    NSWindow *window = (NSWindow *)object;
    NSView *content = window.contentView;
    if (!content) return refused(error, "the window has no content view for the window composition");
    if (sp_window_main_webview(window)) {
        return refused(error, "the window holds a main web view, whose composition already holds the surface hosts");
    }
    // GPUI keeps the plain content view of AppKit and adds its view as a subview of it, so the view of the framework is the first
    // view below the content view that takes the first responder (sp_window_framework_key_view), which may be the content view.
    NSView *framework = (NSView *)sp_window_framework_key_view(window);
    if (!framework) {
        return refused(error, "no view below the content view takes the first responder, so no view of the framework takes the "
            "keyboard of the workbench below the window composition");
    }
    NSView *composition = (NSView *)sp_window_native_view(window);
    if (!sp_window_native_view_lies_above(composition)) {
        return refused(error, "the native view of the window is no window composition");
    }
    if (composition.superview != content || content.subviews.lastObject != composition) {
        // The view stays alive while it moves: the window holds it (sp_window_native_view).
        [composition removeFromSuperview];
        [content addSubview:composition positioned:NSWindowAbove relativeTo:nil];
    }
    // AppKit gives a drag to the topmost view that registered its types, and to the window only when no view did, so the composition
    // passes every drag to the drag destination that AppKit would choose without it: the view of the framework when it registered
    // dragged types, or else the window, on which GPUI registers them (docs/spec/native-surfaces.md#input-over-native-views).
    id destination = framework.registeredDraggedTypes.count == 0 && window.registeredDraggedTypes.count > 0 ? window : framework;
    if (!sp_window_native_view_forward_drops(composition, destination)) {
        return refused(error, "the window composition does not pass its drags to the view of the framework");
    }
    composition.frame = content.bounds;
    composition.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    // The window moves only through its declared drag regions, as a window with a main web view does
    // (sp_webview_window_composition of webview_geometry.m, docs/spec/native-surfaces.md#layout-transaction).
    window.movableByWindowBackground = NO;
    return composition;
}
