// The keyboard of the workbench of a window on Linux (window_keyboard.h).
//
// The keys of the X server wait in front of gtk_main_do_event: the library installs the event function of GDK
// (gdk_event_handler_set), which takes a key event of a window whose keys wait and gives every other event to gtk_main_do_event, as
// the macOS implementation stands in front of -[NSApplication sendEvent:]. GTK installs gtk_main_do_event as that function in
// gtk_init and no framework of the hosts (tao, wry, Wails, mygo) installs another, so the library calls it for every event that it
// does not take. A key of the toplevel goes from there to the focus widget of the window, so no widget, a key handler of a framework
// included, sees a key that waits, and each sees it once when the wait ends. An event made in the process does not pass the event
// function: sp_input_key gives its key to the key wait itself.
#include "window_keyboard.h"

#include <gdk/gdkx.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <webkit2/webkit2.h>

#include "application_log.h"
#include "composition_window.h"
#include "event_ring.h"
#include "image_region_linux.h"
#include "input_inject.h"
#include "input_press_context.h"
#include "surface_layout_linux.h"
#include "webview_geometry.h"
#include "webview_input.h"
#include "window_facts.h"

// One key that waits: the event and the function that gives it to its window with its context.
typedef struct {
    GdkEvent *event;
    sp_window_key_deliver deliver;
    void *context;
    bool injected;
    unsigned long number; // the number of the piece in the process, which its records of native.input.held carry
} keyPiece;

// One move of the keyboard of a window: to an image region and its surface host, to a surface host, which the move holds, or to
// the workbench when surface is NULL. A move without focus runs only while the window has no focus widget, as the move after the
// close of a widget of a surface that held the keyboard (sp_window_focus_surface_after_close).
typedef struct {
    GtkWidget *surface;
    bool awaitsRegion;
    GtkWidget *region;
    bool withoutFocus;
} keyboardMove;

// The keyboard state of one window: its key wait, the last move of its keyboard, which the end of a modal runs, and the moves that
// wait for the release of a left press, in their order. The state lives until the window is destroyed.
typedef struct {
    bool waiting;
    bool decision;
    bool modal;
    GQueue keys;
    keyboardMove *last;
    GQueue waitingMoves;
} windowKeyboard;

static GHashTable *keyboards;
// The windows whose open left press began on the workbench (sp_window_pointer_passing).
static GHashTable *workbenchPresses;
static unsigned long pieces;
static bool watching;

static void dropKeys(GtkWindow *window, windowKeyboard *keyboard);

static keyboardMove *newMove(GtkWidget *surface, bool awaitsRegion, GtkWidget *region) {
    keyboardMove *move = g_new0(keyboardMove, 1);
    move->surface = surface ? g_object_ref(surface) : NULL;
    move->awaitsRegion = awaitsRegion;
    move->region = region ? g_object_ref(region) : NULL;
    return move;
}

static void freeMove(gpointer data) {
    keyboardMove *move = data;
    if (!move) return;
    if (move->surface) g_object_unref(move->surface);
    if (move->region) g_object_unref(move->region);
    g_free(move);
}

// The close of a window drops its keys and the moves that wait for a release (docs/spec/native-surfaces.md#keyboard-of-a-surface).
static void windowDestroyed(GtkWidget *widget, gpointer data) {
    (void)data;
    if (workbenchPresses) g_hash_table_remove(workbenchPresses, widget);
    windowKeyboard *keyboard = g_hash_table_lookup(keyboards, widget);
    if (!keyboard) return;
    g_hash_table_remove(keyboards, widget);
    dropKeys(GTK_WINDOW(widget), keyboard);
    freeMove(keyboard->last);
    g_queue_clear_full(&keyboard->waitingMoves, freeMove);
    g_free(keyboard);
}

static windowKeyboard *keyboardOf(GtkWindow *window, bool create) {
    if (!keyboards) keyboards = g_hash_table_new(NULL, NULL);
    windowKeyboard *keyboard = g_hash_table_lookup(keyboards, window);
    if (keyboard || !create) return keyboard;
    keyboard = g_new0(windowKeyboard, 1);
    g_queue_init(&keyboard->keys);
    g_queue_init(&keyboard->waitingMoves);
    g_hash_table_insert(keyboards, window, keyboard);
    g_signal_connect(window, "destroy", G_CALLBACK(windowDestroyed), NULL);
    return keyboard;
}

// The X window of window, which the records name as the macOS records name the window number.
static unsigned long windowNumber(GtkWindow *window) {
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window));
    return surface && GDK_IS_X11_WINDOW(surface) ? gdk_x11_window_get_xid(surface) : 0;
}

static void recordPiece(GtkWindow *window, keyPiece *piece, const char *step) {
    if (!sp_event_gate(SP_CLASS_INPUT, SP_EVENT_DEBUG)) return;
    char fields[256];
    snprintf(fields, sizeof fields, "{\"window\":%lu,\"piece\":%lu,\"step\":\"%s\",\"kind\":\"%s\",\"key\":true,\"press\":false,\"type\":%d}",
        windowNumber(window), piece->number, step, piece->injected ? "call" : "event", piece->injected ? -1 : (int)piece->event->type);
    sp_event(SP_CLASS_INPUT, SP_EVENT_DEBUG, "native.input.held", fields);
}

static void freePiece(keyPiece *piece) {
    gdk_event_free(piece->event);
    g_free(piece);
}

// The close of the window of a key that waits drops the key, which its function hears.
static void dropPiece(GtkWindow *window, keyPiece *piece) {
    recordPiece(window, piece, "dropped");
    piece->deliver(window, piece->event, piece->context, true);
    freePiece(piece);
}

// The close of a window drops the keys that wait and records how many.
static void dropKeys(GtkWindow *window, windowKeyboard *keyboard) {
    unsigned count = 0;
    for (keyPiece *piece; (piece = g_queue_pop_head(&keyboard->keys)); count++) dropPiece(window, piece);
    if (count == 0) return;
    char fields[64];
    snprintf(fields, sizeof fields, "{\"count\":%u,\"reason\":\"closed\"}", count);
    sp_event(SP_CLASS_INPUT, SP_EVENT_WARN, "native.keyboard.wait_dropped", fields);
}

// The GtkWindow of the toplevel of the GdkWindow of an event, or NULL for a GdkWindow of no window of GTK.
static GtkWindow *windowOfEvent(GdkWindow *surface) {
    if (!surface) return NULL;
    gpointer data = NULL;
    gdk_window_get_user_data(gdk_window_get_toplevel(surface), &data);
    if (!GTK_IS_WIDGET(data)) return NULL;
    GtkWidget *top = gtk_widget_get_toplevel(GTK_WIDGET(data));
    return GTK_IS_WINDOW(top) ? GTK_WINDOW(top) : NULL;
}

static void pressEnded(GtkWindow *window, bool lost);

static void deliverPerson(GtkWindow *window, GdkEvent *event, void *context, bool dropped) {
    (void)window;
    (void)context;
    if (!dropped) gtk_main_do_event(event);
}

// The event function of GDK once a key wait, a keyboard move that waits for a release or a layout transaction existed in the
// process: a press or a key down first ends the open layout transactions, a key event of a window whose keys wait then waits, a
// press of a window ends the decision that its keys wait for before the press goes on, and the release of a left press runs the
// keyboard move that waits for it after the release went on. The end of the transactions comes first, so the keys that a press releases and the press
// itself go to the widgets under the committed layout. A key release and the second and third press events of a click end no
// transaction: a key release continues the action of its key down, and GDK reports a GDK_BUTTON_PRESS before each of the others.
static void dispatchEvent(GdkEvent *event) {
    if (event->type == GDK_KEY_PRESS || event->type == GDK_BUTTON_PRESS) sp_surface_layout_end_by_input();
    switch (event->type) {
    case GDK_KEY_PRESS:
    case GDK_KEY_RELEASE: {
        GtkWindow *window = windowOfEvent(event->key.window);
        // GDK frees its event after this function returns, so the wait keeps a copy.
        GdkEvent *copy = gdk_event_copy(event);
        if (window && sp_window_keys_take(window, copy, false, deliverPerson, NULL)) return;
        gdk_event_free(copy);
        break;
    }
    case GDK_BUTTON_PRESS:
    case GDK_2BUTTON_PRESS:
    case GDK_3BUTTON_PRESS: {
        GtkWindow *window = windowOfEvent(event->button.window);
        if (window) sp_window_keys_pressed(window);
        // GDK reports a GDK_BUTTON_PRESS before the second and the third press event of a click, so that event is the press.
        if (window && event->type == GDK_BUTTON_PRESS && event->button.button == 1)
            sp_window_pointer_passing(window, true, event->button.window);
        break;
    }
    case GDK_BUTTON_RELEASE: {
        GtkWindow *window = event->button.button == 1 ? windowOfEvent(event->button.window) : NULL;
        if (window) sp_window_pointer_passing(window, false, event->button.window);
        break;
    }
    default:
        break;
    }
    gtk_main_do_event(event);
    // The move of the keyboard that waits for the release runs after GTK delivered the release, as the macOS implementation runs
    // it after AppKit delivered it. The implicit grab of a press that another client breaks gives the press to that client,
    // which receives its release.
    if (event->type == GDK_BUTTON_RELEASE && event->button.button == 1) {
        GtkWindow *window = windowOfEvent(event->button.window);
        if (window) pressEnded(window, false);
    } else if (event->type == GDK_GRAB_BROKEN && event->grab_broken.implicit && !event->grab_broken.grab_window) {
        GtkWindow *window = windowOfEvent(event->grab_broken.window);
        if (window) pressEnded(window, true);
    }
}

// The event that the event function dispatches now and the number of that dispatch, which sp_window_event_dispatch answers. A
// dispatch inside the dispatch of another event, such as in the main loop of a menu, keeps the outer one and restores it after.
static GdkEvent *dispatching;
static unsigned long dispatchNumber, dispatches;

static void keyboardEvent(GdkEvent *event, gpointer data) {
    (void)data;
    GdkEvent *outerEvent = dispatching;
    unsigned long outerNumber = dispatchNumber;
    dispatching = event;
    dispatchNumber = ++dispatches;
    dispatchEvent(event);
    dispatching = outerEvent;
    dispatchNumber = outerNumber;
}

unsigned long sp_window_event_dispatch(GdkEvent *event) { return event && event == dispatching ? dispatchNumber : 0; }

void sp_window_input_watch(void) {
    if (watching) return;
    watching = true;
    gdk_event_handler_set(keyboardEvent, NULL, NULL);
}

void sp_window_dispatch_event(GdkEvent *event) {
    if (watching) keyboardEvent(event, NULL);
    else gtk_main_do_event(event);
}

bool sp_window_keys_take(GtkWindow *window, GdkEvent *event, bool injected, sp_window_key_deliver deliver, void *context) {
    windowKeyboard *keyboard = keyboardOf(window, false);
    // silent: a window whose keys do not wait takes no key, and the caller keeps and delivers the event.
    if (!keyboard || !keyboard->waiting) return false;
    keyPiece *piece = g_new0(keyPiece, 1);
    piece->event = event;
    piece->deliver = deliver;
    piece->context = context;
    piece->injected = injected;
    piece->number = ++pieces;
    g_queue_push_tail(&keyboard->keys, piece);
    recordPiece(window, piece, "waited");
    return true;
}

// Ends the key wait of window: the keys that waited go in their order. A key whose delivery lets the keys of the window wait again
// waits again with the keys after it, and the destruction of the window during a delivery drops the keys after it.
static void giveKeys(GtkWindow *window, windowKeyboard *keyboard) {
    keyboard->waiting = false;
    keyboard->decision = false;
    keyboard->modal = false;
    GQueue keys = keyboard->keys;
    g_queue_init(&keyboard->keys);
    g_object_ref(window);
    for (keyPiece *piece; (piece = g_queue_pop_head(&keys));) {
        windowKeyboard *now = keyboardOf(window, false);
        if (!now) {
            dropPiece(window, piece);
            continue;
        }
        if (now->waiting) {
            g_queue_push_tail(&now->keys, piece);
            recordPiece(window, piece, "waited");
            continue;
        }
        recordPiece(window, piece, piece->injected ? "ran" : "returned");
        piece->deliver(window, piece->event, piece->context, false);
        freePiece(piece);
    }
    g_object_unref(window);
}

static windowKeyboard *openWait(GtkWindow *window) {
    sp_window_input_watch();
    windowKeyboard *keyboard = keyboardOf(window, true);
    keyboard->waiting = true;
    return keyboard;
}

void sp_window_keys_wait_for_decision(GtkWindow *window) { openWait(window)->decision = true; }

bool sp_window_keys_wait_state(GtkWindow *window, bool *decision, bool *modal) {
    windowKeyboard *keyboard = keyboardOf(window, false);
    bool waiting = keyboard && keyboard->waiting;
    *decision = waiting && keyboard->decision;
    *modal = waiting && keyboard->modal;
    return waiting;
}

// Ends the wait for the decision of window; the keys go when the modal does not wait either.
static void endDecision(GtkWindow *window) {
    windowKeyboard *keyboard = keyboardOf(window, false);
    // silent: a window whose keys do not wait has no decision to end.
    if (!keyboard || !keyboard->waiting) return;
    keyboard->decision = false;
    if (!keyboard->modal) giveKeys(window, keyboard);
}

void sp_window_keys_pressed(GtkWindow *window) {
    windowKeyboard *keyboard = keyboardOf(window, false);
    // silent: a press ends only a wait for the decision; a modal wait keeps the keys at a press.
    if (!keyboard || !keyboard->waiting || !keyboard->decision) return;
    endDecision(window);
}

void sp_window_keys_decided(void *window) {
    if (!GTK_IS_WINDOW(window)) {
        sp_log_error("workbench keyboard", "the decision of the keyboard names no window");
        return;
    }
    endDecision(GTK_WINDOW(window));
}

void sp_window_keys_page_ended(void *window) {
    if (!GTK_IS_WINDOW(window)) {
        sp_log_error("workbench keyboard", "the end of the page names no window");
        return;
    }
    endDecision(GTK_WINDOW(window));
}

void sp_window_modal_hold(void *window) {
    if (!GTK_IS_WINDOW(window)) {
        sp_log_error("modal keyboard", "the modal hold names no window");
        return;
    }
    openWait(GTK_WINDOW(window))->modal = true;
}

// The web view that contains widget, or NULL.
static WebKitWebView *webViewOf(GtkWidget *widget) {
    for (; widget; widget = gtk_widget_get_parent(widget)) {
        if (WEBKIT_IS_WEB_VIEW(widget)) return WEBKIT_WEB_VIEW(widget);
    }
    return NULL;
}

// A press on the workbench (window_keyboard.h): the widget of the GdkWindow that GDK gives the press is in the content of a window
// that holds a surface, outside its surface hosts, and in no web view or in the main web view. GDK gives a press over a surface host
// that takes no pointer there to the widget below, as macOS gives it to the view below a surface host that returns no hit target.
static bool holdsSurface(GtkWindow *window) {
    GPtrArray *hosts = g_ptr_array_new();
    sp_window_surface_hosts(window, hosts);
    bool holds = hosts->len > 0;
    g_ptr_array_free(hosts, TRUE);
    return holds;
}

static bool pressOnWorkbench(GtkWindow *window, GdkWindow *target) {
    gpointer data = NULL;
    if (target) gdk_window_get_user_data(target, &data);
    GtkWidget *content = gtk_bin_get_child(GTK_BIN(window));
    // silent: a window without a surface, a press of no widget and a press outside the content ask no decision, which is the answer.
    if (!holdsSurface(window) || !GTK_IS_WIDGET(data) || !content) return false;
    GtkWidget *widget = data;
    if (widget != content && !gtk_widget_is_ancestor(widget, content)) return false;
    if (sp_surface_host_of(widget)) return false;
    WebKitWebView *page = webViewOf(widget);
    return !page || page == sp_window_main_webview(window);
}

// A left press of window (down) that began on the workbench when onWorkbench is true, or its release.
static void leftPressPassing(GtkWindow *window, bool down, bool onWorkbench) {
    if (!workbenchPresses) workbenchPresses = g_hash_table_new(NULL, NULL);
    if (down) {
        if (onWorkbench) {
            keyboardOf(window, true);
            g_hash_table_add(workbenchPresses, window);
        } else {
            g_hash_table_remove(workbenchPresses, window);
        }
        return;
    }
    if (g_hash_table_remove(workbenchPresses, window)) sp_window_keys_wait_for_decision(window);
}

void sp_window_pointer_passing(GtkWindow *window, bool down, GdkWindow *target) {
    leftPressPassing(window, down, down && pressOnWorkbench(window, target));
}

void sp_window_workbench_left_press(GtkWindow *window, bool down) {
    leftPressPassing(window, down, down && holdsSurface(window));
}

// Whether a modal web view holds the keyboard of window or the keys wait for one to take it. A modal web view is a web view of the
// window other than the main web view and outside the surface hosts, which hold the web views of views and document regions
// (webview_geometry.h). closing is a modal that closes and keeps the keyboard no longer.
static bool modalKeepsKeyboard(GtkWindow *window, GtkWidget *closing) {
    windowKeyboard *keyboard = keyboardOf(window, false);
    if (keyboard && keyboard->waiting && keyboard->modal) return true;
    WebKitWebView *page = webViewOf(gtk_window_get_focus(window));
    // silent: a focus outside a web view, in the main web view or in a surface host is in no modal, which is the answer and not a
    // failure.
    if (!page || page == sp_window_main_webview(window) || sp_surface_host_of(GTK_WIDGET(page))) return false;
    return !(closing && (GTK_WIDGET(page) == closing || gtk_widget_is_ancestor(GTK_WIDGET(page), closing)));
}

// The widget that draws the workbench of a window without a main web view: the first widget of widget, depth first, that takes the
// keyboard.
static GtkWidget *frameworkKeyWidget(GtkWidget *widget) {
    if (gtk_widget_get_can_focus(widget) && gtk_widget_get_visible(widget) && gtk_widget_get_sensitive(widget)) return widget;
    if (!GTK_IS_CONTAINER(widget)) return NULL;
    GList *children = gtk_container_get_children(GTK_CONTAINER(widget));
    GtkWidget *found = NULL;
    for (GList *child = children; child && !found; child = child->next) found = frameworkKeyWidget(child->data);
    g_list_free(children);
    return found;
}

static void focusWorkbenchNow(GtkWindow *window) {
    // The workbench of a composition window is GPUI: a composition window without a focus widget names the focus proxy of GPUI as
    // the target of the keyboard (composition_window.h).
    if (sp_composition_window_is(window)) {
        gtk_window_set_focus(window, NULL);
        return;
    }
    GtkWidget *target = GTK_WIDGET(sp_window_main_webview(window));
    GtkWidget *content = gtk_bin_get_child(GTK_BIN(window));
    if (!target && content) target = frameworkKeyWidget(content);
    // A framework that draws the workbench may remove its widget while the window is destroyed; the workbench of a window in
    // destruction takes no keyboard, and that is no error.
    if (!target && gtk_widget_in_destruction(GTK_WIDGET(window))) return;
    if (!target) {
        sp_log_error("workbench keyboard", "the window has no widget of the workbench that takes the keyboard");
        return;
    }
    sp_widget_take_focus(target);
    if (gtk_window_get_focus(window) != target) {
        char text[128];
        snprintf(text, sizeof text, "%s refused the keyboard", G_OBJECT_TYPE_NAME(target));
        sp_log_error("workbench keyboard", text);
    }
}

// Whether a left press of a person or of a pointer of sp_input_pointer is open in window. A person's button counts while a virtual
// key window is open only as the input of another application, which gives the application no press (input_inject.h).
static bool leftPressOpen(GtkWindow *window) { return (sp_input_person_buttons() & 1) != 0 || sp_input_press_open(window, 0); }

// Gives the keyboard of window to the target of move now. A surface that left the window, as one that closed while its move
// waited, leaves the keyboard to the workbench.
static void runMoveNow(GtkWindow *window, const keyboardMove *move) {
    // silent: a move that ran before this one at the release placed the keyboard, which this move then leaves where it is.
    if (move->withoutFocus && gtk_window_get_focus(window)) return;
    // A region that closed while its move waited leaves the keyboard to its surface.
    if (move->region && sp_region_is(move->region) && gtk_widget_get_toplevel(move->region) == GTK_WIDGET(window))
        sp_surface_give_region_keyboard(move->region);
    else if (move->surface && gtk_widget_get_toplevel(move->surface) == GTK_WIDGET(window))
        sp_surface_give_keyboard(move->surface, move->awaitsRegion);
    else focusWorkbenchNow(window);
}

// Runs the move of the keyboard of window that a call asked for, or lets it wait for the release of the open left press of the
// window: the calls of a press run at its release in the order they came, so the last call decides where the keyboard stays, an
// earlier call still runs, and no move lands inside the gesture of the press (docs/spec/native-surfaces.md#keyboard-of-a-surface).
// The event function sees the release of a person, so it is installed for the wait.
static void runKeyboardMove(GtkWindow *window, const keyboardMove *move) {
    windowKeyboard *keyboard = keyboardOf(window, true);
    if (leftPressOpen(window)) {
        sp_window_input_watch();
        keyboardMove *waiting = newMove(move->surface, move->awaitsRegion, move->region);
        waiting->withoutFocus = move->withoutFocus;
        g_queue_push_tail(&keyboard->waitingMoves, waiting);
        return;
    }
    runMoveNow(window, move);
}

// Runs the moves that wait for the release of a left press of window, once no left press of the window is open. lost tells that
// the press of the person ended without its release in the window, so the person's button no longer holds the window.
static void pressEnded(GtkWindow *window, bool lost) {
    windowKeyboard *keyboard = keyboardOf(window, false);
    // silent: a window without a waiting move has nothing to run at a release.
    if (!keyboard || g_queue_is_empty(&keyboard->waitingMoves)) return;
    if (sp_input_press_open(window, 0) || (!lost && (sp_input_person_buttons() & 1) != 0)) return;
    GQueue moves = keyboard->waitingMoves;
    g_queue_init(&keyboard->waitingMoves);
    g_object_ref(window);
    for (keyboardMove *move; (move = g_queue_pop_head(&moves)); freeMove(move)) {
        // A move that destroys the window drops the moves after it, as the close of the window does.
        if (keyboardOf(window, false) == keyboard) runMoveNow(window, move);
    }
    g_object_unref(window);
}

// Records the move of the keyboard of window as its last move and runs it, unless a modal keeps the keyboard: then the end of the
// modal runs the last move.
static void moveKeyboard(GtkWindow *window, GtkWidget *surface, bool awaitsRegion, GtkWidget *region) {
    windowKeyboard *keyboard = keyboardOf(window, true);
    freeMove(keyboard->last);
    keyboard->last = newMove(surface, awaitsRegion, region);
    if (modalKeepsKeyboard(window, NULL)) return;
    runKeyboardMove(window, keyboard->last);
}

void sp_window_focus_surface(GtkWidget *surface, bool awaitsRegion) {
    GtkWidget *top = gtk_widget_get_toplevel(surface);
    if (!GTK_IS_WINDOW(top)) {
        sp_log_error("surface keyboard", "the surface that the host focuses is not in a window");
        return;
    }
    moveKeyboard(GTK_WINDOW(top), surface, awaitsRegion, NULL);
}

void sp_window_focus_surface_after_close(GtkWidget *surface) {
    GtkWidget *top = gtk_widget_get_toplevel(surface);
    // silent: a surface outside a window holds no keyboard of a window.
    if (!GTK_IS_WINDOW(top)) return;
    const keyboardMove move = {surface, false, NULL, true};
    runKeyboardMove(GTK_WINDOW(top), &move);
}

void sp_window_focus_region(GtkWidget *region) {
    GtkWidget *surface = sp_region_surface_host(region);
    GtkWidget *top = surface ? gtk_widget_get_toplevel(surface) : NULL;
    if (!top || !GTK_IS_WINDOW(top)) {
        sp_log_error("region keyboard", "the image region that the host focuses is in no surface host of a window");
        return;
    }
    moveKeyboard(GTK_WINDOW(top), surface, false, region);
}

void sp_window_surface_closing(GtkWidget *surface) {
    GtkWidget *top = gtk_widget_get_toplevel(surface);
    // silent: a surface outside a window holds no keyboard of a window.
    if (!GTK_IS_WINDOW(top)) return;
    GtkWindow *window = GTK_WINDOW(top);
    windowKeyboard *keyboard = keyboardOf(window, false);
    if (keyboard && keyboard->last && keyboard->last->surface == surface) {
        freeMove(keyboard->last);
        keyboard->last = newMove(NULL, false, NULL);
    }
    GtkWidget *focus = gtk_window_get_focus(window);
    if (!focus || (focus != surface && !gtk_widget_is_ancestor(focus, surface))) return;
    // A move that waits for a release decides where the keyboard goes once the press ends.
    if (keyboard && !g_queue_is_empty(&keyboard->waitingMoves)) return;
    gtk_window_set_focus(window, NULL);
    focusWorkbenchNow(window);
}

void sp_window_press_released(GtkWindow *window, bool lost) { pressEnded(window, lost); }

bool sp_window_focus_webview(void *view, char **error) {
    *error = NULL;
    if (!WEBKIT_IS_WEB_VIEW(view)) {
        *error = strdup("the view is no web view");
        return false;
    }
    GtkWidget *widget = GTK_WIDGET(view);
    GtkWidget *top = gtk_widget_get_toplevel(widget);
    if (!GTK_IS_WINDOW(top) || !gtk_widget_get_visible(top)) {
        *error = strdup("the web view is not in a shown window");
        return false;
    }
    sp_widget_take_focus(widget);
    GtkWidget *focus = gtk_window_get_focus(GTK_WINDOW(top));
    if (focus != widget) {
        char text[160];
        snprintf(text, sizeof text, "the window did not give the web view keyboard focus; %s holds it",
            focus ? G_OBJECT_TYPE_NAME(focus) : "no widget");
        *error = strdup(text);
        return false;
    }
    return true;
}

void sp_window_focus_workbench(void *window) {
    if (!GTK_IS_WINDOW(window)) {
        sp_log_error("workbench keyboard", "the move of the keyboard names no window");
        return;
    }
    moveKeyboard(GTK_WINDOW(window), NULL, false, NULL);
}

void sp_window_modal_hold_end(void *window) {
    if (!GTK_IS_WINDOW(window)) {
        sp_log_error("modal keyboard", "the end of the modal hold names no window");
        return;
    }
    GtkWindow *gtkWindow = GTK_WINDOW(window);
    windowKeyboard *keyboard = keyboardOf(gtkWindow, false);
    // silent: a window without a modal wait has nothing to end.
    if (!keyboard || !keyboard->waiting || !keyboard->modal) return;
    keyboard->modal = false;
    // A modal that closed or failed before it took the keyboard leaves it to the last move that came while the modal waited.
    if (keyboard->last && !modalKeepsKeyboard(gtkWindow, NULL)) runKeyboardMove(gtkWindow, keyboard->last);
    if (!keyboard->decision) giveKeys(gtkWindow, keyboard);
}

bool sp_window_keyboard_after_modal(void *window, void *closing) {
    if (!GTK_IS_WINDOW(window)) {
        sp_log_error("modal keyboard", "the return of the keyboard names no window");
        return false;
    }
    GtkWindow *gtkWindow = GTK_WINDOW(window);
    if (modalKeepsKeyboard(gtkWindow, closing)) return false;
    windowKeyboard *keyboard = keyboardOf(gtkWindow, false);
    const keyboardMove workbench = {NULL, false, NULL};
    runKeyboardMove(gtkWindow, keyboard && keyboard->last ? keyboard->last : &workbench);
    return true;
}
