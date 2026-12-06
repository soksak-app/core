// The input registration of a WebKitGTK web view (webview_input.h).
#define _GNU_SOURCE
#include "webview_input.h"
#include "webview_dialogs.h"

#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "application_log.h"
#include "event_ring.h"
#include "window_objects_linux.h"

#define RECEIPT_HANDLER "soksakInputReceipt"
#define STATE_KEY "sp-webview-input"
#define MANAGER_KEY "sp-webview-input-view"
#define PAGE_FOCUS_KEY "sp-webview-page-focus-ignored"

// The receipt script. A listener of the capture phase on the window, which the script adds before any script of the document
// runs, hears each pointerdown and pointerup of the document first; it reports only a trusted event.
static const char receiptScript[] =
    "for (const type of ['pointerdown', 'pointerup'])"
    " addEventListener(type, (event) => { if (event.isTrusted) webkit.messageHandlers." RECEIPT_HANDLER ".postMessage(type); },"
    " true);";

struct sp_webview_input_end {
    WebKitWebView *view;
    sp_webview_input_ended ended;
    void *context;
};

typedef struct {
    WebKitWebView *view;
    char *type;
    sp_webview_input_received done;
    void *context;
    sp_webview_input_end *end;
} receiptWait;

// The input state of one web view, which the web view holds as object data until it is finalized.
typedef struct {
    WebKitWebView *view;
    WebKitUserContentManager *manager; // set while the view is registered
    WebKitUserScript *script;
    gulong messageHandler;
    GList *ends;  // sp_webview_input_end, in the order of their observation
    GList *waits; // receiptWait, in the order of their sends
    bool ended;   // the view was destroyed or closed
    char *endText;
} viewInput;

static void endAll(viewInput *state, const char *end) {
    // Each token is removed before its callback runs, so a callback that observes or forgets another token sees the list
    // without it.
    while (state->ends) {
        sp_webview_input_end *token = state->ends->data;
        state->ends = g_list_delete_link(state->ends, state->ends);
        token->ended(token->context, end);
        g_free(token);
    }
}

static void stopRegistration(viewInput *state) {
    if (!state->manager) return;
    g_signal_handler_disconnect(state->manager, state->messageHandler);
    webkit_user_content_manager_unregister_script_message_handler_in_world(state->manager, RECEIPT_HANDLER,
        SP_WEBVIEW_INPUT_WORLD);
    webkit_user_content_manager_remove_script(state->manager, state->script);
    g_object_set_data(G_OBJECT(state->manager), MANAGER_KEY, NULL);
    webkit_user_script_unref(state->script);
    g_object_unref(state->manager);
    state->script = NULL;
    state->manager = NULL;
    state->messageHandler = 0;
    sp_window_object_change(SP_WINDOW_OBJECT_INPUT_REGISTRATION, -1);
}

static void freeState(gpointer data) {
    viewInput *state = data;
    stopRegistration(state);
    endAll(state, "the web view was finalized");
    g_free(state->endText);
    g_free(state);
}

// The first end of the web view, its destroy or its close as a document, ends its registration and its waits; a later end calls
// nothing.
static void endView(viewInput *state, const char *text) {
    if (state->ended) return;
    state->ended = true;
    state->endText = g_strdup(text);
    stopRegistration(state);
    endAll(state, state->endText);
}

static void viewDestroyed(GtkWidget *widget, viewInput *state) {
    (void)widget;
    endView(state, "the web view was destroyed");
}

void webviewInputClosed(WebKitWebView *view) {
    viewInput *state = g_object_get_data(G_OBJECT(view), STATE_KEY);
    if (state) endView(state, "the web view was closed");
}

static const char *terminationName(WebKitWebProcessTerminationReason reason) {
    switch (reason) {
        case WEBKIT_WEB_PROCESS_CRASHED: return "crashed";
        case WEBKIT_WEB_PROCESS_EXCEEDED_MEMORY_LIMIT: return "exceeded the memory limit";
        case WEBKIT_WEB_PROCESS_TERMINATED_BY_API: return "was terminated by the API";
    }
    return "ended for an unknown reason";
}

// The web view starts a new web process at the next load, so a later wait of the view waits again; only the waits and the
// ends that are open now end.
static void processTerminated(WebKitWebView *view, WebKitWebProcessTerminationReason reason, viewInput *state) {
    (void)view;
    char *end = g_strdup_printf("the web process of the web view %s", terminationName(reason));
    endAll(state, end);
    g_free(end);
}

static viewInput *stateOf(WebKitWebView *view) {
    viewInput *state = g_object_get_data(G_OBJECT(view), STATE_KEY);
    if (state) return state;
    state = g_new0(viewInput, 1);
    state->view = view;
    g_object_set_data_full(G_OBJECT(view), STATE_KEY, state, freeState);
    g_signal_connect(view, "destroy", G_CALLBACK(viewDestroyed), state);
    g_signal_connect(view, "web-process-terminated", G_CALLBACK(processTerminated), state);
    return state;
}

static void receiptEnded(void *context, const char *end);

// Ends a wait at its receipt or, without the receipt, at end, which the application log keeps as an error of the web view input in
// the form of macOS (docs/spec/diagnostics.md).
static void finishWait(viewInput *state, receiptWait *wait, bool received, const char *end) {
    if (!received) {
        char *text = g_strdup_printf("wait for %s ended: %s", wait->type, end);
        sp_log_error("webview input", text);
        g_free(text);
    }
    state->waits = g_list_remove(state->waits, wait);
    if (wait->end && received) webviewInputForgetEnd(wait->end);
    wait->end = NULL;
    wait->done(wait->context, received, end);
    g_free(wait->type);
    g_free(wait);
}

static void receiptEnded(void *context, const char *end) {
    receiptWait *wait = context;
    viewInput *state = g_object_get_data(G_OBJECT(wait->view), STATE_KEY);
    // The token is freed after this call returns, so the wait forgets it before it finishes.
    wait->end = NULL;
    finishWait(state, wait, false, end);
}

// The receipt of a trusted pointerdown or pointerup completes the oldest wait for its type.
static void receiptReceived(WebKitUserContentManager *manager, WebKitJavascriptResult *result, viewInput *state) {
    (void)manager;
    JSCValue *value = webkit_javascript_result_get_js_value(result);
    if (!jsc_value_is_string(value)) return;
    char *type = jsc_value_to_string(value);
    for (GList *item = state->waits; item; item = item->next) {
        receiptWait *wait = item->data;
        if (strcmp(wait->type, type) == 0) {
            finishWait(state, wait, true, NULL);
            break;
        }
    }
    g_free(type);
}

// Returns a new text that the caller of webviewInputRegister frees with free.
static char *refusalText(const char *format, ...) G_GNUC_PRINTF(1, 2);
static char *refusalText(const char *format, ...) {
    va_list arguments;
    va_start(arguments, format);
    char *text = NULL;
    if (vasprintf(&text, format, arguments) < 0) {
        fprintf(stderr, "error: webview input: no memory for an error text\n");
        abort();
    }
    va_end(arguments);
    return text;
}

char *webviewInputRegister(WebKitWebView *view) {
    if (!WEBKIT_IS_WEB_VIEW(view)) return strdup("the input registration needs a web view");
    viewInput *state = stateOf(view);
    if (state->ended) return refusalText("the input registration of the web view ended: %s", state->endText);
    if (state->manager) return NULL;
    WebKitUserContentManager *manager = webkit_web_view_get_user_content_manager(view);
    if (!manager) return strdup("the web view has no user content manager");
    if (g_object_get_data(G_OBJECT(manager), MANAGER_KEY)) {
        return strdup("the user content manager of the web view serves another registered web view, and a script message of "
                        "WebKitGTK names no web view");
    }
    if (!webkit_user_content_manager_register_script_message_handler_in_world(manager, RECEIPT_HANDLER,
            SP_WEBVIEW_INPUT_WORLD)) {
        return strdup("the user content manager has a script message handler " RECEIPT_HANDLER " already");
    }
    state->manager = g_object_ref(manager);
    g_object_set_data(G_OBJECT(manager), MANAGER_KEY, view);
    state->messageHandler = g_signal_connect(manager, "script-message-received::" RECEIPT_HANDLER,
        G_CALLBACK(receiptReceived), state);
    state->script = webkit_user_script_new_for_world(receiptScript, WEBKIT_USER_CONTENT_INJECT_ALL_FRAMES,
        WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START, SP_WEBVIEW_INPUT_WORLD, NULL, NULL);
    webkit_user_content_manager_add_script(manager, state->script);
    // The user content manager gives a script to the documents that load after it was added; the document of now gets it here.
    // The web process runs the script before any later message of the view, so a press sent after this call finds it.
    webkit_web_view_evaluate_javascript(view, receiptScript, -1, SP_WEBVIEW_INPUT_WORLD, NULL, NULL, NULL, NULL);
    sp_window_object_change(SP_WINDOW_OBJECT_INPUT_REGISTRATION, 1);
    // The file choosers and the downloads of every registered web view go through the dialogs of its window.
    sp_webview_route_dialogs(view);
    return NULL;
}

void webviewInputUnregister(WebKitWebView *view) {
    viewInput *state = g_object_get_data(G_OBJECT(view), STATE_KEY);
    if (!state || !state->manager) return;
    stopRegistration(state);
    endAll(state, "the input registration of the web view ended");
}

bool webviewInputRegistered(WebKitWebView *view) {
    viewInput *state = g_object_get_data(G_OBJECT(view), STATE_KEY);
    return state && state->manager;
}

sp_webview_input_end *webviewInputObserveEnd(WebKitWebView *view, sp_webview_input_ended ended, void *context) {
    viewInput *state = stateOf(view);
    sp_webview_input_end *token = g_new0(sp_webview_input_end, 1);
    token->view = view;
    token->ended = ended;
    token->context = context;
    if (state->ended) {
        ended(context, state->endText);
        g_free(token);
        return NULL;
    }
    state->ends = g_list_append(state->ends, token);
    return token;
}

void webviewInputForgetEnd(sp_webview_input_end *token) {
    if (!token) return;
    viewInput *state = g_object_get_data(G_OBJECT(token->view), STATE_KEY);
    state->ends = g_list_remove(state->ends, token);
    g_free(token);
}

void webviewInputSendThen(WebKitWebView *view, const char *type, sp_webview_input_send send, sp_webview_input_received done,
    void *context) {
    viewInput *state = stateOf(view);
    // A web view that ended has no document to receive the event, so the event is not sent.
    if (state->ended) {
        done(context, false, state->endText);
        return;
    }
    if (!state->manager) {
        sp_input_send sent = send(context);
        done(context, sent == SP_INPUT_SEND_DELIVERED,
            sent == SP_INPUT_SEND_DELIVERED ? NULL
            : sent == SP_INPUT_SEND_REFUSED ? "the event was not sent"
                                            : "the event reached another widget than the web view");
        return;
    }
    receiptWait *wait = g_new0(receiptWait, 1);
    wait->view = view;
    wait->type = g_strdup(type);
    wait->done = done;
    wait->context = context;
    state->waits = g_list_append(state->waits, wait);
    wait->end = webviewInputObserveEnd(view, receiptEnded, wait);
    sp_input_send sent = send(context);
    if (sent == SP_INPUT_SEND_DELIVERED) return;
    if (!g_list_find(state->waits, wait)) return; // an end that the send caused answered the wait
    webviewInputForgetEnd(wait->end);
    wait->end = NULL;
    finishWait(state, wait, false,
        sent == SP_INPUT_SEND_REFUSED ? "the event was not sent" : "the event reached another widget than the web view");
}

// The depth of the moves of the keyboard that the library makes (sp_widget_take_focus).
static unsigned keyboardMoves;

// Whether GTK dispatches an input event that gives a widget the keyboard: a press, a release, a key or a touch.
static bool dispatchesInput(void) {
    GdkEvent *event = gtk_get_current_event();
    if (!event) return false;
    GdkEventType type = gdk_event_get_event_type(event);
    gdk_event_free(event);
    switch (type) {
    case GDK_BUTTON_PRESS:
    case GDK_2BUTTON_PRESS:
    case GDK_3BUTTON_PRESS:
    case GDK_BUTTON_RELEASE:
    case GDK_KEY_PRESS:
    case GDK_KEY_RELEASE:
    case GDK_TOUCH_BEGIN:
    case GDK_TOUCH_END:
        return true;
    default:
        return false;
    }
}

static void pageFocusRequested(GtkWidget *view, gpointer data) {
    (void)data;
    if (keyboardMoves > 0 || dispatchesInput()) return;
    g_signal_stop_emission_by_name(view, "grab-focus");
    sp_event(SP_CLASS_INPUT, SP_EVENT_DEBUG, "native.webview.page_focus_refused", "{}");
}

bool sp_webview_ignore_page_focus(void *view, char **error) {
    if (!WEBKIT_IS_WEB_VIEW(view)) {
        *error = strdup("the page focus names no web view");
        return false;
    }
    if (g_object_get_data(G_OBJECT(view), PAGE_FOCUS_KEY)) return true;
    g_object_set_data(G_OBJECT(view), PAGE_FOCUS_KEY, GINT_TO_POINTER(1));
    g_signal_connect(view, "grab-focus", G_CALLBACK(pageFocusRequested), NULL);
    return true;
}

void sp_widget_take_focus(GtkWidget *widget) {
    keyboardMoves++;
    gtk_widget_grab_focus(widget);
    keyboardMoves--;
}
