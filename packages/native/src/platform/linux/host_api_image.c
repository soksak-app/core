// The host binding entry points of the image regions on Linux (host_api_image.h). Each runs its native call on the main thread
// through hostRunOnMain, and the event of a region runs its host function on the worker through hostRunOnWorker
// (main_thread_linux.h). A region handle is the GtkWidget of a region that imageCreate returned.
//
// The token of a frame on Linux is the descriptor of a sealed memfd (docs/spec/native-surfaces.md#image-frames-on-linux):
// main_sp_region_present takes it as token_id and requires nonce to be NULL.
#include "host_api_image.h"

#include <limits.h>
#include <stdlib.h>

#include "host_callbacks.h"
#include "image_region_linux.h"
#include "main_thread_linux.h"

typedef struct {
    uintptr_t context;
    const char *json;
} changedCall;

static void changedOnWorker(void *data) {
    changedCall *call = data;
    sp_host_callback_image_changed(call->context, (char *)call->json);
}

static void imageChanged(void *context, const char *json) {
    changedCall call = {(uintptr_t)context, json};
    hostRunOnWorker(changedOnWorker, &call);
}

typedef struct {
    uintptr_t context;
    uint64_t generation, raster;
    int sequence;
} releasedCall;

static void releasedOnWorker(void *data) {
    releasedCall *call = data;
    sp_host_callback_image_released(call->context, call->generation, call->raster, call->sequence);
}

static void imageReleased(void *context, uint64_t generation, uint64_t raster, int sequence) {
    releasedCall call = {(uintptr_t)context, generation, raster, sequence};
    hostRunOnWorker(releasedOnWorker, &call);
}

typedef struct {
    void *surface;
    const char *name;
    uintptr_t context;
    uintptr_t lease;
    void *region;
} createCall;

static void createOnMain(void *data) {
    createCall *call = data;
    call->region = sp_region_create(call->surface, call->name, imageChanged, (void *)call->context);
    if (call->region && call->lease) sp_region_lease(call->region, imageReleased, (void *)call->lease);
}

// A nonzero lease puts the region in the lease mode with that receiver of its released frames
// (docs/spec/native-surfaces.md#image-frames-on-linux).
void *imageCreate(void *surface, const char *name, uintptr_t context, uintptr_t lease) {
    createCall call = {surface, name, context, lease, NULL};
    hostRunOnMain(createOnMain, &call);
    return call.region;
}

typedef struct {
    void *region;
    double left, top, right, bottom;
    bool visible;
} placeCall;

static void placeOnMain(void *data) {
    placeCall *call = data;
    sp_region_place(call->region, call->left, call->top, call->right, call->bottom, call->visible);
}

void main_sp_region_place(void *region, double left, double top, double right, double bottom, bool visible) {
    placeCall call = {region, left, top, right, bottom, visible};
    hostRunOnMain(placeOnMain, &call);
}

typedef struct {
    void *region;
    double *out;
    bool result;
} rasterCall;

static void rasterOnMain(void *data) {
    rasterCall *call = data;
    call->result = sp_region_raster(call->region, call->out);
}

bool main_sp_region_raster(void *region, double *out) {
    rasterCall call = {region, out, false};
    hostRunOnMain(rasterOnMain, &call);
    return call.result;
}

typedef struct {
    void *region;
    bool result;
} placedCall;

static void placedOnMain(void *data) {
    placedCall *call = data;
    call->result = sp_region_surface_placed(call->region);
}

bool main_sp_region_surface_placed(void *region) {
    placedCall call = {region, false};
    hostRunOnMain(placedOnMain, &call);
    return call.result;
}

typedef struct {
    void *region;
    int descriptor;
    const unsigned char *nonce;
    double width, height, scale;
    uint64_t generation, raster;
    int sequence;
    bool result;
} presentCall;

static void presentOnMain(void *data) {
    presentCall *call = data;
    call->result = sp_region_present(call->region, call->descriptor, call->nonce, call->width, call->height, call->scale,
        call->generation, call->raster, call->sequence);
}

// token_id is the descriptor of the memfd of the frame, which the caller keeps; a value above INT_MAX names no descriptor and is
// refused as notFound by the check of the descriptor.
bool main_sp_region_present(void *region, unsigned int token_id, const unsigned char *nonce, double width, double height,
    double scale, uint64_t generation, uint64_t raster, int sequence) {
    presentCall call = {region, token_id <= INT_MAX ? (int)token_id : -1, nonce, width, height, scale, generation, raster, sequence,
        false};
    hostRunOnMain(presentOnMain, &call);
    return call.result;
}

typedef struct {
    void *region;
    char *text;
} textCall;

static void lastErrorOnMain(void *data) {
    textCall *call = data;
    call->text = sp_region_last_error(call->region);
}

char *main_sp_region_last_error(void *region) {
    textCall call = {region, NULL};
    hostRunOnMain(lastErrorOnMain, &call);
    return call.text;
}

static void factsOnMain(void *data) {
    textCall *call = data;
    call->text = sp_region_facts(call->region);
}

const char *main_sp_region_facts(void *region) {
    textCall call = {region, NULL};
    hostRunOnMain(factsOnMain, &call);
    return call.text;
}

static void focusOnMain(void *region) { sp_region_focus(region); }
static void closeOnMain(void *region) { sp_region_close(region); }
static void wantFrameOnMain(void *region) { sp_region_want_frame(region); }
void main_sp_region_focus(void *region) { hostRunOnMain(focusOnMain, region); }
void main_sp_region_close(void *region) { hostRunOnMain(closeOnMain, region); }
void main_sp_region_want_frame(void *region) { hostRunOnMain(wantFrameOnMain, region); }

typedef struct {
    void *region;
    double x, y, w, h;
} caretCall;

static void caretOnMain(void *data) {
    caretCall *call = data;
    sp_region_caret(call->region, call->x, call->y, call->w, call->h);
}

void main_sp_region_caret(void *region, double x, double y, double w, double h) {
    caretCall call = {region, x, y, w, h};
    hostRunOnMain(caretOnMain, &call);
}

typedef struct {
    void *region;
    const char *utf8;
} accessibleCall;

static void accessibleOnMain(void *data) {
    accessibleCall *call = data;
    sp_region_text(call->region, call->utf8);
}

void main_sp_region_text(void *region, const char *utf8) {
    accessibleCall call = {region, utf8};
    hostRunOnMain(accessibleOnMain, &call);
}

typedef struct {
    void *region;
    bool enabled;
} backgroundCall;

static void backgroundOnMain(void *data) {
    backgroundCall *call = data;
    sp_region_background(call->region, call->enabled);
}

void main_sp_region_background(void *region, bool enabled) {
    backgroundCall call = {region, enabled};
    hostRunOnMain(backgroundOnMain, &call);
}
