#include "host_api_window.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "window_controls.h"
#include "window_fullscreen.h"
#include "window_reveal.h"
#include "window_facts.h"
#include "webview_geometry.h"

#include <gtk/gtk.h>

// The native calls of this file run on the thread that runs the default GLib main context (main_thread_linux.h).

// The macOS implementation shortens the resize animation of AppKit, whose duration delays the page behind the window frame. GTK 3
// has no resize animation: a resize or a maximize of the window configures its X window at once, and the window manager, not the
// application, owns any animation of the frame, so the operation has nothing to change on Linux.
void main_windowResizeInstant(void) {}

static void showOnMain(void *window) { sp_window_show(window); }
void main_sp_window_show(uintptr_t window) { hostRunOnMain(showOnMain, (void *)window); }

typedef struct {
    uintptr_t window;
    char **error;
    bool done;
} windowStepCall;

static void placeNewOnMain(void *context) {
    windowStepCall *call = context;
    call->done = sp_window_place_new((GtkWindow *)call->window, call->error);
}
bool main_sp_window_place_new(uintptr_t window, char **error) {
    windowStepCall call = {window, error, false};
    hostRunOnMain(placeNewOnMain, &call);
    return call.done;
}

static void revealAfterLoadOnMain(void *context) {
    windowStepCall *call = context;
    call->done = sp_window_reveal_after_load((GtkWindow *)call->window, call->error);
}
bool main_sp_window_reveal_after_load(uintptr_t window, char **error) {
    windowStepCall call = {window, error, false};
    hostRunOnMain(revealAfterLoadOnMain, &call);
    return call.done;
}

typedef struct {
    uintptr_t window;
    double height;
    double *out;
    char **failure;
    bool set;
} titlebarCall;

static void titlebarHeightOnMain(void *context) {
    titlebarCall *call = context;
    call->height = windowTitlebarHeight((GtkWindow *)call->window);
}
double main_windowTitlebarHeight(uintptr_t window) {
    titlebarCall call = {.window = window};
    hostRunOnMain(titlebarHeightOnMain, &call);
    return call.height;
}

static void setTitlebarHeightOnMain(void *context) {
    titlebarCall *call = context;
    call->set = windowSetTitlebarHeight((GtkWindow *)call->window, call->height, call->failure);
}
bool main_windowSetTitlebarHeight(uintptr_t window, double height, char **failure) {
    titlebarCall call = {.window = window, .height = height, .failure = failure};
    hostRunOnMain(setTitlebarHeightOnMain, &call);
    return call.set;
}

static void controlsOnMain(void *context) {
    titlebarCall *call = context;
    windowControls((GtkWindow *)call->window, call->out);
}
void main_windowControls(uintptr_t window, double *out) {
    titlebarCall call = {.window = window, .out = out};
    hostRunOnMain(controlsOnMain, &call);
}

typedef struct {
    uintptr_t window;
    long *order;
    char **error;
    void *read;
} factsBeginCall;

// The GTK facts of the window; the host asks the X server for the order of the window with sp_window_facts_finish after its
// main-thread step. The view that holds the surfaces of a window is its composition (webview_geometry.h), and the child of the
// GtkWindow for a window that has none.
static void factsBeginOnMain(void *context) {
    factsBeginCall *call = context;
    GtkWidget *window = (GtkWidget *)call->window;
    GtkWidget *view = window != NULL && GTK_IS_WINDOW(window) ? sp_window_composition(GTK_WINDOW(window)) : NULL;
    if (view == NULL && window != NULL && GTK_IS_WINDOW(window)) view = gtk_bin_get_child(GTK_BIN(window));
    call->read = sp_window_facts_begin(window, view, call->order, call->error);
}
void *main_sp_window_facts_begin(uintptr_t window, long *order, char **error) {
    factsBeginCall call = { window, order, error, NULL };
    hostRunOnMain(factsBeginOnMain, &call);
    return call.read;
}

typedef struct {
    uintptr_t window;
    bool onScreen;
} onScreenCall;

static void onScreenOnMain(void *context) {
    onScreenCall *call = context;
    call->onScreen = sp_window_on_screen((void *)call->window);
}
bool main_sp_window_on_screen(uintptr_t window) {
    onScreenCall call = { window, false };
    hostRunOnMain(onScreenOnMain, &call);
    return call.onScreen;
}

typedef struct {
    uintptr_t window;
    double *out;
    long rate;
    bool read;
} windowReadCall;

static void refreshRateOnMain(void *context) {
    windowReadCall *call = context;
    call->rate = sp_window_refresh_rate((void *)call->window);
}
long main_sp_window_refresh_rate(uintptr_t window) {
    windowReadCall call = {.window = window};
    hostRunOnMain(refreshRateOnMain, &call);
    return call.rate;
}

static void contentSizeOnMain(void *context) {
    windowReadCall *call = context;
    call->read = sp_window_content_size((void *)call->window, call->out);
}
bool main_sp_window_content_size(uintptr_t window, double *out) {
    windowReadCall call = {.window = window, .out = out};
    hostRunOnMain(contentSizeOnMain, &call);
    return call.read;
}

typedef struct {
    uintptr_t window;
    double x, y;
    char *hit;
} hitCall;

// The view that holds the surfaces of a window is the child of the GtkWindow, as for the facts.
static void hitOnMain(void *context) {
    hitCall *call = context;
    GtkWidget *window = (GtkWidget *)call->window;
    GtkWidget *view = window != NULL && GTK_IS_WINDOW(window) ? gtk_bin_get_child(GTK_BIN(window)) : NULL;
    call->hit = sp_window_hit(window, view, call->x, call->y);
}
char *main_sp_window_hit(uintptr_t window, double x, double y) {
    hitCall call = {window, x, y, NULL};
    hostRunOnMain(hitOnMain, &call);
    return call.hit;
}

typedef struct {
    uintptr_t window;
    double x, y;
    bool done;
} orderCall;

static void moveOnMain(void *context) {
    orderCall *call = context;
    call->done = sp_window_move((void *)call->window, call->x, call->y);
}
bool main_sp_window_move(uintptr_t window, double x, double y) {
    orderCall call = {window, x, y, false};
    hostRunOnMain(moveOnMain, &call);
    return call.done;
}

static void raiseOnMain(void *context) {
    orderCall *call = context;
    call->done = sp_window_raise((void *)call->window);
}
bool main_sp_window_raise(uintptr_t window) {
    orderCall call = {.window = window};
    hostRunOnMain(raiseOnMain, &call);
    return call.done;
}

static void lowerOnMain(void *context) {
    orderCall *call = context;
    call->done = sp_window_lower((void *)call->window);
}
bool main_sp_window_lower(uintptr_t window) {
    orderCall call = {.window = window};
    hostRunOnMain(lowerOnMain, &call);
    return call.done;
}

typedef struct {
    uintptr_t window;
    bool minimized;
    bool done;
} minimizeCall;

static void minimizeOnMain(void *context) {
    minimizeCall *call = context;
    call->done = sp_window_minimize((void *)call->window, call->minimized);
}
bool main_sp_window_minimize(uintptr_t window, bool minimized) {
    minimizeCall call = {.window = window, .minimized = minimized};
    hostRunOnMain(minimizeOnMain, &call);
    return call.done;
}

typedef struct {
    uintptr_t window;
    char *facts;
} colorSpaceCall;

static void colorSpaceOnMain(void *context) {
    colorSpaceCall *call = context;
    call->facts = sp_window_color_space_facts((void *)call->window);
}
char *main_sp_window_color_space_facts(uintptr_t window) {
    colorSpaceCall call = {window, NULL};
    hostRunOnMain(colorSpaceOnMain, &call);
    return call.facts;
}

// The answer of a full screen request, which the worker task reads while the main thread waits for it. The message of a result is
// a static text, so it outlives the turn of the worker.
typedef struct {
    uintptr_t callback;
    int result;
    const char *message;
} fullscreenAnswer;

static void fullscreenDoneOnWorker(void *context) {
    fullscreenAnswer *call = context;
    sp_host_callback_native_fullscreen_done(call->callback, call->result, (char *)call->message);
}
static void fullscreenDone(void *context, int result, const char *message) {
    fullscreenAnswer call = {(uintptr_t)context, result, message};
    hostRunOnWorker(fullscreenDoneOnWorker, &call);
}

typedef struct {
    uintptr_t window;
    bool on;
    uintptr_t callback;
    bool accepted;
} fullscreenCall;

static void fullscreenOnMain(void *context) {
    fullscreenCall *call = context;
    call->accepted = sp_window_fullscreen((GtkWindow *)call->window, call->on, fullscreenDone, (void *)call->callback);
}
bool nativeWindowFullscreen(uintptr_t window, bool on, uintptr_t callback) {
    fullscreenCall call = {window, on, callback, false};
    hostRunOnMain(fullscreenOnMain, &call);
    return call.accepted;
}

static void screensOnMain(void *context) { *(char **)context = sp_screens(); }
char *main_sp_screens(void) {
    char *screens = NULL;
    hostRunOnMain(screensOnMain, &screens);
    return screens;
}
