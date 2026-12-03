#include "host_api_termination.h"

#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "quit_request.h"

// The request runs its host function on the worker, and the native calls run on the main thread (main_thread_linux.h).
typedef struct {
    int senderPid;
    const char *sender;
} quitSender;

static void requestOnWorker(void *context) {
    quitSender *sender = context;
    sp_host_callback_quit_request(sender->senderPid, (char *)sender->sender);
}

// The name of the sender is borrowed for the call of the request, and the worker runs it while the main thread waits.
static void quitRequested(int senderPid, const char *sender) {
    quitSender call = {senderPid, sender};
    hostRunOnWorker(requestOnWorker, &call);
}

static void install(void *context) { *(bool *)context = sp_quit_request_install(quitRequested); }

bool installQuitRequest(void) {
    bool installed = false;
    hostRunOnMain(install, &installed);
    return installed;
}

static void readEventType(void *context) { *(int *)context = sp_quit_request_event_type(); }

int main_sp_quit_request_event_type(void) {
    int type = -1;
    hostRunOnMain(readEventType, &type);
    return type;
}

static void answer(void *context) {
    (void)context;
    sp_quit_request_answer();
}

static void cancel(void *context) {
    (void)context;
    sp_quit_request_cancel();
}

void main_sp_quit_request_answer(void) { hostRunOnMain(answer, NULL); }
void main_sp_quit_request_cancel(void) { hostRunOnMain(cancel, NULL); }
