#include "host_api_webview.h"
#include "application_log.h"
#include "composition_window.h"
#include "main_thread_linux.h"
#include "web_process_extension.h"
#include "webview_geometry.h"
#include "webview_input.h"
#include "webview_process_end.h"
#include "window_facts.h"
#include "window_keyboard.h"

#include <math.h>
#include <stdlib.h>

// The native calls of this file run on the thread that runs the default GLib main context (main_thread_linux.h).
typedef struct {
    uintptr_t window;
    void *main;
} mainWebviewCall;

static void mainWebviewOnMain(void *context) {
    mainWebviewCall *call = context;
    call->main = sp_window_main_webview((void *)call->window);
}

void *main_sp_window_main_webview(uintptr_t window) {
    mainWebviewCall call = {.window = window};
    hostRunOnMain(mainWebviewOnMain, &call);
    return call.main;
}

// The JavaScript garbage collection of the web process of a web view (web_process_extension.h).
typedef struct {
    void *view;
    bool sent;
} collectCall;

static void collectGarbageOnMain(void *context) {
    collectCall *call = context;
    call->sent = sp_webview_collect_garbage(call->view);
}

bool main_sp_webview_collect_garbage(void *view) {
    collectCall call = {.view = view};
    hostRunOnMain(collectGarbageOnMain, &call);
    return call.sent;
}

// The keyboard of the workbench (window_keyboard.h).
static void focusWorkbenchOnMain(void *window) { sp_window_focus_workbench(window); }
static void focusSurfaceOnMain(void *surface) { sp_surface_focus(surface); }
static void focusSurfaceForRegionOnMain(void *surface) { sp_surface_focus_for_region(surface); }
static void keysDecidedOnMain(void *window) { sp_window_keys_decided(window); }
static void keysPageEndedOnMain(void *window) { sp_window_keys_page_ended(window); }
static void modalHoldOnMain(void *window) { sp_window_modal_hold(window); }
static void modalHoldEndOnMain(void *window) { sp_window_modal_hold_end(window); }
void main_sp_window_focus_workbench(uintptr_t window) { hostRunOnMain(focusWorkbenchOnMain, (void *)window); }
void main_sp_surface_focus(void *surface) { hostRunOnMain(focusSurfaceOnMain, surface); }
void main_sp_surface_focus_for_region(void *surface) { hostRunOnMain(focusSurfaceForRegionOnMain, surface); }
void main_sp_window_keys_decided(uintptr_t window) { hostRunOnMain(keysDecidedOnMain, (void *)window); }
void main_sp_window_keys_page_ended(uintptr_t window) { hostRunOnMain(keysPageEndedOnMain, (void *)window); }
void main_sp_window_modal_hold(uintptr_t window) { hostRunOnMain(modalHoldOnMain, (void *)window); }
void main_sp_window_modal_hold_end(uintptr_t window) { hostRunOnMain(modalHoldEndOnMain, (void *)window); }

// The surface hosts (webview_geometry.h). A window handle is the GtkWindow of the framework, and a surface handle is the GtkWidget
// of a surface host that main_sp_surface_create returned.
typedef struct {
    uintptr_t window;
    void *view;
} viewCall;

static void nativeViewOnMain(void *context) {
    viewCall *call = context;
    if (!GTK_IS_WINDOW(call->window)) {
        sp_log_error("surface", "the native view names no window");
        return;
    }
    call->view = sp_window_native_view((GtkWindow *)call->window);
}
void *main_sp_window_native_view(uintptr_t window) {
    viewCall call = {.window = window};
    hostRunOnMain(nativeViewOnMain, &call);
    return call.view;
}

static void surfaceCreateOnMain(void *context) {
    viewCall *call = context;
    if (!GTK_IS_WINDOW(call->window)) {
        sp_log_error("surface", "the surface host names no window");
        return;
    }
    GtkWidget *composition = sp_window_composition((GtkWindow *)call->window);
    if (!composition) {
        sp_log_error("surface", "the window has no registered main web view and no native view in it");
        return;
    }
    call->view = sp_surface_create(composition);
}
void *main_sp_surface_create(uintptr_t window) {
    viewCall call = {.window = window};
    hostRunOnMain(surfaceCreateOnMain, &call);
    return call.view;
}

// A view of the host is a GObject, such as a surface host or the widget of a framework, which the host keeps alive through its close.
static void retainOnMain(void *view) {
    if (!G_IS_OBJECT(view)) {
        sp_log_error("surface", "the retain names no object");
        return;
    }
    g_object_ref(view);
}
static void releaseOnMain(void *view) {
    if (!G_IS_OBJECT(view)) {
        sp_log_error("surface", "the release names no object");
        return;
    }
    g_object_unref(view);
}
void main_view_retain(void *view) { hostRunOnMain(retainOnMain, view); }
void main_view_release(void *view) { hostRunOnMain(releaseOnMain, view); }

static void surfaceCloseOnMain(void *surface) { sp_surface_close(surface); }
static void markDialogOnMain(void *surface) { sp_surface_mark_dialog(surface); }
void main_sp_surface_close(void *surface) { hostRunOnMain(surfaceCloseOnMain, surface); }
void main_sp_surface_mark_dialog(void *surface) { hostRunOnMain(markDialogOnMain, surface); }

typedef struct {
    void *surface;
    bool flag;
    double x, y, width, height;
    double *out;
    const double *values;
    size_t count;
} surfaceCall;

static void setClipOnMain(void *context) {
    surfaceCall *call = context;
    sp_surface_set_clip(call->surface, call->flag, call->x, call->y, call->width, call->height);
}
void main_sp_surface_set_clip(void *surface, bool clipped, double x, double y, double width, double height) {
    surfaceCall call = {.surface = surface, .flag = clipped, .x = x, .y = y, .width = width, .height = height};
    hostRunOnMain(setClipOnMain, &call);
}

static void setFrameOnMain(void *context) {
    surfaceCall *call = context;
    webviewSetFrame(call->surface, call->x, call->y, call->width, call->height);
}
void main_webviewSetFrame(void *view, double x, double y, double width, double height) {
    surfaceCall call = {.surface = view, .x = x, .y = y, .width = width, .height = height};
    hostRunOnMain(setFrameOnMain, &call);
}

static void getFrameOnMain(void *context) {
    surfaceCall *call = context;
    webviewGetFrame(call->surface, call->out);
}
void main_webviewGetFrame(void *view, double *out) {
    surfaceCall call = {.surface = view, .out = out};
    hostRunOnMain(getFrameOnMain, &call);
}

static void setHiddenOnMain(void *context) {
    surfaceCall *call = context;
    webviewSetSurfaceHidden(call->surface, call->flag);
}
void main_webviewSetSurfaceHidden(void *view, bool hidden) {
    surfaceCall call = {.surface = view, .flag = hidden};
    hostRunOnMain(setHiddenOnMain, &call);
}

static void setAlphaOnMain(void *context) {
    surfaceCall *call = context;
    webviewSetSurfaceAlpha(call->surface, call->x);
}
void main_webviewSetSurfaceAlpha(void *view, double alpha) {
    surfaceCall call = {.surface = view, .x = alpha};
    hostRunOnMain(setAlphaOnMain, &call);
}

static void setWindowOverlaysOnMain(void *context) {
    surfaceCall *call = context;
    if (!GTK_IS_WINDOW(call->surface)) {
        sp_log_error("surface", "the window overlays name no window");
        return;
    }
    sp_surface_set_window_overlays(call->surface, call->values, call->count);
}
void main_sp_surface_set_window_overlays(uintptr_t window, const double *rects, size_t count) {
    surfaceCall call = {.surface = (void *)window, .values = rects, .count = count};
    hostRunOnMain(setWindowOverlaysOnMain, &call);
}

static void setSurfaceOverlaysOnMain(void *context) {
    surfaceCall *call = context;
    webviewSetSurfaceOverlays(call->surface, call->values, call->count);
}
void main_webviewSetSurfaceOverlays(void *view, const double *values, size_t count) {
    surfaceCall call = {.surface = view, .values = values, .count = count};
    hostRunOnMain(setSurfaceOverlaysOnMain, &call);
}

// A modal is a native web view in the window composition (webview_geometry.h): its corners are rounded in its drawing, and its
// position among the native web views and the keyboard move inside the window and change no window of the system.
typedef struct {
    void *view;
    const char *title;
    double radius;
    int take;
} modalCall;

static void modalConfigureOnMain(void *context) {
    modalCall *call = context;
    if (!sp_composition_view_is(call->view)) {
        sp_log_error("modal", "the configuration names no native web view");
        return;
    }
    sp_composition_view_radius(call->view, call->radius);
    if (call->title == NULL) return;
    if (!g_utf8_validate(call->title, -1, NULL)) {
        sp_log_error("modal", "the title of the modal is not UTF-8");
        return;
    }
    atk_object_set_name(gtk_widget_get_accessible(call->view), call->title);
}

static void modalFocusOnMain(void *context) {
    modalCall *call = context;
    if (!sp_composition_view_is(call->view)) {
        sp_log_error("modal", "the keyboard move names no native web view");
        return;
    }
    GtkWidget *window = gtk_widget_get_toplevel(call->view);
    if (call->take) {
        sp_composition_view_raise(call->view);
        char *error = NULL;
        if (!sp_window_focus_webview(call->view, &error)) {
            sp_log_error("modal", error);
            free(error);
        }
        return;
    }
    // The close of the modal returns the keyboard to the last move that the host asked for
    // (docs/spec/exposure.md#the-keyboard-follows-the-focus-ring). A modal that waits or holds the keyboard keeps it, which is no
    // failure.
    sp_window_keyboard_after_modal(window, call->view);
}

void modalViewConfigure(void *handle, const char *title, double radius) {
    modalCall call = {.view = handle, .title = title, .radius = radius};
    hostRunOnMain(modalConfigureOnMain, &call);
}

void modalViewFocus(void *handle, int take) {
    modalCall call = {.view = handle, .take = take};
    hostRunOnMain(modalFocusOnMain, &call);
}

// The fit of a rectangle of the content of a window to its device pixels (modalAligned of host_api_webview.h). GTK 3 gives a
// window an integer scale factor, so a device pixel of the window is 1 / scale of a coordinate of its content, and each edge of the
// rectangle moves inward to the nearest device pixel. A handle that names no window writes the scale 0, which no window has.
typedef struct {
    uintptr_t window;
    double x, y, width, height;
    double *out;
} alignCall;

static void alignOnMain(void *context) {
    alignCall *call = context;
    GtkWidget *window = (GtkWidget *)call->window;
    for (int at = 0; at < 5; at++) call->out[at] = 0;
    if (!window || !GTK_IS_WINDOW(window)) {
        sp_log_error("modal aligned", "the handle names no window");
        return;
    }
    double scale = gtk_widget_get_scale_factor(window);
    double left = ceil(call->x * scale) / scale, top = ceil(call->y * scale) / scale;
    double right = floor((call->x + call->width) * scale) / scale, bottom = floor((call->y + call->height) * scale) / scale;
    call->out[0] = left;
    call->out[1] = top;
    call->out[2] = right > left ? right - left : 0;
    call->out[3] = bottom > top ? bottom - top : 0;
    call->out[4] = scale;
}

void modalAligned(uintptr_t parentWindow, double x, double y, double w, double h, double *out) {
    alignCall call = {parentWindow, x, y, w, h, out};
    hostRunOnMain(alignOnMain, &call);
}

// The web views of a framework that a host places, stacks, rounds and gives the keyboard itself (webview_geometry.h,
// webview_input.h, window_keyboard.h). A view handle is the WebKitWebView of the framework.
typedef struct {
    void *view;
    double x, y, width, height;
    bool render;
    char **error;
    bool done;
} frameworkViewCall;

static void placeOnMain(void *context) {
    frameworkViewCall *call = context;
    call->done = sp_webview_place(call->view, call->x, call->y, call->width, call->height, call->error);
}
static void raiseOnMain(void *context) {
    frameworkViewCall *call = context;
    call->done = sp_webview_raise(call->view, call->error);
}
static void roundCornersOnMain(void *context) {
    frameworkViewCall *call = context;
    call->done = sp_webview_round_corners(call->view, call->width, call->error);
}
static void renderOccludedOnMain(void *context) {
    frameworkViewCall *call = context;
    call->done = sp_webview_render_occluded(call->view, call->render, call->error);
}
static void ignorePageFocusOnMain(void *context) {
    frameworkViewCall *call = context;
    call->done = sp_webview_ignore_page_focus(call->view, call->error);
}
static void focusWebviewOnMain(void *context) {
    frameworkViewCall *call = context;
    call->done = sp_window_focus_webview(call->view, call->error);
}

bool main_sp_webview_place(void *view, double x, double y, double width, double height, char **error) {
    frameworkViewCall call = {.view = view, .x = x, .y = y, .width = width, .height = height, .error = error};
    hostRunOnMain(placeOnMain, &call);
    return call.done;
}
bool main_sp_webview_raise(void *view, char **error) {
    frameworkViewCall call = {.view = view, .error = error};
    hostRunOnMain(raiseOnMain, &call);
    return call.done;
}
bool main_sp_webview_round_corners(void *view, double radius, char **error) {
    frameworkViewCall call = {.view = view, .width = radius, .error = error};
    hostRunOnMain(roundCornersOnMain, &call);
    return call.done;
}
bool main_sp_webview_render_occluded(void *view, bool render, char **error) {
    frameworkViewCall call = {.view = view, .render = render, .error = error};
    hostRunOnMain(renderOccludedOnMain, &call);
    return call.done;
}
bool main_sp_webview_ignore_page_focus(void *view, char **error) {
    frameworkViewCall call = {.view = view, .error = error};
    hostRunOnMain(ignorePageFocusOnMain, &call);
    return call.done;
}
bool main_sp_window_focus_webview(void *view, char **error) {
    frameworkViewCall call = {.view = view, .error = error};
    hostRunOnMain(focusWebviewOnMain, &call);
    return call.done;
}

typedef struct {
    void *window;
    bool named;
    char **error;
    bool done;
} containerKeyboardCall;

static void containerKeyboardOnMain(void *context) {
    containerKeyboardCall *call = context;
    call->done = sp_container_window_keyboard(call->window, call->named, call->error);
}

bool main_sp_container_window_keyboard(void *window, bool named, char **error) {
    containerKeyboardCall call = {window, named, error, false};
    hostRunOnMain(containerKeyboardOnMain, &call);
    return call.done;
}

typedef struct {
    void *window;
    void *closing;
    bool returned;
} keyboardAfterModalCall;

static void keyboardAfterModalOnMain(void *context) {
    keyboardAfterModalCall *call = context;
    call->returned = sp_window_keyboard_after_modal(call->window, call->closing);
}

bool main_sp_window_keyboard_after_modal(void *window, void *closing) {
    keyboardAfterModalCall call = {window, closing, false};
    hostRunOnMain(keyboardAfterModalOnMain, &call);
    return call.returned;
}

typedef struct {
    void *view;
    char *refusal;
} inputRegisterCall;

static void inputRegisterOnMain(void *context) {
    inputRegisterCall *call = context;
    call->refusal = webviewInputRegister(call->view);
}
static void inputUnregisterOnMain(void *view) { webviewInputUnregister(view); }

char *main_webviewInputRegister(void *view) {
    inputRegisterCall call = {view, NULL};
    hostRunOnMain(inputRegisterOnMain, &call);
    return call.refusal;
}
void main_webviewInputUnregister(void *view) { hostRunOnMain(inputUnregisterOnMain, view); }

// The observation of the end of the web process of a web view (webview_process_end.h).
typedef struct {
    uintptr_t view;
    sp_webview_process_ended ended;
    sp_webview_context_release release;
    void *context;
    bool observed;
} processEndCall;

static void observeProcessEndOnMain(void *context) {
    processEndCall *call = context;
    WebKitWebView *view = WEBKIT_IS_WEB_VIEW((void *)call->view) ? WEBKIT_WEB_VIEW((void *)call->view) : NULL;
    call->observed = sp_webview_observe_process_end(view, call->ended, call->release, call->context);
}

bool main_sp_webview_observe_process_end(uintptr_t view, sp_webview_process_ended ended, sp_webview_context_release release,
    void *context) {
    processEndCall call = {view, ended, release, context, false};
    hostRunOnMain(observeProcessEndOnMain, &call);
    return call.observed;
}
