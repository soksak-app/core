#include "host_api_document.h"

#include "document_view.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"

// The callbacks run their host functions on the worker, and the native calls of this file run on the main thread
// (main_thread_linux.h).
typedef struct {
    uintptr_t context;
    const char *plugin;
    const char *path;
    void **bytes;
    size_t *length;
    char **type;
    bool served;
} coreRootRequest;

static void serveOnWorker(void *context) {
    coreRootRequest *request = context;
    request->served = sp_host_callback_core_root_serve(request->context, (char *)request->plugin, (char *)request->path,
        request->bytes, request->length, request->type);
}

static bool coreRootBridge(void *context, const char *plugin, const char *path, void **bytes, size_t *length, char **type) {
    coreRootRequest request = {(uintptr_t)context, plugin, path, bytes, length, type, false};
    hostRunOnWorker(serveOnWorker, &request);
    return request.served;
}

// The core root resolver of the host fills its buffer on the worker, so these calls run on the calling thread.
void *coreRootBufferCreate(size_t length) { return sp_core_root_buffer_create(length); }
void coreRootBufferRelease(void *buffer, size_t length) { sp_core_root_buffer_release(buffer, length); }

static void setResolver(void *context) { sp_core_root_set_resolver(coreRootBridge, context); }

void coreRootSet(uintptr_t context) { hostRunOnMain(setResolver, (void *)context); }

static void setImportMap(void *context) { sp_view_import_map_set(context); }

void main_sp_view_import_map_set(const char *map) { hostRunOnMain(setImportMap, (void *)map); }

static void documentChangedOnWorker(void *context) {
    void **call = context;
    sp_host_callback_document_changed((uintptr_t)call[0], call[1]);
}

static void documentChanged(void *context, const char *state) {
    void *call[] = {context, (void *)state};
    hostRunOnWorker(documentChangedOnWorker, call);
}

typedef struct {
    void *surface;
    const char *store, *package, *plugin, *label, *channel;
    bool sharesProcess;
    uintptr_t context;
    void *document;
} createCall;

static void createOnMain(void *context) {
    createCall *call = context;
    call->document = sp_document_create(call->surface, call->store, call->package, call->plugin, call->label, call->channel,
        call->sharesProcess, documentChanged, (void *)call->context);
}

void *documentCreate(void *surface, const char *store, const char *package, const char *plugin, const char *label,
    const char *channel, bool sharesProcess, uintptr_t context) {
    createCall call = {surface, store, package, plugin, label, channel, sharesProcess, context, NULL};
    hostRunOnMain(createOnMain, &call);
    return call.document;
}

static void lastErrorOnMain(void *context) { *(const char **)context = sp_document_last_error(); }

const char *main_sp_document_last_error(void) {
    const char *text = NULL;
    hostRunOnMain(lastErrorOnMain, &text);
    return text;
}

static void failCreationOnMain(void *context) { sp_document_fail_creation_for_test(context); }

void main_sp_document_fail_creation_for_test(const char *cause) { hostRunOnMain(failCreationOnMain, (void *)cause); }

typedef struct {
    void *document;
    const char *text;
    int action, offset;
    double value;
    bool flag;
    bool result;
} documentCall;

static void loadOnMain(void *context) {
    documentCall *call = context;
    call->result = sp_document_load(call->document, call->text);
}

bool main_sp_document_load(void *document, const char *url) {
    documentCall call = {.document = document, .text = url};
    hostRunOnMain(loadOnMain, &call);
    return call.result;
}

static void goOnMain(void *context) {
    documentCall *call = context;
    call->result = sp_document_go(call->document, call->action, call->offset);
}

bool main_sp_document_go(void *document, int action, int offset) {
    documentCall call = {.document = document, .action = action, .offset = offset};
    hostRunOnMain(goOnMain, &call);
    return call.result;
}

static void zoomOnMain(void *context) {
    documentCall *call = context;
    call->result = sp_document_zoom(call->document, call->value);
}

bool main_sp_document_zoom(void *document, double zoom) {
    documentCall call = {.document = document, .value = zoom};
    hostRunOnMain(zoomOnMain, &call);
    return call.result;
}

typedef struct {
    void *document;
    double left, top, right, bottom;
    bool visible;
} placeCall;

static void placeOnMain(void *context) {
    placeCall *call = context;
    sp_document_place(call->document, call->left, call->top, call->right, call->bottom, call->visible);
}

void main_sp_document_place(void *document, double left, double top, double right, double bottom, bool visible) {
    placeCall call = {document, left, top, right, bottom, visible};
    hostRunOnMain(placeOnMain, &call);
}

static void backgroundOnMain(void *context) {
    documentCall *call = context;
    sp_document_background(call->document, call->flag);
}

void main_sp_document_background(void *document, bool enabled) {
    documentCall call = {.document = document, .flag = enabled};
    hostRunOnMain(backgroundOnMain, &call);
}

static void appearanceOnMain(void *context) {
    documentCall *call = context;
    sp_document_appearance(call->document, call->flag);
}

void main_sp_document_appearance(void *document, bool dark) {
    documentCall call = {.document = document, .flag = dark};
    hostRunOnMain(appearanceOnMain, &call);
}

static void closeOnMain(void *document) { sp_document_close(document); }

void main_sp_document_close(void *document) { hostRunOnMain(closeOnMain, document); }
