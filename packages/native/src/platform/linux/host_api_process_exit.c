#include "host_api_process_exit.h"

#include <stdbool.h>
#include <stdint.h>
#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "process_exit.h"

// The callback runs its host function on the worker, and the native calls run on the main thread (main_thread_linux.h).
typedef struct {
    void *context;
    bool exited;
} exitAnswer;

static void answerOnWorker(void *context) {
    exitAnswer *answer = context;
    sp_host_diagnostic_callback_process_exit_answered((uintptr_t)answer->context, answer->exited);
}

static void answered(void *context, bool exited) {
    exitAnswer answer = {context, exited};
    hostRunOnWorker(answerOnWorker, &answer);
}

typedef struct {
    int32_t pid;
    uintptr_t handle;
} exitWaitCall;

static void startWait(void *context) {
    exitWaitCall *call = context;
    sp_process_when_exited(call->pid, answered, (void *)call->handle);
}

void whenExited(int32_t pid, uintptr_t handle) {
    exitWaitCall call = {pid, handle};
    hostRunOnMain(startWait, &call);
}

static void endWait(void *context) { sp_process_exit_end(context); }

void endExitWait(uintptr_t handle) { hostRunOnMain(endWait, (void *)handle); }
