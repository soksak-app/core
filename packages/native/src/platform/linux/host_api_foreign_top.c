// The operations of a foreign top-level window for the framework adapters (foreign_top.h). Each function runs its operation on
// the thread that runs the default GLib main context (main_thread_linux.h), and the observation reports each change on the worker.
#include "foreign_top.h"
#include "main_thread_linux.h"

typedef struct {
    uint32_t top;
    sp_foreign_top_state *state;
    char **title;
    const char *text;
    uint32_t width, height;
    int32_t x, y;
    bool maximized;
    uint32_t sibling;
    const sp_foreign_top_rect *rects;
    uint32_t count;
    bool bounding;
    bool *composited;
    sp_foreign_top_changed changed;
    void *context;
    char **failure;
    bool done;
} topCall;

static void readOnMain(void *context) {
    topCall *call = context;
    call->done = sp_foreign_top_read(call->top, call->state, call->failure);
}
static void titleOnMain(void *context) {
    topCall *call = context;
    call->done = sp_foreign_top_title(call->top, call->title, call->failure);
}
static void setTitleOnMain(void *context) {
    topCall *call = context;
    call->done = sp_foreign_top_set_title(call->top, call->text, call->failure);
}
static void focusOnMain(void *context) {
    topCall *call = context;
    call->done = sp_foreign_top_focus(call->top, call->failure);
}
static void closeOnMain(void *context) {
    topCall *call = context;
    call->done = sp_foreign_top_close(call->top, call->failure);
}
static void resizeOnMain(void *context) {
    topCall *call = context;
    call->done = sp_foreign_top_resize(call->top, call->width, call->height, call->failure);
}
static void moveOnMain(void *context) {
    topCall *call = context;
    call->done = sp_foreign_top_move(call->top, call->x, call->y, call->failure);
}
static void stackAboveOnMain(void *context) {
    topCall *call = context;
    call->done = sp_foreign_top_stack_above(call->top, call->sibling, call->failure);
}
static void shapeOnMain(void *context) {
    topCall *call = context;
    call->done = sp_foreign_top_shape(call->top, call->rects, call->count, call->bounding, call->failure);
}
static void compositedOnMain(void *context) {
    topCall *call = context;
    call->done = sp_foreign_top_composited(call->top, call->composited, call->failure);
}
static void maximizeOnMain(void *context) {
    topCall *call = context;
    call->done = sp_foreign_top_maximize(call->top, call->maximized, call->failure);
}
static void observeOnMain(void *context) {
    topCall *call = context;
    call->done = sp_foreign_top_observe(call->top, call->changed, call->context, call->failure);
}

bool main_sp_foreign_top_read(uint32_t top, sp_foreign_top_state *state, char **failure) {
    topCall call = {.top = top, .state = state, .failure = failure};
    hostRunOnMain(readOnMain, &call);
    return call.done;
}

bool main_sp_foreign_top_title(uint32_t top, char **title, char **failure) {
    topCall call = {.top = top, .title = title, .failure = failure};
    hostRunOnMain(titleOnMain, &call);
    return call.done;
}

bool main_sp_foreign_top_set_title(uint32_t top, const char *title, char **failure) {
    topCall call = {.top = top, .text = title, .failure = failure};
    hostRunOnMain(setTitleOnMain, &call);
    return call.done;
}

bool main_sp_foreign_top_focus(uint32_t top, char **failure) {
    topCall call = {.top = top, .failure = failure};
    hostRunOnMain(focusOnMain, &call);
    return call.done;
}

bool main_sp_foreign_top_close(uint32_t top, char **failure) {
    topCall call = {.top = top, .failure = failure};
    hostRunOnMain(closeOnMain, &call);
    return call.done;
}

bool main_sp_foreign_top_resize(uint32_t top, uint32_t width, uint32_t height, char **failure) {
    topCall call = {.top = top, .width = width, .height = height, .failure = failure};
    hostRunOnMain(resizeOnMain, &call);
    return call.done;
}

bool main_sp_foreign_top_move(uint32_t top, int32_t x, int32_t y, char **failure) {
    topCall call = {.top = top, .x = x, .y = y, .failure = failure};
    hostRunOnMain(moveOnMain, &call);
    return call.done;
}

bool main_sp_foreign_top_maximize(uint32_t top, bool maximized, char **failure) {
    topCall call = {.top = top, .maximized = maximized, .failure = failure};
    hostRunOnMain(maximizeOnMain, &call);
    return call.done;
}

bool main_sp_foreign_top_observe(uint32_t top, sp_foreign_top_changed changed, void *context, char **failure) {
    topCall call = {.top = top, .changed = changed, .context = context, .failure = failure};
    hostRunOnMain(observeOnMain, &call);
    return call.done;
}

bool main_sp_foreign_top_stack_above(uint32_t top, uint32_t sibling, char **failure) {
    topCall call = {.top = top, .sibling = sibling, .failure = failure};
    hostRunOnMain(stackAboveOnMain, &call);
    return call.done;
}

bool main_sp_foreign_top_shape(uint32_t top, const sp_foreign_top_rect *rects, uint32_t count, bool bounding, char **failure) {
    topCall call = {.top = top, .rects = rects, .count = count, .bounding = bounding, .failure = failure};
    hostRunOnMain(shapeOnMain, &call);
    return call.done;
}

bool main_sp_foreign_top_composited(uint32_t top, bool *composited, char **failure) {
    topCall call = {.top = top, .composited = composited, .failure = failure};
    hostRunOnMain(compositedOnMain, &call);
    return call.done;
}
