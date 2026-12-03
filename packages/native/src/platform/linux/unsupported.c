// The host API functions (host_api.json) that the Linux implementation does not implement yet, and the presentation completion of
// host_callbacks.h, which no Linux operation produces. Each one ends the process with `<operation> is not implemented on linux`,
// named by its C function (docs/spec/hosts.md#linux-state). The host API functions have no common error channel: most return no
// value or a value whose failure form belongs to the function, such as a NULL pointer, false or a JSON status. The language host
// libraries on Linux return the error `<operation> is not implemented on linux` before they call such a function, so a call that the
// library still receives is a defect of a binding, which ends the process with the name of the operation, as a call of a main-thread
// function that is not installed does. An implementation of an operation removes its definition from this file.
#include <stdio.h>
#include <stdlib.h>

#include "host_api.h"
#include "host_callbacks.h"

_Noreturn static void unsupported(const char *operation) {
    fprintf(stderr, "%s is not implemented on linux\n", operation);
    abort();
}

// host_callbacks.h
void sp_host_presentation_complete(void *completion, const char *failure) { unsupported("sp_host_presentation_complete"); }

// capture.h
double sp_capture_clock(void) { unsupported("sp_capture_clock"); }
const char *sp_capture_error(void) { unsupported("sp_capture_error"); }
int sp_capture_late(void) { unsupported("sp_capture_late"); }
double sp_capture_longest_gap(void) { unsupported("sp_capture_longest_gap"); }
int sp_capture_missed(void) { unsupported("sp_capture_missed"); }

// connection_activity.h
void sp_connection_activity_hold(bool held) { unsupported("sp_connection_activity_hold"); }

// diagnostic_reports.h
char *sp_diagnostic_reports_directory(char **failure) { unsupported("sp_diagnostic_reports_directory"); }

// event_ring.h
size_t sp_event_drain(uint8_t *buffer, size_t capacity) { unsupported("sp_event_drain"); }
bool sp_event_set_boot(const char *boot) { unsupported("sp_event_set_boot"); }
bool sp_event_set_policy(const int8_t *levels) { unsupported("sp_event_set_policy"); }
sp_event_ring_loss sp_event_take_loss(uint8_t channel) { unsupported("sp_event_take_loss"); }
int sp_event_wake_fd(void) { unsupported("sp_event_wake_fd"); }
uint64_t sp_mono_ns(void) { unsupported("sp_mono_ns"); }

// host_api_appearance.h
bool main_sp_appearance_observe(void) { unsupported("main_sp_appearance_observe"); }
bool main_sp_application_appearance_is_dark(bool *dark) { unsupported("main_sp_application_appearance_is_dark"); }

// host_api_capture.h
void endCaptureWait(uint64_t token, const char *reason) { unsupported("endCaptureWait"); }
void listDeliveredNotifications(void) { unsupported("listDeliveredNotifications"); }
bool main_sp_capture_hold_new_window(char **error) { unsupported("main_sp_capture_hold_new_window"); }
char *main_surfaceLayoutSettleState(void) { unsupported("main_surfaceLayoutSettleState"); }
void main_surfaceLayoutTracePresented(uint64_t ticket) { unsupported("main_surfaceLayoutTracePresented"); }
uint64_t main_surfaceLayoutTraceRequested(void) { unsupported("main_surfaceLayoutTraceRequested"); }
void main_surfaceLayoutTraceStart(void) { unsupported("main_surfaceLayoutTraceStart"); }
size_t main_surfaceLayoutTraceStop(double *out, size_t capacity) { unsupported("main_surfaceLayoutTraceStop"); }
void releaseCaptureNewWindow(void) { unsupported("releaseCaptureNewWindow"); }
void scheduleCaptureOpen(long windowNumber, bool display, uintptr_t context) { unsupported("scheduleCaptureOpen"); }
void scheduleCaptureStart(const char *directory, double gap, double seconds, int frames, uint64_t token, uintptr_t context) {
    unsupported("scheduleCaptureStart");
}
void scheduleCaptureStill(long windowNumber, const char *path, uintptr_t context) { unsupported("scheduleCaptureStill"); }
void scheduleCaptureStop(double after, uint64_t token, uintptr_t context) { unsupported("scheduleCaptureStop"); }
void scheduleCaptureWaitNewWindow(uint64_t token, uintptr_t context) { unsupported("scheduleCaptureWaitNewWindow"); }
int windowNumbers(uintptr_t nsWindow, long *out, int max) { unsupported("windowNumbers"); }

// host_api_clipboard.h
void main_sp_clipboard_close(void *clipboard) { unsupported("main_sp_clipboard_close"); }
void *main_sp_clipboard_open(const char *name) { unsupported("main_sp_clipboard_open"); }
char *main_sp_clipboard_read_file_urls(void *clipboard) { unsupported("main_sp_clipboard_read_file_urls"); }
char *main_sp_clipboard_read_png(void *clipboard) { unsupported("main_sp_clipboard_read_png"); }
char *main_sp_clipboard_read_text(void *clipboard) { unsupported("main_sp_clipboard_read_text"); }
char *main_sp_clipboard_write_text(void *clipboard, const char *text) { unsupported("main_sp_clipboard_write_text"); }

// host_api_dock.h
bool installDockMenu(void) { unsupported("installDockMenu"); }
uintptr_t main_sp_app_main_window(void) { unsupported("main_sp_app_main_window"); }
char *main_sp_dock_items(void) { unsupported("main_sp_dock_items"); }
bool main_sp_dock_select(const char *title) { unsupported("main_sp_dock_select"); }
char *main_sp_menu_items(void) { unsupported("main_sp_menu_items"); }
const char *main_sp_menu_select(uintptr_t window, const char *menu, const char *title) { unsupported("main_sp_menu_select"); }
char *main_sp_preferred_language(void) { unsupported("main_sp_preferred_language"); }

// host_api_document.h
void *coreRootBufferCreate(size_t length) { unsupported("coreRootBufferCreate"); }
void coreRootBufferRelease(void *buffer, size_t length) { unsupported("coreRootBufferRelease"); }
void coreRootSet(uintptr_t context) { unsupported("coreRootSet"); }
void documentAddScript(void *document, const char *source) { unsupported("documentAddScript"); }
char *documentBinaryPut(void *document, const void *bytes, size_t length, const char *type, char *id) {
    unsupported("documentBinaryPut");
}
const char *documentBinaryTake(void *document, const char *id, void **bytes, size_t *length) {
    unsupported("documentBinaryTake");
}
void documentBoxes(void *document, const char *selector, const char *properties, uintptr_t context) {
    unsupported("documentBoxes");
}
void documentCapture(void *document, const char *options, const char *path, uintptr_t context) { unsupported("documentCapture"); }
void *documentCreate(void *surface, const char *store, const char *package, const char *plugin, const char *label,
    const char *channel, bool sharesProcess, uintptr_t context) {
    unsupported("documentCreate");
}
void documentQuery(void *document, uintptr_t context) { unsupported("documentQuery"); }
void documentSetEvent(void *document, uintptr_t context) { unsupported("documentSetEvent"); }
void documentSetMessage(void *document, uintptr_t context) { unsupported("documentSetMessage"); }
void documentSetStream(void *document, uintptr_t context) { unsupported("documentSetStream"); }
void documentSetViewEnded(void *document, uintptr_t context) { unsupported("documentSetViewEnded"); }
void documentSetViewMessage(void *document, uintptr_t context) { unsupported("documentSetViewMessage"); }
void documentSetViewResponsiveness(void *document, uintptr_t context) { unsupported("documentSetViewResponsiveness"); }
void main_sp_document_appearance(void *document, bool dark) { unsupported("main_sp_document_appearance"); }
void main_sp_document_background(void *document, bool enabled) { unsupported("main_sp_document_background"); }
void main_sp_document_close(void *document) { unsupported("main_sp_document_close"); }
void main_sp_document_fail_creation_for_test(const char *cause) { unsupported("main_sp_document_fail_creation_for_test"); }
bool main_sp_document_go(void *document, int action, int offset) { unsupported("main_sp_document_go"); }
char *main_sp_document_interaction_state(void *document) { unsupported("main_sp_document_interaction_state"); }
const char *main_sp_document_last_error(void) { unsupported("main_sp_document_last_error"); }
bool main_sp_document_load(void *document, const char *url) { unsupported("main_sp_document_load"); }
void main_sp_document_place(void *document, double left, double top, double right, double bottom, bool visible) {
    unsupported("main_sp_document_place");
}
bool main_sp_document_post(void *document, const char *json) { unsupported("main_sp_document_post"); }
const char *main_sp_document_restore(void *document, const char *state) { unsupported("main_sp_document_restore"); }
bool main_sp_document_stream_ack(void *document, unsigned long long seq) { unsupported("main_sp_document_stream_ack"); }
bool main_sp_document_stream_on(void *document, const char *stream, bool on) { unsupported("main_sp_document_stream_on"); }
bool main_sp_document_zoom(void *document, double zoom) { unsupported("main_sp_document_zoom"); }
void main_sp_view_import_map_set(const char *map) { unsupported("main_sp_view_import_map_set"); }

// host_api_document_draw_covered.h
bool main_sp_document_draw_covered(uintptr_t window, bool draw) { unsupported("main_sp_document_draw_covered"); }

// host_api_document_viewport_marker.h
bool main_sp_document_viewport_marker(void *document, bool enabled, uint8_t *rgb3, double *borderWidth, char **error) {
    unsupported("main_sp_document_viewport_marker");
}

// host_api_events.h
void main_sp_observe_activity(void) { unsupported("main_sp_observe_activity"); }

// host_api_image.h
void *imageCreate(void *surface, const char *name, uintptr_t context, uintptr_t lease) { unsupported("imageCreate"); }
void main_sp_region_background(void *region, bool enabled) { unsupported("main_sp_region_background"); }
void main_sp_region_caret(void *region, double x, double y, double w, double h) { unsupported("main_sp_region_caret"); }
void main_sp_region_close(void *region) { unsupported("main_sp_region_close"); }
const char *main_sp_region_facts(void *region) { unsupported("main_sp_region_facts"); }
void main_sp_region_focus(void *region) { unsupported("main_sp_region_focus"); }
char *main_sp_region_last_error(void *region) { unsupported("main_sp_region_last_error"); }
void main_sp_region_place(void *region, double left, double top, double right, double bottom, bool visible) {
    unsupported("main_sp_region_place");
}
bool main_sp_region_present(void *region, unsigned int token_id, const unsigned char *nonce, double width, double height,
    double scale, uint64_t generation, uint64_t raster, int sequence) {
    unsupported("main_sp_region_present");
}
bool main_sp_region_raster(void *region, double *out) { unsupported("main_sp_region_raster"); }
bool main_sp_region_surface_placed(void *region) { unsupported("main_sp_region_surface_placed"); }
void main_sp_region_text(void *region, const char *utf8) { unsupported("main_sp_region_text"); }
void main_sp_region_want_frame(void *region) { unsupported("main_sp_region_want_frame"); }

// host_api_input.h
void activateWindowAt(uintptr_t window, double x, double y, uintptr_t handle) { unsupported("activateWindowAt"); }
void injectPointer(uintptr_t window, char *pointer, double x, double y, int phase, int button, double deltaX, double deltaY,
    int clicks, uintptr_t handle) {
    unsupported("injectPointer");
}
int main_sp_input_key(uintptr_t window, const char *key, const char *text, unsigned int modifiers, bool down) {
    unsupported("main_sp_input_key");
}
int main_sp_input_text(uintptr_t window, int phase, const char *text, long selection_start, long selection_length,
    long replacement_start, long replacement_length) {
    unsupported("main_sp_input_text");
}
void main_sp_input_virtual_end(const char *reason) { unsupported("main_sp_input_virtual_end"); }
void surfaceUnwatchMouse(uintptr_t monitor) { unsupported("surfaceUnwatchMouse"); }
uintptr_t surfaceWatchMouse(uintptr_t nsWindow, uintptr_t owner) { unsupported("surfaceWatchMouse"); }

// host_api_input_person.h
bool main_sp_input_person(uintptr_t window, const char *action, double x, double y, char **error) {
    unsupported("main_sp_input_person");
}

// host_api_input_reference.h
void endInputReferenceWait(uintptr_t window, const char *reason) { unsupported("endInputReferenceWait"); }
void inputReference(uintptr_t window, const char *action, const char *document, uintptr_t context) {
    unsupported("inputReference");
}

// host_api_input_source.h
void endInputSourceSelection(uintptr_t callback, const char *reason) { unsupported("endInputSourceSelection"); }
const char *inputSourceIdentifierRole(const char *identifier) { unsupported("inputSourceIdentifierRole"); }
const char *inputSourceRoleIdentifier(const char *role) { unsupported("inputSourceRoleIdentifier"); }
void inputSourceSelectAndAwait(const char *identifier, uintptr_t callback) { unsupported("inputSourceSelectAndAwait"); }
char *main_sp_input_source_current(void) { unsupported("main_sp_input_source_current"); }

// host_api_layout.h
void main_sp_host_presentation_complete(void *completion, const char *failure) {
    unsupported("main_sp_host_presentation_complete");
}
bool main_surfaceLayoutAbandonView(uintptr_t window, void *view) { unsupported("main_surfaceLayoutAbandonView"); }
void main_surfaceLayoutCancel(uintptr_t window) { unsupported("main_surfaceLayoutCancel"); }
void main_surfaceLayoutCancelTicket(uintptr_t window, uint64_t ticket) { unsupported("main_surfaceLayoutCancelTicket"); }
bool main_surfaceLayoutCommit(uintptr_t window, uint64_t ticket) { unsupported("main_surfaceLayoutCommit"); }
void main_surfaceLayoutInjectSettledFailure(void) { unsupported("main_surfaceLayoutInjectSettledFailure"); }
void *nativeFunctionPresentation(uintptr_t present) { unsupported("nativeFunctionPresentation"); }
void nativeLayoutObserve(void) { unsupported("nativeLayoutObserve"); }
bool nativeWindowAfterDrawn(uintptr_t window, uint64_t ticket, uintptr_t callback) { unsupported("nativeWindowAfterDrawn"); }
bool nativeWindowAfterPresentation(uintptr_t window, uintptr_t callback) { unsupported("nativeWindowAfterPresentation"); }
void nativeWindowAfterRefresh(uintptr_t window, uintptr_t callback) { unsupported("nativeWindowAfterRefresh"); }
void nativeWindowAfterSettled(uintptr_t window, void *present, uintptr_t callback) { unsupported("nativeWindowAfterSettled"); }
bool nativeWindowJoinView(uintptr_t window, uint64_t ticket, void *view, uintptr_t callback) {
    unsupported("nativeWindowJoinView");
}
void nativeWindowLayoutBegin(uintptr_t window, uint64_t ticket, uintptr_t callback) { unsupported("nativeWindowLayoutBegin"); }
void *nativeWindowMainPresentation(uintptr_t window) { unsupported("nativeWindowMainPresentation"); }
void nativeWindowStartPage(uintptr_t window, uint64_t ticket, double height, uintptr_t callback) {
    unsupported("nativeWindowStartPage");
}

// host_api_link.h
char *main_sp_link_open(const char *url) { unsupported("main_sp_link_open"); }

// host_api_memory_pressure.h
bool main_sp_memory_pressure_inject(const char *level) { unsupported("main_sp_memory_pressure_inject"); }
bool startMemoryPressure(void) { unsupported("startMemoryPressure"); }

// host_api_mouse_buttons.h
bool watchButtons(void) { unsupported("watchButtons"); }

// host_api_notifications.h
void main_sp_notifications_post(const char *identifier, const char *title, const char *body) {
    unsupported("main_sp_notifications_post");
}
void main_sp_notifications_remove(const char *identifier) { unsupported("main_sp_notifications_remove"); }
const char *startNotifications(void) { unsupported("startNotifications"); }

// host_api_page_objects.h
void countPageObjects(void *view, bool document, uintptr_t handle) { unsupported("countPageObjects"); }

// host_api_process_exit.h
void endExitWait(uintptr_t handle) { unsupported("endExitWait"); }
void whenExited(int32_t pid, uintptr_t handle) { unsupported("whenExited"); }

// host_api_process_footprint.h
int hostProcessFootprint(int pid, uint64_t *values, int *step, uint32_t *count, uint32_t *expected, int *negativeLedger,
    int64_t *negativeValue) {
    unsupported("hostProcessFootprint");
}

// host_api_shapes.h
void *shapeCreate(uintptr_t nsWindow, double x, double y, double w, double h) { unsupported("shapeCreate"); }
void shapeDestroy(void *handle) { unsupported("shapeDestroy"); }
void shapeSetFrame(void *handle, double x, double y, double w, double h) { unsupported("shapeSetFrame"); }
void shapeSetStyle(void *handle, double radius, double lineWidth, double fr, double fg, double fb, double fa, double lr,
    double lg, double lb, double la) {
    unsupported("shapeSetStyle");
}
void surfaceRaise(void *handle) { unsupported("surfaceRaise"); }

// host_api_system.h
bool main_sp_application_active(void) { unsupported("main_sp_application_active"); }

// host_api_termination.h
bool installQuitRequest(void) { unsupported("installQuitRequest"); }
void main_sp_quit_request_answer(void) { unsupported("main_sp_quit_request_answer"); }
void main_sp_quit_request_cancel(void) { unsupported("main_sp_quit_request_cancel"); }
int main_sp_quit_request_event_type(void) { unsupported("main_sp_quit_request_event_type"); }

// host_api_webview.h
void main_sp_surface_close(void *surface) { unsupported("main_sp_surface_close"); }
void *main_sp_surface_create(uintptr_t window) { unsupported("main_sp_surface_create"); }
void main_sp_surface_focus(void *surface) { unsupported("main_sp_surface_focus"); }
void main_sp_surface_focus_for_region(void *surface) { unsupported("main_sp_surface_focus_for_region"); }
void main_sp_surface_mark_dialog(void *surface) { unsupported("main_sp_surface_mark_dialog"); }
void main_sp_surface_set_clip(void *surface, bool clipped, double x, double y, double width, double height) {
    unsupported("main_sp_surface_set_clip");
}
void main_sp_surface_set_window_overlays(void *main, const double *rects, size_t count) {
    unsupported("main_sp_surface_set_window_overlays");
}
bool main_sp_webview_collect_garbage(void *view) { unsupported("main_sp_webview_collect_garbage"); }
void main_sp_window_focus_workbench(uintptr_t window) { unsupported("main_sp_window_focus_workbench"); }
void main_sp_window_keys_decided(uintptr_t window) { unsupported("main_sp_window_keys_decided"); }
void main_sp_window_keys_page_ended(uintptr_t window) { unsupported("main_sp_window_keys_page_ended"); }
void *main_sp_window_main_webview(uintptr_t window) { unsupported("main_sp_window_main_webview"); }
void main_sp_window_modal_hold(uintptr_t window) { unsupported("main_sp_window_modal_hold"); }
void main_sp_window_modal_hold_end(uintptr_t window) { unsupported("main_sp_window_modal_hold_end"); }
void *main_sp_window_native_view(uintptr_t window) { unsupported("main_sp_window_native_view"); }
void main_view_release(void *view) { unsupported("main_view_release"); }
void main_view_retain(void *view) { unsupported("main_view_retain"); }
void main_webviewGetFrame(void *view, double *out) { unsupported("main_webviewGetFrame"); }
void main_webviewSetFrame(void *view, double x, double y, double width, double height) { unsupported("main_webviewSetFrame"); }
void main_webviewSetSurfaceAlpha(void *view, double alpha) { unsupported("main_webviewSetSurfaceAlpha"); }
void main_webviewSetSurfaceHidden(void *view, bool hidden) { unsupported("main_webviewSetSurfaceHidden"); }
void main_webviewSetSurfaceOverlays(void *view, const double *values, size_t count) {
    unsupported("main_webviewSetSurfaceOverlays");
}
void modalAligned(uintptr_t parentWindow, double x, double y, double w, double h, double *out) { unsupported("modalAligned"); }
void modalViewConfigure(void *handle, const char *title, double radius) { unsupported("modalViewConfigure"); }
void modalViewFocus(void *handle, int take) { unsupported("modalViewFocus"); }
bool nativeWebviewAfterPresentation(void *view, uintptr_t callback) { unsupported("nativeWebviewAfterPresentation"); }
void nativeWebviewBackground(void *view, bool enabled) { unsupported("nativeWebviewBackground"); }
void nativeWebviewBounds(void *view, double x, double y, double width, double height) { unsupported("nativeWebviewBounds"); }
void nativeWebviewClose(void *view) { unsupported("nativeWebviewClose"); }
void *nativeWebviewCreate(uintptr_t window, unsigned long long identifier, const char *name, const char *script, double x,
    double y, double width, double height, bool hidden, bool transparent) {
    unsupported("nativeWebviewCreate");
}
void nativeWebviewEval(void *view, const char *script) { unsupported("nativeWebviewEval"); }
void nativeWebviewHidden(void *view, bool hidden) { unsupported("nativeWebviewHidden"); }
bool nativeWebviewNavigate(void *view, const char *url) { unsupported("nativeWebviewNavigate"); }
bool nativeWindowConfigureMain(uintptr_t window, bool dark) { unsupported("nativeWindowConfigureMain"); }
char *nativeWindowSetMainWebview(uintptr_t window) { unsupported("nativeWindowSetMainWebview"); }
bool windowFileDrop(void *main, uintptr_t context) { unsupported("windowFileDrop"); }

// host_api_window.h
void main_sp_input_virtual_end_cursor_observation(void *observation) {
    unsupported("main_sp_input_virtual_end_cursor_observation");
}
char *main_sp_screens(void) { unsupported("main_sp_screens"); }
char *main_sp_window_color_space_facts(uintptr_t window) { unsupported("main_sp_window_color_space_facts"); }
bool main_sp_window_content_size(uintptr_t window, double *out) { unsupported("main_sp_window_content_size"); }
void main_sp_window_end_responder_observation(void *observation) { unsupported("main_sp_window_end_responder_observation"); }
void main_sp_window_end_sheet_observation(void *observation) { unsupported("main_sp_window_end_sheet_observation"); }
void *main_sp_window_facts_begin(uintptr_t window, long *order) { unsupported("main_sp_window_facts_begin"); }
char *main_sp_window_hit(uintptr_t window, double x, double y) { unsupported("main_sp_window_hit"); }
bool main_sp_window_lower(uintptr_t window) { unsupported("main_sp_window_lower"); }
bool main_sp_window_move(uintptr_t window, double x, double y) { unsupported("main_sp_window_move"); }
bool main_sp_window_on_screen(uintptr_t window) { unsupported("main_sp_window_on_screen"); }
bool main_sp_window_place_new(uintptr_t window, char **error) { unsupported("main_sp_window_place_new"); }
bool main_sp_window_raise(uintptr_t window) { unsupported("main_sp_window_raise"); }
long main_sp_window_refresh_rate(uintptr_t window) { unsupported("main_sp_window_refresh_rate"); }
void main_sp_window_release_dialogs(void *hold) { unsupported("main_sp_window_release_dialogs"); }
bool main_sp_window_reveal_after_load(uintptr_t window, char **error) { unsupported("main_sp_window_reveal_after_load"); }
void main_sp_window_show(uintptr_t window) { unsupported("main_sp_window_show"); }
void main_windowControls(uintptr_t window, double *out) { unsupported("main_windowControls"); }
void main_windowResizeInstant(void) { unsupported("main_windowResizeInstant"); }
bool main_windowSetTitlebarHeight(uintptr_t window, double height, char **failure) {
    unsupported("main_windowSetTitlebarHeight");
}
double main_windowTitlebarHeight(uintptr_t window) { unsupported("main_windowTitlebarHeight"); }
void nativeDialogAnswer(unsigned long long request, char **paths, size_t count, bool cancel, uintptr_t callback) {
    unsupported("nativeDialogAnswer");
}
bool nativeWindowFullscreen(uintptr_t window, bool on, uintptr_t callback) { unsupported("nativeWindowFullscreen"); }
void *nativeWindowHoldDialogs(uintptr_t window, uintptr_t callback) { unsupported("nativeWindowHoldDialogs"); }
void *nativeWindowObserveCursor(uintptr_t window, uintptr_t callback) { unsupported("nativeWindowObserveCursor"); }
void *nativeWindowObserveResponder(uintptr_t window, uintptr_t callback) { unsupported("nativeWindowObserveResponder"); }
void *nativeWindowObserveSheet(uintptr_t window, uintptr_t callback) { unsupported("nativeWindowObserveSheet"); }
void nativeWindowPrepare(uintptr_t window) { unsupported("nativeWindowPrepare"); }

// host_api_window_objects.h
void countWhen(const sp_window_objects *expected, uintptr_t handle) { unsupported("countWhen"); }
void endCountWait(uintptr_t handle) { unsupported("endCountWait"); }

// observe.h
void sp_observe_flush(void) { unsupported("sp_observe_flush"); }

// secret.h
char *sp_secret_delete(const char *service, const char *account) { unsupported("sp_secret_delete"); }
char *sp_secret_get(const char *service, const char *account) { unsupported("sp_secret_get"); }
char *sp_secret_set(const char *service, const char *account, const unsigned char *value, size_t length) {
    unsupported("sp_secret_set");
}

// stall_watch.h
void sp_stall_await_awake(void) { unsupported("sp_stall_await_awake"); }
void sp_stall_heartbeat(uint64_t *now, uint64_t *answered) { unsupported("sp_stall_heartbeat"); }
int sp_stall_schedule(int32_t *priority, uint64_t *cpu_ns) { unsupported("sp_stall_schedule"); }

// window_facts.h
void sp_facts_free(char *text) { unsupported("sp_facts_free"); }
char *sp_window_facts_finish(void *facts, long orderWindow) { unsupported("sp_window_facts_finish"); }
