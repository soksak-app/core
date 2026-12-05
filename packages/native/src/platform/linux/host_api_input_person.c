// The host binding of the diagnostic action of a person on Linux (input_person.h).
#include "host_api_input_person.h"

#include "input_person.h"
#include "main_thread_linux.h"

typedef struct {
    uintptr_t window;
    const char *action;
    double x, y;
    char **error;
    bool done;
} personCall;

static void personOnMain(void *context) {
    personCall *call = context;
    call->done = sp_input_person((void *)call->window, call->action, call->x, call->y, call->error);
}

// The native call runs on the main thread (main_thread_linux.h).
bool main_sp_input_person(uintptr_t window, const char *action, double x, double y, char **error) {
    personCall call = {window, action, x, y, error, false};
    hostRunOnMain(personOnMain, &call);
    return call.done;
}
