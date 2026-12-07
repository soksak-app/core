// Creates GdkEvent values in the process and gives them to the widgets of a window through gtk_main_do_event
// (docs/spec/hosts.md#x11-display): the input reaches the page of a WebKitGTK web view as a person's input does, and its page
// events are trusted. No event goes to the X server: the real pointer and the focus of the X server stay where a person left them,
// the window may be covered, and the application needs no activation.
//
// A pointer event goes to the deepest shown GdkWindow of the toplevel at its point, as GDK routes the event of a person; a drag
// and a release go to the GdkWindow of the press of their pointer and button, as the implicit grab of the X server routes a
// person's gesture. A key goes to the toplevel, which GTK gives to its focus widget, after the window became active: in an
// application that is not really active the window becomes the virtual key window (input_virtual.h).
#define _GNU_SOURCE
#include "input_inject.h"

#include <X11/extensions/XInput2.h>
#include <gdk/gdkx.h>
#include <gtk/gtk.h>
#include <json-glib/json-glib.h>
#include <math.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <webkit2/webkit2.h>

#include "application_log.h"
#include "composition_window.h"
#include "image_region_linux.h"
#include "input_inject_linux.h"
#include "input_press_context.h"
#include "input_virtual.h"
#include "surface_layout_linux.h"
#include "webview_geometry.h"
#include "webview_input.h"
#include "webview_input_method.h"
#include "window_facts.h"
#include "window_facts_linux.h"
#include "window_keyboard.h"
#include "window_reveal.h"

static bool onMainThread(void) { return gettid() == getpid(); }

typedef struct pointerState pointerState;

// The open press of one button of a pointer. The close of its window ends it (docs/spec/exposure.md#methods).
typedef struct {
    pointerState *pointer;
    int button;
    GtkWindow *window;
    gulong windowDestroyed;
    GdkWindow *target; // the GdkWindow of the press, which receives the drags and the release
    GtkWidget *page;   // the web view that contains the widget of the target, or that widget: what hears the gesture
    double windowX, windowY; // the toplevel point of the last delivered press or drag
} pressState;

// One named pointer. Pointers are created at their first input and live as long as the process.
struct pointerState {
    char *name;
    pressState *presses[2];
    // The message of the input of a person that ended the gesture of each button, which the next drag or release of that button
    // answers once; NULL when no input of a person ended it. A delivered press of the button forgets it.
    char *interruptions[2];
};

static GHashTable *pointers;

static pointerState *pointerNamed(const char *name) {
    size_t length = name ? strlen(name) : 0;
    if (length == 0 || length > SP_INPUT_POINTER_NAME_MAX) return NULL;
    for (size_t index = 0; index < length; index++) {
        char c = name[index];
        if (!((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '-')) return NULL;
    }
    if (!pointers) pointers = g_hash_table_new(g_str_hash, g_str_equal);
    pointerState *pointer = g_hash_table_lookup(pointers, name);
    if (!pointer) {
        pointer = g_new0(pointerState, 1);
        pointer->name = g_strdup(name);
        g_hash_table_insert(pointers, pointer->name, pointer);
    }
    return pointer;
}

static unsigned long pointerButtons(pointerState *pointer) {
    unsigned long buttons = 0;
    for (int button = 0; button < 2; button++) if (pointer->presses[button]) buttons |= 1ul << button;
    return buttons;
}

unsigned long sp_input_pointer_buttons(const char *name) {
    if (!onMainThread()) return 0;
    pointerState *pointer = pointerNamed(name);
    return pointer ? pointerButtons(pointer) : 0;
}

// The buttons that the X server reports for the client pointer: bit 0 left (X button 1), bit 1 right (X button 3), bit 2 middle
// (X button 2) and from bit 3 the buttons from 8 up, in the order of +[NSEvent pressedMouseButtons]. Buttons 4 to 7 of X are the
// steps of a scroll wheel.
unsigned long sp_input_physical_buttons(void) {
    GdkDisplay *display = gdk_display_get_default();
    if (!display || !GDK_IS_X11_DISPLAY(display)) return 0;
    Display *xdisplay = gdk_x11_display_get_xdisplay(display);
    int device = 0;
    if (!XIGetClientPointer(xdisplay, None, &device)) return 0;
    Window root, child;
    double rootX, rootY, windowX, windowY;
    XIButtonState state = {0};
    XIModifierState modifiers;
    XIGroupState group;
    gdk_x11_display_error_trap_push(display);
    Bool found = XIQueryPointer(xdisplay, device, DefaultRootWindow(xdisplay), &root, &child, &rootX, &rootY, &windowX, &windowY,
        &state, &modifiers, &group);
    gdk_x11_display_error_trap_pop_ignored(display);
    unsigned long mask = 0;
    if (found) {
        for (int button = 1; button < state.mask_len * 8; button++) {
            if (!XIMaskIsSet(state.mask, button)) continue;
            if (button == 1) mask |= 1;
            else if (button == 3) mask |= 2;
            else if (button == 2) mask |= 4;
            else if (button >= 8) mask |= 1ul << (button - 5);
        }
    }
    XFree(state.mask);
    return mask;
}

unsigned long sp_input_person_buttons(void) { return sp_input_virtual_any() ? 0 : sp_input_physical_buttons(); }

// The top left of the content of window in the coordinates of its GdkWindow, which the toplevel coordinates of this file are. The
// content of a window of GDK is the child of the window, which a framework fills with its widgets; a decoration that GTK draws in
// the window lies outside it. The content of a composition window is its GPUI window (sp_window_foreign_top), as in the window
// facts (window_facts.h), which holds the composition window at its top left, so its origin is the origin of the GdkWindow.
// Returns false and sets *failure (freed with free) when the window has no content.
bool sp_input_content_origin(GtkWindow *window, int *x, int *y, char **failure) {
    uint32_t top = 0;
    if (!sp_window_foreign_top(window, &top, failure)) return false;
    if (top != 0) {
        *x = 0;
        *y = 0;
        return true;
    }
    GtkWidget *child = gtk_bin_get_child(GTK_BIN(window));
    if (!child || !gtk_widget_translate_coordinates(child, GTK_WIDGET(window), 0, 0, x, y)) {
        *failure = strdup("the window has no content");
        return false;
    }
    return true;
}

// The deepest shown GdkWindow under window at the point x, y of window, with the point in its coordinates. GDK keeps the children
// of a window from the top one down, and routes an event of a person in the same way: a child holds the point only in its input
// region, and a child that passes the pointer through (gdk_window_set_pass_through) holds it only when a window inside it does, as
// the container and the surface hosts of a window composition do (webview_geometry.h).
GdkWindow *sp_input_window_at(GdkWindow *window, double x, double y, double *localX, double *localY) {
    GList *children = gdk_window_get_children(window);
    GdkWindow *found = NULL;
    for (GList *item = children; item && !found; item = item->next) {
        GdkWindow *child = item->data;
        if (!gdk_window_is_visible(child)) continue;
        int childX, childY;
        gdk_window_get_position(child, &childX, &childY);
        if (x < childX || y < childY || x >= childX + gdk_window_get_width(child) || y >= childY + gdk_window_get_height(child)) {
            continue;
        }
        if (!sp_window_input_holds(child, (int)floor(x - childX), (int)floor(y - childY))) continue;
        found = sp_input_window_at(child, x - childX, y - childY, localX, localY);
        if (found == child && gdk_window_get_pass_through(child)) found = NULL;
    }
    g_list_free(children);
    if (found) return found;
    *localX = x;
    *localY = y;
    return window;
}

// The point x, y of the toplevel GdkWindow top in the coordinates of its descendant window.
static void pointIn(GdkWindow *window, GdkWindow *top, double x, double y, double *localX, double *localY) {
    for (GdkWindow *step = window; step && step != top; step = gdk_window_get_parent(step)) {
        int stepX, stepY;
        gdk_window_get_position(step, &stepX, &stepY);
        x -= stepX;
        y -= stepY;
    }
    *localX = x;
    *localY = y;
}

static GtkWidget *widgetOf(GdkWindow *window) {
    gpointer widget = NULL;
    gdk_window_get_user_data(window, &widget);
    return GTK_IS_WIDGET(widget) ? widget : NULL;
}

// The web view that contains widget, or widget: the page whose gesture a press on it is.
static GtkWidget *pageOf(GtkWidget *widget) {
    for (GtkWidget *step = widget; step; step = gtk_widget_get_parent(step)) {
        if (WEBKIT_IS_WEB_VIEW(step)) return step;
    }
    return widget;
}

static WebKitWebView *webViewOf(GtkWidget *widget) {
    GtkWidget *page = widget ? pageOf(widget) : NULL;
    return page && WEBKIT_IS_WEB_VIEW(page) ? WEBKIT_WEB_VIEW(page) : NULL;
}

// The time of an event that the library makes for target: the current time of the X server, which GTK compares with the times
// of the events of the X server, as for a double click, and which a clock of the process need not match. gdk_x11_get_server_time
// reads it from the PropertyNotify of a property change on a window that selects property changes, which GDK selects on each of
// its top-level windows, as GTK reads it for the activation of a window.
static guint32 eventTime(GdkWindow *target) { return gdk_x11_get_server_time(gdk_window_get_toplevel(target)); }

static GdkDevice *seatDevice(GdkWindow *window, bool keyboard) {
    GdkSeat *seat = gdk_display_get_default_seat(gdk_window_get_display(window));
    if (!seat) return NULL;
    return keyboard ? gdk_seat_get_keyboard(seat) : gdk_seat_get_pointer(seat);
}

// Sets the device, the root point and the time of an event made for target at the point x, y of target.
static void placeEvent(GdkEvent *event, GdkWindow *target, double x, double y, double *rootX, double *rootY) {
    int originX = 0, originY = 0;
    gdk_window_get_origin(target, &originX, &originY);
    *rootX = originX + x;
    *rootY = originY + y;
    GdkDevice *device = seatDevice(target, false);
    if (device) {
        gdk_event_set_device(event, device);
        gdk_event_set_source_device(event, device);
    }
}

static guint stateOfButtons(unsigned long buttons) {
    guint state = 0;
    if (buttons & 1) state |= GDK_BUTTON1_MASK;
    if (buttons & 2) state |= GDK_BUTTON3_MASK;
    return state;
}

static guint xButton(int button) { return button == 1 ? 3 : 1; }

GdkEvent *sp_input_button_event(GdkEventType type, GdkWindow *target, double x, double y, int button, unsigned long buttons) {
    GdkEvent *event = gdk_event_new(type);
    event->button.window = g_object_ref(target);
    event->button.time = eventTime(target);
    event->button.x = x;
    event->button.y = y;
    event->button.button = xButton(button);
    event->button.state = stateOfButtons(buttons);
    placeEvent(event, target, x, y, &event->button.x_root, &event->button.y_root);
    return event;
}

static void deliverButton(GdkEventType type, GdkWindow *target, double x, double y, int button, unsigned long buttons) {
    GdkEvent *event = sp_input_button_event(type, target, x, y, button, buttons);
    sp_input_virtual_deliver(event);
    gdk_event_free(event);
}

GdkEvent *sp_input_motion_event(GdkWindow *target, double x, double y, unsigned long buttons) {
    GdkEvent *event = gdk_event_new(GDK_MOTION_NOTIFY);
    event->motion.window = g_object_ref(target);
    event->motion.time = eventTime(target);
    event->motion.x = x;
    event->motion.y = y;
    event->motion.state = stateOfButtons(buttons);
    placeEvent(event, target, x, y, &event->motion.x_root, &event->motion.y_root);
    return event;
}

static void deliverMotion(GdkWindow *target, double x, double y, unsigned long buttons) {
    GdkEvent *event = sp_input_motion_event(target, x, y, buttons);
    sp_input_virtual_deliver(event);
    gdk_event_free(event);
}

static void deliverCrossing(GdkEventType type, GdkWindow *target, double x, double y) {
    GdkEvent *event = gdk_event_new(type);
    event->crossing.window = g_object_ref(target);
    event->crossing.time = eventTime(target);
    event->crossing.x = x;
    event->crossing.y = y;
    event->crossing.mode = GDK_CROSSING_NORMAL;
    event->crossing.detail = GDK_NOTIFY_NONLINEAR;
    placeEvent(event, target, x, y, &event->crossing.x_root, &event->crossing.y_root);
    sp_input_virtual_deliver(event);
    gdk_event_free(event);
}

// GTK and WebKitGTK scroll an area by a smooth delta in units of its scroll step, which grows with the size of the area: a unit
// is pow(size, 2/3) pixels of the axis, as GtkScrolledWindow and Scrollbar::pixelsPerLineStep of WebKitGTK compute it, whole
// pixels in WebKitGTK (a unit measured 44 pixels for a web view 300 pixels high and 78 for one 700 pixels high, and
// tests/platform/linux/input_inject_test.c moves the document of both by the pixels of the delta). A delta in pixels is given in the units of the area of the widget at the point, so the document of a web
// view moves by the pixels; a nested scroll area of the document moves by its own unit per unit of the web view.
static double scrollUnit(int size) {
    double unit = floor(pow(size, 2.0 / 3.0));
    return unit >= 1 ? unit : 1;
}

GdkEvent *sp_input_scroll_event(GdkWindow *target, double x, double y, double deltaX, double deltaY) {
    GtkWidget *widget = widgetOf(target);
    GtkWidget *area = widget ? pageOf(widget) : NULL;
    int width = area ? gtk_widget_get_allocated_width(area) : gdk_window_get_width(target);
    int height = area ? gtk_widget_get_allocated_height(area) : gdk_window_get_height(target);
    GdkEvent *event = gdk_event_new(GDK_SCROLL);
    event->scroll.window = g_object_ref(target);
    event->scroll.time = eventTime(target);
    event->scroll.x = x;
    event->scroll.y = y;
    event->scroll.direction = GDK_SCROLL_SMOOTH;
    event->scroll.delta_x = deltaX / scrollUnit(width);
    event->scroll.delta_y = deltaY / scrollUnit(height);
    placeEvent(event, target, x, y, &event->scroll.x_root, &event->scroll.y_root);
    return event;
}

static void deliverScroll(GdkWindow *target, double x, double y, double deltaX, double deltaY) {
    GdkEvent *event = sp_input_scroll_event(target, x, y, deltaX, deltaY);
    sp_input_virtual_deliver(event);
    gdk_event_free(event);
}

#define HOVER_KEY "sp-input-hover"

// Moves the hover of window to the GdkWindow at the toplevel point x, y: the GdkWindow that the hover leaves hears the leave,
// the one it enters hears the enter, and the one at the point hears the move, as GDK delivers the move of a person.
static void moveTo(GtkWindow *window, GdkWindow *top, double x, double y) {
    double localX, localY;
    GdkWindow *target = sp_input_window_at(top, x, y, &localX, &localY);
    GdkWindow *previous = g_object_get_data(G_OBJECT(window), HOVER_KEY);
    if (previous != target) {
        if (previous && !gdk_window_is_destroyed(previous)) {
            double previousX, previousY;
            pointIn(previous, top, x, y, &previousX, &previousY);
            deliverCrossing(GDK_LEAVE_NOTIFY, previous, previousX, previousY);
        }
        g_object_set_data_full(G_OBJECT(window), HOVER_KEY, g_object_ref(target), g_object_unref);
        deliverCrossing(GDK_ENTER_NOTIFY, target, localX, localY);
    }
    deliverMotion(target, localX, localY, 0);
}

static void observePersonInput(void);

static void endPress(pressState *press) {
    if (!press) return;
    press->pointer->presses[press->button] = NULL;
    g_signal_handler_disconnect(press->window, press->windowDestroyed);
    g_object_unref(press->target);
    g_object_unref(press->page);
    g_free(press);
}

static void pressWindowDestroyed(GtkWidget *widget, pressState *press) {
    (void)widget;
    sp_log_info("input inject", "an open press of a window that closed is ended");
    endPress(press);
}

static pressState *openPress(pointerState *pointer, int button, GtkWindow *window, GdkWindow *target, GtkWidget *page, double x,
    double y) {
    pressState *press = g_new0(pressState, 1);
    press->pointer = pointer;
    press->button = button;
    press->window = window;
    press->target = g_object_ref(target);
    press->page = g_object_ref(page);
    press->windowX = x;
    press->windowY = y;
    press->windowDestroyed = g_signal_connect(window, "destroy", G_CALLBACK(pressWindowDestroyed), press);
    pointer->presses[button] = press;
    g_clear_pointer(&pointer->interruptions[button], g_free);
    return press;
}

bool sp_input_press_open(GtkWindow *window, int button) {
    // silent: a process that has not pointed yet holds no press, which is the answer.
    if (!pointers || button < 0 || button > 1) return false;
    GHashTableIter iterator;
    gpointer key, value;
    g_hash_table_iter_init(&iterator, pointers);
    while (g_hash_table_iter_next(&iterator, &key, &value)) {
        pressState *press = ((pointerState *)value)->presses[button];
        if (press && press->window == window) return true;
    }
    return false;
}

// The first open press of a pointer other than pointer in window, or on page when page is not NULL.
static pressState *otherPress(pointerState *pointer, GtkWindow *window, GtkWidget *page) {
    if (!pointers) return NULL;
    GHashTableIter iterator;
    gpointer key, value;
    g_hash_table_iter_init(&iterator, pointers);
    while (g_hash_table_iter_next(&iterator, &key, &value)) {
        pointerState *other = value;
        if (other == pointer) continue;
        for (int button = 0; button < 2; button++) {
            pressState *press = other->presses[button];
            if (press && press->window == window && (!page || press->page == page)) return press;
        }
    }
    return NULL;
}

typedef struct {
    unsigned long buttons;
    const char *holder;
    char *why;
} heldState;

static void setWhy(heldState *held, char *why) {
    g_free(held->why);
    held->why = why;
}

bool sp_input_window_shown(GtkWindow *window) {
    GtkWidget *widget = GTK_WIDGET(window);
    GdkWindow *surface = gtk_widget_get_window(widget);
    return gtk_widget_get_mapped(widget) && surface && !(gdk_window_get_state(surface) & GDK_WINDOW_STATE_ICONIFIED);
}

// The target of an input of pointer: for a drag and a release the GdkWindow of the press of the pointer and button, otherwise the
// GdkWindow at the toplevel point, or NULL for a point outside top, where GDK routes no input of a person to the window. The point of the target is written to localX, localY.
static GdkWindow *pointerTarget(pointerState *pointer, GdkWindow *top, double x, double y, int phase, int button, double *localX,
    double *localY) {
    if (phase == 2 || phase == 3) {
        pressState *press = pointer->presses[button];
        if (!press) return NULL;
        pointIn(press->target, top, x, y, localX, localY);
        return press->target;
    }
    if (x < 0 || y < 0 || x >= gdk_window_get_width(top) || y >= gdk_window_get_height(top)) return NULL;
    return sp_input_window_at(top, x, y, localX, localY);
}

// Delivers an input of pointer to window at the point x, y of its content.
static sp_input_result deliverPointer(pointerState *pointer, GtkWindow *window, double x, double y, int phase, int button,
    double deltaX, double deltaY, int clicks, heldState *held) {
    GdkWindow *top = gtk_widget_get_window(GTK_WIDGET(window));
    if (!top || (phase != 4 && !sp_input_window_shown(window))) {
        setWhy(held, g_strdup("the window is not shown"));
        return SP_INPUT_REJECTED;
    }
    int originX, originY;
    char *failure = NULL;
    if (!sp_input_content_origin(window, &originX, &originY, &failure)) {
        setWhy(held, g_strdup(failure));
        free(failure);
        return SP_INPUT_REJECTED;
    }
    double windowX = originX + x, windowY = originY + y;
    double localX, localY;
    if (phase == 0) {
        pressState *other = otherPress(pointer, window, NULL);
        if (other) {
            held->holder = other->pointer->name;
            setWhy(held, g_strdup("a window has one hover position, and another pointer holds a press in the window"));
            return SP_INPUT_POINTER_HELD;
        }
        moveTo(window, top, windowX, windowY);
        return SP_INPUT_DELIVERED;
    }
    if (phase == 4) {
        GdkWindow *target = pointerTarget(pointer, top, windowX, windowY, phase, button, &localX, &localY);
        if (!target) {
            setWhy(held, g_strdup("no widget at the point"));
            return SP_INPUT_REJECTED;
        }
        deliverScroll(target, localX, localY, deltaX, deltaY);
        return SP_INPUT_DELIVERED;
    }
    if (phase != 1 && phase != 2 && phase != 3) {
        setWhy(held, g_strdup("unknown phase"));
        return SP_INPUT_REJECTED;
    }
    if ((phase == 2 || phase == 3) && !pointer->presses[button] && pointer->interruptions[button]) {
        setWhy(held, pointer->interruptions[button]);
        pointer->interruptions[button] = NULL;
        return SP_INPUT_INTERRUPTED;
    }
    if ((phase == 2 || phase == 3) && pointer->presses[button] && pointer->presses[button]->window != window) {
        setWhy(held, g_strdup("no open press of the pointer and button in the window"));
        return SP_INPUT_REJECTED;
    }
    GdkWindow *target = pointerTarget(pointer, top, windowX, windowY, phase, button, &localX, &localY);
    if (!target) {
        setWhy(held, g_strdup(phase == 1 ? "no widget at the point" : "no open press of the pointer and button in the window"));
        return SP_INPUT_REJECTED;
    }
    GtkWidget *widget = widgetOf(target);
    if (!widget) {
        setWhy(held, g_strdup("no widget at the point"));
        return SP_INPUT_REJECTED;
    }
    // A person who holds a button while the application is really active holds it in this application, where the person comes
    // first, so the press or release is refused; a button that a person holds while another application has the focus belongs to
    // that application and changes no delivery.
    unsigned long personButtons = sp_input_person_buttons();
    if ((phase == 1 || phase == 3) && personButtons != 0 && sp_input_virtual_real_active()) {
        held->buttons = personButtons;
        setWhy(held, g_strdup("the X server reports a pressed mouse button"));
        return SP_INPUT_BUTTON_HELD;
    }
    if ((phase == 1 || phase == 3) && (clicks < 1 || clicks > SP_INPUT_CLICKS_MAX)) {
        setWhy(held, g_strdup("the click count is out of range"));
        return SP_INPUT_REJECTED;
    }
    if (phase == 1) {
        if (pointer->presses[button]) {
            setWhy(held, g_strdup("a press of this button of the pointer is still open"));
            return SP_INPUT_PRESS_OPEN;
        }
        GtkWidget *page = pageOf(widget);
        pressState *other = otherPress(pointer, window, page);
        if (other) {
            held->holder = other->pointer->name;
            setWhy(held, g_strdup("another pointer holds a press on the page"));
            return SP_INPUT_POINTER_HELD;
        }
        observePersonInput();
        // A person moves to the point before the press. The window has one hover position, which a press of another pointer in
        // the window holds.
        if (!otherPress(pointer, window, NULL)) moveTo(window, top, windowX, windowY);
        unsigned long before = pointerButtons(pointer);
        bool firstLeft = button == 0 && !sp_input_press_open(window, 0);
        openPress(pointer, button, window, target, page, windowX, windowY);
        // GDK gives the second and the third press of a person's double and triple click their own event types, from which
        // WebKitGTK takes the click count of the page event.
        GdkEventType type = clicks == 3 ? GDK_3BUTTON_PRESS : clicks == 2 ? GDK_2BUTTON_PRESS : GDK_BUTTON_PRESS;
        // A press ends the open layout transactions and then the wait of the keys of the window for the decision of the workbench,
        // and the keys go before it (window_keyboard.c).
        sp_surface_layout_end_by_input();
        sp_window_keys_pressed(window);
        // The first left press of the pointers in the window passes to its widgets, as the press of a person does (window_keyboard.h).
        if (firstLeft) sp_window_pointer_passing(window, true, target);
        deliverButton(type, target, localX, localY, button, before);
        return SP_INPUT_DELIVERED;
    }
    pressState *press = pointer->presses[button];
    if (phase == 2) {
        deliverMotion(target, localX, localY, pointerButtons(pointer));
        press->windowX = windowX;
        press->windowY = windowY;
        return SP_INPUT_DELIVERED;
    }
    unsigned long buttons = pointerButtons(pointer);
    GdkWindow *kept = g_object_ref(target);
    endPress(press);
    if (button == 0 && !sp_input_press_open(window, 0)) sp_window_pointer_passing(window, false, kept);
    deliverButton(GDK_BUTTON_RELEASE, kept, localX, localY, button, buttons);
    g_object_unref(kept);
    // The keyboard move that waits for the release of the left press runs before the delivery returns (window_keyboard.h).
    if (button == 0) sp_window_press_released(window, false);
    return SP_INPUT_DELIVERED;
}

static sp_input_result pointerInput(pointerState *pointer, void *handle, double x, double y, int phase, int button, double deltaX,
    double deltaY, int clicks, heldState *held) {
    if (!onMainThread() || !GTK_IS_WINDOW(handle)) {
        setWhy(held, g_strdup("no window or not the main thread"));
        return SP_INPUT_REJECTED;
    }
    if (!pointer) {
        setWhy(held, g_strdup("the pointer name is not 1 to 32 characters of a-z, 0-9 and -"));
        return SP_INPUT_REJECTED;
    }
    if (button != 0 && button != 1) {
        setWhy(held, g_strdup("the button is not left or right"));
        return SP_INPUT_REJECTED;
    }
    return deliverPointer(pointer, GTK_WINDOW(handle), x, y, phase, button, deltaX, deltaY, clicks, held);
}

static const char *resultName(sp_input_result result) {
    switch (result) {
        case SP_INPUT_DELIVERED: return "delivered";
        case SP_INPUT_REJECTED: return "rejected";
        case SP_INPUT_INACTIVE: return "inactive";
        case SP_INPUT_UNRECEIVED: return "unreceived";
        case SP_INPUT_BUTTON_HELD: return "button held";
        case SP_INPUT_PRESS_OPEN: return "press open";
        case SP_INPUT_POINTER_HELD: return "pointer held";
        case SP_INPUT_RESIZE_EDGE: return "resize edge";
        case SP_INPUT_INTERRUPTED: return "interrupted";
    }
    return "unknown";
}

// Appends text to record as a JSON string, escaped by json-glib, or null when text is NULL.
static void appendString(GString *record, const char *text) {
    if (!text) {
        g_string_append(record, "null");
        return;
    }
    JsonNode *node = json_node_init_string(json_node_alloc(), text);
    char *json = json_to_string(node, FALSE);
    g_string_append(record, json);
    g_free(json);
    json_node_unref(node);
}

// Appends value to record in the shortest form of %g, as the record of macOS writes a number, with the decimal point of the C
// locale, which the locale that GTK sets does not change.
static void appendNumber(GString *record, double value) {
    char text[G_ASCII_DTOSTR_BUF_SIZE];
    g_string_append(record, g_ascii_formatd(text, sizeof text, "%g", value));
}

// Records one pointer input with its pointer, arguments, result, the reason of its result and the pointer whose press refused it,
// as the record `input inject` of kind pointer that the library writes on macOS (docs/spec/diagnostics.md). Every path by which the
// caller receives the result of a pointer input writes it. A refused input is an error that the caller receives, so its record is
// an error; a delivered input and one that its document did not receive are info, and logUnreceived writes the views of the
// second as an error.
static void logPointer(pointerState *pointer, double x, double y, int phase, int button, double deltaX, double deltaY, int clicks,
    sp_input_result result, const char *why, const char *holder) {
    GString *record = g_string_new("{\"kind\":\"pointer\",\"pointer\":");
    appendString(record, pointer ? pointer->name : NULL);
    g_string_append(record, ",\"x\":");
    appendNumber(record, x);
    g_string_append(record, ",\"y\":");
    appendNumber(record, y);
    g_string_append_printf(record, ",\"phase\":%d,\"button\":%d,\"deltaX\":", phase, button);
    appendNumber(record, deltaX);
    g_string_append(record, ",\"deltaY\":");
    appendNumber(record, deltaY);
    g_string_append_printf(record, ",\"clicks\":%d,\"result\":\"%s\",\"reason\":", clicks, resultName(result));
    appendString(record, why ? why : "");
    g_string_append(record, ",\"holder\":");
    appendString(record, holder);
    g_string_append_c(record, '}');
    if (result == SP_INPUT_DELIVERED || result == SP_INPUT_UNRECEIVED) sp_log_info("input inject", record->str);
    else sp_log_error("input inject", record->str);
    g_string_free(record, TRUE);
}

sp_input_result sp_input_pointer(void *window, double x, double y, int phase, int button, double deltaX, double deltaY) {
    pointerState *pointer = onMainThread() ? pointerNamed(SP_INPUT_POINTER_MAIN) : NULL;
    heldState held = {0};
    sp_input_result result = pointerInput(pointer, window, x, y, phase, button, deltaX, deltaY, 1, &held);
    logPointer(pointer, x, y, phase, button, deltaX, deltaY, 1, result, held.why, held.holder);
    g_free(held.why);
    return result;
}

sp_input_result sp_input_pointer_clicks(void *window, double x, double y, int phase, int button, int clicks) {
    pointerState *pointer = onMainThread() ? pointerNamed(SP_INPUT_POINTER_MAIN) : NULL;
    heldState held = {0};
    sp_input_result result = pointerInput(pointer, window, x, y, phase, button, 0, 0, clicks, &held);
    logPointer(pointer, x, y, phase, button, 0, 0, clicks, result, held.why, held.holder);
    g_free(held.why);
    return result;
}

// Calls done with the report of held for a result that carries one.
static void heldDone(sp_input_done done, void *context, sp_input_result result, heldState *held, void *view) {
    sp_input_held report = {.mask = 0, .pid = -1, .bundleIdentifier = NULL, .pointer = NULL, .reason = NULL};
    switch (result) {
        case SP_INPUT_REJECTED:
        case SP_INPUT_RESIZE_EDGE:
        case SP_INPUT_INTERRUPTED:
            report.reason = held->why ? held->why : "";
            done(context, result, &report, NULL);
            break;
        case SP_INPUT_POINTER_HELD:
            report.pointer = held->holder;
            report.reason = held->why;
            done(context, result, &report, NULL);
            break;
        case SP_INPUT_BUTTON_HELD:
            // The X server names no frontmost application, so pid is -1 and bundleIdentifier is NULL.
            report.mask = held->buttons;
            done(context, result, &report, NULL);
            break;
        default:
            done(context, result, NULL, view);
            break;
    }
    g_free(held->why);
    held->why = NULL;
}

// The input of a person: a press, a move or a scroll that GDK read from the X server and the event function of the library
// dispatches to a widget of the application (sp_window_event_dispatch). It ends every open synthetic gesture in its turn: each
// press is released on its target at the point of its last press or drag, and the pointer keeps the message for the next drag or
// release of the button (docs/spec/exposure.md#named-pointers). GTK emits the signal of one event on each widget that the event
// passes, so the event is told once by the number of its dispatch. An event that does not pass the event function is no new
// action: WebKitGTK gives a wheel event that its page did not handle to gtk_main_do_event again as a copy, after the answer of the
// web process (webkitWebViewBasePropagateWheelEvent of WebKitGTK 2.52), and the copy of an earlier scroll would otherwise end a
// gesture that opened after that scroll.
static unsigned long lastPersonDispatch;

static void interruptGestures(GdkEvent *event) {
    if (!pointers) return;
    const char *what = event->type == GDK_MOTION_NOTIFY ? "move" : event->type == GDK_SCROLL ? "scroll" : "press";
    double rootX = 0, rootY = 0;
    gdk_event_get_root_coords(event, &rootX, &rootY);
    // The message names the point in screen coordinates, the point of the root window minus the origin.
    int originX = 0, originY = 0;
    char *failure = NULL;
    char *place = sp_screen_origin(gdk_event_get_window(event) != NULL ? gdk_window_get_display(gdk_event_get_window(event))
                                                                       : gdk_display_get_default(),
                      &originX, &originY, &failure)
        ? g_strdup_printf("the screen point (%g, %g)", rootX - originX, rootY - originY)
        : g_strdup_printf("a screen point that has no origin (%s)", failure);
    free(failure);
    GHashTableIter iterator;
    gpointer key, value;
    g_hash_table_iter_init(&iterator, pointers);
    while (g_hash_table_iter_next(&iterator, &key, &value)) {
        pointerState *pointer = value;
        for (int button = 0; button < 2; button++) {
            pressState *press = pointer->presses[button];
            if (!press) continue;
            GdkWindow *top = gtk_widget_get_window(GTK_WIDGET(press->window));
            double localX, localY;
            pointIn(press->target, top, press->windowX, press->windowY, &localX, &localY);
            unsigned long buttons = pointerButtons(pointer);
            GdkWindow *target = g_object_ref(press->target);
            char *message = g_strdup_printf("a %s of a person at %s ended the gesture of the pointer %s; "
                "the gesture was released at the window point (%g, %g)", what, place, pointer->name, press->windowX,
                press->windowY);
            GtkWindow *window = g_object_ref(press->window);
            endPress(press);
            if (button == 0 && !sp_input_press_open(window, 0)) sp_window_pointer_passing(window, false, target);
            deliverButton(GDK_BUTTON_RELEASE, target, localX, localY, button, buttons);
            g_object_unref(target);
            g_free(pointer->interruptions[button]);
            pointer->interruptions[button] = message;
            // The record of the interruption has the members of the record of macOS in their sorted order.
            GString *record = g_string_new(NULL);
            g_string_append_printf(record, "{\"button\":%d,\"kind\":\"interruption\",\"message\":", button);
            appendString(record, message);
            g_string_append(record, ",\"pointer\":");
            appendString(record, pointer->name);
            g_string_append_c(record, '}');
            sp_log_info("input inject", record->str);
            g_string_free(record, TRUE);
            // The press of the person keeps the keyboard move that waits until its own release (window_keyboard.h).
            if (button == 0) sp_window_press_released(window, false);
            g_object_unref(window);
        }
    }
    g_free(place);
}

static gboolean personInput(GSignalInvocationHint *hint, guint count, const GValue *values, gpointer data) {
    (void)hint;
    (void)data;
    if (sp_input_virtual_delivering() || count < 2) return TRUE;
    GdkEvent *event = g_value_get_boxed(&values[1]);
    unsigned long dispatch = sp_window_event_dispatch(event);
    if (dispatch == 0 || dispatch == lastPersonDispatch) return TRUE;
    lastPersonDispatch = dispatch;
    interruptGestures(event);
    return TRUE;
}

static void observePersonInput(void) {
    static bool observing;
    if (observing) return;
    observing = true;
    // The input of a person is the input that the event function of the library dispatches.
    sp_window_input_watch();
    g_type_class_unref(g_type_class_ref(GTK_TYPE_WIDGET));
    const char *signals[] = {"button-press-event", "motion-notify-event", "scroll-event"};
    for (size_t index = 0; index < G_N_ELEMENTS(signals); index++) {
        g_signal_add_emission_hook(g_signal_lookup(signals[index], GTK_TYPE_WIDGET), 0, personInput, NULL, NULL);
    }
}

// One request of sp_input_pointer_then that waits for its turn. It keeps a copy of the borrowed pointer name until it starts or
// its window closes.
typedef struct {
    GtkWindow *window;
    gulong windowDestroyed;
    char *name;
    double x, y, deltaX, deltaY;
    int phase, button, clicks;
    sp_input_done done;
    void *context;
} pointerRequest;

static GQueue pointerRequests = G_QUEUE_INIT;
static pointerRequest *runningRequest;
static bool requestsStarting;

static void pointerThen(pointerState *pointer, void *handle, double x, double y, int phase, int button, double deltaX,
    double deltaY, int clicks, sp_input_done done, void *context);

static void freeRequest(pointerRequest *request) {
    if (request->windowDestroyed) g_signal_handler_disconnect(request->window, request->windowDestroyed);
    g_free(request->name);
    g_free(request);
}

static void requestAnswered(void *context, sp_input_result result, const sp_input_held *held, void *view);

static void startRequests(void) {
    if (requestsStarting) return;
    requestsStarting = true;
    while (!runningRequest && !g_queue_is_empty(&pointerRequests)) {
        pointerRequest *request = g_queue_pop_head(&pointerRequests);
        g_signal_handler_disconnect(request->window, request->windowDestroyed);
        request->windowDestroyed = 0;
        runningRequest = request;
        pointerThen(pointerNamed(request->name), request->window, request->x, request->y, request->phase, request->button,
            request->deltaX, request->deltaY, request->clicks, requestAnswered, request);
    }
    requestsStarting = false;
}

static void requestAnswered(void *context, sp_input_result result, const sp_input_held *held, void *view) {
    pointerRequest *request = context;
    request->done(request->context, result, held, view);
    freeRequest(request);
    runningRequest = NULL;
    startRequests();
}

// A request whose window closes before it starts answers in the close turn.
static void requestWindowDestroyed(GtkWidget *widget, pointerRequest *request) {
    (void)widget;
    g_queue_remove(&pointerRequests, request);
    request->windowDestroyed = 0;
    sp_log_error("input inject", "a pointer request of a window that closed before its turn is answered rejected");
    sp_input_held report = {.mask = 0, .pid = -1, .bundleIdentifier = NULL, .pointer = NULL,
        .reason = "the window closed before the request started"};
    request->done(request->context, SP_INPUT_REJECTED, &report, NULL);
    freeRequest(request);
}

void sp_input_pointer_then(void *window, const char *pointer, double x, double y, int phase, int button, double deltaX,
    double deltaY, int clicks, sp_input_done done, void *context) {
    if (!onMainThread() || !GTK_IS_WINDOW(window)) {
        pointerThen(NULL, window, x, y, phase, button, deltaX, deltaY, clicks, done, context);
        return;
    }
    pointerRequest *request = g_new0(pointerRequest, 1);
    request->window = window;
    request->windowDestroyed = g_signal_connect(window, "destroy", G_CALLBACK(requestWindowDestroyed), request);
    request->name = g_strdup(pointer);
    request->x = x;
    request->y = y;
    request->phase = phase;
    request->button = button;
    request->deltaX = deltaX;
    request->deltaY = deltaY;
    request->clicks = clicks;
    request->done = done;
    request->context = context;
    g_queue_push_tail(&pointerRequests, request);
    startRequests();
}

// A press or a release that waits for the receipt of its document.
typedef struct {
    pointerState *pointer;
    GtkWindow *window;
    double x, y;
    int phase, button, clicks;
    WebKitWebView *target;
    GtkWidget *reached; // the widget that the press or the release reached when it was sent, or NULL
    bool sent; // whether webviewInputSendThen called the send, which it does not for a web view that ended
    sp_input_result result;
    heldState held;
    sp_input_done done;
    void *context;
} receiptSend;

static sp_input_send sendForReceipt(void *data) {
    receiptSend *send = data;
    send->sent = true;
    GdkWindow *top = gtk_widget_get_window(GTK_WIDGET(send->window));
    int originX = 0, originY = 0;
    double localX, localY;
    // A content that cannot be read reaches no page here, and pointerInput reports why it rejects the input.
    char *failure = NULL;
    GdkWindow *reached = top && sp_input_content_origin(send->window, &originX, &originY, &failure)
        ? pointerTarget(send->pointer, top, originX + send->x, originY + send->y, send->phase, send->button, &localX, &localY)
        : NULL;
    free(failure);
    GtkWidget *widget = reached ? widgetOf(reached) : NULL;
    if (widget) send->reached = g_object_ref(widget);
    WebKitWebView *page = widget ? webViewOf(widget) : NULL;
    // GTK gives a press or a release to the widget that holds the grab of the window group, such as an open menu, when the widget
    // of the event is not inside it.
    GtkWidget *grab = gtk_window_group_get_current_grab(gtk_window_get_group(send->window));
    if (grab && widget && widget != grab && !gtk_widget_is_ancestor(widget, grab)) page = NULL;
    send->result = pointerInput(send->pointer, send->window, send->x, send->y, send->phase, send->button, 0, 0, send->clicks,
        &send->held);
    if (send->result != SP_INPUT_DELIVERED) return SP_INPUT_SEND_REFUSED;
    return page == send->target ? SP_INPUT_SEND_DELIVERED : SP_INPUT_SEND_ELSEWHERE;
}

// Appends the facts of view for the record of a press or a release that its document did not receive, as the record of macOS
// names them in sorted order: the class, the frame in the coordinates of window, or null when view is not in window, whether it is
// hidden or has a hidden ancestor, whether it is in window, for a web view whether it loads and the address of its document, and
// its address; null for no view.
static void appendViewFacts(GString *record, GtkWidget *view, GtkWindow *window) {
    if (!view) {
        g_string_append(record, "null");
        return;
    }
    g_string_append(record, "{\"class\":");
    appendString(record, G_OBJECT_TYPE_NAME(view));
    g_string_append(record, ",\"frame\":");
    int x, y;
    if (gtk_widget_translate_coordinates(view, GTK_WIDGET(window), 0, 0, &x, &y)) {
        g_string_append_printf(record, "[%d,%d,%d,%d]", x, y, gtk_widget_get_allocated_width(view),
            gtk_widget_get_allocated_height(view));
    } else {
        g_string_append(record, "null");
    }
    g_string_append_printf(record, ",\"hidden\":%s,\"inWindow\":%s", gtk_widget_is_visible(view) ? "false" : "true",
        gtk_widget_get_toplevel(view) == GTK_WIDGET(window) ? "true" : "false");
    if (WEBKIT_IS_WEB_VIEW(view)) {
        g_string_append_printf(record, ",\"loading\":%s,\"url\":",
            webkit_web_view_is_loading(WEBKIT_WEB_VIEW(view)) ? "true" : "false");
        appendString(record, webkit_web_view_get_uri(WEBKIT_WEB_VIEW(view)));
    }
    g_string_append_printf(record, ",\"view\":\"%p\"}", (void *)view);
}

// Records, at the level error, a press or a release whose wait ended before the document of target received it, in the record
// `input inject` of kind unreceived that the library writes on macOS (docs/spec/diagnostics.md): the web view whose receipt was
// awaited, the widget that the input reached when it was sent (NULL when it was not sent) and its web view, the focus widget of
// window, and whether window is active, the virtual key window and active through the X server.
static void logUnreceived(GtkWindow *window, WebKitWebView *target, GtkWidget *reached, const char *type, double x, double y) {
    WebKitWebView *page = reached ? webViewOf(reached) : NULL;
    GtkWidget *focus = gtk_window_get_focus(window);
    bool active = gtk_window_is_active(window);
    bool virtualKey = sp_input_virtual_is(window);
    GString *record = g_string_new("{\"firstResponder\":");
    appendString(record, focus ? G_OBJECT_TYPE_NAME(focus) : NULL);
    g_string_append_printf(record, ",\"key\":%s,\"kind\":\"unreceived\",\"reached\":", active ? "true" : "false");
    appendViewFacts(record, reached, window);
    g_string_append(record, ",\"reachedPage\":");
    appendViewFacts(record, page ? GTK_WIDGET(page) : NULL, window);
    g_string_append_printf(record, ",\"samePage\":%s,\"target\":", page == target ? "true" : "false");
    appendViewFacts(record, GTK_WIDGET(target), window);
    g_string_append_printf(record, ",\"throughApplication\":%s,\"type\":\"%s\",\"virtual\":%s,\"x\":",
        active && !virtualKey && sp_input_virtual_real_active() ? "true" : "false", type, virtualKey ? "true" : "false");
    appendNumber(record, x);
    g_string_append(record, ",\"y\":");
    appendNumber(record, y);
    g_string_append_c(record, '}');
    sp_log_error("input inject", record->str);
    g_string_free(record, TRUE);
}

// A press or a release that its document did not receive answers SP_INPUT_UNRECEIVED, writes the views of the input and writes
// the end of its wait as the reason of its pointer record, as the scroll wait writes its reasons. A press or a release whose web
// view ended before the send is such an end; a send that pointerInput refused answers its own result.
static void receiptDone(void *data, bool received, const char *end) {
    receiptSend *send = data;
    sp_input_result result = send->sent && send->result != SP_INPUT_DELIVERED ? send->result
        : received ? SP_INPUT_DELIVERED : SP_INPUT_UNRECEIVED;
    char *why = NULL;
    if (result == SP_INPUT_UNRECEIVED) {
        logUnreceived(send->window, send->target, send->reached, send->phase == 3 ? "pointerup" : "pointerdown", send->x, send->y);
        why = g_strdup_printf("the document did not receive the press or release: %s", end);
    }
    logPointer(send->pointer, send->x, send->y, send->phase, send->button, 0, 0, send->clicks, result, why ? why : send->held.why,
        send->held.holder);
    g_free(why);
    heldDone(send->done, send->context, result, &send->held, result == SP_INPUT_DELIVERED ? send->target : NULL);
    if (send->reached) g_object_unref(send->reached);
    g_object_unref(send->target);
    g_object_unref(send->window);
    g_free(send);
}

// Delivers the input and reports the result to done in the same turn.
static void pointerNow(pointerState *pointer, void *handle, double x, double y, int phase, int button, double deltaX,
    double deltaY, int clicks, sp_input_done done, void *context) {
    heldState held = {0};
    sp_input_result result = pointerInput(pointer, handle, x, y, phase, button, deltaX, deltaY, clicks, &held);
    logPointer(pointer, x, y, phase, button, deltaX, deltaY, clicks, result, held.why, held.holder);
    heldDone(done, context, result, &held, NULL);
}

// A scroll that waits for the presentation update of the web view at its point (sp_input_pointer_then). WebKit has the scroll tree
// of a document after the first rendering update of the document, and a wheel event that it receives before then neither moves the
// document nor reaches the page: ScrollingTree::computeWheelProcessingSteps of WebKit 2.52 gives an event without a root node of
// the tree only to asynchronous scrolling, whose handleWheelEvent answers it unhandled. The presentation update ends after the page
// finished the rendering update that holds its document at the request, which commits the scroll tree of the document.
typedef struct {
    pointerState *pointer;
    GtkWindow *window;
    double x, y, deltaX, deltaY;
    WebKitWebView *target;
    sp_webview_input_end *end;
    int references; // the wait and the presentation update that has not answered
    bool finished;
    sp_input_done done;
    void *context;
} scrollWait;

static void releaseScroll(scrollWait *wait) {
    if (--wait->references > 0) return;
    g_object_unref(wait->target);
    g_object_unref(wait->window);
    g_free(wait);
}

// Delivers the scroll, or answers SP_INPUT_UNRECEIVED with why when why is not NULL; the first call ends the wait.
static void finishScroll(scrollWait *wait, const char *why) {
    if (wait->finished) return;
    wait->finished = true;
    if (wait->end) webviewInputForgetEnd(wait->end);
    wait->end = NULL;
    if (why) {
        logPointer(wait->pointer, wait->x, wait->y, 4, 0, wait->deltaX, wait->deltaY, 1, SP_INPUT_UNRECEIVED, why, NULL);
        wait->done(wait->context, SP_INPUT_UNRECEIVED, NULL, NULL);
    } else {
        pointerNow(wait->pointer, wait->window, wait->x, wait->y, 4, 0, wait->deltaX, wait->deltaY, 1, wait->done, wait->context);
    }
    releaseScroll(wait);
}

static void scrollTargetEnded(void *context, const char *end) {
    scrollWait *wait = context;
    // The token that fired is freed after this call.
    wait->end = NULL;
    char *why = g_strdup_printf("the scroll target did not present before %s", end);
    finishScroll(wait, why);
    g_free(why);
}

static void scrollTargetPresented(const char *failure, void *context) {
    scrollWait *wait = context;
    char *why = failure ? g_strdup_printf("the scroll target did not present: %s", failure) : NULL;
    finishScroll(wait, why);
    g_free(why);
    releaseScroll(wait);
}

static void scrollThen(pointerState *pointer, GtkWindow *window, double x, double y, double deltaX, double deltaY,
    WebKitWebView *target, sp_input_done done, void *context) {
    scrollWait *wait = g_new0(scrollWait, 1);
    *wait = (scrollWait){.pointer = pointer, .window = g_object_ref(window), .x = x, .y = y, .deltaX = deltaX, .deltaY = deltaY,
        .target = g_object_ref(target), .references = 2, .done = done, .context = context};
    wait->end = webviewInputObserveEnd(target, scrollTargetEnded, wait);
    // A web view that ended before the wait answered in this call, and no presentation update runs.
    if (wait->finished) {
        releaseScroll(wait);
        return;
    }
    sp_surface_layout_after_view_presentation(target, scrollTargetPresented, wait);
}

static void pointerThen(pointerState *pointer, void *handle, double x, double y, int phase, int button, double deltaX,
    double deltaY, int clicks, sp_input_done done, void *context) {
    if (!pointer || !onMainThread() || !GTK_IS_WINDOW(handle) || (button != 0 && button != 1)
        || (phase != 1 && phase != 3 && phase != 4)) {
        pointerNow(pointer, handle, x, y, phase, button, deltaX, deltaY, clicks, done, context);
        return;
    }
    GtkWindow *window = GTK_WINDOW(handle);
    // A window that is minimized or not shown presents nothing until it shows, so its scroll is not received in its turn. GTK
    // unmaps the windows of the widgets of a hidden window, so the point of a hidden window holds no web view, and the window is
    // judged before the search for the web view.
    if (phase == 4 && !sp_input_window_shown(window)) {
        logPointer(pointer, x, y, phase, button, deltaX, deltaY, clicks, SP_INPUT_UNRECEIVED,
            "the window is not shown, so the scroll target presents nothing until it shows", NULL);
        done(context, SP_INPUT_UNRECEIVED, NULL, NULL);
        return;
    }
    GdkWindow *top = gtk_widget_get_window(GTK_WIDGET(window));
    int originX = 0, originY = 0;
    double localX, localY;
    // A content that cannot be read reaches no web view here, and pointerNow reports why it rejects the input.
    char *failure = NULL;
    GdkWindow *target = top && sp_input_content_origin(window, &originX, &originY, &failure)
        ? pointerTarget(pointer, top, originX + x, originY + y, phase, button, &localX, &localY)
        : NULL;
    free(failure);
    WebKitWebView *view = target ? webViewOf(widgetOf(target)) : NULL;
    if (!view) {
        pointerNow(pointer, handle, x, y, phase, button, deltaX, deltaY, clicks, done, context);
        return;
    }
    if (phase == 4) {
        scrollThen(pointer, window, x, y, deltaX, deltaY, view, done, context);
        return;
    }
    receiptSend *send = g_new0(receiptSend, 1);
    send->pointer = pointer;
    send->window = g_object_ref(window);
    send->x = x;
    send->y = y;
    send->phase = phase;
    send->button = button;
    send->clicks = clicks;
    send->target = g_object_ref(view);
    send->done = done;
    send->context = context;
    webviewInputSendThen(view, phase == 3 ? "pointerup" : "pointerdown", sendForReceipt, receiptDone, send);
}

// The activation of a window (sp_input_activate).
typedef struct activation activation;

typedef struct {
    activation *owner;
    WebKitWebView *view;
    sp_webview_input_end *end;
    bool answered;
} activationMember;

struct activation {
    GtkWindow *window;
    gulong destroyed, activeChanged;
    GPtrArray *members;
    GCancellable *cancellable;
    int pending;    // the members whose script round trip has not answered
    int references; // the activation itself and each round trip that has not returned
    bool focusAsked; // the window waits for the focus of the X server
    GdkWindow *top;  // the top-level window of a composition window, whose focus changes the activation reads
    unsigned long askedSerial; // the serial of SetInputFocus with which the activation of a composition window asked for the focus
    bool finished;
    sp_activate_done done;
    void *context;
};

static void releaseActivation(activation *wait) {
    if (--wait->references > 0) return;
    for (guint index = 0; index < wait->members->len; index++) {
        activationMember *member = g_ptr_array_index(wait->members, index);
        g_object_unref(member->view);
        g_free(member);
    }
    g_ptr_array_free(wait->members, TRUE);
    g_object_unref(wait->cancellable);
    g_object_unref(wait->window);
    g_free(wait);
}

static GdkFilterReturn topFocusChanged(GdkXEvent *xevent, GdkEvent *event, gpointer data);

static void finishActivation(activation *wait, sp_activate_result result) {
    if (wait->finished) return;
    wait->finished = true;
    if (wait->destroyed) g_signal_handler_disconnect(wait->window, wait->destroyed);
    if (wait->activeChanged) g_signal_handler_disconnect(wait->window, wait->activeChanged);
    wait->destroyed = wait->activeChanged = 0;
    for (guint index = 0; index < wait->members->len; index++) {
        activationMember *member = g_ptr_array_index(wait->members, index);
        webviewInputForgetEnd(member->end);
        member->end = NULL;
    }
    if (wait->top) {
        gdk_window_remove_filter(wait->top, topFocusChanged, wait);
        g_object_unref(wait->top);
        wait->top = NULL;
    }
    g_cancellable_cancel(wait->cancellable);
    // The X server names no frontmost application.
    wait->done(wait->context, result, NULL);
    releaseActivation(wait);
}

// Whether the window of wait is the key window: any window while GTK makes it active, and a composition window while its GPUI
// window also has the focus, which no keyboard grab of another window holds (sp_composition_window_key); the library keeps the
// composition window active then (composition_window.h), and as the virtual key window it is active without that focus. GDK reads
// the focus changes one at a time, so a focus change in that a window manager already undid shows as that focus while GDK has
// not read the change out; the focus of the X server, which the library reads, also lies in the GPUI window then.
static bool activationKey(activation *wait) {
    if (!gtk_window_is_active(wait->window)) return false;
    if (!wait->top) return true;
    if (!sp_composition_window_key(wait->window)) return false;
    bool focused = false;
    char *failure = NULL;
    if (!sp_window_top_focused(wait->window, &focused, &failure)) {
        sp_log_error("input inject", failure);
        free(failure);
    }
    return focused;
}

static void activationApplied(activation *wait) { finishActivation(wait, activationKey(wait) ? SP_ACTIVATE_DONE : SP_ACTIVATE_LOST); }

// WebKitGTK sends the active state of a web view to its web process after the turn in which the toplevel became active, not in
// that turn (a script that runs in the turn of the change reads document.hasFocus() false; it reads true later). The page of the
// web view that holds the focus of the window hears the state as a focus event of its window, so the wait for that web view is a
// script of the input world that answers when its document has the focus, at once or at that event. Another web view of the
// window shows the state to no page; its wait is a script round trip, which answers after the web process handled the messages
// that the web view sent before it.
static const char focusScript[] = "if (document.hasFocus()) return true;"
                                  " return new Promise((done) => addEventListener('focus', () => done(true), {once: true}));";
static const char roundTripScript[] = "return true;";

static void roundTripAnswered(GObject *source, GAsyncResult *result, gpointer data) {
    activationMember *member = data;
    activation *wait = member->owner;
    GError *error = NULL;
    JSCValue *value = webkit_web_view_call_async_javascript_function_finish(WEBKIT_WEB_VIEW(source), result, &error);
    if (value) g_object_unref(value);
    if (!wait->finished && !member->answered) {
        member->answered = true;
        webviewInputForgetEnd(member->end);
        member->end = NULL;
        // A round trip that fails, because the web process ended or the web view closed, leaves the activity state of the
        // web view unknown.
        if (error) {
            finishActivation(wait, SP_ACTIVATE_PENDING);
        } else if (--wait->pending == 0) {
            activationApplied(wait);
        }
    }
    if (error) g_error_free(error);
    releaseActivation(wait);
}

static void memberEnded(void *context, const char *end) {
    activationMember *member = context;
    (void)end;
    member->end = NULL;
    finishActivation(member->owner, SP_ACTIVATE_PENDING);
}

static void activationWindowDestroyed(GtkWidget *widget, activation *wait) {
    (void)widget;
    finishActivation(wait, SP_ACTIVATE_PENDING);
}

static void startRoundTrips(activation *wait) {
    if (wait->members->len == 0) {
        activationApplied(wait);
        return;
    }
    wait->pending = (int)wait->members->len;
    GtkWidget *focus = gtk_window_get_focus(wait->window);
    for (guint index = 0; index < wait->members->len && !wait->finished; index++) {
        activationMember *member = g_ptr_array_index(wait->members, index);
        member->end = webviewInputObserveEnd(member->view, memberEnded, member);
        if (wait->finished) break;
        wait->references++;
        GtkWidget *view = GTK_WIDGET(member->view);
        bool focused = focus && (focus == view || gtk_widget_is_ancestor(focus, view));
        webkit_web_view_call_async_javascript_function(member->view, focused ? focusScript : roundTripScript, -1, NULL,
            SP_WEBVIEW_INPUT_WORLD, NULL, wait->cancellable, roundTripAnswered, member);
    }
}

// Follows the key state of the window of wait: the window that becomes the key window while the activation waits for the focus
// starts the round trips, and a window that stops being the key window after it got the focus ends the activation as lost.
static void followKey(activation *wait) {
    bool key = activationKey(wait);
    if (key && wait->focusAsked) {
        wait->focusAsked = false;
        startRoundTrips(wait);
    } else if (!key && !wait->focusAsked) {
        finishActivation(wait, SP_ACTIVATE_LOST);
    }
}

// The active state of the window changed. A composition window is the key window only while it is active and the focus lies in
// its GPUI window, and the library makes it active at the focus change of the GPUI window (composition_window.h), so the
// activation reads both the active state and the focus changes and decides at whichever arrives last.
static void activeChanged(GObject *object, GParamSpec *spec, activation *wait) {
    (void)object;
    (void)spec;
    followKey(wait);
}

// A focus change of the GPUI window of a composition window, whose focus the activation asked for or whose loss ends it. GDK
// selects GDK_FOCUS_CHANGE_MASK of a foreign window as XI_FocusIn and XI_FocusOut of XInput 2, and the library counts the focus of
// the GPUI window from these changes as GDK counts the focus of a toplevel (sp_composition_window_key). While the activation waits
// for the focus, a change out of the GPUI window that the X server made at or after the request and that takes the focus from the
// window ends it as lost. The serial of the event decides: the X server gives each event the serial of the last request of the
// connection that it handled, so a change with a serial earlier than that of SetInputFocus precedes the request, while the X time
// has a resolution of a millisecond and gives a change just before the request the time of the request:
// a window manager that refuses the change returns the focus, as KWin does at a FocusIn that its focus stealing prevention does
// not allow, possibly before GDK reads the focus changes. The change itself decides, whatever the order in which GDK runs this
// filter and that of the library: a change out takes the focus only with a detail that the library counts
// (sp_composition_window_focus_counted), so one with the detail Inferior, which GPUI causes when it moves the focus to its target,
// and one with the detail Pointer, which the X server sends before the focus moves from PointerRoot into the window, take none; one
// with the mode Grab or PassiveGrab starts a keyboard grab, after whose end the focus returns. A change out with the mode
// WhileGrabbed moves the requested focus out of the window during a grab, after which no change returns it, so it ends the
// activation as lost. A change out that precedes the request belongs to a focus that left before the activation.
static GdkFilterReturn topFocusChanged(GdkXEvent *xevent, GdkEvent *event, gpointer data) {
    (void)event;
    activation *wait = data;
    const XEvent *x = xevent;
    if (wait->finished || x->type != GenericEvent || !x->xcookie.data) return GDK_FILTER_CONTINUE;
    int type = x->xcookie.evtype;
    if (type != XI_FocusIn && type != XI_FocusOut) return GDK_FILTER_CONTINUE;
    const XIFocusOutEvent *focus = x->xcookie.data;
    bool leaves = type == XI_FocusOut && sp_composition_window_focus_counted(focus->detail) && focus->mode != XINotifyGrab &&
                  focus->mode != XINotifyPassiveGrab;
    if (leaves && wait->focusAsked && (long)(x->xcookie.serial - wait->askedSerial) >= 0) {
        finishActivation(wait, SP_ACTIVATE_LOST);
        return GDK_FILTER_CONTINUE;
    }
    followKey(wait);
    return GDK_FILTER_CONTINUE;
}

static void collectWebViews(GtkWidget *widget, gpointer data) {
    GPtrArray *found = data;
    if (!gtk_widget_get_mapped(widget)) return;
    if (WEBKIT_IS_WEB_VIEW(widget)) {
        g_ptr_array_add(found, widget);
        return;
    }
    if (GTK_IS_CONTAINER(widget)) gtk_container_forall(GTK_CONTAINER(widget), collectWebViews, found);
}

static void activateComposition(activation *wait) {
    GtkWindow *window = wait->window;
    uint32_t top = 0;
    char *failure = NULL;
    if (!sp_window_foreign_top(window, &top, &failure)) {
        sp_log_error("input inject", failure);
        free(failure);
        finishActivation(wait, SP_ACTIVATE_NOT_KEY);
        return;
    }
    GdkWindow *surface = gdk_x11_window_foreign_new_for_display(gtk_widget_get_display(GTK_WIDGET(window)), top);
    if (!surface) {
        sp_log_error("input inject", "GDK made no window for the GPUI window of a composition window");
        finishActivation(wait, SP_ACTIVATE_NOT_KEY);
        return;
    }
    // The event mask of a connection belongs to that connection, so the selection changes no mask of GPUI.
    gdk_window_set_events(surface, gdk_window_get_events(surface) | GDK_FOCUS_CHANGE_MASK | GDK_STRUCTURE_MASK);
    gdk_window_add_filter(surface, topFocusChanged, wait);
    wait->top = surface;
    // The library makes the composition window active in its own filter of the focus changes of the GPUI window, which GDK may run
    // before or after this one, so the activation also follows the active state of the window.
    wait->activeChanged = g_signal_connect(window, "notify::is-active", G_CALLBACK(activeChanged), wait);
    if (activationKey(wait)) {
        startRoundTrips(wait);
        return;
    }
    wait->focusAsked = true;
    // The application is really active, so a window of it holds the focus, and the activation moves the focus to the GPUI window
    // with SetInputFocus and raises no window, with or without a window manager (sp_window_focus_foreign_top). The request carries
    // the current time of the X server, as the activation of any other window does: the X server ignores a request that precedes
    // its last focus change, which neither GDK nor GPUI reads.
    guint32 askedTime = gdk_x11_get_server_time(gtk_widget_get_window(GTK_WIDGET(window)));
    if (!sp_window_focus_foreign_top(window, askedTime, &wait->askedSerial, &failure)) {
        sp_log_error("input inject", failure);
        free(failure);
        finishActivation(wait, SP_ACTIVATE_NOT_KEY);
    }
}

static void activateWindow(void *handle, WebKitWebView *target, bool waitForAll, sp_activate_done done, void *context) {
    if (!onMainThread() || !GTK_IS_WINDOW(handle)) {
        done(context, SP_ACTIVATE_REJECTED, NULL);
        return;
    }
    GtkWindow *window = GTK_WINDOW(handle);
    // A window that is not shown, is minimized or takes no focus is refused in its turn: GTK gives such a window no focus.
    if (!sp_input_window_shown(window) || !gtk_window_get_accept_focus(window)) {
        done(context, SP_ACTIVATE_NOT_KEY, NULL);
        return;
    }
    activation *wait = g_new0(activation, 1);
    wait->window = g_object_ref(window);
    wait->members = g_ptr_array_new();
    wait->cancellable = g_cancellable_new();
    wait->references = 1;
    wait->done = done;
    wait->context = context;
    GPtrArray *views = g_ptr_array_new();
    if (waitForAll) collectWebViews(GTK_WIDGET(window), views);
    else if (target) g_ptr_array_add(views, target);
    for (guint index = 0; index < views->len; index++) {
        activationMember *member = g_new0(activationMember, 1);
        member->owner = wait;
        member->view = g_object_ref(g_ptr_array_index(views, index));
        g_ptr_array_add(wait->members, member);
    }
    g_ptr_array_free(views, TRUE);
    wait->destroyed = g_signal_connect(window, "destroy", G_CALLBACK(activationWindowDestroyed), wait);
    // In an application that is really active, a composition window is the key window while the input focus lies in its GPUI
    // window, where GPUI moves it to the focus proxy or to the composition window, and GTK makes the composition window active only
    // while the focus lies on it: the activation asks for the GPUI window and reads the focus changes of that window
    // (composition_window.h). In an application that is not really active the activation moves no focus of the X server, and the
    // composition window becomes the virtual key window, as any other window does below.
    if (sp_composition_window_is(window) && sp_application_active()) {
        activateComposition(wait);
        return;
    }
    wait->activeChanged = g_signal_connect(window, "notify::is-active", G_CALLBACK(activeChanged), wait);
    // In an application that is really active another toplevel holds the focus of the X server, and only the X server moves it:
    // GDK asks the X server, or the window manager when it supports _NET_ACTIVE_WINDOW, to focus the window, and the wait goes on
    // when GTK makes the window active. The request carries the current time of the X server, which gdk_x11_get_server_time reads
    // from the PropertyNotify of a property change on the window: the X server ignores a focus request whose time is earlier than
    // its last focus change or later than its current time, and the clock of the X server is not a clock of this process.
    if (!gtk_window_is_active(window) && sp_input_virtual_real_active()) {
        wait->focusAsked = true;
        GdkWindow *native = gtk_widget_get_window(GTK_WIDGET(window));
        gdk_window_focus(native, gdk_x11_get_server_time(native));
        return;
    }
    if (!sp_input_virtual_enter(window) || !gtk_window_is_active(window)) {
        finishActivation(wait, SP_ACTIVATE_NOT_KEY);
        return;
    }
    startRoundTrips(wait);
}

void sp_input_activate(void *window, sp_activate_done done, void *context) {
    activateWindow(window, NULL, true, done, context);
}

void sp_input_activate_at(void *window, double x, double y, sp_activate_done done, void *context) {
    WebKitWebView *target = NULL;
    if (onMainThread() && GTK_IS_WINDOW(window)) {
        GdkWindow *top = gtk_widget_get_window(GTK_WIDGET(window));
        int originX, originY;
        double localX, localY;
        char *failure = NULL;
        if (top && !sp_input_content_origin(GTK_WINDOW(window), &originX, &originY, &failure)) {
            sp_log_error("input inject", failure);
            free(failure);
            done(context, SP_ACTIVATE_REJECTED, NULL);
            return;
        }
        if (top) target = webViewOf(widgetOf(sp_input_window_at(top, originX + x, originY + y, &localX, &localY)));
    }
    activateWindow(window, target, false, done, context);
}

// The keyval of a key name of input.key (docs/spec/exposure.md#methods), or 0 for another name.
static guint namedKey(const char *key) {
    static const struct { const char *name; guint keyval; } keys[] = {
        {"Enter", GDK_KEY_Return}, {"Tab", GDK_KEY_Tab}, {"Escape", GDK_KEY_Escape}, {"Backspace", GDK_KEY_BackSpace},
        {"Delete", GDK_KEY_Delete}, {"Space", GDK_KEY_space}, {"ArrowLeft", GDK_KEY_Left}, {"ArrowRight", GDK_KEY_Right},
        {"ArrowDown", GDK_KEY_Down}, {"ArrowUp", GDK_KEY_Up}, {"Home", GDK_KEY_Home}, {"End", GDK_KEY_End},
        {"PageUp", GDK_KEY_Page_Up}, {"PageDown", GDK_KEY_Page_Down},
    };
    for (size_t index = 0; index < G_N_ELEMENTS(keys); index++) if (strcmp(keys[index].name, key) == 0) return keys[index].keyval;
    return 0;
}

// The keyval of a text of exactly one character, or 0.
static guint characterKey(const char *text) {
    if (!g_utf8_validate(text, -1, NULL) || g_utf8_strlen(text, -1) != 1) return 0;
    return gdk_unicode_to_keyval(g_utf8_get_char(text));
}

// The real modifier state of the modifiers of input.key: 1 Shift, 2 Control, 4 Option (Alt, which X binds to Mod1) and 8 Command
// (Super, which the keymap of the display binds to a real modifier).
static guint modifierState(GdkKeymap *keymap, unsigned modifiers) {
    GdkModifierType state = 0;
    if (modifiers & 1) state |= GDK_SHIFT_MASK;
    if (modifiers & 2) state |= GDK_CONTROL_MASK;
    if (modifiers & 4) state |= GDK_MOD1_MASK;
    if (modifiers & 8) {
        GdkModifierType super = GDK_SUPER_MASK;
        gdk_keymap_map_virtual_modifiers(keymap, &super);
        state |= super & ~(GDK_SUPER_MASK | GDK_HYPER_MASK | GDK_META_MASK);
    }
    return state;
}

// A key of sp_input_key: its arguments, which its record states, and whether it waited before its turn.
typedef struct {
    char *key;
    char *text;
    unsigned modifiers;
    bool down;
    bool held;
} keyCall;

static keyCall *newCall(const char *key, const char *text, unsigned modifiers, bool down) {
    keyCall *call = g_new0(keyCall, 1);
    *call = (keyCall){.key = g_strdup(key), .text = g_strdup(text), .modifiers = modifiers, .down = down};
    return call;
}

static void freeCall(keyCall *call) {
    g_free(call->key);
    g_free(call->text);
    g_free(call);
}

// Records the result of a key with its arguments, as the record `input inject` of kind key that the library writes on macOS
// (docs/spec/diagnostics.md): responder is the type of the widget that held the keyboard of the window when the key was sent, or
// "none", and the record adds whether the window is active. Every key has one record: in its call, or in the turn that sends or
// drops a key that waited. No path of this library takes a key past the input method context of a widget, so virtualKeyText and
// inputContextAbsent, which state that path of macOS, are false.
static void logKey(void *handle, const keyCall *call, sp_input_result result, const char *why, const char *responder,
    bool equivalent) {
    bool window = onMainThread() && GTK_IS_WINDOW(handle);
    GString *record = g_string_new("{\"kind\":\"key\",\"key\":");
    appendString(record, call->key);
    g_string_append(record, ",\"text\":");
    appendString(record, call->text);
    g_string_append_printf(record, ",\"modifiers\":%u,\"down\":%s,\"result\":\"%s\",\"reason\":", call->modifiers,
        call->down ? "true" : "false", resultName(result));
    appendString(record, why ? why : "");
    g_string_append(record, ",\"responder\":");
    appendString(record, responder);
    g_string_append_printf(record, ",\"keyWindow\":%s,\"equivalent\":%s,\"virtualKeyText\":false,\"inputContextAbsent\":false,"
        "\"held\":%s}", window && gtk_window_is_active(GTK_WINDOW(handle)) ? "true" : "false", equivalent ? "true" : "false",
        call->held ? "true" : "false");
    sp_log_info("input inject", record->str);
    g_string_free(record, TRUE);
}

// The type of the widget that holds the keyboard of window, or "none".
static const char *keyResponder(void *handle) {
    GtkWidget *focus = onMainThread() && GTK_IS_WINDOW(handle) ? gtk_window_get_focus(GTK_WINDOW(handle)) : NULL;
    return focus ? G_OBJECT_TYPE_NAME(focus) : "none";
}

// Whether an accelerator or a mnemonic took the key that sendKey sends: GtkWindow gives a key down to its mnemonics and its
// accelerator groups before its focus widget (gtk_window_activate_key), and each that takes the key emits
// GtkWidget::mnemonic-activate or GtkAccelGroup::accel-activate. The hosts attach the keys of their menus through accelerator
// groups (application_menu.c reads them there).
static bool sendingKey;
static bool keyTaken;

static gboolean keyEquivalentTaken(GSignalInvocationHint *hint, guint count, const GValue *values, gpointer data) {
    (void)hint;
    (void)count;
    (void)values;
    (void)data;
    if (sendingKey) keyTaken = true;
    return TRUE;
}

static void watchKeyEquivalents(void) {
    static bool watching;
    if (watching) return;
    watching = true;
    // A class holds its signals once it is initialized, and the library keeps both classes for the process.
    g_type_class_ref(GTK_TYPE_ACCEL_GROUP);
    g_type_class_ref(GTK_TYPE_WIDGET);
    g_signal_add_emission_hook(g_signal_lookup("accel-activate", GTK_TYPE_ACCEL_GROUP), 0, keyEquivalentTaken, NULL, NULL);
    g_signal_add_emission_hook(g_signal_lookup("mnemonic-activate", GTK_TYPE_WIDGET), 0, keyEquivalentTaken, NULL, NULL);
}

// Gives the key event of call to window and writes its record. A key that the delivery sends keeps its own answer, so the state of
// the key around it returns after it.
static void sendKey(GtkWindow *window, GdkEvent *event, const keyCall *call) {
    watchKeyEquivalents();
    const char *responder = keyResponder(window);
    bool outerSending = sendingKey, outerTaken = keyTaken;
    sendingKey = true;
    keyTaken = false;
    sp_input_virtual_deliver(event);
    bool equivalent = call->down && keyTaken;
    sendingKey = outerSending;
    keyTaken = outerTaken;
    logKey(window, call, SP_INPUT_DELIVERED, "", responder, equivalent);
}

// The keys of a window that a key made the virtual key window wait until its pages heard the active state (activateWindow), so the
// page of the focus of the window has the focus when it receives the first key, as for a person who activates a window and then
// types. The keys keep their order, and the result of each kept key is SP_INPUT_DELIVERED; the close of the window drops them, and
// the record of each dropped key states it.
typedef struct {
    GdkEvent *event;
    keyCall *call;
} heldKey;

static GtkWindow *heldWindow;
static gulong heldWindowDestroyed;
static GQueue heldKeys = G_QUEUE_INIT;
static unsigned heldActivation; // the activation whose answer releases the keys

static void freeHeldKey(heldKey *held) {
    gdk_event_free(held->event);
    freeCall(held->call);
    g_free(held);
}

static void forgetHeldWindow(void) {
    if (heldWindowDestroyed) g_signal_handler_disconnect(heldWindow, heldWindowDestroyed);
    heldWindowDestroyed = 0;
    heldWindow = NULL;
    heldActivation++;
}

static void releaseKeys(void) {
    GtkWindow *window = heldWindow;
    forgetHeldWindow();
    // A key can hold keys again while it runs, so each one leaves the queue before its delivery. The window stays while its keys
    // go, also when a key closes it.
    GQueue keys = heldKeys;
    g_queue_init(&heldKeys);
    g_object_ref(window);
    for (heldKey *held; (held = g_queue_pop_head(&keys));) {
        sendKey(window, held->event, held->call);
        freeHeldKey(held);
    }
    g_object_unref(window);
}

static void heldWindowClosed(GtkWidget *widget, gpointer data) {
    (void)data;
    heldWindowDestroyed = 0;
    forgetHeldWindow();
    for (heldKey *held; (held = g_queue_pop_head(&heldKeys));) {
        logKey(widget, held->call, SP_INPUT_REJECTED, "the window closed while the key waited", keyResponder(widget), false);
        freeHeldKey(held);
    }
}

// Every answer of the activation releases the keys: a page that did not hear the state, because the window lost it or a web view
// ended, still receives the keys that the window took.
static void keysActivated(void *context, sp_activate_result result, const char *frontmost) {
    (void)result;
    (void)frontmost;
    if ((uintptr_t)context == heldActivation && heldWindow) releaseKeys();
}

// Keeps a copy of the key event and of call until the activation of window answers.
static void holdKey(GtkWindow *window, GdkEvent *event, const keyCall *call) {
    heldKey *held = g_new0(heldKey, 1);
    held->event = gdk_event_copy(event);
    held->call = newCall(call->key, call->text, call->modifiers, call->down);
    held->call->held = true;
    g_queue_push_tail(&heldKeys, held);
    if (heldWindow == window) return;
    heldWindow = window;
    heldWindowDestroyed = g_signal_connect(window, "destroy", G_CALLBACK(heldWindowClosed), NULL);
    sp_input_activate(window, keysActivated, (void *)(uintptr_t)heldActivation);
}

// Makes the key event of a key of sp_input_key for the window handle into *built, which the caller frees, or refuses the key.
static sp_input_result keyEvent(void *handle, const char *key, const char *text, unsigned modifiers, bool down, const char **why,
    GdkEvent **built) {
    *why = "";
    *built = NULL;
    if (!onMainThread() || !GTK_IS_WINDOW(handle) || !key) {
        *why = "no window, no key or not the main thread";
        return SP_INPUT_REJECTED;
    }
    GtkWindow *window = GTK_WINDOW(handle);
    GdkWindow *top = gtk_widget_get_window(GTK_WIDGET(window));
    if (!top || !sp_input_window_shown(window)) {
        *why = "the window is not shown";
        return SP_INPUT_REJECTED;
    }
    if (text && !*text) text = NULL;
    guint named = namedKey(key);
    guint keyKeyval = named ? named : characterKey(key);
    if (!keyKeyval) {
        *why = "unknown key name";
        return SP_INPUT_REJECTED;
    }
    if (named && text) {
        *why = "a named key types no stated text";
        return SP_INPUT_REJECTED;
    }
    guint textKeyval = 0;
    if (text) {
        textKeyval = characterKey(text);
        if (!textKeyval) {
            *why = "a key types one character on linux; a longer text is a step of a composition (input.text)";
            return SP_INPUT_REJECTED;
        }
    }
    GdkKeymap *keymap = gdk_keymap_get_for_display(gdk_window_get_display(top));
    GdkKeymapKey *entries = NULL;
    gint count = 0;
    if (!gdk_keymap_get_entries_for_keyval(keymap, keyKeyval, &entries, &count) || count == 0) {
        g_free(entries);
        *why = "the keymap of the display has no key for the key name";
        return SP_INPUT_REJECTED;
    }
    GdkKeymapKey entry = entries[0];
    g_free(entries);
    guint state = modifierState(keymap, modifiers);
    // A character of the second level of its key, such as an upper case letter, is typed with Shift, as a person types it.
    if (!named && entry.level % 2 == 1) state |= GDK_SHIFT_MASK;
    guint keyval = textKeyval;
    if (!keyval) {
        GdkModifierType consumed;
        gint level, group;
        if (!gdk_keymap_translate_keyboard_state(keymap, entry.keycode, state, entry.group, &keyval, &group, &level, &consumed)) {
            *why = "the keymap of the display translates no keyval for the key";
            return SP_INPUT_REJECTED;
        }
    }
    GdkEvent *event = gdk_event_new(down ? GDK_KEY_PRESS : GDK_KEY_RELEASE);
    event->key.window = g_object_ref(top);
    event->key.time = eventTime(top);
    event->key.state = state;
    event->key.keyval = keyval;
    event->key.hardware_keycode = (guint16)entry.keycode;
    event->key.group = (guint8)entry.group;
    gunichar character = gdk_keyval_to_unicode(keyval);
    char utf8[8] = {0};
    if (character && !g_unichar_iscntrl(character)) g_unichar_to_utf8(character, utf8);
    event->key.string = g_strdup(utf8);
    event->key.length = (gint)strlen(utf8);
    GdkDevice *keyboard = seatDevice(top, true);
    if (keyboard) {
        gdk_event_set_device(event, keyboard);
        gdk_event_set_source_device(event, keyboard);
    }
    *built = event;
    return SP_INPUT_DELIVERED;
}

// Gives the key event of call to window, after the keys that wait for the activation of another window and after the activation
// of window, and writes the record of a key that it sends or refuses. The caller keeps event and call.
static sp_input_result deliverKey(GtkWindow *window, GdkEvent *event, const keyCall *call, const char **why) {
    // The keys that wait for another window go first, in their order.
    if (heldWindow && heldWindow != window) releaseKeys();
    bool entering = !gtk_window_is_active(window);
    if (entering && !sp_input_virtual_enter(window)) {
        *why = "another window of the application is active";
        logKey(window, call, SP_INPUT_INACTIVE, *why, keyResponder(window), false);
        return SP_INPUT_INACTIVE;
    }
    if (entering || heldWindow == window) {
        holdKey(window, event, call);
        return SP_INPUT_DELIVERED;
    }
    sendKey(window, event, call);
    return SP_INPUT_DELIVERED;
}

// Delivers a key that waited for the keyboard of its window (window_keyboard.h), or records the key that the close of its window
// dropped. The caller of sp_input_key had its answer when the key began to wait, so a refusal at the delivery is also written to
// the application log as an error.
static void deliverWaitedKey(GtkWindow *window, GdkEvent *event, void *context, bool dropped) {
    keyCall *call = context;
    const char *why = "";
    if (dropped) {
        logKey(window, call, SP_INPUT_REJECTED, "the window closed while the key waited", keyResponder(window), false);
        freeCall(call);
        return;
    }
    if (!sp_input_window_shown(window)) {
        why = "the window is not shown";
        logKey(window, call, SP_INPUT_REJECTED, why, keyResponder(window), false);
    } else if (deliverKey(window, event, call, &why) == SP_INPUT_DELIVERED) {
        freeCall(call);
        return;
    }
    freeCall(call);
    char *text = g_strdup_printf("a key that waited for the keyboard of its window was not delivered: %s", why);
    sp_log_error("key wait", text);
    g_free(text);
}

// A key of a window whose keys wait for the keyboard of the window waits with them and answers SP_INPUT_DELIVERED; its delivery
// comes at the end of the wait, which writes its record.
static sp_input_result keyInput(void *window, const char *key, const char *text, unsigned modifiers, bool down, const char **why) {
    GdkEvent *event;
    sp_input_result result = keyEvent(window, key, text, modifiers, down, why, &event);
    keyCall *call = newCall(key, text, modifiers, down);
    if (result != SP_INPUT_DELIVERED) {
        logKey(window, call, result, *why, keyResponder(window), false);
        freeCall(call);
        return result;
    }
    // A key down ends the open layout transactions before it waits or goes on, as a key down of the X server does.
    if (down) sp_surface_layout_end_by_input();
    call->held = true;
    if (sp_window_keys_take(GTK_WINDOW(window), event, true, deliverWaitedKey, call)) return SP_INPUT_DELIVERED;
    call->held = false;
    result = deliverKey(GTK_WINDOW(window), event, call, why);
    gdk_event_free(event);
    freeCall(call);
    return result;
}

sp_input_result sp_input_key(void *window, const char *key, const char *text, unsigned modifiers, bool down, const char **reason) {
    const char *why = "";
    sp_input_result result = keyInput(window, key, text, modifiers, down, &why);
    if (reason) *reason = why;
    return result;
}

static long textUnits(const char *text) {
    long units = 0;
    for (const char *at = text; *at; at = g_utf8_next_char(at)) units += g_utf8_get_char(at) >= 0x10000 ? 2 : 1;
    return units;
}

// Whether the UTF-16 offset units of text falls at the end of a character of text.
static bool characterBoundary(const char *text, long units) {
    long counted = 0;
    for (const char *at = text; counted < units; at = g_utf8_next_char(at)) {
        if (!*at) return false;
        counted += g_utf8_get_char(at) >= 0x10000 ? 2 : 1;
    }
    return counted == units;
}

static sp_input_result textInput(void *handle, sp_input_text_phase phase, const char *text, long selectionStart,
    long selectionLength, long replacementStart, long replacementLength, const char **why) {
    if (!onMainThread() || !GTK_IS_WINDOW(handle)) {
        *why = "no window or not the main thread";
        return SP_INPUT_REJECTED;
    }
    GtkWindow *window = GTK_WINDOW(handle);
    if (!gtk_widget_get_window(GTK_WIDGET(window)) || !sp_input_window_shown(window)) {
        *why = "the window is not shown";
        return SP_INPUT_REJECTED;
    }
    if (phase != SP_INPUT_TEXT_MARK && phase != SP_INPUT_TEXT_INSERT && phase != SP_INPUT_TEXT_UNMARK) {
        *why = "unknown phase of a composition step";
        return SP_INPUT_REJECTED;
    }
    if (phase != SP_INPUT_TEXT_UNMARK && (!text || !g_utf8_validate(text, -1, NULL))) {
        *why = "a step of a composition needs a text in UTF-8";
        return SP_INPUT_REJECTED;
    }
    if (phase == SP_INPUT_TEXT_MARK) {
        long length = textUnits(text);
        if (selectionStart < 0 || selectionLength < 0 || selectionStart > length || selectionLength > length - selectionStart ||
            !characterBoundary(text, selectionStart) || !characterBoundary(text, selectionStart + selectionLength)) {
            *why = "the selection is outside the marked text";
            return SP_INPUT_REJECTED;
        }
    }
    if (replacementStart < -1 || (replacementStart >= 0 && replacementLength < 0)) {
        *why = "a replacement start is -1 or an offset in the marked text";
        return SP_INPUT_REJECTED;
    }
    // A step of a composition keeps its order after the keys of the window: a key that waits for the keyboard of the window or
    // for the activation of the window would come after the step.
    if (heldWindow == window || sp_window_keys_wait_state(window, &(bool){false}, &(bool){false})) {
        *why = "keys of the window wait for its keyboard; a step of a composition does not pass them";
        return SP_INPUT_REJECTED;
    }
    if (heldWindow) releaseKeys();
    if (!gtk_window_is_active(window) && !sp_input_virtual_enter(window)) {
        *why = "another window of the application is active";
        return SP_INPUT_INACTIVE;
    }
    GtkWidget *focus = gtk_window_get_focus(window);
    if (focus && sp_region_is(focus)) {
        return sp_region_input_text(focus, phase, text, selectionStart, selectionLength, replacementStart, replacementLength, why);
    }
    if (focus && WEBKIT_IS_WEB_VIEW(focus)) {
        return sp_webview_input_text(WEBKIT_WEB_VIEW(focus), phase, text, selectionStart, selectionLength, replacementStart,
            replacementLength, why);
    }
    *why = "the focus of the window is no text input client";
    return SP_INPUT_REJECTED;
}

// A refusal is written to the application log, because the answer of sp_input_text carries no reason.
sp_input_result sp_input_text(void *window, sp_input_text_phase phase, const char *text, long selectionStart, long selectionLength,
    long replacementStart, long replacementLength) {
    const char *why = "";
    sp_input_result result =
        textInput(window, phase, text, selectionStart, selectionLength, replacementStart, replacementLength, &why);
    if (result != SP_INPUT_DELIVERED) {
        char *detail = g_strdup_printf("a step of a composition is refused: %s", why);
        sp_log_error("input text", detail);
        g_free(detail);
    }
    return result;
}
