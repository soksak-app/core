// The host binding of the keyboard input source on Linux (input_source.h).
#include "host_api_input_source.h"

#include <stdlib.h>
#include "application_log.h"
#include "host_callbacks.h"
#include "input_source.h"
#include "main_thread_linux.h"

// The callback runs its host function on the worker, and the native calls run on the main thread (main_thread_linux.h).
typedef struct {
    uintptr_t callback;
    const char *error;
} adoptionAnswer;

static void adoptedOnWorker(void *context) {
    adoptionAnswer *answer = context;
    sp_host_diagnostic_callback_native_input_source_adopted(answer->callback, (char *)answer->error);
}

static void adopted(void *context, const char *error) {
    adoptionAnswer answer = {(uintptr_t)context, error};
    hostRunOnWorker(adoptedOnWorker, &answer);
}

typedef struct {
    const char *identifier;
    uintptr_t callback;
} selectCall;

static void selectOnMain(void *context) {
    selectCall *call = context;
    sp_input_source_select_and_await(call->identifier, (const void *)call->callback, adopted, (void *)call->callback);
}

void inputSourceSelectAndAwait(const char *identifier, uintptr_t callback) {
    selectCall call = {identifier, callback};
    hostRunOnMain(selectOnMain, &call);
}

typedef struct {
    uintptr_t callback;
    const char *reason;
} endCall;

static void endOnMain(void *context) {
    endCall *call = context;
    sp_input_source_selection_end((const void *)call->callback, call->reason);
}

void endInputSourceSelection(uintptr_t callback, const char *reason) {
    endCall call = {callback, reason};
    hostRunOnMain(endOnMain, &call);
}

// The host function has no error channel, so the reason of a failed read is written to the application log and the function
// returns NULL.
static void currentOnMain(void *context) {
    char *error = NULL;
    char *current = sp_input_source_current(&error);
    if (!current) {
        sp_log_error("input source", error);
        free(error);
    }
    *(char **)context = current;
}

char *main_sp_input_source_current(void) {
    char *current = NULL;
    hostRunOnMain(currentOnMain, &current);
    return current;
}

const char *inputSourceRoleIdentifier(const char *role) { return sp_input_source_role_identifier(role); }
const char *inputSourceIdentifierRole(const char *identifier) { return sp_input_source_identifier_role(identifier); }
