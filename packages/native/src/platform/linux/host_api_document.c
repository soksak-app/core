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

static void setResolver(void *context) { sp_core_root_set_resolver(coreRootBridge, context); }

void coreRootSet(uintptr_t context) { hostRunOnMain(setResolver, (void *)context); }

static void setImportMap(void *context) { sp_view_import_map_set(context); }

void main_sp_view_import_map_set(const char *map) { hostRunOnMain(setImportMap, (void *)map); }
