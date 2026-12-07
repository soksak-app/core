// The layout transactions of the windows and their presentation waits on Linux (surface_layout_linux.h).
#include "surface_layout_linux.h"

#include "application_log.h"
#include "event_ring.h"
#include "observe.h"
#include "webview_geometry.h"
#include "window_facts_linux.h"
#include "window_keyboard.h"
#include "window_reveal.h"

#include <gdk/gdkx.h>
#include <json-glib/json-glib.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static sp_surface_layout_observer layoutStarted, layoutEnded;

void sp_surface_layout_observe(sp_surface_layout_observer started, sp_surface_layout_observer ended) {
    layoutStarted = started;
    layoutEnded = ended;
}

void sp_surface_layout_started(GtkWindow *window) {
    if (layoutStarted) layoutStarted(window);
}

void sp_surface_layout_ended(GtkWindow *window) {
    if (layoutEnded) layoutEnded(window);
}

// The sources of the deliveries that this file receives (observe.h): the paint of a window that ends a presentation wait, the
// document that a load committed while a presentation wait waited for its script, the paint that ends the frame of a settled
// wait, the frame of a refresh wait, the drawing notice of a page, the turn that starts the waiting preparations of a window, the
// destroy of a window that has a transaction or a main page, the transaction that a press or a key down ended, the destroy of a
// joined view, the paint that shows a traced commit, the end of a frame clock before that paint, the traced commit of a window
// that is not mapped, and the modal web views and the reveals that a settled wait waited for.
static void registerSources(void) {
    static bool registered;
    if (registered) return;
    registered = true;
    sp_observe_counter("surface_layout.presentation_paint", SP_OBSERVE_COUNT, "the paints that end a presentation wait");
    sp_observe_counter("surface_layout.presentation_document", SP_OBSERVE_RECORD,
        "the documents that a load committed while a presentation wait waited for the script of the document before them");
    sp_observe_counter("surface_layout.settled_frame", SP_OBSERVE_COUNT, "the paints that end the frame of a settled wait");
    sp_observe_counter("surface_layout.refresh_frame", SP_OBSERVE_COUNT, "the frames that end a refresh wait");
    sp_observe_counter("surface_layout.drawn_notice", SP_OBSERVE_COUNT, "the drawing notices of the main pages");
    sp_observe_counter("surface_layout.start_waiting", SP_OBSERVE_RECORD, "the turns that start the waiting preparations");
    sp_observe_counter("surface_layout.window_destroy", SP_OBSERVE_RECORD, "the destroys of windows with a layout state");
    sp_observe_counter("surface_layout.input_end", SP_OBSERVE_RECORD, "the transactions that a press or a key down ended");
    sp_observe_counter("surface_layout.view_destroy", SP_OBSERVE_RECORD, "the destroys of joined views");
    sp_observe_counter("surface_layout.trace_paint", SP_OBSERVE_COUNT, "the paints that show the commit of a traced transaction");
    sp_observe_counter("surface_layout.trace_clock_end", SP_OBSERVE_RECORD,
        "the frame clocks that ended before the paint that shows the commit of a traced transaction");
    sp_observe_counter("surface_layout.trace_unmapped", SP_OBSERVE_RECORD,
        "the traced commits of windows that are not mapped, which no paint shows");
    sp_observe_counter("surface_layout.settled_modal", SP_OBSERVE_COUNT, "the modal web views that a settled wait waited for");
    sp_observe_counter("surface_layout.settled_reveal", SP_OBSERVE_COUNT, "the reveals that a settled wait waited for");
}

static double nowMs(void) { return (double)sp_mono_ns() / 1e6; }

// The layout trace (diagnostics only): the SURFACE_LAYOUT_TRACE_STAGES values of surface_layout.h for each transaction, in the
// order of their first value, while a trace runs. Linux has no Core Animation transaction and no render server: no pair of this
// code is open at a commit, so open at commit is 0, and no flush is observed, so flushed is NaN. displayed is the end of the
// paint of the window that follows the commit, when GTK handed the drawing of that frame to the X server, and refreshed is the
// frame time of that frame (ms, CLOCK_MONOTONIC, the clock of the other stages).
static GArray *trace;
// Counts the starts and stops of the trace, so a paint handler marks only the trace that ran when it was added.
static unsigned traceGeneration;
// The preparation that started last, which surfaceLayoutTraceRequested names.
static uint64_t lastPreparation;

typedef struct {
    double values[SURFACE_LAYOUT_TRACE_STAGES];
} traceRecord;

static void traceValue(uint64_t ticket, unsigned stage, double value) {
    if (!trace) return;
    traceRecord *record = NULL;
    for (guint at = trace->len; at > 0 && !record; at--) {
        traceRecord *item = &g_array_index(trace, traceRecord, at - 1);
        if (item->values[0] == (double)ticket) record = item;
    }
    if (!record) {
        traceRecord added;
        added.values[0] = (double)ticket;
        for (unsigned at = 1; at < SURFACE_LAYOUT_TRACE_STAGES; at++) added.values[at] = NAN;
        g_array_append_val(trace, added);
        record = &g_array_index(trace, traceRecord, trace->len - 1);
    }
    // When one transaction checks the presentation several times, the last check is kept.
    record->values[stage] = value;
}

static void traceMark(uint64_t ticket, unsigned stage) { traceValue(ticket, stage, nowMs()); }

// The paint that shows a traced commit: the end of the next paint of the window after the commit, and the frame time of its
// frame. The record belongs to the after-paint handler of the frame clock that paints the window (sp_widget_frame_clock) and
// holds no reference to the frame clock, so GObject releases it when the handler is disconnected at the paint or destroyed with
// the frame clock, whichever comes first.
typedef struct {
    GArray *tickets;
    unsigned generation;
    gulong handler;
    bool painted;
} tracePaint;
// The trace paints that wait for their paint (sp_surface_layout_trace_paints).
static size_t tracePaints;

static void tracePainted(GdkFrameClock *clock, gpointer data) {
    sp_observe_delivered("surface_layout.trace_paint");
    tracePaint *paint = data;
    paint->painted = true;
    if (trace && traceGeneration == paint->generation) {
        double displayed = nowMs(), refreshed = (double)gdk_frame_clock_get_frame_time(clock) / 1000.0;
        for (guint at = 0; at < paint->tickets->len; at++) {
            uint64_t ticket = g_array_index(paint->tickets, uint64_t, at);
            traceValue(ticket, 8, displayed);
            traceValue(ticket, 9, refreshed);
        }
    }
    // The disconnect releases the record (traceReleased), so the record is not read after it.
    g_signal_handler_disconnect(clock, paint->handler);
}

// Releases the record of a trace paint when its handler ends. A handler that ends without its paint ended with its frame clock, such
// as at the destroy of the window: the commit was shown by no paint, so its record keeps displayed and refreshed NaN, and the
// counter states the end.
static void traceReleased(gpointer data, GClosure *closure) {
    (void)closure;
    tracePaint *paint = data;
    if (!paint->painted) sp_observe_delivered("surface_layout.trace_clock_end");
    g_array_unref(paint->tickets);
    g_free(paint);
    tracePaints--;
}

// Records the commit of the transaction of owner through path for each of its tickets, and asks the paint of the window that shows
// it. A window that is not mapped paints nothing, so its record keeps no displayed and no refreshed time, and the counter states
// the commit.
static void traceCommit(void *owner, GArray *tickets, int path) {
    if (!trace) return;
    double committed = nowMs();
    for (guint at = 0; at < tickets->len; at++) {
        uint64_t ticket = g_array_index(tickets, uint64_t, at);
        traceValue(ticket, 5, path);
        traceValue(ticket, 6, 0);
        traceValue(ticket, 3, committed);
    }
    GtkWidget *window = GTK_IS_WINDOW(owner) ? owner : NULL;
    GdkFrameClock *clock = window && gtk_widget_get_mapped(window) ? sp_widget_frame_clock(window) : NULL;
    if (!clock) {
        sp_observe_delivered("surface_layout.trace_unmapped");
        return;
    }
    tracePaint *paint = g_new0(tracePaint, 1);
    tracePaints++;
    paint->tickets = g_array_ref(tickets);
    paint->generation = traceGeneration;
    paint->handler = g_signal_connect_data(clock, "after-paint", G_CALLBACK(tracePainted), paint, traceReleased, 0);
    gdk_frame_clock_request_phase(clock, GDK_FRAME_CLOCK_PHASE_PAINT);
}

void surfaceLayoutTraceStart(void) {
    registerSources();
    if (trace) g_array_unref(trace);
    trace = g_array_new(FALSE, FALSE, sizeof(traceRecord));
    traceGeneration++;
}

size_t surfaceLayoutTraceStop(double *out, size_t capacity) {
    size_t total = trace ? trace->len : 0;
    for (size_t at = 0; at < total && at < capacity; at++)
        memcpy(out + at * SURFACE_LAYOUT_TRACE_STAGES, g_array_index(trace, traceRecord, at).values,
            sizeof(double) * SURFACE_LAYOUT_TRACE_STAGES);
    if (trace) g_array_unref(trace);
    trace = NULL;
    traceGeneration++;
    return total;
}

size_t sp_surface_layout_trace_paints(void) { return tracePaints; }

uint64_t surfaceLayoutTraceRequested(void) {
    traceMark(lastPreparation, 4);
    return lastPreparation;
}

void surfaceLayoutTracePresented(uint64_t ticket) { traceMark(ticket, 2); }

// The presentation update of a web view (surface_layout_linux.h): the page answers a script after its second animation frame, and
// the wait then ends at the next after-paint of the frame clock that paints the web view (sp_widget_frame_clock), which is the
// frame clock of its toplevel window. The script runs in the main world of the document that the web view shows when the script
// arrives, whose animation frames it requests, and reads nothing of the page.
static const char *const presentationScript =
    "return new Promise(resolve => { let frames = count;"
    " const next = () => { frames -= 1; if (frames === 0) resolve(true); else requestAnimationFrame(next); };"
    " requestAnimationFrame(next); });";

// A presentation wait holds one reference for itself and one for each script call that has not answered, so a call that answers
// after the wait ended, or after a new document replaced the one that it ran in, reads valid memory.
typedef struct presentationCall presentationCall;
typedef struct {
    WebKitWebView *view;
    int frames;
    // The script call of the document that the web view shows, until it answers.
    presentationCall *current;
    GtkWidget *window;
    GdkFrameClock *clock;
    gulong commitHandler, paintHandler, unmapHandler;
    sp_surface_layout_done done;
    void *context;
    int references;
} presentationWait;

struct presentationCall {
    presentationWait *wait;
};

static void releasePresentationWait(presentationWait *wait) {
    if (--wait->references > 0) return;
    g_object_unref(wait->view);
    g_free(wait);
}

// Ends the observation of the loads of the web view. The destroy of a web view disposes it, which removes its signal handlers.
static void stopDocumentWatch(presentationWait *wait) {
    if (wait->commitHandler && g_signal_handler_is_connected(wait->view, wait->commitHandler))
        g_signal_handler_disconnect(wait->view, wait->commitHandler);
    wait->commitHandler = 0;
}

static void endPresentationWait(presentationWait *wait, const char *failure) {
    stopDocumentWatch(wait);
    if (wait->paintHandler) g_signal_handler_disconnect(wait->clock, wait->paintHandler);
    if (wait->unmapHandler) g_signal_handler_disconnect(wait->window, wait->unmapHandler);
    if (wait->clock) g_object_unref(wait->clock);
    if (wait->window) g_object_unref(wait->window);
    wait->paintHandler = wait->unmapHandler = 0;
    wait->clock = NULL;
    wait->window = NULL;
    wait->done(failure, wait->context);
    releasePresentationWait(wait);
}

static void presentationPainted(GdkFrameClock *clock, gpointer data) {
    (void)clock;
    sp_observe_delivered("surface_layout.presentation_paint");
    endPresentationWait(data, NULL);
}

static void presentationUnmapped(GtkWidget *window, gpointer data) {
    (void)window;
    endPresentationWait(data, "the window was hidden before it painted the presentation of its page");
}

static void presentationAnswered(GObject *object, GAsyncResult *result, gpointer data);

// Sends the script to the document that the web view shows.
static void requestPresentationScript(presentationWait *wait) {
    presentationCall *call = g_new(presentationCall, 1);
    call->wait = wait;
    wait->current = call;
    wait->references++;
    GVariantDict arguments;
    g_variant_dict_init(&arguments, NULL);
    g_variant_dict_insert(&arguments, "count", "i", wait->frames);
    webkit_web_view_call_async_javascript_function(wait->view, presentationScript, -1, g_variant_dict_end(&arguments), NULL,
        NULL, NULL, presentationAnswered, call);
}

// A load that commits a new document while the script waits ends the document that the script runs in: the animation frames of
// that document never run, and WebKit answers the script only when the collection of the script objects of that document
// fails it with `Completion handler for function call is no longer reachable`. The web view presents the new document, so the
// wait sends the script to the new document, and the answer of the earlier call is not read.
static void presentationDocumentCommitted(WebKitWebView *view, WebKitLoadEvent event, gpointer data) {
    (void)view;
    if (event != WEBKIT_LOAD_COMMITTED) return;
    presentationWait *wait = data;
    sp_observe_delivered("surface_layout.presentation_document");
    requestPresentationScript(wait);
}

static void presentationAnswered(GObject *object, GAsyncResult *result, gpointer data) {
    presentationCall *call = data;
    presentationWait *wait = call->wait;
    GError *error = NULL;
    JSCValue *value = webkit_web_view_call_async_javascript_function_finish(WEBKIT_WEB_VIEW(object), result, &error);
    bool current = wait->current == call;
    g_free(call);
    // The answer of a call whose document a new document replaced, or of a wait that ended, belongs to no wait: a replaced
    // document fails its call when its script objects are collected (presentationDocumentCommitted), and the counter
    // surface_layout.presentation_document records each replacement.
    if (!current) {
        if (value) g_object_unref(value);
        if (error) g_error_free(error);
        releasePresentationWait(wait);
        return;
    }
    wait->current = NULL;
    stopDocumentWatch(wait);
    if (!value) {
        char *failure = g_strdup_printf("the page answered no presentation script: %s", error->message);
        g_error_free(error);
        endPresentationWait(wait, failure);
        g_free(failure);
        releasePresentationWait(wait);
        return;
    }
    g_object_unref(value);
    GtkWidget *window = gtk_widget_get_toplevel(GTK_WIDGET(wait->view));
    GdkFrameClock *clock = gtk_widget_is_toplevel(window) ? sp_widget_frame_clock(GTK_WIDGET(wait->view)) : NULL;
    if (!clock || !gtk_widget_get_mapped(window)) {
        endPresentationWait(wait, "the web view is in no mapped window");
        releasePresentationWait(wait);
        return;
    }
    wait->window = g_object_ref(window);
    wait->clock = g_object_ref(clock);
    wait->paintHandler = g_signal_connect(clock, "after-paint", G_CALLBACK(presentationPainted), wait);
    wait->unmapHandler = g_signal_connect(window, "unmap", G_CALLBACK(presentationUnmapped), wait);
    gdk_frame_clock_request_phase(clock, GDK_FRAME_CLOCK_PHASE_PAINT);
    releasePresentationWait(wait);
}

// Waits for the presentation update of view after frames animation frames of its page: two for a document state at the call, and
// one after a drawing notice, which ran in the animation frame of the rendering update that holds the drawing.
static void afterPresentationUpdate(WebKitWebView *view, int frames, sp_surface_layout_done done, void *context) {
    registerSources();
    presentationWait *wait = g_new0(presentationWait, 1);
    wait->view = g_object_ref(view);
    wait->frames = frames;
    wait->done = done;
    wait->context = context;
    wait->references = 1;
    wait->commitHandler = g_signal_connect(view, "load-changed", G_CALLBACK(presentationDocumentCommitted), wait);
    requestPresentationScript(wait);
}

// The presentation check of a page records, for the trace, its request and its presentation under the preparation that started last.
typedef struct {
    uint64_t ticket;
    sp_surface_layout_done done;
    void *context;
} tracedPresentation;

static void tracedPresented(const char *failure, void *context) {
    tracedPresentation *traced = context;
    if (!failure) surfaceLayoutTracePresented(traced->ticket);
    sp_surface_layout_done done = traced->done;
    void *doneContext = traced->context;
    g_free(traced);
    done(failure, doneContext);
}

void sp_surface_layout_after_presentation(WebKitWebView *view, sp_surface_layout_done done, void *context) {
    tracedPresentation *traced = g_new(tracedPresentation, 1);
    *traced = (tracedPresentation){surfaceLayoutTraceRequested(), done, context};
    afterPresentationUpdate(view, 2, tracedPresented, traced);
}

void sp_surface_layout_after_view_presentation(WebKitWebView *view, sp_surface_layout_done done, void *context) {
    afterPresentationUpdate(view, 2, done, context);
}

// A preparation of a window that waits to start, and its answer.
typedef struct {
    GtkWindow *owner;
    uint64_t ticket;
    sp_surface_layout_ready ready;
    void *context;
} layoutRequest;

static void answerRequest(layoutRequest *request, bool allowed) {
    request->ready(allowed, request->context);
    g_free(request);
}

// A web view that the open transaction of its owner waits for. The transaction and the presentation wait of the view each hold a
// reference, so a join that ended stays valid until its presentation answers. The destroy of the view ends the join while it is
// open.
typedef struct {
    GtkWindow *owner;
    WebKitWebView *view;
    gulong destroyHandler;
    bool resolved;
    sp_surface_layout_join_ended ended;
    void *context;
    int references;
} viewJoin;

static void releaseJoin(viewJoin *join) {
    if (--join->references > 0) return;
    g_object_unref(join->view);
    g_free(join);
}

// The open layout transaction of one window: its preparation, whether its commit waits for its joined views, those views, whether
// the page posted the drawing notice of the preparation, and the preparations of the window that wait for its end.
typedef struct {
    GtkWindow *owner;
    uint64_t preparation;
    bool committing;
    bool presenting;
    GPtrArray *joins;
    GPtrArray *waiting;
    // The earlier preparations that this transaction took over, whose changes its commit sends too.
    GArray *carried;
} windowLayout;

// The open transaction of each window, and the preparations of each window whose transaction ended and that start in the next
// turn of the default main context, in their order.
static GHashTable *layouts, *starting;

static windowLayout *layoutOf(void *owner) { return layouts ? g_hash_table_lookup(layouts, owner) : NULL; }
static GPtrArray *startingOf(void *owner) { return starting ? g_hash_table_lookup(starting, owner) : NULL; }

// A change of the window owner reaches the screen only later while the window has an open transaction or preparations that wait
// for the next turn to start.
static bool layoutOpen(void *owner) { return layoutOf(owner) || startingOf(owner); }

static void releaseSettled(void);
static void observeDestroy(GtkWindow *window);
static void dropDrawnWaits(GtkWindow *owner, uint64_t ticket);
static void drawnMarkedLayout(windowLayout *layout, uint64_t ticket);

static void startLayout(layoutRequest *request) {
    observeDestroy(request->owner);
    // The event function of GDK, which the keyboard installs, observes the press or key down that ends the transaction.
    sp_window_input_watch();
    if (!layouts) layouts = g_hash_table_new(NULL, NULL);
    windowLayout *layout = layoutOf(request->owner);
    if (!layout) {
        layout = g_new0(windowLayout, 1);
        layout->owner = request->owner;
        layout->joins = g_ptr_array_new();
        layout->waiting = g_ptr_array_new();
        layout->carried = g_array_new(FALSE, FALSE, sizeof(uint64_t));
        g_hash_table_insert(layouts, request->owner, layout);
    }
    if (layout->preparation != 0 && layout->preparation != request->ticket) g_array_append_val(layout->carried, layout->preparation);
    layout->preparation = request->ticket;
    lastPreparation = request->ticket;
    traceMark(request->ticket, 1);
    dropDrawnWaits(request->owner, request->ticket);
    drawnMarkedLayout(layout, request->ticket);
    sp_surface_layout_started(request->owner);
    answerRequest(request, true);
}

static void beginRequest(layoutRequest *request) {
    windowLayout *layout = layoutOf(request->owner);
    if (!layout || (!layout->committing && !layout->presenting)) {
        startLayout(request);
        return;
    }
    g_ptr_array_add(layout->waiting, request);
}

void sp_surface_layout_begin(GtkWindow *owner, uint64_t ticket, sp_surface_layout_ready ready, void *context) {
    layoutRequest *request = g_new(layoutRequest, 1);
    *request = (layoutRequest){owner, ticket, ready, context};
    GPtrArray *queued = startingOf(owner);
    if (queued) {
        g_ptr_array_add(queued, request);
        return;
    }
    beginRequest(request);
}

// Starts the preparations of a window that waited for the end of its transaction, in the turn after that end, so the commit of the
// host returns before the next preparation applies its layout.
static gboolean startQueued(gpointer owner) {
    sp_observe_delivered("surface_layout.start_waiting");
    GPtrArray *next = startingOf(owner);
    g_hash_table_steal(starting, owner);
    for (guint at = 0; next && at < next->len; at++) beginRequest(g_ptr_array_index(next, at));
    if (next) g_ptr_array_free(next, TRUE);
    releaseSettled();
    return G_SOURCE_REMOVE;
}

static void startWaiting(void *owner, GPtrArray *requests) {
    if (requests->len == 0) return;
    if (!starting) starting = g_hash_table_new(NULL, NULL);
    GPtrArray *queued = startingOf(owner);
    bool scheduled = queued != NULL;
    if (!queued) {
        queued = g_ptr_array_new();
        g_hash_table_insert(starting, owner, queued);
    }
    for (guint at = 0; at < requests->len; at++) g_ptr_array_add(queued, g_ptr_array_index(requests, at));
    if (!scheduled) g_idle_add_full(G_PRIORITY_DEFAULT, startQueued, owner, NULL);
}

// Refuses the preparations of owner that wait for the next turn; with exact, only the one of ticket.
static void refuseStarting(void *owner, bool exact, uint64_t ticket) {
    GPtrArray *queued = startingOf(owner);
    for (guint at = 0; queued && at < queued->len;) {
        layoutRequest *request = g_ptr_array_index(queued, at);
        if (exact && request->ticket != ticket) {
            at++;
            continue;
        }
        g_ptr_array_remove_index(queued, at);
        answerRequest(request, false);
    }
}

// Refuses the preparations of owner that wait for the end of its transaction; with exact, only the one of ticket.
static void refuseWaiting(windowLayout *layout, bool exact, uint64_t ticket) {
    for (guint at = 0; at < layout->waiting->len;) {
        layoutRequest *request = g_ptr_array_index(layout->waiting, at);
        if (exact && request->ticket != ticket) {
            at++;
            continue;
        }
        g_ptr_array_remove_index(layout->waiting, at);
        answerRequest(request, false);
    }
}

// Ends the open transaction of owner through path (SURFACE_LAYOUT_COMMIT_*): the trace records the path, the observer learns of the
// end, and the preparations of the window that waited for it start in the next turn.
static void finishTransaction(void *owner, int path) {
    windowLayout *layout = layoutOf(owner);
    if (!layout) return;
    g_hash_table_remove(layouts, owner);
    g_array_append_val(layout->carried, layout->preparation);
    traceCommit(owner, layout->carried, path);
    g_array_unref(layout->carried);
    sp_surface_layout_ended(owner);
    startWaiting(owner, layout->waiting);
    g_ptr_array_free(layout->waiting, TRUE);
    g_ptr_array_free(layout->joins, TRUE);
    g_free(layout);
    releaseSettled();
}

// Detaches a join from the transaction of its owner; returns false when the join already ended, so each join ends once.
static bool detachJoin(viewJoin *join) {
    if (join->resolved) return false;
    join->resolved = true;
    g_signal_handler_disconnect(join->view, join->destroyHandler);
    windowLayout *layout = layoutOf(join->owner);
    if (layout && g_ptr_array_remove(layout->joins, join)) releaseJoin(join);
    return true;
}

// The deferred commit of owner ends when no view is joined: path names the end of the last join.
static void finishDeferredCommit(void *owner, int path) {
    windowLayout *layout = layoutOf(owner);
    if (layout && layout->committing && layout->joins->len == 0) finishTransaction(owner, path);
}

// Ends every join of layout without a presentation; with a reason, each join is told why, and without one it calls nothing.
static void endViewJoins(windowLayout *layout, const char *reason) {
    while (layout->joins->len > 0) {
        viewJoin *join = g_ptr_array_index(layout->joins, 0);
        if (detachJoin(join) && reason) join->ended(reason, join->context);
    }
}

// The preparations whose transaction a press or a key down ended before their commit: the commit of each reports success once,
// also after a newer preparation of the window started, because the press committed what the views had presented.
typedef struct {
    void *owner;
    uint64_t ticket;
} inputEnd;

static GArray *inputEnds;

static void recordInputEnd(void *owner, uint64_t ticket) {
    if (!inputEnds) inputEnds = g_array_new(FALSE, FALSE, sizeof(inputEnd));
    inputEnd end = {owner, ticket};
    g_array_append_val(inputEnds, end);
}

// Removes the records of owner; with exact, only the one of ticket. Returns whether one was removed.
static bool takeInputEnd(void *owner, bool exact, uint64_t ticket) {
    bool taken = false;
    for (guint at = 0; inputEnds && at < inputEnds->len;) {
        inputEnd *end = &g_array_index(inputEnds, inputEnd, at);
        if (end->owner != owner || (exact && end->ticket != ticket)) {
            at++;
            continue;
        }
        g_array_remove_index(inputEnds, at);
        taken = true;
    }
    return taken;
}

void sp_surface_layout_end_by_input(void) {
    if (!layouts || g_hash_table_size(layouts) == 0) return;
    GList *open = g_hash_table_get_values(layouts);
    for (GList *item = open; item; item = item->next) {
        windowLayout *layout = item->data;
        void *owner = layout->owner;
        // silent: a join that a preceding end told can cancel the transaction of another window, which then has nothing to end.
        if (layoutOf(owner) != layout) continue;
        sp_observe_delivered("surface_layout.input_end");
        endViewJoins(layout, "input");
        if (!layout->committing) recordInputEnd(owner, layout->preparation);
        finishTransaction(owner, SURFACE_LAYOUT_COMMIT_INPUT);
    }
    g_list_free(open);
}

bool surfaceLayoutCommit(void *owner, uint64_t ticket) {
    if (takeInputEnd(owner, true, ticket)) return true;
    windowLayout *layout = layoutOf(owner);
    if (!layout || ticket != layout->preparation || layout->committing) return false;
    if (layout->joins->len > 0) {
        layout->committing = true;
        return true;
    }
    finishTransaction(owner, SURFACE_LAYOUT_COMMIT_PRESENT);
    return true;
}

bool surfaceLayoutIsPreparing(void *owner) { return layoutOf(owner) != NULL; }

void surfaceLayoutCancel(void *owner) {
    takeInputEnd(owner, false, 0);
    refuseStarting(owner, false, 0);
    windowLayout *layout = layoutOf(owner);
    if (layout) {
        refuseWaiting(layout, false, 0);
        endViewJoins(layout, NULL);
        finishTransaction(owner, SURFACE_LAYOUT_COMMIT_CANCEL);
    }
    releaseSettled();
}

void surfaceLayoutCancelTicket(void *owner, uint64_t ticket) {
    takeInputEnd(owner, true, ticket);
    refuseStarting(owner, true, ticket);
    windowLayout *layout = layoutOf(owner);
    if (layout) {
        refuseWaiting(layout, true, ticket);
        if (layout->preparation == ticket) {
            endViewJoins(layout, NULL);
            finishTransaction(owner, SURFACE_LAYOUT_COMMIT_CANCEL);
        }
    }
    releaseSettled();
}

static void joinPresented(const char *failure, void *context) {
    viewJoin *join = context;
    // A page without a running web content process answers no script; its view presents nothing more, so the join ends as
    // presented, as the presentation update of WebKit on macOS ends at once for such a page, and the failure is recorded. The
    // presentation of a join that already ended answers nothing: an abandon, a cancel, an input or the destroy of the view ended
    // it, and the destroy fails the script of the page.
    if (detachJoin(join)) {
        if (failure) sp_log_error("surface layout join", failure);
        join->ended(NULL, join->context);
        finishDeferredCommit(join->owner, SURFACE_LAYOUT_COMMIT_VIEW_JOIN);
    }
    releaseJoin(join);
}

// A view out of its window never presents, so its close ends its join with the reason closed, and the deferred commit ends when no
// other view is joined.
static void endClosedJoin(viewJoin *join) {
    detachJoin(join);
    join->ended("closed", join->context);
    finishDeferredCommit(join->owner, SURFACE_LAYOUT_COMMIT_VIEW_ABANDON);
}

// The destroy of a joined view ends its join in the turn of the destroy, as the close of a view does on macOS.
static void joinedViewDestroyed(GtkWidget *view, gpointer data) {
    (void)view;
    sp_observe_delivered("surface_layout.view_destroy");
    endClosedJoin(data);
}

// The open join of view in layout, or NULL.
static viewJoin *joinOf(windowLayout *layout, WebKitWebView *view) {
    for (guint at = 0; layout && at < layout->joins->len; at++) {
        viewJoin *join = g_ptr_array_index(layout->joins, at);
        if (join->view == view) return join;
    }
    return NULL;
}

void sp_surface_layout_view_closed(WebKitWebView *view) {
    if (!layouts) return;
    // The end of a join can finish the transaction of its owner, which frees the layout, so the layout is looked up again after
    // each end.
    GList *owners = g_hash_table_get_keys(layouts);
    for (GList *owner = owners; owner; owner = owner->next)
        for (viewJoin *join; (join = joinOf(layoutOf(owner->data), view));) endClosedJoin(join);
    g_list_free(owners);
}

bool sp_surface_layout_join_view(GtkWindow *owner, uint64_t ticket, WebKitWebView *view, sp_surface_layout_join_ended ended,
    void *context) {
    windowLayout *layout = layoutOf(owner);
    if (!WEBKIT_IS_WEB_VIEW(view) || !layout || ticket != layout->preparation || layout->committing) return false;
    viewJoin *join = g_new0(viewJoin, 1);
    *join = (viewJoin){.owner = owner, .view = g_object_ref(view), .ended = ended, .context = context, .references = 2};
    join->destroyHandler = g_signal_connect(view, "destroy", G_CALLBACK(joinedViewDestroyed), join);
    g_ptr_array_add(layout->joins, join);
    afterPresentationUpdate(view, 2, joinPresented, join);
    return true;
}

bool surfaceLayoutAbandonView(void *owner, void *view) {
    windowLayout *layout = layoutOf(owner);
    for (guint at = 0; layout && at < layout->joins->len; at++) {
        viewJoin *join = g_ptr_array_index(layout->joins, at);
        if ((void *)join->view != view) continue;
        detachJoin(join);
        finishDeferredCommit(owner, SURFACE_LAYOUT_COMMIT_VIEW_ABANDON);
        return true;
    }
    return false;
}

size_t surfaceLayoutViewJoinCount(void *owner) {
    windowLayout *layout = layoutOf(owner);
    return layout ? layout->joins->len : 0;
}

// The registration of the main page of a window for the drawing notice: the page, held weakly, and its user content manager with
// the signal handler of the notice. A manager is registered for one window, because the notice of WebKitGTK names no web view.
typedef struct {
    GtkWindow *window;
    WebKitWebView *page;
    WebKitUserContentManager *manager;
    gulong handler;
} drawnPage;

static GHashTable *drawnPages;

static drawnPage *drawnPageOf(void *window) { return drawnPages ? g_hash_table_lookup(drawnPages, window) : NULL; }

// The drawing presentation of one preparation of a window: whether the notice came, whether a presentation wait runs, whether it
// presented or failed, and the requests that wait for it.
typedef struct {
    GtkWindow *owner;
    uint64_t ticket;
    bool marked, running, presented;
    char *failure;
    GPtrArray *dones;
} drawnWait;

typedef struct {
    sp_surface_layout_done done;
    void *context;
} drawnDone;

static GPtrArray *drawnWaits;

static drawnWait *drawnWaitOf(GtkWindow *owner, uint64_t ticket, bool create) {
    for (guint at = 0; drawnWaits && at < drawnWaits->len; at++) {
        drawnWait *wait = g_ptr_array_index(drawnWaits, at);
        if (wait->owner == owner && wait->ticket == ticket) return wait;
    }
    if (!create) return NULL;
    if (!drawnWaits) drawnWaits = g_ptr_array_new();
    drawnWait *wait = g_new0(drawnWait, 1);
    wait->owner = owner;
    wait->ticket = ticket;
    wait->dones = g_ptr_array_new_with_free_func(g_free);
    g_ptr_array_add(drawnWaits, wait);
    return wait;
}

static void freeDrawnWait(drawnWait *wait) {
    g_ptr_array_remove(drawnWaits, wait);
    g_ptr_array_free(wait->dones, TRUE);
    g_free(wait->failure);
    g_free(wait);
}

static void deliverDrawn(drawnWait *wait) {
    GPtrArray *dones = wait->dones;
    wait->dones = g_ptr_array_new_with_free_func(g_free);
    for (guint at = 0; at < dones->len; at++) {
        drawnDone *done = g_ptr_array_index(dones, at);
        done->done(wait->failure, done->context);
    }
    g_ptr_array_free(dones, TRUE);
}

// Removes the waits of owner for other preparations than ticket that no request waits for; a later preparation of the window
// replaces them.
static void dropDrawnWaits(GtkWindow *owner, uint64_t ticket) {
    for (guint at = 0; drawnWaits && at < drawnWaits->len;) {
        drawnWait *wait = g_ptr_array_index(drawnWaits, at);
        if (wait->owner == owner && wait->ticket != ticket && wait->dones->len == 0 && !wait->running) freeDrawnWait(wait);
        else at++;
    }
}

static void drawnPresented(const char *failure, void *context) {
    drawnWait *wait = context;
    wait->running = false;
    // The destroy of the window answered the requests of the wait while its presentation ran.
    if (!wait->owner) {
        freeDrawnWait(wait);
        return;
    }
    if (failure) wait->failure = g_strdup(failure);
    else {
        wait->presented = true;
        traceMark(wait->ticket, 2);
    }
    deliverDrawn(wait);
}

// Starts the presentation wait of a marked wait that a request waits for: the next animation frame after the notice begins the
// rendering update after the one that holds the drawing.
static void runDrawn(drawnWait *wait) {
    if (wait->running || !wait->marked || wait->dones->len == 0) return;
    drawnPage *page = drawnPageOf(wait->owner);
    if (!page || !page->page) {
        wait->failure = g_strdup("the window has no registered main page");
        deliverDrawn(wait);
        return;
    }
    wait->running = true;
    afterPresentationUpdate(page->page, 1, drawnPresented, wait);
}

// A notice of the open preparation marks the transaction: its drawing is in the document, so a later preparation of the window
// waits for its commit instead of taking it over.
static void drawnMarkedLayout(windowLayout *layout, uint64_t ticket) {
    drawnWait *wait = drawnWaitOf(layout->owner, ticket, false);
    if (wait && wait->marked && layout->preparation == ticket) layout->presenting = true;
}

static void drawnNotice(WebKitUserContentManager *manager, WebKitJavascriptResult *message, gpointer data) {
    (void)manager;
    sp_observe_delivered("surface_layout.drawn_notice");
    drawnPage *page = data;
    JSCValue *body = webkit_javascript_result_get_js_value(message);
    double value = jsc_value_is_number(body) ? jsc_value_to_double(body) : 0;
    if (value < 1 || value != (double)(uint64_t)value) {
        sp_log_error("surface layout", "a drawing notice names no preparation ticket");
        return;
    }
    uint64_t ticket = (uint64_t)value;
    drawnWait *wait = drawnWaitOf(page->window, ticket, true);
    wait->marked = true;
    windowLayout *layout = layoutOf(page->window);
    if (layout) drawnMarkedLayout(layout, ticket);
    runDrawn(wait);
}

const char *sp_surface_layout_watch_drawn(GtkWindow *window, WebKitWebView *main) {
    registerSources();
    drawnPage *registered = drawnPageOf(window);
    if (registered && registered->page == main) return NULL;
    if (registered && registered->page) return "the window already has another main page";
    // A registration whose page was finalized is taken over by the new page of the window.
    WebKitUserContentManager *manager = webkit_web_view_get_user_content_manager(main);
    GHashTableIter iterator;
    gpointer key, value;
    if (drawnPages) {
        g_hash_table_iter_init(&iterator, drawnPages);
        while (g_hash_table_iter_next(&iterator, &key, &value)) {
            drawnPage *other = value;
            if (other->window != window && other->manager == manager)
                return "the main page shares its user content manager with the main page of another window, and the drawing "
                       "notice of WebKitGTK names no web view";
        }
    }
    if (registered) {
        // The earlier page of the window was finalized; its manager keeps the handler, which the new page reuses when it shares it.
        if (registered->manager != manager) {
            g_signal_handler_disconnect(registered->manager, registered->handler);
            webkit_user_content_manager_unregister_script_message_handler(registered->manager, "surfaceDrawn");
            g_object_unref(registered->manager);
            registered->manager = NULL;
        }
    }
    drawnPage *page = registered;
    if (!page) {
        page = g_new0(drawnPage, 1);
        page->window = window;
    }
    if (!page->manager) {
        if (!webkit_user_content_manager_register_script_message_handler(manager, "surfaceDrawn")) {
            if (!registered) g_free(page);
            return "the user content manager of the main page already has a handler surfaceDrawn";
        }
        page->manager = g_object_ref(manager);
        page->handler = g_signal_connect(manager, "script-message-received::surfaceDrawn", G_CALLBACK(drawnNotice), page);
    }
    page->page = main;
    g_object_add_weak_pointer(G_OBJECT(main), (gpointer *)&page->page);
    if (!drawnPages) drawnPages = g_hash_table_new(NULL, NULL);
    g_hash_table_insert(drawnPages, window, page);
    observeDestroy(window);
    return NULL;
}

// Removes the registration of the main page of a destroyed window and fails the requests that wait for its drawing.
static void forgetDrawnPage(GtkWindow *window) {
    drawnPage *page = drawnPageOf(window);
    if (page) {
        g_hash_table_remove(drawnPages, window);
        if (page->page) g_object_remove_weak_pointer(G_OBJECT(page->page), (gpointer *)&page->page);
        g_signal_handler_disconnect(page->manager, page->handler);
        webkit_user_content_manager_unregister_script_message_handler(page->manager, "surfaceDrawn");
        g_object_unref(page->manager);
        g_free(page);
    }
    for (guint at = 0; drawnWaits && at < drawnWaits->len;) {
        drawnWait *wait = g_ptr_array_index(drawnWaits, at);
        if (wait->owner != window) {
            at++;
            continue;
        }
        if (!wait->failure) wait->failure = g_strdup("the window closed before the drawing presented");
        deliverDrawn(wait);
        // A running presentation wait answers later and finds the wait through its context, so the wait stays until then.
        if (wait->running) {
            wait->owner = NULL;
            at++;
        } else {
            freeDrawnWait(wait);
        }
    }
}

void sp_surface_layout_after_drawn(GtkWindow *window, uint64_t ticket, sp_surface_layout_done done, void *context) {
    drawnPage *page = drawnPageOf(window);
    if (!page || !page->page) {
        done("the window has no registered main page", context);
        return;
    }
    traceMark(ticket, 4);
    drawnWait *wait = drawnWaitOf(window, ticket, true);
    if (wait->presented || wait->failure) {
        done(wait->failure, context);
        return;
    }
    drawnDone *request = g_new(drawnDone, 1);
    *request = (drawnDone){done, context};
    g_ptr_array_add(wait->dones, request);
    runDrawn(wait);
}

// The destroy of a window cancels its transactions and waiting preparations in that turn and removes the registration of its main
// page, so a window that closes leaves no transaction, no waiting preparation and no drawing wait behind.
static void windowDestroyed(GtkWidget *widget, gpointer data) {
    (void)data;
    sp_observe_delivered("surface_layout.window_destroy");
    surfaceLayoutCancel(widget);
    forgetDrawnPage(GTK_WINDOW(widget));
}

static const char *const destroyKey = "soksak-surface-layout-destroy";

static void observeDestroy(GtkWindow *window) {
    registerSources();
    if (!GTK_IS_WINDOW(window) || g_object_get_data(G_OBJECT(window), destroyKey)) return;
    g_object_set_data(G_OBJECT(window), destroyKey, GINT_TO_POINTER(1));
    g_signal_connect(window, "destroy", G_CALLBACK(windowDestroyed), NULL);
}

// A presentation of a settled wait (surface_layout_linux.h).
struct sp_surface_presentation {
    WebKitWebView *page;
    sp_surface_presentation_function present;
    void (*ended)(void *context);
    void *context;
};

sp_surface_presentation *sp_surface_layout_main_presentation(WebKitWebView *main) {
    if (!WEBKIT_IS_WEB_VIEW(main)) return NULL;
    sp_surface_presentation *presentation = g_new0(sp_surface_presentation, 1);
    presentation->page = g_object_ref(main);
    return presentation;
}

sp_surface_presentation *sp_surface_layout_function_presentation(sp_surface_presentation_function present,
    void (*ended)(void *context), void *context) {
    sp_surface_presentation *presentation = g_new0(sp_surface_presentation, 1);
    *presentation = (sp_surface_presentation){.present = present, .ended = ended, .context = context};
    return presentation;
}

static void releasePresentation(sp_surface_presentation *presentation) {
    if (presentation->page) g_object_unref(presentation->page);
    if (presentation->ended) presentation->ended(presentation->context);
    g_free(presentation);
}

static void askPresentation(sp_surface_presentation *presentation, sp_surface_layout_done presented, void *context) {
    if (presentation->page) afterPresentationUpdate(presentation->page, 2, presented, context);
    else presentation->present(presented, context, presentation->context);
}

// A settled wait from its request to its answer: its stage (transaction, presentation, modals, reveal or frame), which
// surfaceLayoutSettleState reports with the time since the request, and the modal web views whose presentation it waits for.
typedef struct {
    GtkWindow *window;
    sp_surface_presentation *presentation;
    sp_surface_layout_timed done;
    void *context;
    GdkFrameClock *clock;
    gulong paintHandler, unmapHandler;
    const char *stage;
    double started;
    unsigned modals;
    char *modalFailure;
} settleRequest;

// The settled waits that wait for the end of the transactions of their windows, in the order of their requests.
static GPtrArray *settling;
// Every settled wait that has not answered, in the order of the requests.
static GPtrArray *settleWaits;
static bool injectSettledFailure;

static void answerSettled(settleRequest *request, double time, const char *failure) {
    g_ptr_array_remove(settleWaits, request);
    g_free(request->modalFailure);
    if (request->paintHandler) g_signal_handler_disconnect(request->clock, request->paintHandler);
    if (request->unmapHandler) g_signal_handler_disconnect(request->window, request->unmapHandler);
    if (request->clock) g_object_unref(request->clock);
    g_object_unref(request->window);
    releasePresentation(request->presentation);
    sp_surface_layout_timed done = request->done;
    void *context = request->context;
    g_free(request);
    done(time, failure, context);
}

static void settledPainted(GdkFrameClock *clock, gpointer data) {
    (void)clock;
    sp_observe_delivered("surface_layout.settled_frame");
    answerSettled(data, nowMs(), NULL);
}

static void settledUnmapped(GtkWidget *window, gpointer data) {
    (void)window;
    settleRequest *request = data;
    answerSettled(request, nowMs(), NULL);
}

// The screen shows the presented state at the end of the paint of the next frame of the window, when GTK has given the drawing of
// that frame to the X server; the frame is one of the frame clock that paints the window (sp_widget_frame_clock). A window that
// is not mapped shows nothing, so its time is the time of the answer, and a window that is hidden before that paint answers at
// its unmap.
static void afterNextFrame(settleRequest *request) {
    request->stage = "frame";
    GtkWidget *window = GTK_WIDGET(request->window);
    GdkFrameClock *clock = sp_widget_frame_clock(window);
    if (!clock || !gtk_widget_get_mapped(window)) {
        answerSettled(request, nowMs(), NULL);
        return;
    }
    request->clock = g_object_ref(clock);
    request->paintHandler = g_signal_connect(clock, "after-paint", G_CALLBACK(settledPainted), request);
    request->unmapHandler = g_signal_connect(window, "unmap", G_CALLBACK(settledUnmapped), request);
    gdk_frame_clock_request_phase(clock, GDK_FRAME_CLOCK_PHASE_PAINT);
}

static void settle(settleRequest *request);

// A window that waits for its reveal shows nothing under a compositing manager, so the screen that shows its state is the frame
// after the reveal (window_reveal.h).
static void settledRevealed(void *context, bool revealed) {
    sp_observe_delivered("surface_layout.settled_reveal");
    settleRequest *request = context;
    if (!revealed) {
        answerSettled(request, 0, "the window was destroyed before its reveal");
        return;
    }
    afterNextFrame(request);
}

static void modalsPresented(settleRequest *request) {
    if (request->modalFailure) {
        char *failure = g_strdup(request->modalFailure);
        answerSettled(request, 0, failure);
        g_free(failure);
        return;
    }
    // A transaction that opened while the presentations ran is settled first, and the presentation is asked again.
    if (layoutOpen(request->window)) {
        settle(request);
        return;
    }
    request->stage = "reveal";
    sp_window_after_reveal(request->window, settledRevealed, request);
}

// The presentation of one modal web view of a settled wait.
typedef struct {
    settleRequest *request;
    WebKitWebView *view;
} modalPresentation;

static void modalPresented(const char *failure, void *context) {
    sp_observe_delivered("surface_layout.settled_modal");
    modalPresentation *modal = context;
    settleRequest *request = modal->request;
    GtkWidget *view = GTK_WIDGET(modal->view);
    // silent: a modal that left the window or was hidden before it presented shows nothing, so the screen waits for no
    // presentation of it.
    bool shown = gtk_widget_get_mapped(view) && gtk_widget_get_toplevel(view) == GTK_WIDGET(request->window);
    if (failure && shown && !request->modalFailure)
        request->modalFailure = g_strdup_printf("a modal web view presented nothing: %s", failure);
    g_object_unref(modal->view);
    g_free(modal);
    if (--request->modals == 0) modalsPresented(request);
}

// Collects the shown modal web views of window: the mapped native web views of its composition (webview_geometry.h), as the
// macOS settled wait takes the web views that stand directly in the content view. A modal starts drawing when it is shown, and the
// presentation of the main page says nothing about it. A document region is a web view in the native plane of a surface host
// inside the container of the composition and draws on its own, so it is no modal, as a web view of a surface on macOS is not.
static void collectModals(GtkWindow *window, GPtrArray *found) {
    GtkWidget *composition = sp_window_composition(window);
    if (!composition) return;
    GList *children = gtk_container_get_children(GTK_CONTAINER(composition));
    for (GList *child = children; child; child = child->next) {
        if (sp_composition_view_is(child->data) && gtk_widget_get_mapped(child->data)) g_ptr_array_add(found, child->data);
    }
    g_list_free(children);
}

static void settledPresented(const char *failure, void *context) {
    settleRequest *request = context;
    if (failure) {
        answerSettled(request, 0, failure);
        return;
    }
    request->stage = "modals";
    GPtrArray *modals = g_ptr_array_new();
    collectModals(request->window, modals);
    if (modals->len == 0) {
        g_ptr_array_free(modals, TRUE);
        modalsPresented(request);
        return;
    }
    request->modals = modals->len;
    for (guint at = 0; at < modals->len; at++) {
        modalPresentation *modal = g_new(modalPresentation, 1);
        *modal = (modalPresentation){request, g_object_ref(g_ptr_array_index(modals, at))};
        afterPresentationUpdate(modal->view, 2, modalPresented, modal);
    }
    g_ptr_array_free(modals, TRUE);
}

static void settle(settleRequest *request) {
    if (layoutOpen(request->window)) {
        request->stage = "transaction";
        if (!settling) settling = g_ptr_array_new();
        g_ptr_array_add(settling, request);
        return;
    }
    request->stage = "presentation";
    askPresentation(request->presentation, settledPresented, request);
}

static void releaseSettled(void) {
    for (guint at = 0; settling && at < settling->len;) {
        settleRequest *request = g_ptr_array_index(settling, at);
        if (layoutOpen(request->window)) {
            at++;
            continue;
        }
        g_ptr_array_remove_index(settling, at);
        settle(request);
    }
}

void sp_surface_layout_after_settled(GtkWindow *window, sp_surface_presentation *present, sp_surface_layout_timed done,
    void *context) {
    const char *failure = injectSettledFailure ? "injected native presentation failure"
        : !GTK_IS_WINDOW(window)              ? "the settled wait has no window"
        : !present                            ? "the settled wait has no presentation"
                                              : NULL;
    injectSettledFailure = false;
    if (failure) {
        if (present) releasePresentation(present);
        done(0, failure, context);
        return;
    }
    settleRequest *request = g_new0(settleRequest, 1);
    *request = (settleRequest){.window = g_object_ref(window), .presentation = present, .done = done, .context = context,
        .started = nowMs()};
    if (!settleWaits) settleWaits = g_ptr_array_new();
    g_ptr_array_add(settleWaits, request);
    settle(request);
}

// The window number of window (sp_window_number), which the capture tool reads too, or 0 for a window that is not realized. A read
// of the window tree that the X server answers with an error gives 0, and the application log records it.
static gint64 windowNumber(GtkWindow *window) {
    uint32_t number = 0;
    char *failure = NULL;
    if (!sp_window_number(window, &number, &failure)) sp_log_error("surface settle state", failure);
    free(failure);
    return number;
}

char *surfaceLayoutSettleState(void) {
    double now = nowMs();
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    // Linux holds no change of the screen for all windows: a transaction holds only the commit of its own window.
    json_builder_set_member_name(builder, "holdOpen");
    json_builder_add_boolean_value(builder, false);
    json_builder_set_member_name(builder, "layouts");
    json_builder_begin_array(builder);
    GHashTableIter iter;
    gpointer owner, value;
    if (layouts) g_hash_table_iter_init(&iter, layouts);
    while (layouts && g_hash_table_iter_next(&iter, &owner, &value)) {
        windowLayout *layout = value;
        gint64 unresolved = 0;
        for (guint at = 0; at < layout->joins->len; at++) {
            if (!((viewJoin *)g_ptr_array_index(layout->joins, at))->resolved) unresolved++;
        }
        json_builder_begin_object(builder);
        json_builder_set_member_name(builder, "window");
        json_builder_add_int_value(builder, GTK_IS_WINDOW(owner) ? windowNumber(owner) : 0);
        json_builder_set_member_name(builder, "ticket");
        json_builder_add_int_value(builder, (gint64)layout->preparation);
        json_builder_set_member_name(builder, "committing");
        json_builder_add_boolean_value(builder, layout->committing);
        json_builder_set_member_name(builder, "joins");
        json_builder_add_int_value(builder, layout->joins->len);
        json_builder_set_member_name(builder, "unresolved");
        json_builder_add_int_value(builder, unresolved);
        json_builder_set_member_name(builder, "waiting");
        json_builder_add_int_value(builder, layout->waiting->len);
        json_builder_end_object(builder);
    }
    json_builder_end_array(builder);
    json_builder_set_member_name(builder, "waits");
    json_builder_begin_array(builder);
    for (guint at = 0; settleWaits && at < settleWaits->len; at++) {
        settleRequest *request = g_ptr_array_index(settleWaits, at);
        json_builder_begin_object(builder);
        json_builder_set_member_name(builder, "window");
        json_builder_add_int_value(builder, windowNumber(request->window));
        json_builder_set_member_name(builder, "stage");
        json_builder_add_string_value(builder, request->stage);
        json_builder_set_member_name(builder, "ms");
        json_builder_add_double_value(builder, now - request->started);
        json_builder_end_object(builder);
    }
    json_builder_end_array(builder);
    json_builder_end_object(builder);
    JsonNode *root = json_builder_get_root(builder);
    char *text = json_to_string(root, FALSE);
    json_node_unref(root);
    g_object_unref(builder);
    // The caller releases the text with free(), as the host API of the macOS implementation states.
    char *result = strdup(text);
    g_free(text);
    if (!result) {
        fprintf(stderr, "error: surface settle: no memory for the settle state\n");
        abort();
    }
    return result;
}

void surfaceLayoutInjectSettledFailure(void) { injectSettledFailure = true; }

// A refresh wait: its window, the frame clock of the window and its answer.
typedef struct {
    GtkWidget *window;
    GdkFrameClock *clock;
    gulong handler;
    sp_surface_layout_timed done;
    void *context;
} refreshWait;

static void refreshFrame(GdkFrameClock *clock, gpointer data) {
    sp_observe_delivered("surface_layout.refresh_frame");
    refreshWait *wait = data;
    g_signal_handler_disconnect(clock, wait->handler);
    gint64 frameTime = gdk_frame_clock_get_frame_time(clock);
    // The frame clock holds the refresh interval of the window only when a compositing manager reports it through
    // _NET_WM_FRAME_TIMINGS, which a window without the frame synchronization of GDK never receives, and a default interval of
    // GDK otherwise, so the wait reads the rate of the monitor that holds the window at this frame. GDK keeps that rate from the
    // mode of the CRTC of the monitor, which it reads again at each RRScreenChangeNotify, in millihertz, and gives 0 when the
    // mode has no dot clock, as the mode of Xvfb has none.
    GdkWindow *surface = gtk_widget_get_window(wait->window);
    char *failure = NULL;
    double time = 0;
    if (surface == NULL) {
        failure = g_strdup("the window is on no screen");
    } else {
        GdkDisplay *display = gdk_window_get_display(surface);
        GdkMonitor *monitor = gdk_display_get_monitor_at_window(display, surface);
        int millihertz = gdk_monitor_get_refresh_rate(monitor);
        if (millihertz > 0) {
            // The frame time is on the clock of g_get_monotonic_time, CLOCK_MONOTONIC in microseconds.
            time = (double)frameTime / 1000.0 + 1000000.0 / millihertz;
        } else {
            int index = 0;
            while (index < gdk_display_get_n_monitors(display) && gdk_display_get_monitor(display, index) != monitor) index++;
            const char *model = gdk_monitor_get_model(monitor);
            failure = g_strdup_printf("the X server reports no refresh rate of monitor %d (%s)", index,
                model != NULL ? model : "no model");
        }
    }
    g_object_unref(wait->clock);
    g_object_unref(wait->window);
    sp_surface_layout_timed done = wait->done;
    void *context = wait->context;
    g_free(wait);
    done(time, failure, context);
    g_free(failure);
}

void sp_surface_layout_after_refresh(GtkWindow *window, sp_surface_layout_timed done, void *context) {
    registerSources();
    GdkFrameClock *clock = GTK_IS_WINDOW(window) ? sp_widget_frame_clock(GTK_WIDGET(window)) : NULL;
    if (!clock || !gtk_widget_get_mapped(GTK_WIDGET(window))) {
        done(0, "the window is on no screen", context);
        return;
    }
    refreshWait *wait = g_new0(refreshWait, 1);
    *wait = (refreshWait){.window = g_object_ref(GTK_WIDGET(window)), .clock = g_object_ref(clock), .done = done,
        .context = context};
    wait->handler = g_signal_connect(clock, "update", G_CALLBACK(refreshFrame), wait);
    gdk_frame_clock_request_phase(clock, GDK_FRAME_CLOCK_PHASE_UPDATE);
}
