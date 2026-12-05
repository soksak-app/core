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

// A text of a region and the context of its host callback (uintptr_t context, char *text). Each task names its callback, so the
// main-thread audit sees that the callback runs on the worker (docs/spec/hosts.md#main-thread-of-the-wails-host).
typedef struct {
    void *context;
    const char *text;
} textCall;

static void documentMessageOnWorker(void *data) {
    textCall *call = data;
    sp_host_callback_document_message((uintptr_t)call->context, (char *)call->text);
}

static void documentStreamOnWorker(void *data) {
    textCall *call = data;
    sp_host_callback_document_stream((uintptr_t)call->context, (char *)call->text);
}

static void documentEventOnWorker(void *data) {
    textCall *call = data;
    sp_host_callback_document_event((uintptr_t)call->context, (char *)call->text);
}

static void documentQueriedOnWorker(void *data) {
    textCall *call = data;
    sp_host_callback_document_queried((uintptr_t)call->context, (char *)call->text);
}

static void documentBoxedOnWorker(void *data) {
    textCall *call = data;
    sp_host_callback_document_boxed((uintptr_t)call->context, (char *)call->text);
}

static void documentCapturedOnWorker(void *data) {
    textCall *call = data;
    sp_host_callback_document_captured((uintptr_t)call->context, (char *)call->text);
}

static void viewMessageOnWorker(void *data) {
    textCall *call = data;
    sp_host_callback_view_message((uintptr_t)call->context, (char *)call->text);
}

static void documentMessage(void *context, const char *json) { hostRunOnWorker(documentMessageOnWorker, &(textCall){context, json}); }
static void documentStream(void *context, const char *json) { hostRunOnWorker(documentStreamOnWorker, &(textCall){context, json}); }
static void documentEvent(void *context, const char *json) { hostRunOnWorker(documentEventOnWorker, &(textCall){context, json}); }
static void documentQueried(void *context, const char *json) { hostRunOnWorker(documentQueriedOnWorker, &(textCall){context, json}); }
static void documentBoxed(void *context, const char *json) { hostRunOnWorker(documentBoxedOnWorker, &(textCall){context, json}); }
static void documentCaptured(void *context, const char *json) { hostRunOnWorker(documentCapturedOnWorker, &(textCall){context, json}); }
static void viewMessage(void *context, const char *json) { hostRunOnWorker(viewMessageOnWorker, &(textCall){context, json}); }

static void viewEndedOnWorker(void *context) { sp_host_callback_view_ended((uintptr_t)context); }

static void viewEnded(void *context) { hostRunOnWorker(viewEndedOnWorker, context); }

typedef struct {
    void *context;
    bool responsive;
} responsivenessCall;

static void viewResponsivenessOnWorker(void *context) {
    responsivenessCall *call = context;
    sp_host_callback_view_responsiveness((uintptr_t)call->context, call->responsive);
}

static void viewResponsiveness(void *context, bool responsive) {
    responsivenessCall call = {context, responsive};
    hostRunOnWorker(viewResponsivenessOnWorker, &call);
}

typedef struct {
    void *document;
    uintptr_t context;
    const char *selector, *properties;
} receiverCall;

static void setMessageOnMain(void *context) {
    receiverCall *call = context;
    sp_document_set_message(call->document, documentMessage, (void *)call->context);
}

void documentSetMessage(void *document, uintptr_t context) {
    receiverCall call = {document, context, NULL, NULL};
    hostRunOnMain(setMessageOnMain, &call);
}

static void setStreamOnMain(void *context) {
    receiverCall *call = context;
    sp_document_set_stream(call->document, documentStream, (void *)call->context);
}

void documentSetStream(void *document, uintptr_t context) {
    receiverCall call = {document, context, NULL, NULL};
    hostRunOnMain(setStreamOnMain, &call);
}

static void setEventOnMain(void *context) {
    receiverCall *call = context;
    sp_document_set_event(call->document, documentEvent, (void *)call->context);
}

void documentSetEvent(void *document, uintptr_t context) {
    receiverCall call = {document, context, NULL, NULL};
    hostRunOnMain(setEventOnMain, &call);
}

static void setViewMessageOnMain(void *context) {
    receiverCall *call = context;
    sp_document_set_view_message(call->document, viewMessage, (void *)call->context);
}

void documentSetViewMessage(void *document, uintptr_t context) {
    receiverCall call = {document, context, NULL, NULL};
    hostRunOnMain(setViewMessageOnMain, &call);
}

static void setViewEndedOnMain(void *context) {
    receiverCall *call = context;
    sp_document_set_view_ended(call->document, viewEnded, (void *)call->context);
}

void documentSetViewEnded(void *document, uintptr_t context) {
    receiverCall call = {document, context, NULL, NULL};
    hostRunOnMain(setViewEndedOnMain, &call);
}

static void setViewResponsivenessOnMain(void *context) {
    receiverCall *call = context;
    sp_document_set_view_responsiveness(call->document, viewResponsiveness, (void *)call->context);
}

void documentSetViewResponsiveness(void *document, uintptr_t context) {
    receiverCall call = {document, context, NULL, NULL};
    hostRunOnMain(setViewResponsivenessOnMain, &call);
}

// sp_document_add_user_script copies the source before it returns.
static void addScriptOnMain(void *context) {
    documentCall *call = context;
    sp_document_add_user_script(call->document, call->text);
}

void documentAddScript(void *document, const char *source) {
    documentCall call = {.document = document, .text = source};
    hostRunOnMain(addScriptOnMain, &call);
}

static void queryOnMain(void *context) {
    receiverCall *call = context;
    sp_document_query(call->document, documentQueried, (void *)call->context);
}

void documentQuery(void *document, uintptr_t context) {
    receiverCall call = {document, context, NULL, NULL};
    hostRunOnMain(queryOnMain, &call);
}

// sp_document_boxes copies the selector and the properties into the arguments of its script before it returns.
static void boxesOnMain(void *context) {
    receiverCall *call = context;
    sp_document_boxes(call->document, call->selector, call->properties, documentBoxed, (void *)call->context);
}

void documentBoxes(void *document, const char *selector, const char *properties, uintptr_t context) {
    receiverCall call = {document, context, selector, properties};
    hostRunOnMain(boxesOnMain, &call);
}

typedef struct {
    void *document;
    uintptr_t context;
    const char *options, *path;
} captureCall;

// sp_document_capture reads the options and copies the path before it returns.
static void captureOnMain(void *context) {
    captureCall *call = context;
    sp_document_capture(call->document, call->options, call->path, documentCaptured, (void *)call->context);
}

void documentCapture(void *document, const char *options, const char *path, uintptr_t context) {
    captureCall call = {document, context, options, path};
    hostRunOnMain(captureOnMain, &call);
}

static void postOnMain(void *context) {
    documentCall *call = context;
    call->result = sp_document_post(call->document, call->text);
}

bool main_sp_document_post(void *document, const char *json) {
    documentCall call = {.document = document, .text = json};
    hostRunOnMain(postOnMain, &call);
    return call.result;
}

static void streamOnOnMain(void *context) {
    documentCall *call = context;
    call->result = sp_document_stream_on(call->document, call->text, call->flag);
}

bool main_sp_document_stream_on(void *document, const char *stream, bool on) {
    documentCall call = {.document = document, .text = stream, .flag = on};
    hostRunOnMain(streamOnOnMain, &call);
    return call.result;
}

typedef struct {
    void *document;
    const char *state;
    char *text;
    const char *failure;
} sessionCall;

static void interactionStateOnMain(void *context) {
    sessionCall *call = context;
    call->text = sp_document_interaction_state(call->document);
}

char *main_sp_document_interaction_state(void *document) {
    sessionCall call = {.document = document};
    hostRunOnMain(interactionStateOnMain, &call);
    return call.text;
}

static void restoreOnMain(void *context) {
    sessionCall *call = context;
    call->failure = sp_document_restore(call->document, call->state);
}

const char *main_sp_document_restore(void *document, const char *state) {
    sessionCall call = {.document = document, .state = state};
    hostRunOnMain(restoreOnMain, &call);
    return call.failure;
}

typedef struct {
    void *document;
    const void *input;
    const char *text, *type;
    void **bytes;
    size_t length, *size;
    char *id;
    const char *failure;
    char *refusal;
} binaryCall;

static void takeOnMain(void *context) {
    binaryCall *call = context;
    call->failure = sp_document_binary_take(call->document, call->text, call->bytes, call->size);
}

const char *documentBinaryTake(void *document, const char *id, void **bytes, size_t *length) {
    binaryCall call = {.document = document, .text = id, .bytes = bytes, .size = length};
    hostRunOnMain(takeOnMain, &call);
    return call.failure;
}

static void putOnMain(void *context) {
    binaryCall *call = context;
    call->refusal = sp_document_binary_put(call->document, call->input, call->length, call->type, call->id);
}

char *documentBinaryPut(void *document, const void *bytes, size_t length, const char *type, char *id) {
    binaryCall call = {.document = document, .input = bytes, .length = length, .type = type, .id = id};
    hostRunOnMain(putOnMain, &call);
    return call.refusal;
}

typedef struct {
    void *document;
    unsigned long long seq;
    bool result;
} ackCall;

static void streamAckOnMain(void *context) {
    ackCall *call = context;
    call->result = sp_document_stream_ack(call->document, call->seq);
}

bool main_sp_document_stream_ack(void *document, unsigned long long seq) {
    ackCall call = {document, seq, false};
    hostRunOnMain(streamAckOnMain, &call);
    return call.result;
}
