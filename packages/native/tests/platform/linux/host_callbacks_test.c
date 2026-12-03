// Native callbacks are installed as a complete table, copied once, and dispatched without a link to Go symbols.
#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "host_api_ui_queue.h"
#include "support/event_wait.h"
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

// The entries of the callback tables that a case does not judge. A table installs only when every entry is set, so each case
// that judges one entry sets the others to these functions, which take their arguments and return 0.
#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)
SP_HOST_DIAGNOSTIC_CALLBACKS(UNUSED)

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static void checkMissing(const char *name, sp_main_thread_task call) {
    int output[2];
    if (pipe(output) != 0) { perror("pipe"); exit(2); }
    fflush(NULL);
    pid_t child = fork();
    if (child < 0) { perror("fork"); exit(2); }
    if (child == 0) {
        close(output[0]);
        if (dup2(output[1], STDERR_FILENO) < 0) _exit(2);
        close(output[1]);
        hostRunOnWorker(call, NULL);
        _exit(3);
    }
    close(output[1]);
    int status = 0;
    if (waitpid(child, &status, 0) != child) { perror("waitpid"); exit(2); }
    char message[1024];
    ssize_t size = read(output[0], message, sizeof(message) - 1);
    if (size < 0) { perror("read"); exit(2); }
    message[size] = '\0';
    close(output[0]);
    check(WIFSIGNALED(status) && WTERMSIG(status) == SIGABRT && strstr(message, name)
          && strstr(message, "is not installed"), "an unregistered callback aborts and names its entry");
}

static int view;
static int presses;
static void pressed(uintptr_t owner, void *target) {
    if (owner == 17 && target == &view) presses++;
}
static bool receivedPoint;
static void point(uintptr_t owner, int phase, double x, double y) {
    receivedPoint = owner == 19 && phase == -3 && x == 12.25 && y == -0.5;
}
static bool receivedImage;
static void image(uintptr_t context, uint64_t generation, uint64_t raster, int sequence) {
    receivedImage = context == 17 && generation == UINT64_C(0xf123456789abcdef)
        && raster == UINT64_C(0x8123456789abcdef) && sequence == -7;
}
static bool receivedExit;
static void processExited(uintptr_t context, bool exited) { receivedExit = context == 29 && exited; }
static bool serve(uintptr_t context, char *plugin, char *path, void **bytes, size_t *length, char **contentType) {
    if (context != 17 || strcmp(plugin, "plugin") || strcmp(path, "/file")) return false;
    *bytes = strdup("body");
    *length = 4;
    *contentType = strdup("text/plain");
    return true;
}

static int directCalls;
static void directly(sp_main_thread_task task, void *context) { directCalls++; task(context); }

static uintptr_t uiRunContext;
static void uiRan(uintptr_t context) { uiRunContext = context; }
static bool uiRunArrived(void *unused) { (void)unused; return uiRunContext != 0; }

static void callPressedUnregistered(void *context) { (void)context; sp_host_callback_surface_pressed(0, NULL); }
static void callExitUnregistered(void *context) { (void)context; sp_host_diagnostic_callback_process_exit_answered(0, false); }
static void callPressed(void *context) { (void)context; sp_host_callback_surface_pressed(17, &view); }
static void callPoint(void *context) { (void)context; sp_host_callback_surface_point(19, -3, 12.25, -0.5); }
static void callImage(void *context) {
    (void)context;
    sp_host_callback_image_released(17, UINT64_C(0xf123456789abcdef), UINT64_C(0x8123456789abcdef), -7);
}
static void callExit(void *context) { (void)context; sp_host_diagnostic_callback_process_exit_answered(29, true); }

typedef struct {
    const char *plugin;
    bool served;
    void *bytes;
    size_t length;
    char *contentType;
} serveCall;
static void callServe(void *context) {
    serveCall *call = context;
    call->served = sp_host_callback_core_root_serve(17, (char *)call->plugin, "/file", &call->bytes, &call->length,
                                                    &call->contentType);
}

int main(void) {
#define COUNT(mode, result, name, parameters, arguments) +1
    enum { baseCount = 0 SP_HOST_CALLBACKS(COUNT), diagnosticCount = 0 SP_HOST_DIAGNOSTIC_CALLBACKS(COUNT) };
    check(baseCount == 45 && diagnosticCount == 7, "the native ABI declares 45 base and 7 diagnostic callbacks");
    hostInstallMainThread(directly, directly);
    checkMissing("surface_pressed", callPressedUnregistered);
    sp_host_callbacks callbacks = {0};
    check(sp_host_callbacks_install(NULL) != NULL, "a missing callback table is rejected");
#define INITIALIZE(mode, result, name, parameters, arguments) callbacks.name = unused_##name;
    SP_HOST_CALLBACKS(INITIALIZE)
#define MISSING(mode, result, name, parameters, arguments) { \
    sp_host_callbacks incomplete = callbacks; incomplete.name = NULL; \
    const char *failure = sp_host_callbacks_install(&incomplete); \
    check(failure && strstr(failure, #name), "a missing " #name " is named and leaves registration open"); \
}
    SP_HOST_CALLBACKS(MISSING)
    callbacks.surface_pressed = pressed;
    callbacks.surface_point = point;
    callbacks.image_released = image;
    callbacks.core_root_serve = serve;
    callbacks.native_ui_run = uiRan;
    check(sp_host_callbacks_install(&callbacks) == NULL, "a complete callback table is installed");
    callbacks.surface_pressed = NULL;
    hostRunOnWorker(callPressed, NULL);
    check(presses == 1, "the native owner copies the table and passes the owner and pointer arguments");
    hostRunOnWorker(callPoint, NULL);
    check(receivedPoint, "integer and floating callback arguments keep their values");
    hostRunOnWorker(callImage, NULL);
    check(receivedImage, "integer token, unsigned 64-bit and signed callback arguments keep their values");
    serveCall found = {.plugin = "plugin"};
    hostRunOnWorker(callServe, &found);
    check(found.served && found.bytes && !memcmp(found.bytes, "body", 4) && found.length == 4 && found.contentType
          && !strcmp(found.contentType, "text/plain"), "a boolean callback returns its byte pointer, length and string output");
    free(found.bytes);
    free(found.contentType);
    serveCall missing = {.plugin = "missing"};
    hostRunOnWorker(callServe, &missing);
    check(!missing.served && !missing.bytes && missing.length == 0 && !missing.contentType,
          "a false callback result preserves its untouched output pointers");
    int before = directCalls;
    uiEnqueue(41);
    bool synchronous = uiRunContext != 0;
    eventWait("the queued UI step runs", uiRunArrived, NULL);
    check(!synchronous && uiRunContext == 41 && directCalls == before + 1,
          "a queued UI step runs its context through the worker in a later iteration of the main context");
    check(sp_host_callbacks_install(&callbacks) != NULL, "the installed callback table cannot be replaced");
    hostRunOnWorker(callPressed, NULL);
    check(presses == 2, "a rejected replacement preserves the installed callbacks");
    checkMissing("process_exit_answered", callExitUnregistered);
    sp_host_diagnostic_callbacks diagnostics = {0};
#define INITIALIZE_DIAGNOSTIC(mode, result, name, parameters, arguments) diagnostics.name = unused_##name;
    SP_HOST_DIAGNOSTIC_CALLBACKS(INITIALIZE_DIAGNOSTIC)
#define MISSING_DIAGNOSTIC(mode, result, name, parameters, arguments) { \
    sp_host_diagnostic_callbacks incomplete = diagnostics; incomplete.name = NULL; \
    const char *failure = sp_host_diagnostic_callbacks_install(&incomplete); \
    check(failure && strstr(failure, #name), "a missing diagnostic " #name " is named and leaves registration open"); \
}
    SP_HOST_DIAGNOSTIC_CALLBACKS(MISSING_DIAGNOSTIC)
    diagnostics.process_exit_answered = processExited;
    check(sp_host_diagnostic_callbacks_install(&diagnostics) == NULL, "the diagnostic callbacks have their own complete registration");
    diagnostics.process_exit_answered = NULL;
    hostRunOnWorker(callExit, NULL);
    check(receivedExit, "the diagnostic owner copies its table and dispatches the registered callback");
    receivedExit = false;
    check(sp_host_diagnostic_callbacks_install(&diagnostics) != NULL, "the diagnostic callbacks cannot be replaced");
    hostRunOnWorker(callExit, NULL);
    check(receivedExit, "a rejected diagnostic replacement preserves its installed callback");
    hostRunOnWorker(callPressed, NULL);
    check(presses == 3, "diagnostic registration leaves the base callbacks unchanged");
    return failures ? 1 : 0;
}
