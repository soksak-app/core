// The main web view of a window, the dialogs of its pages and the observer of the layout transactions (host_api_webview.h,
// host_api_window.h, host_api_layout.h). The window handle is the GtkWindow of the framework, and each function runs its body on the thread that
// runs the default GLib main context through hostRunOnMain (main_thread_linux.h).
#include "host_api_layout.h"
#include "host_api_webview.h"
#include "host_api_window.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "surface_layout_linux.h"
#include "webview_dialogs.h"
#include "webview_geometry.h"
#include "webview_input.h"
#include "window_controls.h"
#include "window_facts.h"
#include "window_facts_linux.h"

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
    bool dark;
    bool configured;
    char *failure;
} windowCall;

static void setMainWebviewOnMain(void *context) {
    windowCall *call = context;
    if (sp_window_main_webview(call->window)) return;
    WebKitWebView *main = NULL;
    if (GTK_IS_WINDOW(call->window)) gtk_container_forall(GTK_CONTAINER(call->window), findWebview, &main);
    if (!main) {
        call->failure = strdup("the window holds no main web view in its widget tree");
        return;
    }
    const char *failure = NULL;
    if (!sp_window_register_main(call->window, main, &failure)) {
        call->failure = strdup(failure);
        return;
    }
    // The window composition holds the window overlays and, above the main web view, the container of the surface hosts
    // (docs/spec/native-surfaces.md#surface-host-container).
    if (!sp_webview_window_composition(main, &failure)) {
        call->failure = strdup(failure);
        return;
    }
    // The layout transaction waits for the rendering update of this web view that shows the drawing of each preparation
    // (docs/spec/native-surfaces.md#drawing-presentation).
    const char *drawn = sp_surface_layout_watch_drawn(call->window, main);
    if (drawn) {
        call->failure = strdup(drawn);
        return;
    }
    // The file choosers and the downloads of the main web view go through the dialogs of its window.
    sp_webview_route_dialogs(main);
    // The main web view takes the input registration when it is set, so a press or a release into the main page answers after
    // the document received it (docs/spec/exposure.md#methods).
    char *refused = webviewInputRegister(main);
    if (refused) {
        call->failure = g_strdup_printf("the main web view takes no input registration: %s", refused);
        g_free(refused);
    }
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
