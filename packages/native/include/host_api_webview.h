#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

// Host-facing native operations retain their existing main-thread dispatch contract.
void *nativeWebviewCreate(uintptr_t window, unsigned long long identifier, const char *name, const char *script,
    double x, double y, double width, double height, bool hidden, bool transparent);
bool nativeWebviewNavigate(void *view, const char *url);
void nativeWebviewBounds(void *view, double x, double y, double width, double height);
// Runs the presentation callback after the view presented its next frame; false when the view is gone.
bool nativeWebviewAfterPresentation(void *view, uintptr_t callback);
void nativeWebviewHidden(void *view, bool hidden);
void nativeWebviewBackground(void *view, bool enabled);
void nativeWebviewEval(void *view, const char *script);
void nativeWebviewClose(void *view);
bool nativeWindowConfigureMain(uintptr_t window, bool dark);
// Registers the main web view of window; NULL, or the reason of the failure, which the caller frees.
char *nativeWindowSetMainWebview(uintptr_t window);
void *main_sp_window_main_webview(uintptr_t window);
bool main_sp_webview_collect_garbage(void *view);
void main_webviewGetFrame(void *view, double *out);
void main_view_retain(void *view);
void main_view_release(void *view);
void *main_sp_window_native_view(uintptr_t window);
void *main_sp_surface_create(uintptr_t window);
void main_sp_surface_close(void *surface);
// Gives the surface host its layer, 10, 20 or 30, on the main thread (sp_surface_set_layer).
void main_sp_surface_set_layer(void *surface, int32_t layer);
// Puts the surface host at the top of its layer on the main thread (sp_surface_raise).
void main_sp_surface_raise(void *surface);
void main_sp_surface_set_clip(void *surface, bool clipped, double x, double y, double width, double height);
void main_webviewSetFrame(void *view, double x, double y, double width, double height);
void main_sp_surface_focus(void *surface);
void main_sp_surface_focus_for_region(void *surface);
void main_sp_window_focus_workbench(uintptr_t window);
void main_sp_window_keys_decided(uintptr_t window);
void main_sp_window_keys_page_ended(uintptr_t window);
void main_sp_window_modal_hold(uintptr_t window);
void main_sp_window_modal_hold_end(uintptr_t window);
void main_webviewSetSurfaceHidden(void *view, bool hidden);
void main_webviewSetSurfaceAlpha(void *view, double alpha);
// Gives the window overlays as (x, y, w, h, cut) to the composition of window, also in a window without a main web view.
void main_sp_surface_set_window_overlays(uintptr_t window, const double *rects, size_t count);
void main_webviewSetSurfaceOverlays(void *view, const double *values, size_t count);
bool windowFileDrop(void *main, uintptr_t context);
void modalViewConfigure(void* handle, const char* title, double radius);
void modalViewFocus(void* handle, int take);
void modalAligned(uintptr_t parentWindow, double x, double y, double w, double h, double* out);
// The web view of the top layer of a page host (docs/spec/native-surfaces.md#top-layer). topLayerViewAdopt puts view, a
// transparent web view of the window, above every other view of the window, sized to its content and resized with it, keeps it
// rendering while the window is occluded, and makes it take no point until topLayerViewSetItems gives it items; it returns 1, or 0
// after it wrote the reason to the application log. topLayerViewSetItems gives the view count items of five numbers each, x, y,
// width, height and the corner radius, in points from the top left of the view: the view takes the pointer only inside them, by
// the hit rule of the top layer. A web view that is not adopted, the modal web view of a menu, keeps its place in the window and
// takes the rule with its first items. topLayerViewRemove takes the hit rule away before the view closes. Each runs on the main thread.
int topLayerViewAdopt(uintptr_t window, void* view);
void topLayerViewSetItems(void* view, const double* items, size_t count);
void topLayerViewRemove(void* view);
