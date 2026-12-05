// The host binding entry points of the input of a window on Linux (host_api_input.h). Each runs its native call on the main thread
// through hostRunOnMain, and each callback runs its host function on the worker through hostRunOnWorker (main_thread_linux.h).
#include "host_api_input.h"

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

#include <gtk/gtk.h>

#include "application_log.h"
#include "host_callbacks.h"
#include "input_inject.h"
#include "input_virtual.h"
#include "main_thread_linux.h"
#include "observe_glib.h"
#include "webview_geometry.h"

typedef struct {
    uintptr_t handle;
    int result;
    char *frontmost;
} activatedCall;

static void activatedOnWorker(void *context) {
    activatedCall *call = context;
    sp_host_callback_input_activated(call->handle, call->result, call->frontmost);
}

static void activated(void *context, sp_activate_result result, const char *frontmost) {
    activatedCall call = {(uintptr_t)context, (int)result, (char *)frontmost};
    hostRunOnWorker(activatedOnWorker, &call);
}

typedef struct {
    uintptr_t window;
    double x, y;
    uintptr_t handle;
} activateCall;

static void activateOnMain(void *context) {
    activateCall *call = context;
    sp_input_activate_at((void *)call->window, call->x, call->y, activated, (void *)call->handle);
}

void activateWindowAt(uintptr_t window, double x, double y, uintptr_t handle) {
    activateCall call = {window, x, y, handle};
    hostRunOnMain(activateOnMain, &call);
}

typedef struct {
    uintptr_t handle;
    int result;
    sp_input_held *held;
    uintptr_t view;
} deliveredCall;

static void deliveredOnWorker(void *context) {
    deliveredCall *call = context;
    sp_host_callback_input_delivered(call->handle, call->result, call->held, call->view);
}

static void delivered(void *context, sp_input_result result, const sp_input_held *held, void *view) {
    deliveredCall call = {(uintptr_t)context, (int)result, (sp_input_held *)held, (uintptr_t)view};
    hostRunOnWorker(deliveredOnWorker, &call);
}

typedef struct {
    uintptr_t window;
    char *pointer;
    double x, y, deltaX, deltaY;
    int phase, button, clicks;
    uintptr_t handle;
} pointerCall;

static void pointerOnMain(void *context) {
    pointerCall *call = context;
    sp_input_pointer_then((void *)call->window, call->pointer, call->x, call->y, call->phase, call->button, call->deltaX,
        call->deltaY, call->clicks, delivered, (void *)call->handle);
}

// pointer is a C string that this function frees after the delivery took it: sp_input_pointer_then copies a name that waits.
void injectPointer(uintptr_t window, char *pointer, double x, double y, int phase, int button, double deltaX, double deltaY, int clicks,
    uintptr_t handle) {
    pointerCall call = {window, pointer, x, y, deltaX, deltaY, phase, button, clicks, handle};
    hostRunOnMain(pointerOnMain, &call);
    free(pointer);
}

typedef struct {
    uintptr_t window;
    const char *key;
    const char *text;
    unsigned int modifiers;
    bool down;
    int result;
    const char **reason;
} keyCall;

static void keyOnMain(void *context) {
    keyCall *call = context;
    call->result = sp_input_key((void *)call->window, call->key, call->text, call->modifiers, call->down, call->reason);
}

int main_sp_input_key(uintptr_t window, const char *key, const char *text, unsigned int modifiers, bool down, const char **reason) {
    keyCall call = {window, key, text, modifiers, down, SP_INPUT_REJECTED, reason};
    hostRunOnMain(keyOnMain, &call);
    return call.result;
}

typedef struct {
    uintptr_t window;
    int phase;
    const char *text;
    long selectionStart, selectionLength, replacementStart, replacementLength;
    int result;
} textCall;

static void textOnMain(void *context) {
    textCall *call = context;
    call->result = sp_input_text((void *)call->window, (sp_input_text_phase)call->phase, call->text, call->selectionStart,
        call->selectionLength, call->replacementStart, call->replacementLength);
}

int main_sp_input_text(uintptr_t window, int phase, const char *text, long selection_start, long selection_length, long replacement_start,
    long replacement_length) {
    textCall call = {window, phase, text, selection_start, selection_length, replacement_start, replacement_length, SP_INPUT_REJECTED};
    hostRunOnMain(textOnMain, &call);
    return call.result;
}

static void virtualEndOnMain(void *context) { sp_input_virtual_end(context); }

// A reason is required (docs/spec/exposure.md#methods); the binding rejects a request without one before it calls, so a NULL
// reason is a defect of the binding, which ends the process with the name of the function.
void main_sp_input_virtual_end(const char *reason) {
    if (reason == NULL) {
        fprintf(stderr, "main_sp_input_virtual_end requires a reason\n");
        abort();
    }
    hostRunOnMain(virtualEndOnMain, (void *)reason);
}

// A surface host is a native widget above the page, so a press over a surface host does not reach the page. One watch of the
// window receives the presses and drags of the left button through a drag gesture of the window in the capture phase, which GTK
// runs from the window down to the widget of the event before that widget handles it, and announces the surface host and the
// position of the input. The widget of the press is the widget whose GdkWindow GDK gave the press through the input regions of the
// windows; the windows of a host pass the pointer through, so a press on a part of a host that holds no widget reaches the page and
// is no press of the host, and a widget of a host receives the moves and the release of its drag when it selects them. A key input is not a press (docs/spec/text-size.md#scope), so the watch reports none. The gesture claims
// no sequence, so the widget of the event still receives each event.
//
// The position is converted to the page of the main web view, which fills the window composition, so the page decides the meaning
// of the position. A drag that started in the page is handled by the page, so it is not delivered.
typedef struct {
    GtkWindow *window;
    uintptr_t owner;
    GtkGesture *drag;
    bool dragging;
    double startX, startY; // the press in the coordinates of the window
    double left, top;      // the origin of the composition in the coordinates of the window at the press
} mouseWatch;

typedef struct {
    uintptr_t owner;
    void *view;
} pressedCall;

static void pressedOnWorker(void *context) {
    pressedCall *call = context;
    sp_host_callback_surface_pressed(call->owner, call->view);
}

typedef struct {
    uintptr_t owner;
    int phase;
    double x, y;
} pointCall;

static void pointOnWorker(void *context) {
    pointCall *call = context;
    sp_host_callback_surface_point(call->owner, call->phase, call->x, call->y);
}

static void reportPoint(mouseWatch *watch, int phase, double offsetX, double offsetY) {
    pointCall call = {watch->owner, phase, watch->startX + offsetX - watch->left, watch->startY + offsetY - watch->top};
    hostRunOnWorker(pointOnWorker, &call);
}

static void dragBegun(GtkGestureDrag *gesture, double x, double y, mouseWatch *watch) {
    GtkGesture *base = GTK_GESTURE(gesture);
    const GdkEvent *event = gtk_gesture_get_last_event(base, gtk_gesture_single_get_current_sequence(GTK_GESTURE_SINGLE(gesture)));
    GtkWidget *host = event ? sp_surface_host_of(gtk_get_event_widget((GdkEvent *)event)) : NULL;
    GtkWidget *composition = sp_window_composition(watch->window);
    int left = 0, top = 0;
    watch->dragging = host && composition &&
        gtk_widget_translate_coordinates(composition, GTK_WIDGET(watch->window), 0, 0, &left, &top);
    if (!watch->dragging) return;
    watch->startX = x;
    watch->startY = y;
    watch->left = left;
    watch->top = top;
    pressedCall pressed = {watch->owner, host};
    hostRunOnWorker(pressedOnWorker, &pressed);
    reportPoint(watch, 0, 0, 0);
}

static void dragUpdated(GtkGestureDrag *gesture, double offsetX, double offsetY, mouseWatch *watch) {
    (void)gesture;
    if (watch->dragging) reportPoint(watch, 1, offsetX, offsetY);
}

static void dragEnded(GtkGestureDrag *gesture, double offsetX, double offsetY, mouseWatch *watch) {
    (void)gesture;
    if (!watch->dragging) return;
    watch->dragging = false;
    reportPoint(watch, 2, offsetX, offsetY);
}

typedef struct {
    uintptr_t window;
    uintptr_t owner;
    mouseWatch *watch;
} watchCall;

static void watchOnMain(void *context) {
    watchCall *call = context;
    if (!GTK_IS_WINDOW((void *)call->window)) {
        sp_log_error("surface input", "surfaceWatchMouse names no GTK window");
        return;
    }
    mouseWatch *watch = g_new0(mouseWatch, 1);
    watch->window = GTK_WINDOW((void *)call->window);
    watch->owner = call->owner;
    watch->drag = gtk_gesture_drag_new(GTK_WIDGET(watch->window));
    gtk_gesture_single_set_button(GTK_GESTURE_SINGLE(watch->drag), GDK_BUTTON_PRIMARY);
    gtk_event_controller_set_propagation_phase(GTK_EVENT_CONTROLLER(watch->drag), GTK_PHASE_CAPTURE);
    sp_observe_signal("host_input.surface", SP_OBSERVE_COUNT, watch->drag, "drag-begin", G_CALLBACK(dragBegun), watch, 0);
    sp_observe_signal("host_input.surface", SP_OBSERVE_COUNT, watch->drag, "drag-update", G_CALLBACK(dragUpdated), watch, 0);
    sp_observe_signal("host_input.surface", SP_OBSERVE_COUNT, watch->drag, "drag-end", G_CALLBACK(dragEnded), watch, 0);
    call->watch = watch;
}

// Returns the watch, or 0 after an error in the application log when window is no GTK window.
uintptr_t surfaceWatchMouse(uintptr_t window, uintptr_t owner) {
    watchCall call = {window, owner, NULL};
    hostRunOnMain(watchOnMain, &call);
    return (uintptr_t)call.watch;
}

// The gesture holds a weak reference to its window, so the watch of a window that was destroyed ends as well.
static void unwatchOnMain(void *context) {
    mouseWatch *watch = context;
    g_object_unref(watch->drag);
    g_free(watch);
}

void surfaceUnwatchMouse(uintptr_t monitor) {
    if (monitor) hostRunOnMain(unwatchOnMain, (void *)monitor);
}
