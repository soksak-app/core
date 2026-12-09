// The state and the operations of a foreign top-level window (foreign_top.h, docs/spec/hosts.md#linux-state).
#define _GNU_SOURCE
#include "foreign_top.h"
#include "main_thread_linux.h"
#include "observe_glib.h"
#include "window_reveal.h"

#include <X11/Xlib-xcb.h>
#include <X11/extensions/XInput2.h>
#include <gdk/gdkx.h>
#include <glib.h>
#include <gtk/gtk.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <xcb/shape.h>
#include <xcb/xcb.h>

// Returns a new text that the caller frees with free.
static char *failureText(const char *format, ...) {
    va_list arguments;
    va_start(arguments, format);
    char *text = NULL;
    if (vasprintf(&text, format, arguments) < 0) {
        fprintf(stderr, "error: foreign top-level window: no memory for an error text\n");
        abort();
    }
    va_end(arguments);
    return text;
}

// The failure of request for top: the error that the X server answered, which the function frees, or the end of the connection.
static char *xFailure(const char *request, uint32_t top, xcb_generic_error_t *error) {
    if (error == NULL) return failureText("%s of window 0x%x: the connection to the X server ended", request, top);
    char *text = failureText("the X server answered %s of window 0x%x with error %u", request, top, error->error_code);
    free(error);
    return text;
}

// The default GdkDisplay when it is an X11 display, or NULL with *failure set.
static GdkDisplay *x11Display(char **failure) {
    GdkDisplay *display = gdk_display_get_default();
    if (display == NULL || !GDK_IS_X11_DISPLAY(display)) {
        *failure = failureText("no X11 display is open");
        return NULL;
    }
    return display;
}

// The XCB connection of the Xlib connection of GDK, after the requests that GDK has not sent yet, so a request that GDK made before
// counts, or NULL with *failure set.
static xcb_connection_t *gdkConnection(GdkDisplay **display, char **failure) {
    *display = x11Display(failure);
    if (*display == NULL) return NULL;
    Display *xdisplay = GDK_DISPLAY_XDISPLAY(*display);
    XFlush(xdisplay);
    return XGetXCBConnection(xdisplay);
}

static xcb_atom_t atom(GdkDisplay *display, const char *name) {
    return (xcb_atom_t)gdk_x11_get_xatom_by_name_for_display(display, name);
}

// Waits for the answer of a request without a reply and sets *failure when the X server answered it with an error.
static bool checked(xcb_connection_t *connection, xcb_void_cookie_t cookie, const char *request, uint32_t top, char **failure) {
    xcb_generic_error_t *error = xcb_request_check(connection, cookie);
    if (error == NULL && xcb_connection_has_error(connection) == 0) return true;
    *failure = xFailure(request, top, error);
    return false;
}

// Sets *focused to whether the input focus of the X server lies in top or in a window inside it, read along the window tree from
// the focus toward the root window. The focus None or PointerRoot names no window.
static bool focusIn(xcb_connection_t *connection, uint32_t top, xcb_get_input_focus_cookie_t cookie, bool *focused,
    char **failure) {
    *focused = false;
    xcb_generic_error_t *error = NULL;
    xcb_get_input_focus_reply_t *focus = xcb_get_input_focus_reply(connection, cookie, &error);
    if (focus == NULL) {
        *failure = xFailure("GetInputFocus", top, error);
        return false;
    }
    uint32_t current = focus->focus;
    free(focus);
    while (current != XCB_NONE && current != XCB_INPUT_FOCUS_POINTER_ROOT) {
        if (current == top) {
            *focused = true;
            return true;
        }
        xcb_query_tree_reply_t *tree = xcb_query_tree_reply(connection, xcb_query_tree(connection, current), &error);
        if (tree == NULL) {
            *failure = xFailure("QueryTree of the focus window", top, error);
            return false;
        }
        // The parent of the root window is None.
        current = tree->parent;
        free(tree);
    }
    return true;
}

bool sp_foreign_top_read(uint32_t top, sp_foreign_top_state *state, char **failure) {
    *failure = NULL;
    *state = (sp_foreign_top_state){0};
    GdkDisplay *display = NULL;
    xcb_connection_t *connection = gdkConnection(&display, failure);
    if (connection == NULL) return false;
    xcb_atom_t vertical = atom(display, "_NET_WM_STATE_MAXIMIZED_VERT"), horizontal = atom(display, "_NET_WM_STATE_MAXIMIZED_HORZ"),
               fullscreen = atom(display, "_NET_WM_STATE_FULLSCREEN"), hidden = atom(display, "_NET_WM_STATE_HIDDEN");
    // The requests go out before the first reply is read, so the read waits for one round trip.
    xcb_get_geometry_cookie_t geometryCookie = xcb_get_geometry(connection, top);
    xcb_get_property_cookie_t statesCookie =
        xcb_get_property(connection, 0, top, atom(display, "_NET_WM_STATE"), XCB_ATOM_ATOM, 0, 1024);
    xcb_get_input_focus_cookie_t focusCookie = xcb_get_input_focus(connection);
    xcb_generic_error_t *error = NULL;
    xcb_get_geometry_reply_t *geometry = xcb_get_geometry_reply(connection, geometryCookie, &error);
    if (geometry == NULL) {
        *failure = xFailure("GetGeometry", top, error);
        xcb_discard_reply(connection, statesCookie.sequence);
        xcb_discard_reply(connection, focusCookie.sequence);
        return false;
    }
    state->width = geometry->width;
    state->height = geometry->height;
    xcb_window_t root = geometry->root;
    free(geometry);
    xcb_get_property_reply_t *states = xcb_get_property_reply(connection, statesCookie, &error);
    if (states == NULL) {
        *failure = xFailure("GetProperty _NET_WM_STATE", top, error);
        xcb_discard_reply(connection, focusCookie.sequence);
        return false;
    }
    bool hasVertical = false, hasHorizontal = false;
    if (states->type == XCB_ATOM_ATOM && states->format == 32) {
        const xcb_atom_t *atoms = xcb_get_property_value(states);
        int count = xcb_get_property_value_length(states) / (int)sizeof(xcb_atom_t);
        for (int at = 0; at < count; at++) {
            hasVertical = hasVertical || atoms[at] == vertical;
            hasHorizontal = hasHorizontal || atoms[at] == horizontal;
            state->fullscreen = state->fullscreen || atoms[at] == fullscreen;
            state->hidden = state->hidden || atoms[at] == hidden;
        }
    }
    free(states);
    state->maximized = hasVertical && hasHorizontal;
    if (!focusIn(connection, top, focusCookie, &state->focused, failure)) return false;
    xcb_translate_coordinates_reply_t *place =
        xcb_translate_coordinates_reply(connection, xcb_translate_coordinates(connection, top, root, 0, 0), &error);
    if (place == NULL) {
        *failure = xFailure("TranslateCoordinates", top, error);
        return false;
    }
    state->x = place->dst_x;
    state->y = place->dst_y;
    free(place);
    return true;
}

bool sp_foreign_top_title(uint32_t top, char **title, char **failure) {
    *failure = NULL;
    *title = NULL;
    GdkDisplay *display = NULL;
    xcb_connection_t *connection = gdkConnection(&display, failure);
    if (connection == NULL) return false;
    xcb_generic_error_t *error = NULL;
    xcb_get_property_reply_t *reply = xcb_get_property_reply(connection,
        xcb_get_property(connection, 0, top, atom(display, "_NET_WM_NAME"), atom(display, "UTF8_STRING"), 0, UINT32_MAX / 4),
        &error);
    if (reply == NULL) {
        *failure = xFailure("GetProperty _NET_WM_NAME", top, error);
        return false;
    }
    // A property of another type or format gives no value, as a window without the property.
    int length = reply->format == 8 ? xcb_get_property_value_length(reply) : 0;
    const char *value = xcb_get_property_value(reply);
    if (!g_utf8_validate(value, length, NULL)) {
        free(reply);
        *failure = failureText("_NET_WM_NAME of window 0x%x is no UTF-8 text", top);
        return false;
    }
    *title = strndup(value, (size_t)length);
    free(reply);
    if (*title == NULL) {
        fprintf(stderr, "error: foreign top-level window: no memory for a title of %d bytes\n", length);
        abort();
    }
    return true;
}

bool sp_foreign_top_set_title(uint32_t top, const char *title, char **failure) {
    *failure = NULL;
    GdkDisplay *display = NULL;
    xcb_connection_t *connection = gdkConnection(&display, failure);
    if (connection == NULL) return false;
    uint32_t length = (uint32_t)strlen(title);
    // GPUI writes the UTF-8 bytes of the title to WM_NAME of the type STRING as well, so a window manager that reads only WM_NAME
    // shows the same bytes.
    return checked(connection,
               xcb_change_property_checked(connection, XCB_PROP_MODE_REPLACE, top, XCB_ATOM_WM_NAME, XCB_ATOM_STRING, 8, length,
                   title),
               "ChangeProperty WM_NAME", top, failure) &&
        checked(connection,
            xcb_change_property_checked(connection, XCB_PROP_MODE_REPLACE, top, atom(display, "_NET_WM_NAME"),
                atom(display, "UTF8_STRING"), 8, length, title),
            "ChangeProperty _NET_WM_NAME", top, failure);
}

bool sp_foreign_top_focus(uint32_t top, char **failure) {
    *failure = NULL;
    GdkDisplay *display = x11Display(failure);
    return display != NULL && sp_window_activate_top(display, top, failure);
}

bool sp_foreign_top_focused(uint32_t top, bool *focused, char **failure) {
    *failure = NULL;
    *focused = false;
    GdkDisplay *display = NULL;
    xcb_connection_t *connection = gdkConnection(&display, failure);
    return connection != NULL && focusIn(connection, top, xcb_get_input_focus(connection), focused, failure);
}

bool sp_foreign_top_close(uint32_t top, char **failure) {
    *failure = NULL;
    GdkDisplay *display = NULL;
    xcb_connection_t *connection = gdkConnection(&display, failure);
    if (connection == NULL) return false;
    xcb_client_message_event_t message = {
        .response_type = XCB_CLIENT_MESSAGE,
        .format = 32,
        .window = top,
        .type = atom(display, "WM_PROTOCOLS"),
        .data.data32 = {atom(display, "WM_DELETE_WINDOW"), XCB_CURRENT_TIME, 0, 0, 0},
    };
    // An event without an event mask goes to the client that created the window.
    return checked(connection, xcb_send_event_checked(connection, 0, top, XCB_EVENT_MASK_NO_EVENT, (const char *)&message),
        "SendEvent WM_DELETE_WINDOW", top, failure);
}

static bool configure(uint32_t top, uint16_t mask, const uint32_t *values, char **failure) {
    *failure = NULL;
    GdkDisplay *display = NULL;
    xcb_connection_t *connection = gdkConnection(&display, failure);
    if (connection == NULL) return false;
    return checked(connection, xcb_configure_window_checked(connection, top, mask, values), "ConfigureWindow", top, failure);
}

bool sp_foreign_top_resize(uint32_t top, uint32_t width, uint32_t height, char **failure) {
    const uint32_t values[] = {width, height};
    return configure(top, XCB_CONFIG_WINDOW_WIDTH | XCB_CONFIG_WINDOW_HEIGHT, values, failure);
}

bool sp_foreign_top_move(uint32_t top, int32_t x, int32_t y, char **failure) {
    // The X protocol carries a coordinate of a ConfigureWindow in 32 bits as a signed value.
    const uint32_t values[] = {(uint32_t)x, (uint32_t)y};
    return configure(top, XCB_CONFIG_WINDOW_X | XCB_CONFIG_WINDOW_Y, values, failure);
}

bool sp_foreign_top_stack_above(uint32_t top, uint32_t sibling, char **failure) {
    // The values follow the order of the bits of the mask: the sibling, then the stack mode.
    const uint32_t values[] = {sibling, XCB_STACK_MODE_ABOVE};
    return configure(top, XCB_CONFIG_WINDOW_SIBLING | XCB_CONFIG_WINDOW_STACK_MODE, values, failure);
}

bool sp_foreign_top_shape(uint32_t top, const sp_foreign_top_rect *rects, uint32_t count, bool bounding, char **failure) {
    *failure = NULL;
    GdkDisplay *display = NULL;
    xcb_connection_t *connection = gdkConnection(&display, failure);
    if (connection == NULL) return false;
    const xcb_query_extension_reply_t *shape = xcb_get_extension_data(connection, &xcb_shape_id);
    if (shape == NULL || !shape->present) {
        *failure = failureText("the X server has no SHAPE extension for window 0x%x", top);
        return false;
    }
    // sp_foreign_top_rect has the layout of xcb_rectangle_t: two signed and two unsigned 16-bit values.
    const xcb_rectangle_t *rectangles = (const xcb_rectangle_t *)rects;
    if (!checked(connection,
            xcb_shape_rectangles_checked(connection, XCB_SHAPE_SO_SET, XCB_SHAPE_SK_INPUT, XCB_CLIP_ORDERING_UNSORTED, top, 0, 0,
                count, rectangles),
            "ShapeRectangles input", top, failure))
        return false;
    if (!bounding) return true;
    return checked(connection,
        xcb_shape_rectangles_checked(connection, XCB_SHAPE_SO_SET, XCB_SHAPE_SK_BOUNDING, XCB_CLIP_ORDERING_UNSORTED, top, 0, 0,
            count, rectangles),
        "ShapeRectangles bounding", top, failure);
}

// The top layer of each window by its window id, which the captures read on their workers.
static GMutex layerLock;
static GHashTable *layers;

void sp_foreign_top_set_layer(uint32_t top, uint32_t layer) {
    g_mutex_lock(&layerLock);
    if (layers == NULL) layers = g_hash_table_new(g_direct_hash, g_direct_equal);
    if (layer == 0) g_hash_table_remove(layers, GUINT_TO_POINTER(top));
    else g_hash_table_insert(layers, GUINT_TO_POINTER(top), GUINT_TO_POINTER(layer));
    g_mutex_unlock(&layerLock);
}

uint32_t sp_foreign_top_layer(uint32_t top) {
    g_mutex_lock(&layerLock);
    uint32_t layer = layers == NULL ? 0 : GPOINTER_TO_UINT(g_hash_table_lookup(layers, GUINT_TO_POINTER(top)));
    g_mutex_unlock(&layerLock);
    return layer;
}

bool sp_foreign_top_composited(uint32_t top, bool *composited, char **failure) {
    *failure = NULL;
    *composited = false;
    GdkDisplay *display = NULL;
    xcb_connection_t *connection = gdkConnection(&display, failure);
    if (connection == NULL) return false;
    char name[32];
    // The default screen of the Xlib display of GDK, which GDK opens on the one screen it uses (gdk_x11_screen_get_screen_number
    // is deprecated since GTK 3.22).
    snprintf(name, sizeof name, "_NET_WM_CM_S%d", XDefaultScreen(gdk_x11_display_get_xdisplay(display)));
    xcb_generic_error_t *error = NULL;
    xcb_get_selection_owner_reply_t *owner =
        xcb_get_selection_owner_reply(connection, xcb_get_selection_owner(connection, atom(display, name)), &error);
    if (owner == NULL) {
        *failure = xFailure("GetSelectionOwner", top, error);
        return false;
    }
    *composited = owner->owner != XCB_NONE;
    free(owner);
    return true;
}

bool sp_foreign_top_maximize(uint32_t top, bool maximized, char **failure) {
    *failure = NULL;
    GdkDisplay *display = NULL;
    xcb_connection_t *connection = gdkConnection(&display, failure);
    if (connection == NULL) return false;
    xcb_client_message_event_t message = {
        .response_type = XCB_CLIENT_MESSAGE,
        .format = 32,
        .window = top,
        .type = atom(display, "_NET_WM_STATE"),
        .data.data32 = {maximized ? 1 : 0, atom(display, "_NET_WM_STATE_MAXIMIZED_VERT"),
            atom(display, "_NET_WM_STATE_MAXIMIZED_HORZ"), 1, 0},
    };
    xcb_window_t root = (xcb_window_t)GDK_WINDOW_XID(gdk_screen_get_root_window(gdk_display_get_default_screen(display)));
    return checked(connection,
        xcb_send_event_checked(connection, 0, root,
            XCB_EVENT_MASK_SUBSTRUCTURE_REDIRECT | XCB_EVENT_MASK_SUBSTRUCTURE_NOTIFY, (const char *)&message),
        "SendEvent _NET_WM_STATE", top, failure);
}

// The observation of one foreign top-level window, held as data of its GdkWindow, which GDK finalizes after the destroy of the X
// window. framed is false until the first ConfigureNotify gave the frame.
typedef struct {
    uint32_t top;
    sp_foreign_top_changed changed;
    void *context;
    bool framed;
    int x;
    int y;
    unsigned width;
    unsigned height;
} observation;

static const char *const observationKey = "sp-foreign-top-observation";

// The major opcode of the X Input extension, whose focus events GDK selects for GDK_FOCUS_CHANGE_MASK.
static int inputOpcode;

typedef struct {
    observation *watched;
    int change;
} changeDelivery;

static void changeOnWorker(void *context) {
    changeDelivery *delivery = context;
    delivery->watched->changed(delivery->watched->context, delivery->watched->top, delivery->change);
}

// Reports a change of the window to the function of the observation in a task of the worker (main_thread_linux.h).
static void report(observation *watched, int change) {
    changeDelivery delivery = {watched, change};
    hostRunOnWorker(changeOnWorker, &delivery);
}

static GdkFilterReturn topChanged(GdkXEvent *xevent, GdkEvent *event, gpointer data) {
    (void)event;
    XEvent *x = xevent;
    observation *watched = data;
    if (x->type == ConfigureNotify && x->xconfigure.window == watched->top) {
        bool resized = !watched->framed || watched->width != (unsigned)x->xconfigure.width ||
            watched->height != (unsigned)x->xconfigure.height;
        bool moved = !watched->framed || watched->x != x->xconfigure.x || watched->y != x->xconfigure.y;
        watched->framed = true;
        watched->x = x->xconfigure.x;
        watched->y = x->xconfigure.y;
        watched->width = (unsigned)x->xconfigure.width;
        watched->height = (unsigned)x->xconfigure.height;
        if (resized) report(watched, SP_FOREIGN_TOP_RESIZED);
        if (moved) report(watched, SP_FOREIGN_TOP_MOVED);
    } else if (x->type == DestroyNotify && x->xdestroywindow.window == watched->top) {
        report(watched, SP_FOREIGN_TOP_DESTROYED);
    } else if (x->type == GenericEvent && x->xcookie.extension == inputOpcode && x->xcookie.data != NULL &&
               (x->xcookie.evtype == XI_FocusIn || x->xcookie.evtype == XI_FocusOut)) {
        const XIFocusInEvent *focus = x->xcookie.data;
        bool counted = focus->detail == XINotifyAncestor || focus->detail == XINotifyVirtual ||
            focus->detail == XINotifyNonlinear || focus->detail == XINotifyNonlinearVirtual;
        if (focus->event == watched->top && counted)
            report(watched, x->xcookie.evtype == XI_FocusIn ? SP_FOREIGN_TOP_FOCUSED : SP_FOREIGN_TOP_UNFOCUSED);
    }
    return GDK_FILTER_CONTINUE;
}

bool sp_foreign_top_observe(uint32_t top, sp_foreign_top_changed changed, void *context, char **failure) {
    *failure = NULL;
    GdkDisplay *display = x11Display(failure);
    if (display == NULL) return false;
    int event = 0, error = 0;
    if (inputOpcode == 0 && !XQueryExtension(GDK_DISPLAY_XDISPLAY(display), "XInputExtension", &inputOpcode, &event, &error)) {
        *failure = failureText("the X server has no X Input extension, whose focus events GDK selects");
        return false;
    }
    GdkWindow *surface = gdk_x11_window_foreign_new_for_display(display, top);
    if (surface == NULL) {
        *failure = failureText("GDK made no window for the top-level window 0x%x", top);
        return false;
    }
    observation *watched = g_object_get_data(G_OBJECT(surface), observationKey);
    if (watched != NULL) {
        watched->changed = changed;
        watched->context = context;
        g_object_unref(surface);
        return true;
    }
    watched = g_new0(observation, 1);
    watched->top = top;
    watched->changed = changed;
    watched->context = context;
    // The event mask of a connection belongs to that connection, so the selection changes no mask of another client.
    gdk_window_set_events(surface, gdk_window_get_events(surface) | GDK_STRUCTURE_MASK | GDK_FOCUS_CHANGE_MASK);
    if (!sp_observe_gdk_filter("foreign_top.changes", SP_OBSERVE_COUNT, surface, "the changes of a foreign top-level window",
            topChanged, watched)) {
        g_free(watched);
        g_object_unref(surface);
        *failure = failureText("the filter of the changes of window 0x%x is not registered", top);
        return false;
    }
    g_object_set_data_full(G_OBJECT(surface), observationKey, watched, g_free);
    g_object_unref(surface);
    return true;
}

// The key of the GtkWindow parents that sp_foreign_top_parent made, which the release requires.
static const char *const parentKey = "sp-foreign-top-parent";

bool sp_foreign_top_parent(uint32_t top, void **parent, char **failure) {
    *parent = NULL;
    *failure = NULL;
    GdkDisplay *display = x11Display(failure);
    if (display == NULL) return false;
    GdkWindow *surface = gdk_x11_window_foreign_new_for_display(display, top);
    if (surface == NULL) {
        *failure = failureText("GDK made no window for the top-level window 0x%x", top);
        return false;
    }
    GtkWidget *window = gtk_window_new(GTK_WINDOW_TOPLEVEL);
    // The window holds the reference of surface that the call above returned, which the release gives back.
    gtk_widget_set_window(window, surface);
    gtk_widget_set_realized(window, TRUE);
    g_object_set_data(G_OBJECT(window), parentKey, surface);
    *parent = window;
    return true;
}

bool sp_foreign_top_parent_release(void *parent, char **failure) {
    *failure = NULL;
    GdkWindow *surface = GTK_IS_WINDOW(parent) ? g_object_get_data(G_OBJECT(parent), parentKey) : NULL;
    if (surface == NULL) {
        *failure = failureText("the window %p is no parent that sp_foreign_top_parent made", parent);
        return false;
    }
    GtkWidget *window = parent;
    g_object_set_data(G_OBJECT(window), parentKey, NULL);
    // A window that is not realized unrealizes nothing at its destruction, and NULL removes the GdkWindow without a reference.
    gtk_widget_set_realized(window, FALSE);
    gtk_widget_set_window(window, NULL);
    g_object_unref(surface);
    gtk_widget_destroy(window);
    return true;
}
