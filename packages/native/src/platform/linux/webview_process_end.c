#include "webview_process_end.h"

#include "main_thread_linux.h"

typedef struct {
    sp_webview_process_ended ended;
    sp_webview_context_release release;
    void *context;
} observation;

typedef struct {
    observation *observed;
    const char *reason;
} endDelivery;

static const char *reasonText(WebKitWebProcessTerminationReason reason) {
    switch (reason) {
        case WEBKIT_WEB_PROCESS_CRASHED: return "crashed";
        case WEBKIT_WEB_PROCESS_EXCEEDED_MEMORY_LIMIT: return "exceeded the memory limit";
        case WEBKIT_WEB_PROCESS_TERMINATED_BY_API: return "terminated by the API";
    }
    return "ended for an unknown reason";
}

static void endedOnWorker(void *context) {
    endDelivery *delivery = context;
    delivery->observed->ended(delivery->observed->context, delivery->reason);
}

static void processTerminated(WebKitWebView *view, WebKitWebProcessTerminationReason reason, gpointer data) {
    (void)view;
    endDelivery delivery = {data, reasonText(reason)};
    hostRunOnWorker(endedOnWorker, &delivery);
}

static void releaseOnWorker(void *context) {
    observation *observed = context;
    observed->release(observed->context);
}

// GObject calls this when the handler is disconnected, which the disposal of the web view does for each of its handlers.
static void observationEnded(gpointer data, GClosure *closure) {
    (void)closure;
    hostRunOnWorker(releaseOnWorker, data);
    g_free(data);
}

bool sp_webview_observe_process_end(WebKitWebView *view, sp_webview_process_ended ended, sp_webview_context_release release,
    void *context) {
    if (!WEBKIT_IS_WEB_VIEW(view)) return false;
    observation *observed = g_new(observation, 1);
    *observed = (observation){ended, release, context};
    g_signal_connect_data(view, "web-process-terminated", G_CALLBACK(processTerminated), observed, observationEnded, 0);
    return true;
}
