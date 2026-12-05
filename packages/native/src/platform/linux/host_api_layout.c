// The host API functions of the layout transactions and their presentation waits (host_api_layout.h) on the layout of
// surface_layout_linux.h. A window handle is the GtkWindow of the framework. Each function runs its body on the thread that runs
// the default GLib main context through hostRunOnMain, and each answer reaches the host through its host callback on the worker
// through hostRunOnWorker (main_thread_linux.h).
#include "host_api_layout.h"
#include "host_api_webview.h"
#include "application_log.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "surface_layout_linux.h"
#include "view_presentation_fault.h"
#include "window_facts.h"

#include <stdlib.h>
#include <string.h>

// The arguments of one host callback, which the worker task reads while the main thread waits for it.
typedef struct {
    uintptr_t callback;
    bool allowed;
    double time;
    const char *text;
    void *pointer;
} answer;

static void layoutReadyOnWorker(void *context) {
    answer *call = context;
    sp_host_callback_native_layout_ready(call->callback, call->allowed);
}

static void layoutReady(bool allowed, void *context) {
    answer call = {.callback = (uintptr_t)context, .allowed = allowed};
    hostRunOnWorker(layoutReadyOnWorker, &call);
}

typedef struct {
    uintptr_t window;
    uint64_t ticket;
    void *view;
    uintptr_t callback;
    bool result;
    void *pointer;
} layoutCall;

static void beginOnMain(void *context) {
    layoutCall *call = context;
    sp_surface_layout_begin((GtkWindow *)call->window, call->ticket, layoutReady, (void *)call->callback);
}

void nativeWindowLayoutBegin(uintptr_t window, uint64_t ticket, uintptr_t callback) {
    layoutCall call = {.window = window, .ticket = ticket, .callback = callback};
    hostRunOnMain(beginOnMain, &call);
}

static void commitOnMain(void *context) {
    layoutCall *call = context;
    call->result = surfaceLayoutCommit((void *)call->window, call->ticket);
}

bool main_surfaceLayoutCommit(uintptr_t window, uint64_t ticket) {
    layoutCall call = {.window = window, .ticket = ticket};
    hostRunOnMain(commitOnMain, &call);
    return call.result;
}

static void cancelOnMain(void *context) {
    layoutCall *call = context;
    surfaceLayoutCancel((void *)call->window);
}

void main_surfaceLayoutCancel(uintptr_t window) {
    layoutCall call = {.window = window};
    hostRunOnMain(cancelOnMain, &call);
}

static void cancelTicketOnMain(void *context) {
    layoutCall *call = context;
    surfaceLayoutCancelTicket((void *)call->window, call->ticket);
}

void main_surfaceLayoutCancelTicket(uintptr_t window, uint64_t ticket) {
    layoutCall call = {.window = window, .ticket = ticket};
    hostRunOnMain(cancelTicketOnMain, &call);
}

static void abandonOnMain(void *context) {
    layoutCall *call = context;
    call->result = surfaceLayoutAbandonView((void *)call->window, call->view);
}

bool main_surfaceLayoutAbandonView(uintptr_t window, void *view) {
    layoutCall call = {.window = window, .view = view};
    hostRunOnMain(abandonOnMain, &call);
    return call.result;
}

static void injectOnMain(void *context) {
    (void)context;
    surfaceLayoutInjectSettledFailure();
}

void main_surfaceLayoutInjectSettledFailure(void) { hostRunOnMain(injectOnMain, NULL); }

static void joinEndedOnWorker(void *context) {
    answer *call = context;
    sp_host_callback_native_join_ended(call->callback, (char *)call->text);
}

// The reason of an end is borrowed for the call of the host.
static void joinEnded(const char *reason, void *context) {
    answer call = {.callback = (uintptr_t)context, .text = reason};
    hostRunOnWorker(joinEndedOnWorker, &call);
}

static void joinOnMain(void *context) {
    layoutCall *call = context;
    call->result = sp_surface_layout_join_view((GtkWindow *)call->window, call->ticket, call->view, joinEnded,
        (void *)call->callback);
}

// The callback runs once: with no reason when the view presents, with input when a press or a key down ends the transaction
// first and with closed when the view is destroyed. An abandon or a cancel ends the join without a call.
bool nativeWindowJoinView(uintptr_t window, uint64_t ticket, void *view, uintptr_t callback) {
    layoutCall call = {.window = window, .ticket = ticket, .view = view, .callback = callback};
    hostRunOnMain(joinOnMain, &call);
    return call.result;
}

static void presentationDoneOnWorker(void *context) {
    answer *call = context;
    sp_host_callback_native_presentation_done(call->callback);
}

// The callback native_presentation_done carries no failure, so a page that answers no script, which presents nothing more, ends
// the wait as the presentation update of WebKit on macOS ends at once for a page without a web content process, and the failure
// is recorded.
static void presentationDone(const char *failure, void *context) {
    if (failure) sp_log_error("surface presentation", failure);
    answer call = {.callback = (uintptr_t)context};
    hostRunOnWorker(presentationDoneOnWorker, &call);
}

static void afterPresentationOnMain(void *context) {
    layoutCall *call = context;
    WebKitWebView *main = sp_window_main_webview((void *)call->window);
    if (!main) return;
    sp_surface_layout_after_presentation(main, presentationDone, (void *)call->callback);
    call->result = true;
}

bool nativeWindowAfterPresentation(uintptr_t window, uintptr_t callback) {
    layoutCall call = {.window = window, .callback = callback};
    hostRunOnMain(afterPresentationOnMain, &call);
    return call.result;
}

// The fault point SOKSAK_FAULT_VIEW_PRESENTATION=hold (view_presentation_fault.h). The count of the releases and the held waits are
// read and changed on the main thread only.
static GPtrArray *heldPresentations;
static unsigned long presentationReleases;

// A presentation wait under the fault point: the callback of the host and the count of the releases when the wait began.
typedef struct {
    uintptr_t callback;
    unsigned long releasesAtStart;
} heldPresentation;

static bool presentationHeld(void) {
    const char *fault = getenv("SOKSAK_FAULT_VIEW_PRESENTATION");
    if (fault == NULL || fault[0] == '\0') return false;
    if (strcmp(fault, "hold") != 0) {
        sp_log_error("view presentation fault", "SOKSAK_FAULT_VIEW_PRESENTATION names no fault");
        return false;
    }
    if (!heldPresentations) heldPresentations = g_ptr_array_new();
    return true;
}

static void deliverHeld(heldPresentation *held) {
    presentationDone(NULL, (void *)held->callback);
    g_free(held);
}

// The presentation came: the callback goes when a release came after the wait began, and waits for the next release otherwise.
static void heldPresentationDone(const char *failure, void *context) {
    heldPresentation *held = context;
    if (failure) sp_log_error("surface presentation", failure);
    if (presentationReleases == held->releasesAtStart) g_ptr_array_add(heldPresentations, held);
    else deliverHeld(held);
}

void sp_view_presentation_fault_release(void) {
    presentationReleases++;
    if (!heldPresentations) return;
    GPtrArray *released = heldPresentations;
    heldPresentations = g_ptr_array_new();
    for (guint index = 0; index < released->len; index++) deliverHeld(g_ptr_array_index(released, index));
    g_ptr_array_free(released, TRUE);
}

static void webviewAfterPresentationOnMain(void *context) {
    layoutCall *call = context;
    if (!WEBKIT_IS_WEB_VIEW(call->view)) return;
    if (presentationHeld()) {
        heldPresentation *held = g_new(heldPresentation, 1);
        *held = (heldPresentation){call->callback, presentationReleases};
        sp_surface_layout_after_presentation(call->view, heldPresentationDone, held);
    } else {
        sp_surface_layout_after_presentation(call->view, presentationDone, (void *)call->callback);
    }
    call->result = true;
}

// The presentation wait of any web view (host_api_webview.h), with which the host waits for the first frame of a revealed web
// view; it shares the answer of nativeWindowAfterPresentation.
bool nativeWebviewAfterPresentation(void *view, uintptr_t callback) {
    layoutCall call = {.view = view, .callback = callback};
    hostRunOnMain(webviewAfterPresentationOnMain, &call);
    return call.result;
}

static void drawnDoneOnWorker(void *context) {
    answer *call = context;
    sp_host_callback_native_drawn_done(call->callback, (char *)call->text);
}

static void drawnDone(const char *failure, void *context) {
    answer call = {.callback = (uintptr_t)context, .text = failure};
    hostRunOnWorker(drawnDoneOnWorker, &call);
}

static void afterDrawnOnMain(void *context) {
    layoutCall *call = context;
    if (!sp_window_main_webview((void *)call->window)) return;
    sp_surface_layout_after_drawn((GtkWindow *)call->window, call->ticket, drawnDone, (void *)call->callback);
    call->result = true;
}

bool nativeWindowAfterDrawn(uintptr_t window, uint64_t ticket, uintptr_t callback) {
    layoutCall call = {.window = window, .ticket = ticket, .callback = callback};
    hostRunOnMain(afterDrawnOnMain, &call);
    return call.result;
}

static void mainPresentationOnMain(void *context) {
    layoutCall *call = context;
    WebKitWebView *main = sp_window_main_webview((void *)call->window);
    call->pointer = main ? sp_surface_layout_main_presentation(main) : NULL;
}

void *nativeWindowMainPresentation(uintptr_t window) {
    layoutCall call = {.window = window};
    hostRunOnMain(mainPresentationOnMain, &call);
    return call.pointer;
}

static void settledDoneOnWorker(void *context) {
    answer *call = context;
    sp_host_callback_native_settled_done(call->callback, call->time, (char *)call->text);
}

// The message of native_settled_done passes to the host, which frees it.
static void settledDone(double time, const char *failure, void *context) {
    answer call = {.callback = (uintptr_t)context, .time = time, .text = failure ? strdup(failure) : NULL};
    hostRunOnWorker(settledDoneOnWorker, &call);
}

static void afterSettledOnMain(void *context) {
    layoutCall *call = context;
    sp_surface_layout_after_settled((GtkWindow *)call->window, call->pointer, settledDone, (void *)call->callback);
}

// The wait takes present, which nativeWindowMainPresentation or nativeFunctionPresentation made, and releases it.
void nativeWindowAfterSettled(uintptr_t window, void *present, uintptr_t callback) {
    layoutCall call = {.window = window, .pointer = present, .callback = callback};
    hostRunOnMain(afterSettledOnMain, &call);
}

static void afterRefreshOnMain(void *context) {
    layoutCall *call = context;
    sp_surface_layout_after_refresh((GtkWindow *)call->window, settledDone, (void *)call->callback);
}

// The refresh wait answers through the callback of the settled wait, which carries a time and an error.
void nativeWindowAfterRefresh(uintptr_t window, uintptr_t callback) {
    layoutCall call = {.window = window, .callback = callback};
    hostRunOnMain(afterRefreshOnMain, &call);
}

// The completion of one presentation of a host function: the host calls it once through sp_host_presentation_complete.
typedef struct {
    sp_surface_layout_done presented;
    void *context;
} presentationCompletion;

static void settledPresentOnWorker(void *context) {
    answer *call = context;
    sp_host_callback_native_settled_present(call->callback, call->pointer);
}

static void presentFunction(sp_surface_layout_done presented, void *presentedContext, void *context) {
    presentationCompletion *completion = g_new(presentationCompletion, 1);
    *completion = (presentationCompletion){presented, presentedContext};
    answer call = {.callback = (uintptr_t)context, .pointer = completion};
    hostRunOnWorker(settledPresentOnWorker, &call);
}

static void presentEndedOnWorker(void *context) {
    answer *call = context;
    sp_host_callback_native_settled_present_ended(call->callback);
}

static void presentEnded(void *context) {
    answer call = {.callback = (uintptr_t)context};
    hostRunOnWorker(presentEndedOnWorker, &call);
}

static void functionPresentationOnMain(void *context) {
    layoutCall *call = context;
    call->pointer = sp_surface_layout_function_presentation(presentFunction, presentEnded, (void *)call->callback);
}

void *nativeFunctionPresentation(uintptr_t present) {
    layoutCall call = {.callback = present};
    hostRunOnMain(functionPresentationOnMain, &call);
    return call.pointer;
}

void sp_host_presentation_complete(void *completion, const char *failure) {
    presentationCompletion *presentation = completion;
    sp_surface_layout_done presented = presentation->presented;
    void *context = presentation->context;
    g_free(presentation);
    presented(failure, context);
}

typedef struct {
    void *completion;
    const char *failure;
} completionCall;

static void completeOnMain(void *context) {
    completionCall *call = context;
    sp_host_presentation_complete(call->completion, call->failure);
}

void main_sp_host_presentation_complete(void *completion, const char *failure) {
    completionCall call = {completion, failure};
    hostRunOnMain(completeOnMain, &call);
}
