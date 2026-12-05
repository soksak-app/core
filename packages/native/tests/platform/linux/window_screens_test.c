// The display list, the refresh rate of the monitor that holds a window and the content size of a window (window_facts.h,
// docs/spec/hosts.md#linux-state). The rate is read at each call from the monitor that holds the window at that time: the check
// gives the CRTC of Xvfb a mode of 75 Hz and then one of 60 Hz through RandR, and moves the window off every monitor. Xvfb gives
// its own mode no dot clock, so a window on its monitor has no rate. The composition window of a GPUI window has the rate of the
// monitor that holds it in root coordinates. Screen coordinates have their origin at the top left of the primary display: the
// check gives the CRTC a mode of a quarter of the screen at (640, 400) of the root window and reads the display list, the frame
// and the pointer of the facts and the move of a window and of a foreign top-level window in screen coordinates. The check
// restores the mode of Xvfb and removes its modes, so the next check of the display finds the monitor of Xvfb.
#include "composition_window.h"
#include "host_api_window.h"
#include "support/event_wait.h"
#include "support/foreign_window.h"
#include "support/main_window.h"
#include "window_facts.h"

#include <X11/Xlib.h>
#include <X11/extensions/Xrandr.h>
#include <gdk/gdkx.h>
#include <json-glib/json-glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { SCREEN_WIDTH = 1280, SCREEN_HEIGHT = 800, H_TOTAL = 1440, V_TOTAL = 823 };

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// The RandR state of the check: a connection of its own, the CRTC and the output of Xvfb and the mode that Xvfb gave the CRTC.
typedef struct {
    Display *display;
    Window root;
    RRCrtc crtc;
    RROutput output;
    RRMode original;
} randr;

static randr randrOpen(void) {
    randr state = {.display = XOpenDisplay(NULL)};
    if (state.display == NULL) {
        fprintf(stderr, "FAIL: the check opens no connection to the X server for RandR\n");
        exit(1);
    }
    state.root = DefaultRootWindow(state.display);
    XRRScreenResources *resources = XRRGetScreenResources(state.display, state.root);
    if (resources == NULL || resources->ncrtc < 1 || resources->noutput < 1) {
        fprintf(stderr, "FAIL: the X server lists no CRTC and no output\n");
        exit(1);
    }
    state.crtc = resources->crtcs[0];
    state.output = resources->outputs[0];
    XRRCrtcInfo *crtc = XRRGetCrtcInfo(state.display, resources, state.crtc);
    state.original = crtc->mode;
    XRRFreeCrtcInfo(crtc);
    XRRFreeScreenResources(resources);
    return state;
}

// Gives the CRTC a mode of the size of the screen whose dot clock makes hertz frames per second, and returns the mode.
static RRMode setRate(randr *state, const char *name, unsigned long hertz) {
    XRRModeInfo info = {.width = SCREEN_WIDTH, .height = SCREEN_HEIGHT, .dotClock = (unsigned long)H_TOTAL * V_TOTAL * hertz,
        .hTotal = H_TOTAL, .vTotal = V_TOTAL, .name = (char *)name, .nameLength = strlen(name)};
    RRMode mode = XRRCreateMode(state->display, state->root, &info);
    XRRAddOutputMode(state->display, state->output, mode);
    XRRScreenResources *resources = XRRGetScreenResources(state->display, state->root);
    Status status = XRRSetCrtcConfig(state->display, resources, state->crtc, CurrentTime, 0, 0, mode, RR_Rotate_0,
        &state->output, 1);
    XRRFreeScreenResources(resources);
    XSync(state->display, False);
    if (status != RRSetConfigSuccess) {
        fprintf(stderr, "FAIL: the X server sets no mode of %lu Hz: status %d\n", hertz, status);
        exit(1);
    }
    return mode;
}

// Gives the CRTC a mode of width × height at (x, y) of the root window, and returns the mode.
static RRMode placeMode(randr *state, const char *name, unsigned int width, unsigned int height, int x, int y) {
    enum { PLACED_H_TOTAL = 800, PLACED_V_TOTAL = 420 };
    XRRModeInfo info = {.width = width, .height = height, .dotClock = (unsigned long)PLACED_H_TOTAL * PLACED_V_TOTAL * 60,
        .hTotal = PLACED_H_TOTAL, .vTotal = PLACED_V_TOTAL, .name = (char *)name, .nameLength = strlen(name)};
    RRMode mode = XRRCreateMode(state->display, state->root, &info);
    XRRAddOutputMode(state->display, state->output, mode);
    XRRScreenResources *resources = XRRGetScreenResources(state->display, state->root);
    Status status = XRRSetCrtcConfig(state->display, resources, state->crtc, CurrentTime, x, y, mode, RR_Rotate_0,
        &state->output, 1);
    XRRFreeScreenResources(resources);
    XSync(state->display, False);
    if (status != RRSetConfigSuccess) {
        fprintf(stderr, "FAIL: the X server places no mode of %u × %u at %d,%d: status %d\n", width, height, x, y, status);
        exit(1);
    }
    return mode;
}

typedef struct {
    int x, y, width, height;
} monitorWait;
static bool monitorIs(void *context) {
    monitorWait *wait = context;
    GdkDisplay *display = gdk_display_get_default();
    if (gdk_display_get_n_monitors(display) != 1) return false;
    GdkRectangle geometry;
    gdk_monitor_get_geometry(gdk_display_get_monitor(display, 0), &geometry);
    return geometry.x == wait->x && geometry.y == wait->y && geometry.width == wait->width && geometry.height == wait->height;
}

// The JSON value of text, which the check frees with the returned parser; ends the check when text is no JSON of the type.
static JsonParser *parsed(char *text, JsonNodeType type, const char *what) {
    JsonParser *parser = json_parser_new();
    if (text == NULL || !json_parser_load_from_data(parser, text, -1, NULL) ||
        json_node_get_node_type(json_parser_get_root(parser)) != type) {
        fprintf(stderr, "FAIL: %s is no JSON of the expected type: %s\n", what, text ? text : "(null)");
        exit(1);
    }
    printf("%s: %s\n", what, text);
    free(text);
    return parser;
}

static void setMode(randr *state, RRMode mode) {
    XRRScreenResources *resources = XRRGetScreenResources(state->display, state->root);
    Status status =
        XRRSetCrtcConfig(state->display, resources, state->crtc, CurrentTime, 0, 0, mode, RR_Rotate_0, &state->output, 1);
    XRRFreeScreenResources(resources);
    XSync(state->display, False);
    if (status != RRSetConfigSuccess) {
        fprintf(stderr, "FAIL: the X server restores no mode: status %d\n", status);
        failures++;
    }
}

static void removeMode(randr *state, RRMode mode) {
    XRRDeleteOutputMode(state->display, state->output, mode);
    XRRDestroyMode(state->display, mode);
    XSync(state->display, False);
}

typedef struct {
    GtkWindow *window;
    long rate;
} rateWait;
static bool rateIs(void *context) {
    rateWait *wait = context;
    return main_sp_window_refresh_rate((uintptr_t)wait->window) == wait->rate;
}

typedef struct {
    GtkWindow *window;
    int x, y;
} positionWait;
static bool positionIs(void *context) {
    positionWait *wait = context;
    int x = 0, y = 0;
    gdk_window_get_position(gtk_widget_get_window(GTK_WIDGET(wait->window)), &x, &y);
    return x == wait->x && y == wait->y;
}

typedef struct {
    GtkWindow *window;
    double width, height;
} sizeWait;
static bool sizeIs(void *context) {
    sizeWait *wait = context;
    double size[2] = {0, 0};
    return main_sp_window_content_size((uintptr_t)wait->window, size) && size[0] == wait->width && size[1] == wait->height;
}

static bool mapped(void *window) { return gtk_widget_get_mapped(window); }

static bool memberIs(JsonObject *object, const char *name, gint64 value) {
    return json_object_has_member(object, name) && json_object_get_int_member(object, name) == value;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    randr state = randrOpen();

    // The display list holds the one monitor of Xvfb with its scale and its work area, which is the monitor without a window
    // manager that declares a work area.
    char *screens = main_sp_screens();
    JsonParser *parser = json_parser_new();
    if (screens == NULL || !json_parser_load_from_data(parser, screens, -1, NULL) ||
        !JSON_NODE_HOLDS_ARRAY(json_parser_get_root(parser))) {
        fprintf(stderr, "FAIL: the display list is no JSON array: %s\n", screens ? screens : "(null)");
        return 1;
    }
    printf("screens: %s\n", screens);
    free(screens);
    JsonArray *list = json_node_get_array(json_parser_get_root(parser));
    JsonObject *screen = json_array_get_length(list) == 1 ? json_array_get_object_element(list, 0) : NULL;
    check(screen != NULL && memberIs(screen, "x", 0) && memberIs(screen, "y", 0) && memberIs(screen, "width", SCREEN_WIDTH) &&
              memberIs(screen, "height", SCREEN_HEIGHT) && memberIs(screen, "scale", 1),
          "the display list holds the monitor of Xvfb with its frame and its scale");
    JsonObject *visible = screen != NULL ? json_object_get_object_member(screen, "visible") : NULL;
    check(visible != NULL && memberIs(visible, "x", 0) && memberIs(visible, "y", 0) && memberIs(visible, "width", SCREEN_WIDTH) &&
              memberIs(visible, "height", SCREEN_HEIGHT),
          "the visible area of the monitor is its frame without a declared work area");
    g_object_unref(parser);

    mainWindow paged = mainWindowCreate(100, 50, 320, 240, "<body style=\"margin:0;background:#00ff00\"></body>");
    double size[2] = {0, 0};
    check(!main_sp_window_content_size((uintptr_t)paged.window, size), "a window that is not realized has no content size");
    check(main_sp_window_refresh_rate((uintptr_t)paged.window) == 0, "a window that is not realized has no refresh rate");
    gtk_widget_show(GTK_WIDGET(paged.window));
    eventWait("the window is mapped", mapped, paged.window);

    sizeWait sized = {paged.window, 320, 240};
    eventWait("the content size is the size of the window", sizeIs, &sized);
    check(true, "the content size is the size of the window");
    gtk_window_resize(paged.window, 400, 300);
    sized = (sizeWait){paged.window, 400, 300};
    eventWait("the content size follows a resize of the window", sizeIs, &sized);
    check(true, "the content size follows a resize of the window");

    check(main_sp_window_refresh_rate((uintptr_t)paged.window) == 0,
          "a window on a monitor whose mode has no dot clock has no refresh rate");
    RRMode fast = setRate(&state, "soksak-75hz", 75);
    rateWait rate = {paged.window, 75};
    eventWait("the refresh rate is the rate of the mode of 75 Hz", rateIs, &rate);
    check(true, "the refresh rate is the rate of the mode of the monitor that holds the window");
    RRMode slow = setRate(&state, "soksak-60hz", 60);
    rate.rate = 60;
    eventWait("the refresh rate follows the mode of 60 Hz", rateIs, &rate);
    check(true, "the refresh rate follows a change of the mode of the monitor");

    // A window that no monitor holds has no refresh rate.
    gtk_window_move(paged.window, SCREEN_WIDTH + 100, SCREEN_HEIGHT + 100);
    positionWait away = {paged.window, SCREEN_WIDTH + 100, SCREEN_HEIGHT + 100};
    eventWait("the window lies outside every monitor", positionIs, &away);
    check(main_sp_window_refresh_rate((uintptr_t)paged.window) == 0, "a window that no monitor holds has no refresh rate");
    gtk_window_move(paged.window, 100, 50);
    positionWait back = {paged.window, 100, 50};
    eventWait("the window lies on the monitor again", positionIs, &back);
    check(main_sp_window_refresh_rate((uintptr_t)paged.window) == 60, "the window on the monitor again has its refresh rate");

    // A container window reads the size and the monitor of its top-level window.
    Display *framework = XOpenDisplay(NULL);
    Window top = XCreateSimpleWindow(framework, DefaultRootWindow(framework), 10, 20, 640, 480, 0, 0, 0);
    XMapWindow(framework, top);
    XSync(framework, False);
    mainWindow contained = mainWindowCreate(40, 30, 320, 240, "<body style=\"margin:0;background:#0000ff\"></body>");
    foreignContainer(contained.window, top, 40, 30, 320, 240);
    check(main_sp_window_content_size((uintptr_t)contained.window, size) && size[0] == 640 && size[1] == 480,
          "the content size of a window in a foreign top-level window is the size of the top-level window");
    check(main_sp_window_refresh_rate((uintptr_t)contained.window) == 60,
          "a window in a foreign top-level window has the refresh rate of the monitor of the top-level window");
    XMoveWindow(framework, top, SCREEN_WIDTH + 100, 0);
    XSync(framework, False);
    check(main_sp_window_refresh_rate((uintptr_t)contained.window) == 0,
          "a window in a foreign top-level window that no monitor holds has no refresh rate");

    // The composition window of a GPUI window reads the monitor that holds it in root coordinates: GDK keeps the position of its
    // GdkWindow relative to the GPUI window, its X parent.
    Window gpuiTop = XCreateSimpleWindow(framework, DefaultRootWindow(framework), SCREEN_WIDTH + 100, 0, 320, 240, 0, 0, 0);
    Window gpuiProxy = XCreateWindow(framework, gpuiTop, -1, -1, 1, 1, 0, 0, InputOnly, CopyFromParent, 0, NULL);
    XMapWindow(framework, gpuiProxy);
    XMapWindow(framework, gpuiTop);
    XSync(framework, False);
    char *failure = NULL;
    GtkWindow *composition = sp_composition_window_create(gpuiTop, gpuiProxy, &failure);
    if (composition == NULL) {
        fprintf(stderr, "FAIL: the composition window is not created: %s\n", failure != NULL ? failure : "(no reason)");
        return 1;
    }
    check(main_sp_window_refresh_rate((uintptr_t)composition) == 0,
          "the composition window of a GPUI window that no monitor holds has no refresh rate");
    XMoveWindow(framework, gpuiTop, 100, 50);
    XSync(framework, False);
    check(main_sp_window_refresh_rate((uintptr_t)composition) == 60,
          "the composition window of a GPUI window on the monitor has the refresh rate of the monitor");
    gtk_widget_destroy(GTK_WIDGET(composition));
    XSync(GDK_DISPLAY_XDISPLAY(gdk_display_get_default()), False);
    XDestroyWindow(framework, gpuiTop);
    XSync(framework, False);

    // The primary display, the one monitor, at (640, 400) of the root window.
    RRMode quarter = placeMode(&state, "soksak-quarter", 640, 400, 640, 400);
    monitorWait placed = {640, 400, 640, 400};
    eventWait("GDK reads the monitor at 640,400 of the root window", monitorIs, &placed);
    parser = parsed(main_sp_screens(), JSON_NODE_ARRAY, "screens at 640,400");
    list = json_node_get_array(json_parser_get_root(parser));
    screen = json_array_get_length(list) == 1 ? json_array_get_object_element(list, 0) : NULL;
    visible = screen != NULL ? json_object_get_object_member(screen, "visible") : NULL;
    check(screen != NULL && memberIs(screen, "x", 0) && memberIs(screen, "y", 0) && memberIs(screen, "width", 640) &&
              memberIs(screen, "height", 400) && visible != NULL && memberIs(visible, "x", 0) && memberIs(visible, "y", 0),
          "the primary display lies at the origin of the screen coordinates");
    g_object_unref(parser);
    gtk_window_move(paged.window, 700, 450);
    positionWait inside = {paged.window, 700, 450};
    eventWait("the window lies at 700,450 of the root window", positionIs, &inside);
    XWarpPointer(state.display, None, state.root, 0, 0, 0, 0, 900, 600);
    XSync(state.display, False);
    parser = parsed(sp_window_facts(paged.window, gtk_bin_get_child(GTK_BIN(paged.window))), JSON_NODE_OBJECT, "facts at 640,400");
    JsonObject *facts = json_node_get_object(json_parser_get_root(parser));
    JsonObject *frame = json_object_get_object_member(facts, "frame");
    JsonObject *pointer = json_object_get_object_member(facts, "pointer");
    check(memberIs(frame, "x", 60) && memberIs(frame, "y", 50), "the frame of the facts is in screen coordinates");
    check(memberIs(pointer, "x", 260) && memberIs(pointer, "y", 200), "the pointer of the facts is in screen coordinates");
    g_object_unref(parser);
    check(main_sp_window_move((uintptr_t)paged.window, 10, 20), "a window moves to a point in screen coordinates");
    positionWait moved = {paged.window, 650, 420};
    eventWait("the moved window lies at 650,420 of the root window", positionIs, &moved);
    check(true, "the move places the window at the point of the screen coordinates");
    check(main_sp_window_move((uintptr_t)contained.window, 30, 40), "a foreign top-level window moves to a point in screen coordinates");
    XWindowAttributes attributes;
    XSync(framework, False);
    check(XGetWindowAttributes(framework, top, &attributes) && attributes.x == 670 && attributes.y == 440,
          "the move places the foreign top-level window at the point of the screen coordinates");

    setMode(&state, state.original);
    removeMode(&state, fast);
    removeMode(&state, slow);
    removeMode(&state, quarter);
    XCloseDisplay(state.display);
    foreignContainerEnd(contained.window);
    mainWindowEnd();
    XDestroyWindow(framework, top);
    XCloseDisplay(framework);
    return failures ? 1 : 0;
}
