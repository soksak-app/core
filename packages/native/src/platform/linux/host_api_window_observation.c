// The observations of a window for the language host libraries (host_api_window.h, window_observation_linux.h). Each function runs
// its body on the thread that runs the default GLib main context, and each change runs its host callback on the worker
// (main_thread_linux.h).
#include "application_log.h"
#include "host_api_window.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "window_facts.h"
#include "window_observation_linux.h"

typedef enum { responderKind, cursorKind, sheetKind } observationKind;

static void responderOnWorker(void *context) { sp_host_callback_native_responder_changed((uintptr_t)context); }
static void cursorOnWorker(void *context) { sp_host_callback_native_cursor_changed((uintptr_t)context); }
static void sheetOnWorker(void *context) { sp_host_callback_native_sheet_changed((uintptr_t)context); }

static void responderChanged(void *context) { hostRunOnWorker(responderOnWorker, context); }
static void cursorChanged(void *context) { hostRunOnWorker(cursorOnWorker, context); }
static void sheetChanged(void *context) { hostRunOnWorker(sheetOnWorker, context); }

typedef struct {
    observationKind kind;
    uintptr_t window;
    uintptr_t callback;
    void *observation;
} observeCall;

static void observeOnMain(void *context) {
    observeCall *call = context;
    GtkWindow *window = GTK_IS_WINDOW((void *)call->window) ? GTK_WINDOW((void *)call->window) : NULL;
    void *callback = (void *)call->callback;
    switch (call->kind) {
        case responderKind:
            call->observation = sp_window_observe_responder(window, responderChanged, callback);
            break;
        case cursorKind:
            call->observation = sp_window_observe_cursor(window, cursorChanged, callback);
            break;
        case sheetKind:
            call->observation = sp_window_observe_sheet(window, sheetChanged, callback);
            break;
    }
}

static void *observe(observationKind kind, uintptr_t window, uintptr_t callback) {
    observeCall call = {kind, window, callback, NULL};
    hostRunOnMain(observeOnMain, &call);
    return call.observation;
}

void *nativeWindowObserveResponder(uintptr_t window, uintptr_t callback) { return observe(responderKind, window, callback); }
void *nativeWindowObserveCursor(uintptr_t window, uintptr_t callback) { return observe(cursorKind, window, callback); }
void *nativeWindowObserveSheet(uintptr_t window, uintptr_t callback) { return observe(sheetKind, window, callback); }

static void endResponderOnMain(void *observation) { sp_window_end_responder_observation(observation); }
static void endCursorOnMain(void *observation) { sp_window_end_cursor_observation(observation); }
static void endSheetOnMain(void *observation) { sp_window_end_sheet_observation(observation); }

void main_sp_window_end_responder_observation(void *observation) { hostRunOnMain(endResponderOnMain, observation); }
void main_sp_input_virtual_end_cursor_observation(void *observation) { hostRunOnMain(endCursorOnMain, observation); }
void main_sp_window_end_sheet_observation(void *observation) { hostRunOnMain(endSheetOnMain, observation); }

// The receiver of an occlusion observation of a language host library, whose change and release run on the worker.
typedef struct {
    sp_window_on_screen_changed changed;
    sp_window_context_release release;
    void *context;
} occlusionReceiver;

typedef struct {
    occlusionReceiver *receiver;
    bool onScreen;
} occlusionDelivery;

static void occlusionOnWorker(void *context) {
    occlusionDelivery *delivery = context;
    delivery->receiver->changed(delivery->receiver->context, delivery->onScreen);
}

static void occlusionChanged(void *context, bool onScreen) {
    occlusionDelivery delivery = {context, onScreen};
    hostRunOnWorker(occlusionOnWorker, &delivery);
}

static void occlusionReleaseOnWorker(void *context) {
    occlusionReceiver *receiver = context;
    receiver->release(receiver->context);
}

static void occlusionReleased(void *context) {
    hostRunOnWorker(occlusionReleaseOnWorker, context);
    g_free(context);
}

typedef struct {
    uintptr_t window;
    occlusionReceiver *receiver;
    bool observed;
} occlusionCall;

static void observeOcclusionOnMain(void *context) {
    occlusionCall *call = context;
    GtkWindow *window = GTK_IS_WINDOW((void *)call->window) ? GTK_WINDOW((void *)call->window) : NULL;
    call->observed = sp_window_observe_occlusion(window, occlusionChanged, occlusionReleased, call->receiver);
}

bool main_sp_window_observe_occlusion(uintptr_t window, sp_window_on_screen_changed changed, sp_window_context_release release,
    void *context) {
    if (!changed || !release) {
        sp_log_error("window occlusion", "the change or the release of the occlusion observation is missing");
        return false;
    }
    occlusionReceiver *receiver = g_new(occlusionReceiver, 1);
    *receiver = (occlusionReceiver){changed, release, context};
    occlusionCall call = {window, receiver, false};
    hostRunOnMain(observeOcclusionOnMain, &call);
    if (!call.observed) g_free(receiver);
    return call.observed;
}

// The receiver of a scale observation of a language host library, whose change and release run on the worker.
typedef struct {
    sp_window_scale_changed changed;
    sp_window_context_release release;
    void *context;
} scaleReceiver;

typedef struct {
    scaleReceiver *receiver;
    int scale;
} scaleDelivery;

static void scaleOnWorker(void *context) {
    scaleDelivery *delivery = context;
    delivery->receiver->changed(delivery->receiver->context, delivery->scale);
}

static void scaleChanged(void *context, int scale) {
    scaleDelivery delivery = {context, scale};
    hostRunOnWorker(scaleOnWorker, &delivery);
}

static void scaleReleaseOnWorker(void *context) {
    scaleReceiver *receiver = context;
    receiver->release(receiver->context);
}

static void scaleReleased(void *context) {
    hostRunOnWorker(scaleReleaseOnWorker, context);
    g_free(context);
}

typedef struct {
    uintptr_t window;
    scaleReceiver *receiver;
    bool observed;
} scaleCall;

static void observeScaleOnMain(void *context) {
    scaleCall *call = context;
    GtkWindow *window = GTK_IS_WINDOW((void *)call->window) ? GTK_WINDOW((void *)call->window) : NULL;
    call->observed = sp_window_observe_scale(window, scaleChanged, scaleReleased, call->receiver);
}

bool main_sp_window_observe_scale(uintptr_t window, sp_window_scale_changed changed, sp_window_context_release release,
    void *context) {
    if (!changed || !release) {
        sp_log_error("window scale", "the change or the release of the scale observation is missing");
        return false;
    }
    scaleReceiver *receiver = g_new(scaleReceiver, 1);
    *receiver = (scaleReceiver){changed, release, context};
    scaleCall call = {window, receiver, false};
    hostRunOnMain(observeScaleOnMain, &call);
    if (!call.observed) g_free(receiver);
    return call.observed;
}
