// The host binding of the diagnostic input reference on Linux (input_reference.h).
#include "host_api_input_reference.h"

#include "host_callbacks.h"
#include "input_reference.h"
#include "main_thread_linux.h"

// The callback runs its host function on the worker, and the native calls run on the main thread (main_thread_linux.h).
typedef struct {
    uintptr_t context;
    const char *value;
    const char *failure;
} referenceAnswer;

static void replyOnWorker(void *context) {
    referenceAnswer *answer = context;
    sp_host_diagnostic_callback_input_reference_reply(answer->context, (char *)answer->value, (char *)answer->failure);
}

static void referenceReply(void *context, const char *value, const char *failure) {
    referenceAnswer answer = {(uintptr_t)context, value, failure};
    hostRunOnWorker(replyOnWorker, &answer);
}

typedef struct {
    uintptr_t window;
    const char *action;
    const char *document;
    uintptr_t context;
} referenceCall;

static void referenceOnMain(void *context) {
    referenceCall *call = context;
    sp_input_reference((void *)call->window, call->action, call->document, referenceReply, (void *)call->context);
}

void inputReference(uintptr_t window, const char *action, const char *document, uintptr_t context) {
    referenceCall call = {window, action, document, context};
    hostRunOnMain(referenceOnMain, &call);
}

typedef struct {
    uintptr_t window;
    const char *reason;
} endCall;

static void endOnMain(void *context) {
    endCall *call = context;
    sp_input_reference_end((void *)call->window, call->reason);
}

void endInputReferenceWait(uintptr_t window, const char *reason) {
    endCall call = {window, reason};
    hostRunOnMain(endOnMain, &call);
}
