#include "host_api_window.h"
#include <stdlib.h>
#include "input_virtual.h"
#include "webview_geometry.h"
#include "window_controls.h"
#include "window_facts.h"
#include "window_fullscreen.h"
#include "window_motion.h"
#include "window_reveal.h"
#include "main_thread.h"

#import <Cocoa/Cocoa.h>

// The native calls of this file run on the main thread (main_thread.h).
void main_sp_window_end_responder_observation(void *observation) {
    hostRunOnMain(^{ sp_window_end_responder_observation(observation); });
}
void main_sp_input_virtual_end_cursor_observation(void *observation) {
    hostRunOnMain(^{ sp_input_virtual_end_cursor_observation(observation); });
}
void main_sp_window_end_sheet_observation(void *observation) {
    hostRunOnMain(^{ sp_window_end_sheet_observation(observation); });
}
double main_windowTitlebarHeight(uintptr_t window) { return ON_MAIN(double, windowTitlebarHeight((void *)window)); }
bool main_windowSetTitlebarHeight(uintptr_t window, double height, char **failure) {
    return ON_MAIN(bool, windowSetTitlebarHeight((void *)window, height, failure));
}
void main_windowControls(uintptr_t window, double *out) { hostRunOnMain(^{ windowControls((void *)window, out); }); }
// The AppKit facts of the window; the host asks the window server for the order of the window with sp_window_facts_finish after its
// main-thread step, so the main thread does not wait for the window server.
void *main_sp_window_facts_begin(uintptr_t window, long *order, char **error) {
    return ON_MAIN(void *, sp_window_facts_begin((void *)window, sp_window_composition((void *)window), order, error));
}
bool main_sp_window_on_screen(uintptr_t window) { return ON_MAIN(bool, sp_window_on_screen((void *)window)); }
long main_sp_window_refresh_rate(uintptr_t window) { return ON_MAIN(long, sp_window_refresh_rate((void *)window)); }
bool main_sp_window_content_size(uintptr_t window, double *out) { return ON_MAIN(bool, sp_window_content_size((void *)window, out)); }
char *main_sp_window_color_space_facts(uintptr_t window) { return ON_MAIN(char *, sp_window_color_space_facts((void *)window)); }
char *main_sp_window_hit(uintptr_t window, double x, double y) {
    return ON_MAIN(char *, sp_window_hit((void *)window, sp_window_composition((void *)window), x, y));
}
bool main_sp_window_move(uintptr_t window, double x, double y) { return ON_MAIN(bool, sp_window_move((void *)window, x, y)); }
bool main_sp_window_raise(uintptr_t window) { return ON_MAIN(bool, sp_window_raise((void *)window)); }
bool main_sp_window_lower(uintptr_t window) { return ON_MAIN(bool, sp_window_lower((void *)window)); }
bool main_sp_window_minimize(uintptr_t window, bool minimized) { return ON_MAIN(bool, sp_window_minimize((void *)window, minimized)); }
char *main_sp_screens(void) { return ON_MAIN(char *, sp_screens()); }
void main_windowResizeInstant(void) { hostRunOnMain(^{ windowResizeInstant(); }); }
bool main_sp_window_reveal_after_load(uintptr_t window, char **error) {
    return ON_MAIN(bool, sp_window_reveal_after_load((void *)window, error));
}
bool main_sp_window_place_new(uintptr_t window, char **error) {
    return ON_MAIN(bool, sp_window_place_new((void *)window, error));
}
void main_sp_window_show(uintptr_t window) { hostRunOnMain(^{ sp_window_show((void *)window); }); }
