#include "host_api_page_objects.h"

#include <stdbool.h>
#include <stdint.h>
#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "webview_geometry.h"

// The callback runs its host function on the worker, and the native call runs on the main thread (main_thread_linux.h).
typedef struct {
    void *context;
    long elements;
    long documents;
    const char *failure;
} pageCount;

static void countedOnWorker(void *context) {
    pageCount *count = context;
    sp_host_diagnostic_callback_page_objects_counted((uintptr_t)count->context, count->elements, count->documents,
        (char *)count->failure);
}

static void pageCounted(void *context, long elements, long documents, const char *failure) {
    pageCount count = {context, elements, documents, failure};
    hostRunOnWorker(countedOnWorker, &count);
}

typedef struct {
    void *view;
    bool document;
    uintptr_t handle;
} countCall;

static void startCount(void *context) {
    countCall *call = context;
    sp_webview_count_objects(call->view, call->document, pageCounted, (void *)call->handle);
}

void countPageObjects(void *view, bool document, uintptr_t handle) {
    countCall call = {view, document, handle};
    hostRunOnMain(startCount, &call);
}
