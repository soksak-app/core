#include "host_api_document_draw_covered.h"

#include "document_view.h"
#include "main_thread_linux.h"

// The native call runs on the thread that runs the default GLib main context (main_thread_linux.h).
typedef struct {
    uintptr_t window;
    bool draw, applied;
} drawCoveredCall;

static void drawCoveredOnMain(void *context) {
    drawCoveredCall *call = context;
    call->applied = sp_document_draw_covered((void *)call->window, call->draw);
}

bool main_sp_document_draw_covered(uintptr_t window, bool draw) {
    drawCoveredCall call = {.window = window, .draw = draw};
    hostRunOnMain(drawCoveredOnMain, &call);
    return call.applied;
}
