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
#include <string.h>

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
void main_sp_surface_close(void *surface) { hostRunOnMain(surfaceCloseOnMain, surface); }

typedef struct {
    void *surface;
    int32_t layer;
} layerCall;
static void setLayerOnMain(void *data) {
    layerCall *call = data;
    sp_surface_set_layer(call->surface, call->layer);
}
void main_sp_surface_set_layer(void *surface, int32_t layer) {
    layerCall call = {surface, layer};
    hostRunOnMain(setLayerOnMain, &call);
}

static void raiseOnMain(void *data) { sp_surface_raise(data); }
void main_sp_surface_raise(void *surface) { hostRunOnMain(raiseOnMain, surface); }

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

// The web view of the top layer of a page host (topLayerViewAdopt of host_api_webview.h): a native web view of the window
// composition or a web view of a framework in a GtkFixed, put on top of the views beside it, whose GdkWindows take the pointer only in
// the region of its items. GDK keeps an input region with its window, so the region is set again on each realize of the view.
static const char *const topItemsKey = "soksak-top-layer-items";

typedef struct {
    size_t count;
    double values[];
} topItems;

// Adds the item x, y, width, height, radius to region, in whole pixels, with each corner left out row by row as the drawing of a
// native web view with round corners leaves it out (viewDraw of webview_geometry.c).
static void addTopItem(cairo_region_t *region, const double *item) {
    long left = lround(item[0]), top = lround(item[1]);
    int width = (int)(lround(item[0] + item[2]) - left), height = (int)(lround(item[1] + item[3]) - top);
    if (width <= 0 || height <= 0) return;
    double radius = fmin(item[4], fmin(width, height) / 2.0);
    int rows = radius > 0 ? (int)ceil(radius) : 0;
    for (int row = 0; row < rows; row++) {
        double above = radius - (row + 0.5);
        int inset = above > 0 ? (int)lround(radius - sqrt(radius * radius - above * above)) : 0;
        cairo_rectangle_int_t upper = {(int)left + inset, (int)top + row, width - 2 * inset, 1};
        cairo_rectangle_int_t lower = {(int)left + inset, (int)top + height - 1 - row, width - 2 * inset, 1};
        cairo_region_union_rectangle(region, &upper);
        cairo_region_union_rectangle(region, &lower);
    }
    if (height > 2 * rows) {
        cairo_rectangle_int_t middle = {(int)left, (int)top + rows, width, height - 2 * rows};
        cairo_region_union_rectangle(region, &middle);
    }
}

// Sets the input region of the items of view on each GdkWindow from the window of view to the window of its parent widget, the child
// window of an overlay child included; a NULL region takes the region away.
static void applyTopItems(GtkWidget *view, bool remove) {
    if (!gtk_widget_get_realized(view)) return;
    topItems *items = g_object_get_data(G_OBJECT(view), topItemsKey);
    cairo_region_t *region = NULL;
    if (!remove) {
        region = cairo_region_create();
        for (size_t at = 0; items && at < items->count; at++) addTopItem(region, &items->values[at * 5]);
    }
    GtkWidget *parent = gtk_widget_get_parent(view);
    GdkWindow *stop = parent ? gtk_widget_get_window(parent) : NULL;
    for (GdkWindow *window = gtk_widget_get_window(view); window && window != stop; window = gdk_window_get_parent(window))
        sp_widget_set_input(view, window, region);
    if (region) cairo_region_destroy(region);
}

static void topViewRealized(GtkWidget *view, gpointer data) {
    (void)data;
    applyTopItems(view, false);
}

static void setTopItems(GtkWidget *view, const double *values, size_t count) {
    topItems *items = g_malloc(sizeof(topItems) + count * 5 * sizeof(double));
    items->count = count;
    if (count) memcpy(items->values, values, count * 5 * sizeof(double));
    g_object_set_data_full(G_OBJECT(view), topItemsKey, items, g_free);
    applyTopItems(view, false);
}

typedef struct {
    void *view;
    const double *items;
    size_t count;
    int adopted;
} topLayerCall;

static void topLayerAdoptOnMain(void *context) {
    topLayerCall *call = context;
    GtkWidget *view = call->view;
    if (!WEBKIT_IS_WEB_VIEW(view)) {
        sp_log_error("top layer", "the top layer names no web view");
        return;
    }
    if (sp_composition_view_is(view)) {
        sp_composition_view_raise(view);
    } else {
        char *error = NULL;
        if (!sp_webview_raise(view, &error)) {
            sp_log_error("top layer", error);
            free(error);
            return;
        }
    }
    if (!g_object_get_data(G_OBJECT(view), topItemsKey)) g_signal_connect_after(view, "realize", G_CALLBACK(topViewRealized), NULL);
    setTopItems(view, NULL, 0);
    call->adopted = 1;
}

static void topLayerItemsOnMain(void *context) {
    topLayerCall *call = context;
    if (!WEBKIT_IS_WEB_VIEW(call->view)) {
        sp_log_error("top layer", "the items name no web view");
        return;
    }
    // A web view that is not adopted, the modal web view of a menu, takes the rule with its first items.
    if (!g_object_get_data(G_OBJECT(call->view), topItemsKey))
        g_signal_connect_after(call->view, "realize", G_CALLBACK(topViewRealized), NULL);
    setTopItems(call->view, call->items, call->count);
}

static void topLayerRemoveOnMain(void *context) {
    topLayerCall *call = context;
    GtkWidget *view = call->view;
    if (!WEBKIT_IS_WEB_VIEW(view) || !g_object_get_data(G_OBJECT(view), topItemsKey)) return;
    applyTopItems(view, true);
    g_signal_handlers_disconnect_by_func(view, G_CALLBACK(topViewRealized), NULL);
    g_object_set_data(G_OBJECT(view), topItemsKey, NULL);
}

int topLayerViewAdopt(uintptr_t window, void *view) {
    (void)window;
    topLayerCall call = {.view = view};
    hostRunOnMain(topLayerAdoptOnMain, &call);
    return call.adopted;
}

void topLayerViewSetItems(void *view, const double *items, size_t count) {
    topLayerCall call = {.view = view, .items = items, .count = count};
    hostRunOnMain(topLayerItemsOnMain, &call);
}

void topLayerViewRemove(void *view) {
    topLayerCall call = {.view = view};
    hostRunOnMain(topLayerRemoveOnMain, &call);
}
