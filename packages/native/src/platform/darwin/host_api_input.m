// Native implementation of the host binding helpers formerly owned by input.go.
#include "host_api_input.h"

#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include "input_inject.h"
#include "input_virtual.h"
#include "application_log.h"
#include "main_thread.h"
#include "host_callbacks.h"
#import "observe_objc.h"
#include "webview_geometry.h"
#import <Cocoa/Cocoa.h>

static void activated(void *context, sp_activate_result result, const char *frontmost) {
    hostRunOnWorker(^{ sp_host_callback_input_activated((uintptr_t)context, (int)result, (char *)frontmost); });
}
void activateWindowAt(uintptr_t window, double x, double y, uintptr_t handle) {
    hostRunOnMain(^{ sp_input_activate_at((void *)window, x, y, activated, (void *)handle); });
}

static void delivered(void *context, sp_input_result result, const sp_input_held *held, void *view) {
    hostRunOnWorker(^{ sp_host_callback_input_delivered((uintptr_t)context, (int)result, (sp_input_held *)held, (uintptr_t)view); });
}
// pointer is a C string that the block frees after the delivery took it.
void injectPointer(uintptr_t window, char *pointer, double x, double y, int phase, int button, double deltaX, double deltaY, int clicks,
    uintptr_t handle) {
    hostRunOnMain(^{
        sp_input_pointer_then((void *)window, pointer, x, y, phase, button, deltaX, deltaY, clicks, delivered, (void *)handle);
        free(pointer);
    });
}

// Announces one step of a left button drag in page coordinates. phase is 0 for press, 1 for move and 2 for release.

// Finds the first surface host while going up from a view to the content view and reports the press of that surface to the host
// with a callback that needs no answer. The class of the view is native state, so the walk enters no Go step for a view on the
// way up (docs/spec/hosts.md#main-thread-of-the-wails-host). It returns whether a surface was found. This value shows whether the
// input started in a view of this app and not in the page.
static int surfaceWalk(uintptr_t owner, NSView* view, NSView* content) {
    while (view != nil && view != content) {
        if (sp_surface_is_host(view)) {
            hostRunOnWorker(^{ sp_host_callback_surface_pressed(owner, (void*)view); });
            return 1;
        }
        view = [view superview];
    }
    return 0;
}

// A surface is a native view, so a press over a surface does not reach the page. One monitor of the app receives the presses and
// drags of the left button and announces the target view and the position of the input. The target of a press is found with
// hitTest:. A key input is not a press (docs/spec/text-size.md#scope), so the monitor reports none: the keyboard follows the focus
// ring, and a change of the first responder is reported through the responder facts of the window.
//
// The position of a drag must be converted. The grab region of a boundary is wider than the passage between two cards, so when the passage
// width is one line, that whole region is over a surface and a press inside it does not reach the page.
// The page decides the meaning of the position, and this function computes the page
// coordinates from the height of the content view that the page view filled.
//
// A drag that started in the page is handled by the page, so it is not delivered. Delivering it would pile up one message per pointer move on the thread
// that redraws the plane.
//
// The monitor returns the event without changing it, so the view also receives the event.
static uintptr_t surfaceWatchMouseOnMain(void* nsWindow, uintptr_t owner) {
    __block int surfaceDragging = 0;
    NSWindow* window = (NSWindow*)nsWindow;
    NSEventMask mask = NSEventMaskLeftMouseDown | NSEventMaskLeftMouseDragged | NSEventMaskLeftMouseUp;
    return (uintptr_t)sp_observe_local_monitor("host_input.surface", SP_OBSERVE_COUNT, mask, ^NSEvent*(NSEvent* event) {
        if ([event window] == window) {
            NSView* content = [window contentView];
            NSEventType type = [event type];
            NSPoint at = [event locationInWindow];
            double x = at.x;
            double y = [content bounds].size.height - at.y;
            if (type == NSEventTypeLeftMouseDown) {
                surfaceDragging = surfaceWalk(owner, [content hitTest:at], content);
                if (surfaceDragging) hostRunOnWorker(^{ sp_host_callback_surface_point(owner, 0, x, y); });
            } else if (surfaceDragging) {
                int phase = type == NSEventTypeLeftMouseDragged ? 1 : 2;
                hostRunOnWorker(^{ sp_host_callback_surface_point(owner, phase, x, y); });
                if (type == NSEventTypeLeftMouseUp) surfaceDragging = 0;
            }
        }
        return event;
    });
}

uintptr_t surfaceWatchMouse(uintptr_t nsWindow, uintptr_t owner) {
    return ON_MAIN(uintptr_t, surfaceWatchMouseOnMain((void *)nsWindow, owner));
}

void surfaceUnwatchMouse(uintptr_t monitor) {
    hostRunOnMain(^{ if (monitor) [NSEvent removeMonitor:(id)monitor]; });
}

int main_sp_input_key(uintptr_t window, const char *key, const char *text, unsigned int modifiers, bool down, const char **reason) {
    return ON_MAIN(sp_input_result, sp_input_key((void *)window, key, text, modifiers, down, reason));
}

int main_sp_input_text(uintptr_t window, int phase, const char *text, long selection_start, long selection_length, long replacement_start,
    long replacement_length) {
    return ON_MAIN(sp_input_result, sp_input_text((void *)window, (sp_input_text_phase)phase, text, selection_start, selection_length,
        replacement_start, replacement_length));
}

void main_sp_input_virtual_end(const char *reason) {
    if (reason == NULL) {
        hostRunOnMain(^{
            sp_log_error("input virtual", "main_sp_input_virtual_end requires a reason");
        });
        return;
    }
    // The block runs after the call returned, so it copies the text of the reason for itself and ends on the main thread.
    hostRunOnMain(^{
        NSString *held = [NSString stringWithUTF8String:reason];
        sp_input_virtual_end(held.UTF8String);
    });
}
