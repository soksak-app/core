#include "host_api_ui_queue.h"

#include "ui_queue.h"
#include "main_thread_linux.h"
#include "host_callbacks.h"

static void runOnWorker(void *context) { sp_host_callback_native_ui_run((uintptr_t)context); }

// The main queue runs the step in C: the work runs on the worker while the main thread waits (main_thread_linux.h).
static void nativeUIRun(uintptr_t context) { hostRunOnWorker(runOnWorker, (void *)context); }

void uiEnqueue(uintptr_t context) { sp_ui_enqueue(nativeUIRun, context); }
void installMainThread(uintptr_t worker, uintptr_t main) {
    hostInstallMainThread((sp_main_thread_function)worker, (sp_main_thread_function)main);
}
void mainThreadInstalled(bool *worker, bool *main) { hostMainThreadInstalled(worker, main); }
