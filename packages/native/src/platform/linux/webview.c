// The main web view of a window, the native web views of the host, the dialogs of its pages and the observer of the layout transactions (host_api_webview.h,
// host_api_window.h, host_api_layout.h). The window handle is the GtkWindow of the framework, and each function runs its body on the thread that
// runs the default GLib main context through hostRunOnMain (main_thread_linux.h).
#define _GNU_SOURCE
#include "host_api_layout.h"
#include "host_api_webview.h"
#include "host_api_window.h"
#include "application_log.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "surface_layout_linux.h"
#include "webview_dialogs.h"
#include "webview_geometry.h"
#include "webview_input.h"
#include "webview_paint.h"
#include "window_controls.h"
#include "window_facts.h"
#include "window_facts_linux.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

// Finds the web view of the framework in the widget tree of the window, depth first, internal children included.
static void findWebview(GtkWidget *widget, gpointer data) {
    WebKitWebView **found = data;
    if (*found) return;
    if (WEBKIT_IS_WEB_VIEW(widget)) {
        *found = WEBKIT_WEB_VIEW(widget);
        return;
    }
    if (GTK_IS_CONTAINER(widget)) gtk_container_forall(GTK_CONTAINER(widget), findWebview, data);
}

typedef struct {
    GtkWindow *window;
    WebKitWebView *main;
    bool dark;
    bool configured;
    char *failure;
} windowCall;

// Prepares main as the main web view of window and registers it: the window composition, the drawing watch, the paint, the dialogs
// and the input registration. The registration comes after every step, so a failed step leaves no registration and a second call
// runs the steps again; each step is done once for one web view, so a step that succeeded before changes nothing then. A second
// registration of the registered web view changes nothing. Returns NULL or the reason of the failure, which the caller frees with
// free.
static char *registerMain(GtkWindow *window, WebKitWebView *main) {
    WebKitWebView *registered = sp_window_main_webview(window);
    if (registered && registered == main) return NULL;
    const char *failure = sp_window_main_refusal(window, main);
    if (failure) return strdup(failure);
    // The window composition holds the window overlays and, above the main web view, the container of the surface hosts
    // (docs/spec/native-surfaces.md#surface-host-container).
    if (!sp_webview_window_composition(main, &failure)) return strdup(failure);
    // The layout transaction waits for the rendering update of this web view that shows the drawing of each preparation
    // (docs/spec/native-surfaces.md#drawing-presentation).
    const char *drawn = sp_surface_layout_watch_drawn(window, main);
    if (drawn) return strdup(drawn);
    // A region of the window that is drawn again, as under a shape that changes, shows the page in its place.
    sp_webview_paint_install(main);
    // The file choosers and the downloads of the main web view go through the dialogs of its window.
    sp_webview_route_dialogs(main);
    // The main web view takes the input registration when it is set, so a press or a release into the main page answers after
    // the document received it (docs/spec/exposure.md#methods).
    char *refused = webviewInputRegister(main);
    if (refused) {
        char *text = NULL;
        if (asprintf(&text, "the main web view takes no input registration: %s", refused) < 0) {
            fprintf(stderr, "error: main web view: no memory for an error text\n");
            abort();
        }
        free(refused);
        return text;
    }
    if (!sp_window_register_main(window, main, &failure)) return strdup(failure);
    return NULL;
}

// The framework of the Go host gives no handle of its web view, so the library finds the web view in the widget tree of the window.
static void setMainWebviewOnMain(void *context) {
    windowCall *call = context;
    if (sp_window_main_webview(call->window)) return;
    WebKitWebView *main = NULL;
    if (GTK_IS_WINDOW(call->window)) gtk_container_forall(GTK_CONTAINER(call->window), findWebview, &main);
    if (!main) {
        call->failure = strdup("the window holds no main web view in its widget tree");
        return;
    }
    call->failure = registerMain(call->window, main);
}

static void registerMainWebviewOnMain(void *context) {
    windowCall *call = context;
    call->failure = registerMain(call->window, call->main);
}

// The page draws on the background of the window: the web view draws no background of its own, as on macOS. GTK 3 has one theme
// for the windows of a process, the GtkSettings of the screen, so the preference of the dark variant applies to the window
// decorations and widgets of every window, and WebKitGTK derives prefers-color-scheme of its pages from the same theme.
static void configureMainOnMain(void *context) {
    windowCall *call = context;
    WebKitWebView *main = sp_window_main_webview(call->window);
    if (!main) return;
    const GdkRGBA transparent = {0, 0, 0, 0};
    webkit_web_view_set_background_color(main, &transparent);
    g_object_set(gtk_widget_get_settings(GTK_WIDGET(call->window)), "gtk-application-prefer-dark-theme", call->dark, NULL);
    call->configured = true;
}

static void layoutStartedOnWorker(void *window) { sp_host_callback_native_layout_started((uintptr_t)window); }
static void layoutEndedOnWorker(void *window) { sp_host_callback_native_layout_ended((uintptr_t)window); }
static void layoutStarted(GtkWindow *window) { hostRunOnWorker(layoutStartedOnWorker, window); }
static void layoutEnded(GtkWindow *window) { hostRunOnWorker(layoutEndedOnWorker, window); }
static void observeLayoutOnMain(void *context) {
    (void)context;
    sp_surface_layout_observe(layoutStarted, layoutEnded);
}

// The macOS implementation fits the main web view to the content view, which Wails makes 1pt smaller than the web view. A GTK
// container allocates its child the area of its own allocation that the packing of the framework gives it, and the window
// allocates its child its content area, so the size of the main web view follows the window on Linux without a correction.
void nativeWindowPrepare(uintptr_t window) { (void)window; }

bool nativeWindowConfigureMain(uintptr_t window, bool dark) {
    windowCall call = {.window = (GtkWindow *)window, .dark = dark};
    hostRunOnMain(configureMainOnMain, &call);
    return call.configured;
}

char *nativeWindowSetMainWebview(uintptr_t window) {
    windowCall call = {.window = (GtkWindow *)window};
    hostRunOnMain(setMainWebviewOnMain, &call);
    return call.failure;
}

char *main_sp_window_register_main_webview(uintptr_t window, void *main) {
    windowCall call = {.window = (GtkWindow *)window, .main = main};
    hostRunOnMain(registerMainWebviewOnMain, &call);
    return call.failure;
}

void nativeLayoutObserve(void) { hostRunOnMain(observeLayoutOnMain, NULL); }

typedef struct {
    GtkWindow *window;
    double height;
    char *failure;
} startPageCall;

// The macOS implementation sets the title bar of a visible window inside a start transaction, so the new height appears with the
// first draw of the new page. No title bar lies in the page of a Linux window (window_controls.h), so a new page changes nothing
// in the window that a transaction would have to hold back: the start checks the registration and the height and begins no
// transaction (docs/spec/native-surfaces.md#title-bar-height).
static void startPageOnMain(void *context) {
    startPageCall *call = context;
    if (!sp_window_main_webview(call->window)) {
        call->failure = strdup("the start title bar needs a registered main webview");
        return;
    }
    windowSetTitlebarHeight(call->window, call->height, &call->failure);
}

typedef struct {
    uintptr_t callback;
    char *failure;
} startPageReady;

static void startPageReadyOnWorker(void *context) {
    startPageReady *ready = context;
    sp_host_callback_native_start_page_ready(ready->callback, ready->failure);
}

void nativeWindowStartPage(uintptr_t window, uint64_t ticket, double height, uintptr_t callback) {
    (void)ticket;
    startPageCall call = {.window = (GtkWindow *)window, .height = height};
    hostRunOnMain(startPageOnMain, &call);
    startPageReady ready = {callback, call.failure};
    hostRunOnWorker(startPageReadyOnWorker, &ready);
    free(call.failure);
}

// The dialogs of the pages of a window (webview_dialogs.h): the hold gives each request to the context of the hold, and an answer
// gives its end to the context of the answer, each through native_dialog_requested and native_dialog_answered on the worker.
typedef struct {
    uintptr_t callback;
    uint64_t request;
    const char *text;
} dialogDelivery;

static void dialogRequestedOnWorker(void *context) {
    dialogDelivery *delivery = context;
    sp_host_callback_native_dialog_requested(delivery->callback, delivery->request, (char *)delivery->text);
}

static void dialogRequested(void *context, uint64_t request, const char *json) {
    dialogDelivery delivery = {(uintptr_t)context, request, json};
    hostRunOnWorker(dialogRequestedOnWorker, &delivery);
}

static void dialogAnsweredOnWorker(void *context) {
    dialogDelivery *delivery = context;
    sp_host_callback_native_dialog_answered(delivery->callback, (char *)delivery->text);
}

static void dialogAnswered(void *context, const char *error) {
    dialogDelivery delivery = {(uintptr_t)context, 0, error};
    hostRunOnWorker(dialogAnsweredOnWorker, &delivery);
}

typedef struct {
    uintptr_t window;
    uintptr_t callback;
    void *hold;
} dialogHoldCall;

static void holdDialogsOnMain(void *context) {
    dialogHoldCall *call = context;
    GtkWindow *window = GTK_IS_WINDOW((void *)call->window) ? GTK_WINDOW((void *)call->window) : NULL;
    call->hold = sp_window_hold_dialogs(window, dialogRequested, (void *)call->callback);
}

void *nativeWindowHoldDialogs(uintptr_t window, uintptr_t callback) {
    dialogHoldCall call = {window, callback, NULL};
    hostRunOnMain(holdDialogsOnMain, &call);
    return call.hold;
}

static void releaseDialogsOnMain(void *hold) { sp_window_release_dialogs(hold); }
void main_sp_window_release_dialogs(void *hold) { hostRunOnMain(releaseDialogsOnMain, hold); }

typedef struct {
    unsigned long long request;
    char **paths;
    size_t count;
    bool cancel;
    uintptr_t callback;
} dialogAnswerCall;

static void dialogAnswerOnMain(void *context) {
    dialogAnswerCall *call = context;
    sp_dialog_answer(call->request, (const char *const *)call->paths, call->count, call->cancel, dialogAnswered,
        (void *)call->callback);
}

void nativeDialogAnswer(unsigned long long request, char **paths, size_t count, bool cancel, uintptr_t callback) {
    dialogAnswerCall call = {request, paths, count, cancel, callback};
    hostRunOnMain(dialogAnswerOnMain, &call);
}

// The native web views of the host (nativeWebviewCreate), the modal web views of docs/spec/native-modals.md, as the macOS
// webview.m makes them. A view shares the web context and the settings of the main web view of its window, so it loads the
// scheme of the framework and uses the data of its website data manager, and has a user content manager of its own with the
// script of the host and the message handler soksak, through which only a document of the origin of the main page calls the host.
static const char *const nativeKey = "soksak-native-webview";
static const char nativeHandler[] = "soksak";

typedef struct {
    unsigned long long identifier;
    // The address of the main page at the creation, against which a navigation resolves, and its origin.
    char *base;
    char *scheme;
    char *host;
    bool background;
    WebKitUserContentManager *manager;
    gulong messages;
} nativeWebview;

static void nativeFree(gpointer data) {
    nativeWebview *native = data;
    g_free(native->base);
    g_free(native->scheme);
    g_free(native->host);
    g_object_unref(native->manager);
    g_free(native);
}

// The record of an open native web view, or NULL with an error record that names the operation.
static nativeWebview *nativeOf(void *view, const char *operation) {
    if (sp_composition_view_is(view)) return g_object_get_data(G_OBJECT(view), nativeKey);
    char *text = g_strdup_printf("%s names no native web view", operation);
    sp_log_error("native webview", text);
    g_free(text);
    return NULL;
}

// The end of a script of the host in a native web view: a failure is written to the application log with the role of the script.
// The host takes no result of these scripts, so a result that WebKitGTK cannot return, such as the promise of a postMessage, is
// no failure (WEBKIT_JAVASCRIPT_ERROR_INVALID_RESULT); an exception of the script is one.
static void nativeScriptDone(GObject *source, GAsyncResult *result, gpointer data) {
    GError *error = NULL;
    JSCValue *value = webkit_web_view_evaluate_javascript_finish(WEBKIT_WEB_VIEW(source), result, &error);
    if (value) g_object_unref(value);
    if (!error) return;
    if (g_error_matches(error, WEBKIT_JAVASCRIPT_ERROR, WEBKIT_JAVASCRIPT_ERROR_INVALID_RESULT)) {
        g_error_free(error);
        return;
    }
    char *text = g_strdup_printf("%s failed: %s", (const char *)data, error->message);
    sp_log_error("native webview", text);
    g_free(text);
    g_error_free(error);
}

static void nativeScript(WebKitWebView *view, const char *script, const char *role) {
    webkit_web_view_evaluate_javascript(view, script, -1, NULL, NULL, NULL, nativeScriptDone, (gpointer)role);
}

static void applyBackground(WebKitWebView *view, nativeWebview *native) {
    nativeScript(view, native->background ? "window.__soksakBackground = true" : "window.__soksakBackground = false",
        "the background flag");
}

typedef struct {
    unsigned long long identifier;
    char *text;
} nativeDelivery;

static void committedOnWorker(void *context) {
    nativeDelivery *delivery = context;
    sp_host_callback_native_committed(delivery->identifier, delivery->text);
}

static void messageOnWorker(void *context) {
    nativeDelivery *delivery = context;
    sp_host_callback_native_message(delivery->identifier, delivery->text);
}

static void terminatedOnWorker(void *context) {
    nativeDelivery *delivery = context;
    sp_host_callback_native_terminated(delivery->identifier);
}

// The main frame committed a document: the host receives its address, and the document receives the background flag.
static void nativeLoadChanged(WebKitWebView *view, WebKitLoadEvent event, gpointer data) {
    nativeWebview *native = data;
    if (event != WEBKIT_LOAD_COMMITTED || !sp_composition_view_is(view)) return;
    // The host may close the view while it receives the commit, so the view stays alive through the call.
    g_object_ref(view);
    char *url = g_strdup(webkit_web_view_get_uri(view));
    nativeDelivery delivery = {native->identifier, url};
    hostRunOnWorker(committedOnWorker, &delivery);
    g_free(url);
    if (sp_composition_view_is(view)) applyBackground(view, native);
    g_object_unref(view);
}

// Whether the document of view has the origin of the main page. A script message of WebKitGTK names no frame, so the origin is
// that of the main frame document of the view.
static bool nativeOrigin(WebKitWebView *view, nativeWebview *native) {
    const char *address = webkit_web_view_get_uri(view);
    GUri *uri = address ? g_uri_parse(address, G_URI_FLAGS_NONE, NULL) : NULL;
    bool same = uri && g_strcmp0(g_uri_get_scheme(uri), native->scheme) == 0 && g_strcmp0(g_uri_get_host(uri), native->host) == 0;
    if (uri) g_uri_unref(uri);
    return same;
}

static void nativeMessaged(WebKitUserContentManager *manager, WebKitJavascriptResult *result, gpointer data) {
    (void)manager;
    WebKitWebView *view = data;
    // silent: the close disconnects this handler before it destroys the view, so a destroyed view receives no message.
    if (!sp_composition_view_is(view)) return;
    nativeWebview *native = g_object_get_data(G_OBJECT(view), nativeKey);
    JSCValue *body = webkit_javascript_result_get_js_value(result);
    if (!nativeOrigin(view, native)) {
        sp_log_error("native webview", "a message of a document outside the origin of the main page is refused");
        return;
    }
    if (!jsc_value_is_string(body)) {
        sp_log_error("native webview", "a message that is not a string is refused");
        return;
    }
    char *text = jsc_value_to_string(body);
    nativeDelivery delivery = {native->identifier, text};
    hostRunOnWorker(messageOnWorker, &delivery);
    g_free(text);
}

static const char *terminationText(WebKitWebProcessTerminationReason reason) {
    switch (reason) {
        case WEBKIT_WEB_PROCESS_CRASHED: return "the web process of a native web view crashed";
        case WEBKIT_WEB_PROCESS_EXCEEDED_MEMORY_LIMIT: return "the web process of a native web view exceeded the memory limit";
        case WEBKIT_WEB_PROCESS_TERMINATED_BY_API: return "the web process of a native web view was terminated by the API";
    }
    return "the web process of a native web view ended for an unknown reason";
}

// The web process of the view ended; the host records it as it records the page process of a window.
static void nativeTerminated(WebKitWebView *view, WebKitWebProcessTerminationReason reason, gpointer data) {
    nativeWebview *native = data;
    // silent: the web process of a closed view ends with no receiver of the host.
    if (!sp_composition_view_is(view)) return;
    sp_log_error("native webview", terminationText(reason));
    nativeDelivery delivery = {native->identifier, NULL};
    hostRunOnWorker(terminatedOnWorker, &delivery);
}

typedef struct {
    uintptr_t window;
    unsigned long long identifier;
    const char *name, *script, *url;
    double x, y, width, height;
    bool hidden, transparent, flag;
    WebKitWebView *view;
    bool done;
} nativeCall;

// Makes the native web view of call, or returns the static reason that it cannot.
static const char *createNative(nativeCall *call) {
    GtkWindow *window = GTK_IS_WINDOW((void *)call->window) ? GTK_WINDOW((void *)call->window) : NULL;
    if (!window) return "the native web view names no window";
    WebKitWebView *main = sp_window_main_webview(window);
    if (!main) return "the window has no registered main web view";
    const char *base = webkit_web_view_get_uri(main);
    if (!base) return "the main web view has no address";
    if (!webviewInputRegistered(main)) return "the main web view has no input registration";
    if (!call->script || !g_utf8_validate(call->script, -1, NULL)) return "the script of the native web view is not UTF-8";
    if (call->name && !g_utf8_validate(call->name, -1, NULL)) return "the name of the native web view is not UTF-8";
    GtkWidget *composition = sp_window_composition(window);
    if (!composition) return "the main web view is in no window composition";
    GUri *origin = g_uri_parse(base, G_URI_FLAGS_NONE, NULL);
    if (!origin) return "the address of the main web view is no URI";

    WebKitUserContentManager *manager = webkit_user_content_manager_new();
    webkit_user_content_manager_register_script_message_handler(manager, nativeHandler);
    WebKitUserScript *script = webkit_user_script_new(call->script, WEBKIT_USER_CONTENT_INJECT_TOP_FRAME,
        WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START, NULL, NULL);
    webkit_user_content_manager_add_script(manager, script);
    webkit_user_script_unref(script);
    WebKitWebView *view = g_object_ref_sink(g_object_new(WEBKIT_TYPE_WEB_VIEW, "web-context", webkit_web_view_get_context(main),
        "settings", webkit_web_view_get_settings(main), "user-content-manager", manager, NULL));
    nativeWebview *native = g_new0(nativeWebview, 1);
    native->identifier = call->identifier;
    native->base = g_strdup(base);
    native->scheme = g_strdup(g_uri_get_scheme(origin));
    native->host = g_strdup(g_uri_get_host(origin));
    native->manager = manager;
    g_uri_unref(origin);
    g_object_set_data_full(G_OBJECT(view), nativeKey, native, nativeFree);
    native->messages = g_signal_connect_object(manager, "script-message-received::soksak", G_CALLBACK(nativeMessaged), view, 0);
    g_signal_connect(view, "load-changed", G_CALLBACK(nativeLoadChanged), native);
    g_signal_connect(view, "web-process-terminated", G_CALLBACK(nativeTerminated), native);
    if (call->name && call->name[0] != '\0') gtk_widget_set_name(GTK_WIDGET(view), call->name);
    if (call->transparent) {
        const GdkRGBA transparent = {0, 0, 0, 0};
        webkit_web_view_set_background_color(view, &transparent);
    }
    // A press or a release into the page of the view answers after the document received it, as in the main page
    // (docs/spec/exposure.md#methods).
    // The page of the view does not give the view the keyboard by itself, as on macOS.
    char *refused = webviewInputRegister(view);
    char *pageFocus = NULL;
    const char *failure = NULL;
    if (refused) {
        free(refused);
        failure = "the native web view takes no input registration";
    } else if (!sp_webview_ignore_page_focus(view, &pageFocus)) {
        free(pageFocus);
        webviewInputUnregister(view);
        failure = "the page focus of the native web view stays allowed";
    } else if (!sp_composition_add_view(composition, view, &failure)) {
        webviewInputUnregister(view);
    }
    if (failure) {
        gtk_widget_destroy(GTK_WIDGET(view));
        g_object_unref(view);
        return failure;
    }
    // The rounded clip of the composition (sp_composition_add_view) applies first, and a region drawn again shows the page.
    sp_webview_paint_install(view);
    // The show of a window shows its widgets one by one (main_sp_window_show), and a hidden view stays hidden through it.
    gtk_widget_set_no_show_all(GTK_WIDGET(view), TRUE);
    sp_composition_view_frame(view, call->x, call->y, call->width, call->height);
    gtk_widget_set_visible(GTK_WIDGET(view), !call->hidden);
    // The composition holds the view until nativeWebviewClose destroys it.
    g_object_unref(view);
    call->view = view;
    return NULL;
}

static void createOnMain(void *context) {
    nativeCall *call = context;
    const char *failure = createNative(call);
    if (failure) sp_log_error("native webview", failure);
}

// A navigation resolves its address against the address of the main page at the creation; an address that does not resolve
// starts no load, and the caller reports the refusal.
static void navigateOnMain(void *context) {
    nativeCall *call = context;
    nativeWebview *native = nativeOf(call->view, "the navigation");
    if (!native) return;
    char *target = call->url && g_utf8_validate(call->url, -1, NULL)
        ? g_uri_resolve_relative(native->base, call->url, G_URI_FLAGS_NONE, NULL) : NULL;
    if (!target) return;
    webkit_web_view_load_uri(call->view, target);
    g_free(target);
    call->done = true;
}

static void boundsOnMain(void *context) {
    nativeCall *call = context;
    sp_composition_view_frame(call->view, call->x, call->y, call->width, call->height);
}

static void hiddenOnMain(void *context) {
    nativeCall *call = context;
    if (nativeOf(call->view, "the visibility")) gtk_widget_set_visible(GTK_WIDGET(call->view), !call->flag);
}

static void backgroundOnMain(void *context) {
    nativeCall *call = context;
    nativeWebview *native = nativeOf(call->view, "the background");
    if (!native) return;
    native->background = call->flag;
    applyBackground(call->view, native);
}

static void evalOnMain(void *context) {
    nativeCall *call = context;
    if (!nativeOf(call->view, "the script")) return;
    if (!call->script || !g_utf8_validate(call->script, -1, NULL)) {
        sp_log_error("native webview", "the script of the host is not UTF-8");
        return;
    }
    nativeScript(call->view, call->script, "a script of the host");
}

// The close ends the input registration before the view leaves its window, so the objects of the registration end with the close
// and not when the last reference of the view ends, and the destroy ends each join of the view in this turn.
static void closeOnMain(void *context) {
    nativeCall *call = context;
    nativeWebview *native = nativeOf(call->view, "the close");
    if (!native) return;
    webviewInputUnregister(call->view);
    webkit_web_view_stop_loading(call->view);
    g_signal_handler_disconnect(native->manager, native->messages);
    webkit_user_content_manager_unregister_script_message_handler(native->manager, nativeHandler);
    gtk_widget_destroy(GTK_WIDGET(call->view));
}

void *nativeWebviewCreate(uintptr_t window, unsigned long long identifier, const char *name, const char *script, double x, double y,
    double width, double height, bool hidden, bool transparent) {
    nativeCall call = {.window = window, .identifier = identifier, .name = name, .script = script, .x = x, .y = y, .width = width,
        .height = height, .hidden = hidden, .transparent = transparent};
    hostRunOnMain(createOnMain, &call);
    return call.view;
}

bool nativeWebviewNavigate(void *view, const char *url) {
    nativeCall call = {.view = view, .url = url};
    hostRunOnMain(navigateOnMain, &call);
    return call.done;
}

void nativeWebviewBounds(void *view, double x, double y, double width, double height) {
    nativeCall call = {.view = view, .x = x, .y = y, .width = width, .height = height};
    hostRunOnMain(boundsOnMain, &call);
}

void nativeWebviewHidden(void *view, bool hidden) {
    nativeCall call = {.view = view, .flag = hidden};
    hostRunOnMain(hiddenOnMain, &call);
}

void nativeWebviewBackground(void *view, bool enabled) {
    nativeCall call = {.view = view, .flag = enabled};
    hostRunOnMain(backgroundOnMain, &call);
}

void nativeWebviewEval(void *view, const char *script) {
    nativeCall call = {.view = view, .script = script};
    hostRunOnMain(evalOnMain, &call);
}

void nativeWebviewClose(void *view) {
    nativeCall call = {.view = view};
    hostRunOnMain(closeOnMain, &call);
}
