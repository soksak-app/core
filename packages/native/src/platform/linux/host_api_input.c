// The host binding entry points of the input of a window on Linux (host_api_input.h). Each runs its native call on the main thread
// through hostRunOnMain, and each callback runs its host function on the worker through hostRunOnWorker (main_thread_linux.h).
#include "host_api_input.h"

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

#include "host_callbacks.h"
#include "input_inject.h"
#include "input_virtual.h"
#include "main_thread_linux.h"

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
