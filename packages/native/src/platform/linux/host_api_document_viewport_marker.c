#include "host_api_document_viewport_marker.h"

#include "document_view.h"
#include "main_thread_linux.h"

// The native call runs on the thread that runs the default GLib main context (main_thread_linux.h).
typedef struct {
    void *document;
    bool enabled, done;
    uint8_t *rgb3;
    double *borderWidth;
    char **error;
} markerCall;

static void markerOnMain(void *context) {
    markerCall *call = context;
    call->done = sp_document_viewport_marker(call->document, call->enabled, call->rgb3, call->borderWidth, call->error);
}

bool main_sp_document_viewport_marker(void *document, bool enabled, uint8_t *rgb3, double *borderWidth, char **error) {
    markerCall call = {.document = document, .enabled = enabled, .rgb3 = rgb3, .borderWidth = borderWidth, .error = error};
    hostRunOnMain(markerOnMain, &call);
    return call.done;
}
