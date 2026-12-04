// The main web view of a window (window_facts.h, window_facts_linux.h) and the native values of the window state that the host
// publishes (host.window) from GTK, GDK and the X server (docs/spec/hosts.md#linux-state).
#define _GNU_SOURCE
#include "window_facts.h"
#include "window_facts_linux.h"
#include "window_order.h"
#include "activity_observers.h"
#include "application_log.h"
#include "document_region_linux.h"
#include "input_reference.h"
#include "input_virtual.h"
#include "observe.h"
#include "web_process_extension.h"
#include "webview_geometry.h"

#include <X11/Xatom.h>
#include <X11/Xlib-xcb.h>
#include <X11/extensions/Xrandr.h>
#include <gdk/gdkx.h>
#include <json-glib/json-glib.h>
#include <lcms2.h>
#include <math.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <xcb/composite.h>
#include <xcb/res.h>

// The registration of a window: a weak pointer to its main web view, which GObject clears when it disposes the web view. The
// window owns the record, which removes the weak pointer when the window is finalized first.
typedef struct {
    WebKitWebView *main;
} mainRegistration;

static const char *const registrationKey = "soksak-main-webview";

static void endRegistration(gpointer data) {
    mainRegistration *registration = data;
    if (registration->main) g_object_remove_weak_pointer(G_OBJECT(registration->main), (gpointer *)&registration->main);
    g_free(registration);
}

bool sp_window_register_main(GtkWindow *window, WebKitWebView *main, const char **failure) {
    if (!GTK_IS_WINDOW(window) || !WEBKIT_IS_WEB_VIEW(main)
        || gtk_widget_get_toplevel(GTK_WIDGET(main)) != GTK_WIDGET(window)) {
        *failure = "the main web view to register is missing or belongs to another window";
        return false;
    }
    mainRegistration *registered = g_object_get_data(G_OBJECT(window), registrationKey);
    if (registered && registered->main) {
        if (registered->main == main) return true;
        *failure = "the window already has another main web view";
        return false;
    }
    mainRegistration *registration = g_new(mainRegistration, 1);
    registration->main = main;
    g_object_add_weak_pointer(G_OBJECT(main), (gpointer *)&registration->main);
    // Replacing the data ends a registration whose web view was finalized.
    g_object_set_data_full(G_OBJECT(window), registrationKey, registration, endRegistration);
    return true;
}

void *sp_window_main_webview(void *handle) {
    if (!GTK_IS_WINDOW(handle)) return NULL;
    mainRegistration *registration = g_object_get_data(G_OBJECT(handle), registrationKey);
    return registration ? registration->main : NULL;
}

// Returns a new text that the caller frees with free.
static char *failureText(const char *format, ...) {
    va_list arguments;
    va_start(arguments, format);
    char *text = NULL;
    if (vasprintf(&text, format, arguments) < 0) {
        fprintf(stderr, "error: window facts: no memory for an error text\n");
        abort();
    }
    va_end(arguments);
    return text;
}

// An error that a function without an error channel meets goes to the application log.
static void reportFailure(const char *where, char *failure) {
    sp_log_error(where, failure);
    free(failure);
}

static char *xError(const char *request, xcb_generic_error_t *error) {
    char *text = failureText("the X server answered %s with error %u", request, error->error_code);
    free(error);
    return text;
}

static GMutex serverLock;
static xcb_connection_t *server;
static uint32_t serverRoot;
static bool serverComposite;
static bool serverResource;

static bool onMainThread(void) { return gettid() == getpid(); }

xcb_connection_t *sp_window_server(char **failure) {
    *failure = NULL;
    g_mutex_lock(&serverLock);
    xcb_connection_t *connection = server;
    if (connection != NULL) {
        g_mutex_unlock(&serverLock);
        return connection;
    }
    GdkDisplay *display = onMainThread() ? gdk_display_get_default() : NULL;
    int screenNumber = 0;
    if (!onMainThread()) {
        *failure = failureText("the connection to the X server opens on the main thread");
    } else if (display == NULL || !GDK_IS_X11_DISPLAY(display)) {
        *failure = failureText("no X11 display is open");
    } else {
        connection = xcb_connect(gdk_display_get_name(display), &screenNumber);
        int error = xcb_connection_has_error(connection);
        if (error != 0) {
            *failure = failureText("cannot connect to the X server of %s: XCB error %d", gdk_display_get_name(display), error);
            xcb_disconnect(connection);
            connection = NULL;
        }
    }
    if (connection != NULL) {
        xcb_screen_iterator_t screens = xcb_setup_roots_iterator(xcb_get_setup(connection));
        for (int index = 0; index < screenNumber && screens.rem > 0; index++) xcb_screen_next(&screens);
        serverRoot = screens.rem > 0 ? screens.data->root : 0;
        const xcb_query_extension_reply_t *composite = xcb_get_extension_data(connection, &xcb_composite_id);
        if (composite != NULL && composite->present) {
            xcb_composite_query_version_reply_t *version =
                xcb_composite_query_version_reply(connection, xcb_composite_query_version(connection, 0, 4), NULL);
            serverComposite = version != NULL && (version->major_version > 0 || version->minor_version >= 2);
            free(version);
        }
        const xcb_query_extension_reply_t *resource = xcb_get_extension_data(connection, &xcb_res_id);
        if (resource != NULL && resource->present) {
            xcb_res_query_version_reply_t *version =
                xcb_res_query_version_reply(connection, xcb_res_query_version(connection, 1, 2), NULL);
            serverResource = version != NULL &&
                (version->server_major > 1 || (version->server_major == 1 && version->server_minor >= 2));
            free(version);
        }
        if (serverRoot == 0) {
            *failure = failureText("the X server lists no screen %d", screenNumber);
            xcb_disconnect(connection);
            connection = NULL;
        }
    }
    server = connection;
    g_mutex_unlock(&serverLock);
    return connection;
}

char *sp_window_server_composite(void) {
    return serverComposite ? NULL : failureText("the X server has no Composite extension of version 0.2 or later");
}

// The process of the client of window, or 0 when the X server names none.
static pid_t windowProcess(xcb_connection_t *connection, uint32_t window, char **failure) {
    xcb_res_client_id_spec_t spec = { .client = window, .mask = XCB_RES_CLIENT_ID_MASK_LOCAL_CLIENT_PID };
    xcb_generic_error_t *error = NULL;
    xcb_res_query_client_ids_reply_t *reply =
        xcb_res_query_client_ids_reply(connection, xcb_res_query_client_ids(connection, 1, &spec), &error);
    if (reply == NULL) {
        *failure = error ? xError("X-Resource QueryClientIds", error) : failureText("the connection to the X server ended");
        return 0;
    }
    pid_t pid = 0;
    for (xcb_res_client_id_value_iterator_t ids = xcb_res_query_client_ids_ids_iterator(reply); ids.rem > 0;
         xcb_res_client_id_value_next(&ids)) {
        if ((ids.data->spec.mask & XCB_RES_CLIENT_ID_MASK_LOCAL_CLIENT_PID) && ids.data->length >= 4)
            pid = (pid_t)xcb_res_client_id_value_value(ids.data)[0];
    }
    free(reply);
    return pid;
}

// Whether window holds the property atom. A window that the X server no longer knows holds none.
static bool holdsProperty(xcb_connection_t *connection, uint32_t window, xcb_atom_t atom, char **failure) {
    xcb_generic_error_t *error = NULL;
    xcb_get_property_reply_t *reply = xcb_get_property_reply(connection,
        xcb_get_property(connection, 0, window, atom, XCB_GET_PROPERTY_TYPE_ANY, 0, 0), &error);
    if (reply == NULL) {
        if (error != NULL && error->error_code == XCB_WINDOW) {
            free(error);
            return false;
        }
        *failure = error ? xError("GetProperty", error) : failureText("the connection to the X server ended");
        return false;
    }
    bool holds = reply->type != XCB_NONE;
    free(reply);
    return holds;
}

// The client window of an ICCCM window manager under window: the first inferior, depth first, that holds WM_STATE. XmuClientWindow
// of libXmu searches the same way but takes an Xlib display, and this connection is an XCB connection.
static uint32_t inferiorClient(xcb_connection_t *connection, uint32_t window, xcb_atom_t state, char **failure) {
    xcb_generic_error_t *error = NULL;
    xcb_query_tree_reply_t *tree = xcb_query_tree_reply(connection, xcb_query_tree(connection, window), &error);
    if (tree == NULL) {
        if (error != NULL && error->error_code == XCB_WINDOW) free(error);
        else *failure = error ? xError("QueryTree", error) : failureText("the connection to the X server ended");
        return 0;
    }
    xcb_window_t *children = xcb_query_tree_children(tree);
    int count = xcb_query_tree_children_length(tree);
    uint32_t found = 0;
    for (int index = 0; index < count && found == 0 && *failure == NULL; index++) {
        if (holdsProperty(connection, children[index], state, failure)) found = children[index];
    }
    for (int index = 0; index < count && found == 0 && *failure == NULL; index++)
        found = inferiorClient(connection, children[index], state, failure);
    free(tree);
    return found;
}

static uint32_t clientWindow(xcb_connection_t *connection, uint32_t window, xcb_atom_t state, char **failure) {
    if (state == XCB_NONE || holdsProperty(connection, window, state, failure) || *failure != NULL) return window;
    uint32_t client = inferiorClient(connection, window, state, failure);
    return client != 0 ? client : window;
}

// The atom name, or XCB_NONE when no client of the X server named it, so no window holds a property or a value of that name.
static xcb_atom_t existingAtom(xcb_connection_t *connection, const char *name, char **failure) {
    xcb_generic_error_t *error = NULL;
    xcb_intern_atom_reply_t *reply =
        xcb_intern_atom_reply(connection, xcb_intern_atom(connection, 1, strlen(name), name), &error);
    if (reply == NULL) {
        *failure = error ? xError("InternAtom", error) : failureText("the connection to the X server ended");
        return XCB_NONE;
    }
    xcb_atom_t atom = reply->atom;
    free(reply);
    return atom;
}

bool sp_window_rows(xcb_connection_t *connection, uint32_t root, bool processes, sp_window_row **rows, size_t *count,
    char **failure) {
    *failure = NULL;
    *rows = NULL;
    *count = 0;
    if (processes && !serverResource) {
        *failure = failureText("the X server has no X-Resource extension of version 1.2 or later");
        return false;
    }
    xcb_generic_error_t *error = NULL;
    xcb_query_tree_reply_t *tree = xcb_query_tree_reply(connection, xcb_query_tree(connection, root), &error);
    if (tree == NULL) {
        *failure = error ? xError("QueryTree of the root window", error) : failureText("the connection to the X server ended");
        return false;
    }
    xcb_window_t *children = xcb_query_tree_children(tree);
    int length = xcb_query_tree_children_length(tree);
    xcb_get_window_attributes_cookie_t *attributes = calloc((size_t)length + 1, sizeof *attributes);
    xcb_get_geometry_cookie_t *geometries = calloc((size_t)length + 1, sizeof *geometries);
    sp_window_row *found = calloc((size_t)length + 1, sizeof *found);
    if (attributes == NULL || geometries == NULL || found == NULL) {
        fprintf(stderr, "error: window facts: no memory for %d windows\n", length);
        abort();
    }
    // The requests of every window go out before the first reply is read, so the read waits for one round trip.
    for (int index = 0; index < length; index++) {
        attributes[index] = xcb_get_window_attributes(connection, children[index]);
        geometries[index] = xcb_get_geometry(connection, children[index]);
    }
    size_t shown = 0;
    // QueryTree lists the children from bottom to top; the rows go from front to back.
    for (int index = length - 1; index >= 0; index--) {
        xcb_generic_error_t *attributeError = NULL, *geometryError = NULL;
        xcb_get_window_attributes_reply_t *attribute =
            xcb_get_window_attributes_reply(connection, attributes[index], &attributeError);
        xcb_get_geometry_reply_t *geometry = xcb_get_geometry_reply(connection, geometries[index], &geometryError);
        // A window that was destroyed after QueryTree is not shown.
        bool gone = (attributeError && attributeError->error_code == XCB_WINDOW) ||
            (geometryError && geometryError->error_code == XCB_DRAWABLE);
        if (*failure == NULL && !gone && (attribute == NULL || geometry == NULL)) {
            *failure = attributeError ? xError("GetWindowAttributes", attributeError)
                : geometryError ? xError("GetGeometry", geometryError) : failureText("the connection to the X server ended");
            attributeError = geometryError = NULL;
        }
        if (*failure == NULL && !gone && attribute->map_state == XCB_MAP_STATE_VIEWABLE &&
            attribute->_class == XCB_WINDOW_CLASS_INPUT_OUTPUT) {
            found[shown++] = (sp_window_row){
                .window = children[index],
                .x = geometry->x,
                .y = geometry->y,
                .width = geometry->width + 2 * geometry->border_width,
                .height = geometry->height + 2 * geometry->border_width,
                .overrideRedirect = attribute->override_redirect,
            };
        }
        free(attributeError);
        free(geometryError);
        free(attribute);
        free(geometry);
    }
    free(attributes);
    free(geometries);
    free(tree);
    if (*failure == NULL && processes) {
        xcb_atom_t state = existingAtom(connection, "WM_STATE", failure);
        for (size_t index = 0; index < shown && *failure == NULL; index++) {
            uint32_t client = clientWindow(connection, found[index].window, state, failure);
            if (*failure == NULL) found[index].pid = windowProcess(connection, client, failure);
        }
    }
    if (*failure != NULL) {
        free(found);
        return false;
    }
    *rows = found;
    *count = shown;
    return true;
}

// sp_window_top, which sets *known to false and returns true when the X server knows no such window, so a caller tells a window
// that was destroyed from a failure of the X server.
static bool windowTop(xcb_connection_t *connection, uint32_t window, uint32_t *top, bool *known, char **failure) {
    *failure = NULL;
    *top = 0;
    *known = true;
    uint32_t current = window;
    for (;;) {
        xcb_generic_error_t *error = NULL;
        xcb_query_tree_reply_t *tree = xcb_query_tree_reply(connection, xcb_query_tree(connection, current), &error);
        if (tree == NULL) {
            if (error != NULL && error->error_code == XCB_WINDOW) {
                free(error);
                *known = false;
                return true;
            }
            *failure = error ? xError("QueryTree", error) : failureText("the connection to the X server ended");
            return false;
        }
        uint32_t parent = tree->parent, root = tree->root;
        free(tree);
        if (current == root) {
            *failure = failureText("window %u is the root window", window);
            return false;
        }
        if (parent == root) {
            *top = current;
            return true;
        }
        current = parent;
    }
}

bool sp_window_top(xcb_connection_t *connection, uint32_t window, uint32_t *top, char **failure) {
    bool known = true;
    if (!windowTop(connection, window, top, &known, failure)) return false;
    if (known) return true;
    *failure = failureText("the X server knows no window %u", window);
    return false;
}

// The XCB connection of the Xlib connection of GDK, after the requests that GDK has not sent yet, so a request that GDK made before
// counts. XCB returns the errors of the requests of the library to the library, outside the error handler of GDK.
static xcb_connection_t *gdkConnection(GdkWindow *native) {
    Display *display = GDK_WINDOW_XDISPLAY(native);
    XFlush(display);
    return XGetXCBConnection(display);
}

bool sp_window_foreign_top(GtkWindow *window, uint32_t *top, char **failure) {
    *top = 0;
    *failure = NULL;
    GdkWindow *native = GTK_IS_WINDOW(window) ? gtk_widget_get_window(GTK_WIDGET(window)) : NULL;
    if (native == NULL || !GDK_IS_X11_WINDOW(native)) {
        *failure = failureText("the window has no X window of GDK");
        return false;
    }
    if (gdk_window_get_window_type(native) != GDK_WINDOW_FOREIGN) return true;
    xcb_connection_t *connection = gdkConnection(native);
    xcb_atom_t state = existingAtom(connection, "WM_STATE", failure);
    if (*failure != NULL) return false;
    uint32_t current = (uint32_t)gdk_x11_window_get_xid(native);
    for (;;) {
        // No client of the X server named WM_STATE when its atom does not exist, so no window holds it.
        if (state != XCB_NONE && holdsProperty(connection, current, state, failure)) {
            *top = current;
            return true;
        }
        if (*failure != NULL) return false;
        xcb_generic_error_t *error = NULL;
        xcb_query_tree_reply_t *tree = xcb_query_tree_reply(connection, xcb_query_tree(connection, current), &error);
        if (tree == NULL) {
            if (error != NULL && error->error_code == XCB_WINDOW) {
                free(error);
                *failure = failureText("the X server knows no window %u", current);
            } else {
                *failure = error ? xError("QueryTree", error) : failureText("the connection to the X server ended");
            }
            return false;
        }
        uint32_t parent = tree->parent, root = tree->root;
        free(tree);
        if (current == root) {
            *failure = failureText("the foreign window %u lies in no top-level window", (uint32_t)gdk_x11_window_get_xid(native));
            return false;
        }
        if (parent == root) {
            *top = current;
            return true;
        }
        current = parent;
    }
}

// Sets *holds to whether the X window inner is window or lies inside it, read along the window tree from inner toward the root
// window. Returns false and sets *failure (freed with free) when the X server answers a read of the tree with an error.
static bool windowHolds(xcb_connection_t *connection, uint32_t window, uint32_t inner, bool *holds, char **failure) {
    *holds = false;
    for (uint32_t current = inner; current != XCB_NONE;) {
        if (current == window) {
            *holds = true;
            return true;
        }
        xcb_generic_error_t *error = NULL;
        xcb_query_tree_reply_t *tree = xcb_query_tree_reply(connection, xcb_query_tree(connection, current), &error);
        if (tree == NULL) {
            *failure = error ? xError("QueryTree", error) : failureText("the connection to the X server ended");
            return false;
        }
        current = tree->parent;
        free(tree);
    }
    return true;
}

// Sets *focus to the window that holds the input focus of the X server, or XCB_NONE when the focus is None or PointerRoot, which
// name no window. Returns false and sets *failure (freed with free) when the X server answers with an error.
static bool inputFocus(xcb_connection_t *connection, uint32_t *focus, char **failure) {
    xcb_generic_error_t *error = NULL;
    xcb_get_input_focus_reply_t *reply = xcb_get_input_focus_reply(connection, xcb_get_input_focus(connection), &error);
    if (reply == NULL) {
        *failure = error ? xError("GetInputFocus", error) : failureText("the connection to the X server ended");
        return false;
    }
    *focus = reply->focus == XCB_INPUT_FOCUS_POINTER_ROOT ? XCB_NONE : reply->focus;
    free(reply);
    return true;
}

// Sets *maximized to whether _NET_WM_STATE of the client window top holds both _NET_WM_STATE_MAXIMIZED_VERT and
// _NET_WM_STATE_MAXIMIZED_HORZ, which a window manager of the Extended Window Manager Hints sets on a maximized client window and
// from which GDK reads the maximized state of a window of its own. Returns false and sets *failure (freed with free) when the X
// server answers with an error.
static bool foreignMaximized(xcb_connection_t *connection, uint32_t top, bool *maximized, char **failure) {
    *maximized = false;
    xcb_atom_t state = existingAtom(connection, "_NET_WM_STATE", failure);
    if (*failure != NULL) return false;
    xcb_atom_t vertical = existingAtom(connection, "_NET_WM_STATE_MAXIMIZED_VERT", failure);
    if (*failure != NULL) return false;
    xcb_atom_t horizontal = existingAtom(connection, "_NET_WM_STATE_MAXIMIZED_HORZ", failure);
    if (*failure != NULL) return false;
    if (state == XCB_NONE || vertical == XCB_NONE || horizontal == XCB_NONE) return true;
    xcb_generic_error_t *error = NULL;
    xcb_get_property_reply_t *reply = xcb_get_property_reply(connection,
        xcb_get_property(connection, 0, top, state, XCB_ATOM_ATOM, 0, UINT32_MAX / 4), &error);
    if (reply == NULL) {
        *failure = error ? xError("GetProperty", error) : failureText("the connection to the X server ended");
        return false;
    }
    bool hasVertical = false, hasHorizontal = false;
    if (reply->type == XCB_ATOM_ATOM && reply->format == 32) {
        const xcb_atom_t *atoms = xcb_get_property_value(reply);
        int count = xcb_get_property_value_length(reply) / (int)sizeof(xcb_atom_t);
        for (int at = 0; at < count; at++) {
            hasVertical = hasVertical || atoms[at] == vertical;
            hasHorizontal = hasHorizontal || atoms[at] == horizontal;
        }
    }
    free(reply);
    *maximized = hasVertical && hasHorizontal;
    return true;
}

// Sets *focused to whether the input focus of the X server lies in the top-level window of a GtkWindow around a foreign GdkWindow,
// as in the window of GPUI, which no GtkWindow of the application is, so GTK makes no toplevel active then. Returns false and sets
// *failure (freed with free) when the X server answers a read with an error.
static bool foreignTopFocused(bool *focused, char **failure) {
    *focused = false;
    *failure = NULL;
    GList *toplevels = gtk_window_list_toplevels();
    bool focusRead = false;
    uint32_t focus = XCB_NONE;
    for (GList *item = toplevels; item != NULL && !*focused && *failure == NULL; item = item->next) {
        GdkWindow *native = gtk_widget_get_window(item->data);
        if (native == NULL || gdk_window_get_window_type(native) != GDK_WINDOW_FOREIGN) continue;
        xcb_connection_t *connection = gdkConnection(native);
        if (!focusRead && !inputFocus(connection, &focus, failure)) break;
        focusRead = true;
        if (focus == XCB_NONE) break;
        uint32_t top = 0;
        if (sp_window_foreign_top(item->data, &top, failure)) windowHolds(connection, top, focus, focused, failure);
    }
    g_list_free(toplevels);
    return *failure == NULL;
}

// Sets *active to whether a window of the application holds the focus: a toplevel that GTK made active, really or as the virtual
// key window (input_virtual.h), or the foreign top-level window of a GtkWindow around a foreign GdkWindow (foreignTopFocused).
// Returns false and sets *failure (freed with free) when the X server answers a read with an error.
static bool applicationActive(bool *active, char **failure) {
    *active = false;
    *failure = NULL;
    GList *toplevels = gtk_window_list_toplevels();
    for (GList *item = toplevels; item != NULL && !*active; item = item->next) *active = gtk_window_is_active(item->data);
    g_list_free(toplevels);
    return *active || foreignTopFocused(active, failure);
}

bool sp_window_number(GtkWindow *window, uint32_t *number, char **failure) {
    *number = 0;
    *failure = NULL;
    GdkWindow *native = GTK_IS_WINDOW(window) ? gtk_widget_get_window(GTK_WIDGET(window)) : NULL;
    if (native == NULL || !GDK_IS_X11_WINDOW(native)) return true;
    uint32_t foreignTop = 0;
    if (!sp_window_foreign_top(window, &foreignTop, failure)) return false;
    *number = foreignTop != 0 ? foreignTop : (uint32_t)gdk_x11_window_get_xid(native);
    return true;
}

// Reads the frame of the foreign top-level window top, the child of the root window that holds it (the frame of a window manager,
// or top itself without one), in root coordinates, and the size of top as its content, both divided by the scale factor of GDK as
// GDK gives the frame and the size of its own windows. Returns false and sets *failure (freed with free) when the X server answers
// with an error.
static bool foreignFrame(xcb_connection_t *connection, uint32_t top, int scale, GdkRectangle *frame, int *width, int *height,
    char **failure) {
    uint32_t outer = 0;
    if (!sp_window_top(connection, top, &outer, failure)) return false;
    xcb_get_geometry_cookie_t outerCookie = xcb_get_geometry(connection, outer), topCookie = xcb_get_geometry(connection, top);
    xcb_generic_error_t *outerError = NULL, *topError = NULL;
    xcb_get_geometry_reply_t *outerGeometry = xcb_get_geometry_reply(connection, outerCookie, &outerError);
    xcb_get_geometry_reply_t *topGeometry = xcb_get_geometry_reply(connection, topCookie, &topError);
    bool read = outerGeometry != NULL && topGeometry != NULL;
    if (read) {
        *frame = (GdkRectangle){ outerGeometry->x / scale, outerGeometry->y / scale,
            (outerGeometry->width + 2 * outerGeometry->border_width) / scale,
            (outerGeometry->height + 2 * outerGeometry->border_width) / scale };
        *width = topGeometry->width / scale;
        *height = topGeometry->height / scale;
    } else if (outerError != NULL) {
        *failure = xError("GetGeometry", outerError);
        outerError = NULL;
    } else if (topError != NULL) {
        *failure = xError("GetGeometry", topError);
        topError = NULL;
    } else {
        *failure = failureText("the connection to the X server ended");
    }
    free(outerError);
    free(topError);
    free(outerGeometry);
    free(topGeometry);
    return read;
}

static bool meets(const sp_window_row *a, const sp_window_row *b) {
    return a->x < b->x + b->width && b->x < a->x + a->width && a->y < b->y + b->height && b->y < a->y + a->height;
}

bool sp_window_order_in(const sp_window_row *rows, size_t count, uint32_t top, pid_t pid, sp_window_order *order) {
    size_t own = count;
    for (size_t at = 0; at < count; at++) {
        if (rows[at].window == top) {
            own = at;
            break;
        }
    }
    if (own == count) return false;
    *order = (sp_window_order){ 0 };
    for (size_t at = 0; at < count; at++) {
        if (rows[at].overrideRedirect != rows[own].overrideRedirect) continue;
        order->count++;
        if (at >= own) continue;
        order->index++;
        if (rows[at].pid != pid && meets(&rows[at], &rows[own])) order->otherInFront = true;
    }
    return true;
}

void sp_facts_free(char *text) { free(text); }

// The X window of a realized GtkWindow, 0 for another widget or a window without one.
static uint32_t windowNumber(GtkWidget *window) {
    GdkWindow *native = GTK_IS_WINDOW(window) ? gtk_widget_get_window(window) : NULL;
    return native != NULL && GDK_IS_X11_WINDOW(native) ? (uint32_t)gdk_x11_window_get_xid(native) : 0;
}

// Sets *shows to whether a part of window shows on the screen (sp_window_on_screen). Returns false and sets *failure (freed with
// free) when the X server answers the read of the stacking with an error.
static bool windowOnScreen(GtkWidget *window, bool *shows, char **failure) {
    *shows = false;
    *failure = NULL;
    if (window == NULL || !GTK_IS_WINDOW(window) || !gtk_widget_get_mapped(window)) return true;
    GdkWindow *native = gtk_widget_get_window(window);
    if (native == NULL || !GDK_IS_X11_WINDOW(native)) return true;
    uint32_t foreignTop = 0;
    if (!sp_window_foreign_top(GTK_WINDOW(window), &foreignTop, failure)) return false;
    // The stacking is read through the connection of GDK after its pending requests, so a raise or a map that GDK sent before
    // counts.
    xcb_connection_t *connection = gdkConnection(native);
    if (foreignTop == 0 && (!gdk_window_is_viewable(native) ||
        (gdk_window_get_state(native) & (GDK_WINDOW_STATE_ICONIFIED | GDK_WINDOW_STATE_WITHDRAWN)) != 0))
        return true;
    if (foreignTop != 0) {
        // GDK does not follow the map state of a foreign window and of its ancestors, so the X server judges it: a window is
        // viewable while it and every ancestor are mapped, and a window manager unmaps an iconified client window.
        xcb_generic_error_t *error = NULL;
        xcb_get_window_attributes_reply_t *attributes = xcb_get_window_attributes_reply(connection,
            xcb_get_window_attributes(connection, (uint32_t)gdk_x11_window_get_xid(native)), &error);
        if (attributes == NULL) {
            *failure = error ? xError("GetWindowAttributes", error) : failureText("the connection to the X server ended");
            return false;
        }
        bool viewable = attributes->map_state == XCB_MAP_STATE_VIEWABLE;
        free(attributes);
        if (!viewable) return true;
    }
    uint32_t top = 0;
    sp_window_row *rows = NULL;
    size_t count = 0;
    if (!sp_window_top(connection, windowNumber(window), &top, failure) ||
        !sp_window_rows(connection, gdk_x11_window_get_xid(gdk_screen_get_root_window(gdk_window_get_screen(native))), false,
            &rows, &count, failure))
        return false;
    GdkScreen *screen = gdk_window_get_screen(native);
    G_GNUC_BEGIN_IGNORE_DEPRECATIONS
    cairo_rectangle_int_t bounds = { 0, 0, gdk_screen_get_width(screen) * gdk_window_get_scale_factor(native),
        gdk_screen_get_height(screen) * gdk_window_get_scale_factor(native) };
    G_GNUC_END_IGNORE_DEPRECATIONS
    cairo_region_t *visible = NULL;
    // Each window in front of the window, of either level, covers its bounds; the window shows while a part of it on the screen
    // stays uncovered.
    for (size_t at = 0; at < count; at++) {
        cairo_rectangle_int_t rect = { rows[at].x, rows[at].y, rows[at].width, rows[at].height };
        if (rows[at].window == top) {
            visible = cairo_region_create_rectangle(&rect);
            cairo_region_intersect_rectangle(visible, &bounds);
            for (size_t front = 0; front < at; front++) {
                cairo_rectangle_int_t cover = { rows[front].x, rows[front].y, rows[front].width, rows[front].height };
                cairo_region_subtract_rectangle(visible, &cover);
            }
            break;
        }
    }
    free(rows);
    *shows = visible != NULL && !cairo_region_is_empty(visible);
    if (visible != NULL) cairo_region_destroy(visible);
    return true;
}

bool sp_window_on_screen(void *handle) {
    bool shows = false;
    char *failure = NULL;
    if (!windowOnScreen(handle, &shows, &failure)) reportFailure("window on screen", failure);
    return shows;
}

// The application is really active while the X server focuses a top-level window of it: a toplevel that is active and is not the
// virtual key window, because GTK makes a toplevel active at the focus change of the X server and the virtual key window only within
// the application (input_virtual.h), or the top-level window of a GtkWindow around a foreign GdkWindow (foreignTopFocused). The X
// input focus, not _NET_ACTIVE_WINDOW, decides, because GTK follows the focus changes of the X server for its own toplevels and the
// X server keeps the input focus also without a window manager of the Extended Window Manager Hints.
bool sp_application_active(void) {
    if (sp_input_virtual_real_active()) return true;
    bool focused = false;
    char *failure = NULL;
    if (!foreignTopFocused(&focused, &failure)) reportFailure("application active", failure);
    return focused;
}

static bool widgetOrigin(GtkWidget *widget, GtkWidget *window, int *x, int *y);

bool sp_screen_origin(GdkDisplay *display, int *x, int *y, char **failure) {
    GdkMonitor *primary = gdk_display_get_primary_monitor(display);
    if (primary == NULL) {
        *failure = failureText("the display has no primary monitor, whose top left is the origin of the screen coordinates");
        return false;
    }
    GdkRectangle geometry;
    gdk_monitor_get_geometry(primary, &geometry);
    *x = geometry.x;
    *y = geometry.y;
    return true;
}

// Adds the window coordinates of widget: relative to the top left of the top-level window, which is the X window of window, or
// the top-level window that holds the foreign X window of window at (left, top) of it. widgetOrigin, not
// gtk_widget_translate_coordinates, gives the place of widget in window, because GDK makes the GdkWindow of a widget in a foreign
// window a child of the root window, so gtk_widget_translate_coordinates finds no common ancestor there. Returns false and sets
// *failure (freed with free) when the windows of widget do not lead to window, as for a widget that is not realized.
static bool addWindowRect(JsonBuilder *builder, GtkWidget *widget, GtkWidget *window, int left, int top, char **failure) {
    int x = 0, y = 0;
    if (!widgetOrigin(widget, window, &x, &y)) {
        *failure = failureText("the position of the %s %p cannot be read: %s", G_OBJECT_TYPE_NAME(widget), (void *)widget,
            gtk_widget_get_realized(widget) ? "its windows do not lead to the window" : "it is not realized");
        return false;
    }
    x += left;
    y += top;
    json_builder_set_member_name(builder, "x");
    json_builder_add_int_value(builder, x);
    json_builder_set_member_name(builder, "y");
    json_builder_add_int_value(builder, y);
    json_builder_set_member_name(builder, "width");
    json_builder_add_int_value(builder, gtk_widget_get_allocated_width(widget));
    json_builder_set_member_name(builder, "height");
    json_builder_add_int_value(builder, gtk_widget_get_allocated_height(widget));
    return true;
}

// Sets *left and *up to the position of the X window of native in the X window top, in the coordinates of GDK of a window of the
// scale factor scale. Returns false and sets *failure (freed with free) when the X server answers with an error.
static bool foreignPlace(xcb_connection_t *connection, GdkWindow *native, uint32_t top, int scale, int *left, int *up,
    char **failure) {
    xcb_generic_error_t *error = NULL;
    xcb_translate_coordinates_reply_t *place = xcb_translate_coordinates_reply(connection,
        xcb_translate_coordinates(connection, (xcb_window_t)GDK_WINDOW_XID(native), top, 0, 0), &error);
    if (place == NULL) {
        *failure = error != NULL ? xError("TranslateCoordinates", error) : failureText("the connection to the X server ended");
        free(error);
        return false;
    }
    *left = place->dst_x / scale;
    *up = place->dst_y / scale;
    free(place);
    return true;
}

bool sp_window_top_place(GtkWindow *window, int *x, int *y, char **failure) {
    *x = *y = 0;
    uint32_t foreignTop = 0;
    if (!sp_window_foreign_top(window, &foreignTop, failure)) return false;
    if (foreignTop == 0) return true;
    GdkWindow *native = gtk_widget_get_window(GTK_WIDGET(window));
    return foreignPlace(gdkConnection(native), native, foreignTop, gdk_window_get_scale_factor(native), x, y, failure);
}

static void collectWebViews(GtkWidget *widget, gpointer found) {
    if (WEBKIT_IS_WEB_VIEW(widget)) g_ptr_array_add(found, widget);
    // gtk_container_forall also lists the internal children, so a web view inside a composite widget is found.
    if (GTK_IS_CONTAINER(widget)) gtk_container_forall(GTK_CONTAINER(widget), collectWebViews, found);
}

static void addMember(JsonBuilder *builder, const char *name) { json_builder_set_member_name(builder, name); }

// The index of the monitor that holds most of frame in the list of gdk_display_get_monitor, or -1 when no monitor holds a part.
static int displayIndex(GdkDisplay *display, const GdkRectangle *frame) {
    int best = -1;
    long bestArea = 0;
    for (int index = 0; index < gdk_display_get_n_monitors(display); index++) {
        GdkRectangle geometry, part;
        gdk_monitor_get_geometry(gdk_display_get_monitor(display, index), &geometry);
        if (!gdk_rectangle_intersect(frame, &geometry, &part)) continue;
        long area = (long)part.width * part.height;
        if (area > bestArea) {
            bestArea = area;
            best = index;
        }
    }
    return best;
}

void *sp_window_facts_begin(void *handle, void *surfaceView, long *orderWindow, char **error) {
    *orderWindow = 0;
    *error = NULL;
    GtkWidget *window = handle;
    GtkWidget *view = surfaceView;
    if (window == NULL || !GTK_IS_WINDOW(window) || view == NULL || !GTK_IS_WIDGET(view) || gtk_widget_get_toplevel(view) != window ||
        gtk_widget_get_window(window) == NULL) {
        *error = failureText("the window is not realized or the view that holds its surfaces is not in it");
        return NULL;
    }
    // The web view rows name the web process of each page, which only the web process extension reports.
    if (sp_web_process_extension_failure() != NULL) {
        *error = failureText("the web processes of the web views are unknown: %s", sp_web_process_extension_failure());
        return NULL;
    }
    // The order is read off the main thread through the connection of the library, which opens on the main thread.
    if (sp_window_server(error) == NULL) return NULL;
    bool onScreen = false;
    if (!windowOnScreen(window, &onScreen, error)) return NULL;
    GdkWindow *native = gtk_widget_get_window(window);
    GdkDisplay *display = gdk_window_get_display(native);
    if (gtk_widget_get_mapped(window)) *orderWindow = windowNumber(window);
    uint32_t foreignTop = 0;
    if (!sp_window_foreign_top(GTK_WINDOW(window), &foreignTop, error)) return NULL;
    GdkRectangle frame;
    int contentWidth = 0, contentHeight = 0;
    // The place of the X window of the window in its top-level window, which the window coordinates of its widgets add.
    int placeX = 0, placeY = 0;
    if (foreignTop == 0) {
        gdk_window_get_frame_extents(native, &frame);
        contentWidth = gdk_window_get_width(native);
        contentHeight = gdk_window_get_height(native);
    } else if (!foreignFrame(gdkConnection(native), foreignTop, gdk_window_get_scale_factor(native), &frame, &contentWidth,
                   &contentHeight, error) ||
               !foreignPlace(gdkConnection(native), native, foreignTop, gdk_window_get_scale_factor(native), &placeX, &placeY,
                   error)) {
        return NULL;
    }
    // The window state of a GtkWindow around a foreign GdkWindow is the state of its top-level window: the maximized state of
    // the client window and the input focus of the X server in it, besides the active state that GTK gives the container itself.
    bool zoomed = gtk_window_is_maximized(GTK_WINDOW(window)), key = gtk_window_is_active(GTK_WINDOW(window)), active = false;
    if (foreignTop != 0) {
        uint32_t focus = XCB_NONE;
        bool focused = false;
        if (!foreignMaximized(gdkConnection(native), foreignTop, &zoomed, error) ||
            !inputFocus(gdkConnection(native), &focus, error) ||
            !windowHolds(gdkConnection(native), foreignTop, focus, &focused, error))
            return NULL;
        key = key || focused;
    }
    if (!applicationActive(&active, error)) return NULL;
    // The frame and the pointer are screen coordinates, the coordinates of the root window minus the origin.
    int originX = 0, originY = 0;
    if (!sp_screen_origin(display, &originX, &originY, error)) return NULL;
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);

    GtkWidget *focus = gtk_window_get_focus(GTK_WINDOW(window));
    GtkWidget *owner = focus;
    while (owner != NULL && !WEBKIT_IS_WEB_VIEW(owner)) owner = gtk_widget_get_parent(owner);
    addMember(builder, "responder");
    json_builder_begin_object(builder);
    addMember(builder, "class");
    json_builder_add_string_value(builder, focus != NULL ? G_OBJECT_TYPE_NAME(focus) : "");
    addMember(builder, "webview");
    json_builder_add_int_value(builder, (gint64)(uintptr_t)owner);
    // The surface host that holds the focus widget, the reference of its row in nativeSurfaces, or 0 when no surface holds it.
    addMember(builder, "surface");
    json_builder_add_int_value(builder, (gint64)(uintptr_t)sp_surface_host_of(focus));
    addMember(builder, "main");
    json_builder_add_boolean_value(builder, owner != NULL && owner == sp_window_main_webview(window));
    // The diagnostic input reference is a widget of the host outside the workbench (docs/spec/endpoint.md#diagnostic-builds).
    addMember(builder, "reference");
    json_builder_add_boolean_value(builder, sp_input_reference_holds(GTK_WINDOW(window), focus));
    json_builder_end_object(builder);

    addMember(builder, "frame");
    json_builder_begin_object(builder);
    addMember(builder, "x");
    json_builder_add_int_value(builder, frame.x - originX);
    addMember(builder, "y");
    json_builder_add_int_value(builder, frame.y - originY);
    addMember(builder, "width");
    json_builder_add_int_value(builder, frame.width);
    addMember(builder, "height");
    json_builder_add_int_value(builder, frame.height);
    json_builder_end_object(builder);

    int index = displayIndex(display, &frame);
    addMember(builder, "display");
    if (index < 0) json_builder_add_null_value(builder);
    else json_builder_add_int_value(builder, index);

    int pointerX = 0, pointerY = 0;
    gdk_device_get_position(gdk_seat_get_pointer(gdk_display_get_default_seat(display)), NULL, &pointerX, &pointerY);
    addMember(builder, "pointer");
    json_builder_begin_object(builder);
    addMember(builder, "x");
    json_builder_add_int_value(builder, pointerX - originX);
    addMember(builder, "y");
    json_builder_add_int_value(builder, pointerY - originY);
    json_builder_end_object(builder);

    addMember(builder, "content");
    json_builder_begin_object(builder);
    addMember(builder, "width");
    json_builder_add_int_value(builder, contentWidth);
    addMember(builder, "height");
    json_builder_add_int_value(builder, contentHeight);
    json_builder_end_object(builder);

    addMember(builder, "scale");
    json_builder_add_int_value(builder, gdk_window_get_scale_factor(native));
    // GDK gives the refresh rate of a monitor in millihertz and 0 when the X server does not report it, as Xvfb does not.
    GdkMonitor *monitor = index < 0 ? NULL : gdk_display_get_monitor(display, index);
    int millihertz = monitor != NULL ? gdk_monitor_get_refresh_rate(monitor) : 0;
    addMember(builder, "refreshRate");
    if (millihertz <= 0) json_builder_add_null_value(builder);
    else json_builder_add_int_value(builder, (millihertz + 500) / 1000);
    addMember(builder, "zoomed");
    json_builder_add_boolean_value(builder, zoomed);
    addMember(builder, "key");
    json_builder_add_boolean_value(builder, key);
    GList *toplevels = gtk_window_list_toplevels();
    int children = 0;
    for (GList *item = toplevels; item != NULL; item = item->next) {
        if (gtk_window_get_transient_for(item->data) == GTK_WINDOW(window)) children++;
    }
    g_list_free(toplevels);
    addMember(builder, "active");
    json_builder_add_boolean_value(builder, active);
    // The count is a decimal string, because a JSON number of a reader loses an unsigned 64-bit value above 2^53.
    addMember(builder, "activationObservation");
    json_builder_begin_object(builder);
    addMember(builder, "registered");
    json_builder_add_boolean_value(builder, sp_activity_activation_registered());
    addMember(builder, "count");
    char *count = g_strdup_printf("%llu", sp_observe_count("activity.app.activated"));
    json_builder_add_string_value(builder, count);
    g_free(count);
    json_builder_end_object(builder);
    addMember(builder, "occluded");
    json_builder_add_boolean_value(builder, !onScreen);
    // A GTK dialog is a window of its own, transient for the window, so it counts among children; GTK attaches no sheet.
    addMember(builder, "children");
    json_builder_add_int_value(builder, children);
    addMember(builder, "sheet");
    json_builder_add_null_value(builder);
    // The process of the main web view, as the process of each row of webviews, or 0 when the window has no main web view.
    addMember(builder, "pageProcess");
    json_builder_add_int_value(builder, sp_webview_web_process(sp_window_main_webview(window)));
    addMember(builder, "pagelessProcesses");
    json_builder_add_null_value(builder);
    // A GtkWindow on X11 has no window buttons of its own: the window manager draws them in its frame.
    addMember(builder, "controls");
    json_builder_begin_array(builder);
    json_builder_end_array(builder);

    GPtrArray *views = g_ptr_array_new();
    collectWebViews(window, views);
    addMember(builder, "webviews");
    json_builder_begin_array(builder);
    guint documents = 0;
    for (guint at = 0; at < views->len; at++) {
        GtkWidget *webview = g_ptr_array_index(views, at);
        GdkRGBA background;
        webkit_web_view_get_background_color(WEBKIT_WEB_VIEW(webview), &background);
        json_builder_begin_object(builder);
        if (!addWindowRect(builder, webview, window, placeX, placeY, error)) {
            g_ptr_array_unref(views);
            g_object_unref(builder);
            return NULL;
        }
        addMember(builder, "view");
        json_builder_add_int_value(builder, (gint64)(uintptr_t)webview);
        addMember(builder, "hidden");
        json_builder_add_boolean_value(builder, !gtk_widget_is_visible(webview));
        addMember(builder, "focused");
        json_builder_add_boolean_value(builder, focus != NULL && (focus == webview || gtk_widget_is_ancestor(focus, webview)));
        // WebKitGTK paints the background colour of the web view under the page and paints no background when its alpha is 0.
        addMember(builder, "draws");
        json_builder_add_boolean_value(builder, background.alpha > 0);
        addMember(builder, "alpha");
        json_builder_add_double_value(builder, background.alpha);
        addMember(builder, "main");
        json_builder_add_boolean_value(builder, webview == sp_window_main_webview(window));
        // The web process of the page of the web view, 0 before the web process extension reports it and after its end.
        addMember(builder, "process");
        json_builder_add_int_value(builder, sp_webview_web_process(webview));
        // A web view is the web view of a document region when it holds the record of an open region (document_region_linux.h).
        sp_document_region *region = sp_document_region_of_view(WEBKIT_WEB_VIEW(webview));
        bool document = region != NULL;
        if (document) documents++;
        addMember(builder, "document");
        json_builder_add_boolean_value(builder, document);
        // A document web view that the host blurs while a dialog is open draws its blurred image (sp_document_background); no
        // other web view carries that blur.
        addMember(builder, "blurred");
        json_builder_add_boolean_value(builder, document && region->blurred);
        json_builder_end_object(builder);
    }
    json_builder_end_array(builder);
    GPtrArray *hosts = g_ptr_array_new();
    sp_window_surface_hosts(GTK_WINDOW(window), hosts);
    addMember(builder, "nativeSurfaces");
    json_builder_begin_array(builder);
    for (guint at = 0; at < hosts->len; at++) {
        GtkWidget *host = g_ptr_array_index(hosts, at);
        json_builder_begin_object(builder);
        if (!addWindowRect(builder, host, window, placeX, placeY, error)) {
            g_ptr_array_unref(hosts);
            g_ptr_array_unref(views);
            g_object_unref(builder);
            return NULL;
        }
        addMember(builder, "view");
        json_builder_add_int_value(builder, (gint64)(uintptr_t)host);
        addMember(builder, "hidden");
        json_builder_add_boolean_value(builder, !gtk_widget_is_visible(host));
        json_builder_end_object(builder);
    }
    json_builder_end_array(builder);
    g_ptr_array_unref(hosts);
    addMember(builder, "appDomWebviews");
    json_builder_add_int_value(builder, views->len - documents);
    addMember(builder, "documentWebviews");
    json_builder_add_int_value(builder, documents);
    g_ptr_array_unref(views);
    return builder;
}

// Adds the place of the window orderWindow among the windows that the X server shows, or null when orderWindow is 0 or the X server
// shows no such window, as for a window destroyed after sp_window_facts_begin. Returns false and sets *failure (freed with free)
// when the X server answers a read of the order with an error.
static bool addOrder(JsonBuilder *builder, long orderWindow, char **failure) {
    *failure = NULL;
    addMember(builder, "order");
    if (orderWindow <= 0) {
        json_builder_add_null_value(builder);
        return true;
    }
    xcb_connection_t *connection = sp_window_server(failure);
    if (connection == NULL) return false;
    uint32_t top = 0;
    bool known = true;
    if (!windowTop(connection, (uint32_t)orderWindow, &top, &known, failure)) return false;
    sp_window_row *rows = NULL;
    size_t count = 0;
    if (known && !sp_window_rows(connection, serverRoot, true, &rows, &count, failure)) return false;
    sp_window_order order;
    bool shown = known && sp_window_order_in(rows, count, top, getpid(), &order);
    free(rows);
    if (!shown) {
        json_builder_add_null_value(builder);
        return true;
    }
    json_builder_begin_object(builder);
    addMember(builder, "index");
    json_builder_add_int_value(builder, (gint64)order.index);
    addMember(builder, "count");
    json_builder_add_int_value(builder, (gint64)order.count);
    addMember(builder, "otherInFront");
    json_builder_add_boolean_value(builder, order.otherInFront);
    json_builder_end_object(builder);
    return true;
}

// Returns the JSON text of the root of builder, which the caller frees with sp_facts_free, and releases builder.
static char *builderText(JsonBuilder *builder) {
    JsonNode *root = json_builder_get_root(builder);
    g_object_unref(builder);
    gchar *json = json_to_string(root, FALSE);
    json_node_unref(root);
    char *text = strdup(json);
    g_free(json);
    if (text == NULL) {
        fprintf(stderr, "error: window facts: no memory for the facts\n");
        abort();
    }
    return text;
}

char *sp_window_facts_finish(void *read, long orderWindow, char **error) {
    *error = NULL;
    if (read == NULL) {
        *error = failureText("there is no read of the window facts to finish");
        return NULL;
    }
    JsonBuilder *builder = read;
    if (!addOrder(builder, orderWindow, error)) {
        g_object_unref(builder);
        return NULL;
    }
    json_builder_end_object(builder);
    return builderText(builder);
}

char *sp_window_facts(void *handle, void *surfaceView) {
    long orderWindow = 0;
    char *error = NULL;
    void *read = sp_window_facts_begin(handle, surfaceView, &orderWindow, &error);
    char *text = read != NULL ? sp_window_facts_finish(read, orderWindow, &error) : NULL;
    if (text == NULL) reportFailure("window facts", error);
    return text;
}

// The realized GtkWindow of handle with an X window of GDK, or NULL.
static GtkWidget *realizedWindow(void *handle) {
    GtkWidget *window = handle;
    if (window == NULL || !GTK_IS_WINDOW(window)) return NULL;
    GdkWindow *native = gtk_widget_get_window(window);
    return native != NULL && GDK_IS_X11_WINDOW(native) ? window : NULL;
}

// Sets *area to the rectangle of the realized window on the screen and *width and *height to the size of its content, in the units
// of GDK. A window of GDK gives the position and the size that GDK keeps from the configure events of the X server, in root
// coordinates for a toplevel, so the read asks the X server nothing; a GtkWindow around a foreign GdkWindow gives the frame and the
// size of its top-level window, which the X server answers (foreignFrame). Returns false and sets *failure (freed with free) when
// the X server answers a read with an error.
static bool windowArea(GtkWidget *window, GdkRectangle *area, int *width, int *height, char **failure) {
    GdkWindow *native = gtk_widget_get_window(window);
    uint32_t foreignTop = 0;
    if (!sp_window_foreign_top(GTK_WINDOW(window), &foreignTop, failure)) return false;
    if (foreignTop != 0)
        return foreignFrame(gdkConnection(native), foreignTop, gdk_window_get_scale_factor(native), area, width, height, failure);
    gdk_window_get_position(native, &area->x, &area->y);
    area->width = *width = gdk_window_get_width(native);
    area->height = *height = gdk_window_get_height(native);
    return true;
}

long sp_window_refresh_rate(void *handle) {
    GtkWidget *window = realizedWindow(handle);
    if (window == NULL) return 0;
    GdkRectangle area;
    int width = 0, height = 0;
    char *failure = NULL;
    if (!windowArea(window, &area, &width, &height, &failure)) {
        reportFailure("window refresh rate", failure);
        return 0;
    }
    GdkDisplay *display = gtk_widget_get_display(window);
    int index = displayIndex(display, &area);
    if (index < 0) return 0;
    // GDK keeps the refresh rate of each monitor from the mode of its CRTC, which it reads again at each RRScreenChangeNotify of
    // the X server, in millihertz, and gives 0 when the mode has no dot clock, as the mode of Xvfb has none.
    GdkMonitor *monitor = gdk_display_get_monitor(display, index);
    int millihertz = gdk_monitor_get_refresh_rate(monitor);
    if (millihertz <= 0) {
        reportFailure("window refresh rate", failureText("the X server reports no refresh rate of monitor %d (%s)", index,
            gdk_monitor_get_model(monitor) != NULL ? gdk_monitor_get_model(monitor) : "no model"));
        return 0;
    }
    return (millihertz + 500) / 1000;
}

bool sp_window_content_size(void *handle, double *out) {
    GtkWidget *window = realizedWindow(handle);
    if (window == NULL) return false;
    GdkRectangle area;
    int width = 0, height = 0;
    char *failure = NULL;
    if (!windowArea(window, &area, &width, &height, &failure)) {
        reportFailure("window content size", failure);
        return false;
    }
    out[0] = width;
    out[1] = height;
    return true;
}

static void addRect(JsonBuilder *builder, const GdkRectangle *rect) {
    json_builder_begin_object(builder);
    addMember(builder, "x");
    json_builder_add_int_value(builder, rect->x);
    addMember(builder, "y");
    json_builder_add_int_value(builder, rect->y);
    addMember(builder, "width");
    json_builder_add_int_value(builder, rect->width);
    addMember(builder, "height");
    json_builder_add_int_value(builder, rect->height);
    json_builder_end_object(builder);
}

char *sp_screens(void) {
    GdkDisplay *display = gdk_display_get_default();
    if (display == NULL || !GDK_IS_X11_DISPLAY(display)) {
        sp_log_error("display list", "no X11 display is open");
        return NULL;
    }
    int originX = 0, originY = 0;
    char *failure = NULL;
    if (!sp_screen_origin(display, &originX, &originY, &failure)) {
        reportFailure("display list", failure);
        return NULL;
    }
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_array(builder);
    // The monitors in the order of gdk_display_get_monitor, the order whose index the window facts give as display, in screen
    // coordinates.
    for (int index = 0; index < gdk_display_get_n_monitors(display); index++) {
        GdkMonitor *monitor = gdk_display_get_monitor(display, index);
        GdkRectangle geometry, workarea;
        gdk_monitor_get_geometry(monitor, &geometry);
        gdk_monitor_get_workarea(monitor, &workarea);
        geometry.x -= originX;
        geometry.y -= originY;
        workarea.x -= originX;
        workarea.y -= originY;
        json_builder_begin_object(builder);
        addMember(builder, "x");
        json_builder_add_int_value(builder, geometry.x);
        addMember(builder, "y");
        json_builder_add_int_value(builder, geometry.y);
        addMember(builder, "width");
        json_builder_add_int_value(builder, geometry.width);
        addMember(builder, "height");
        json_builder_add_int_value(builder, geometry.height);
        addMember(builder, "scale");
        json_builder_add_int_value(builder, gdk_monitor_get_scale_factor(monitor));
        addMember(builder, "visible");
        addRect(builder, &workarea);
        json_builder_end_object(builder);
    }
    json_builder_end_array(builder);
    return builderText(builder);
}

GdkWindow *sp_window_parent(GdkWindow *window) {
    gpointer owner = NULL;
    gdk_window_get_user_data(window, &owner);
    if (owner == NULL || !GTK_IS_WIDGET(owner)) return gdk_window_get_parent(window);
    if (gtk_widget_get_window(owner) == window) return gtk_widget_get_parent_window(owner);
    return gtk_widget_get_window(owner);
}

GList *sp_window_children(GdkWindow *window) {
    if (gdk_window_get_window_type(window) != GDK_WINDOW_FOREIGN) return gdk_window_get_children(window);
    GList *children = NULL;
    GList *roots = gdk_window_get_children(gdk_screen_get_root_window(gdk_window_get_screen(window)));
    for (GList *item = roots; item != NULL; item = item->next) {
        if (sp_window_parent(item->data) == window) children = g_list_prepend(children, item->data);
    }
    g_list_free(roots);
    return g_list_reverse(children);
}

GdkFrameClock *sp_widget_frame_clock(GtkWidget *widget) {
    if (!gtk_widget_get_realized(widget)) return NULL;
    GdkWindow *top = gdk_window_get_toplevel(gtk_widget_get_window(widget));
    return gdk_window_is_viewable(top) ? gdk_window_get_frame_clock(top) : NULL;
}

GdkFrameClock *sp_window_frame_clock(GtkWindow *window) {
    GdkWindow *native = gtk_widget_get_window(GTK_WIDGET(window));
    if (native == NULL || gdk_window_get_window_type(native) != GDK_WINDOW_FOREIGN)
        return sp_widget_frame_clock(GTK_WIDGET(window));
    GtkWidget *main = sp_window_main_webview(window);
    return main != NULL ? sp_widget_frame_clock(main) : NULL;
}

GList *sp_window_painted(GtkWindow *window) {
    GdkWindow *native = gtk_widget_get_window(GTK_WIDGET(window));
    if (native == NULL) return NULL;
    if (gdk_window_get_window_type(native) != GDK_WINDOW_FOREIGN) return g_list_prepend(NULL, native);
    GList *children = sp_window_children(native), *painted = NULL;
    for (GList *item = children; item != NULL; item = item->next) {
        if (gdk_window_is_viewable(item->data)) painted = g_list_prepend(painted, item->data);
    }
    g_list_free(children);
    return g_list_reverse(painted);
}

// Sets *x and *y to the top left of the realized widget in the coordinates of the X window of its toplevel window, as
// gtk_widget_translate_coordinates gives them: the allocation of a widget without a window of its own lies in the window of its
// parent, and each window lies at its position in the window that GTK created it in (sp_window_parent). GDK treats a window whose
// parent is a foreign window as a child of the root window, so gtk_widget_translate_coordinates finds no common ancestor of a
// widget with a window of its own in a GtkWindow around a foreign GdkWindow and of that GtkWindow, and the position of a child
// window that GDK gives is the position in its X parent. Returns false when the windows of the widget do not lead to the window of
// its toplevel, as for a widget that is not realized.
static bool widgetOrigin(GtkWidget *widget, GtkWidget *window, int *x, int *y) {
    GdkWindow *top = gtk_widget_get_window(window);
    GdkWindow *current = gtk_widget_get_window(widget);
    *x = *y = 0;
    if (!gtk_widget_get_has_window(widget)) {
        GtkAllocation allocation;
        gtk_widget_get_allocation(widget, &allocation);
        *x = allocation.x;
        *y = allocation.y;
    }
    while (current != top) {
        if (current == NULL) return false;
        int left = 0, up = 0;
        gdk_window_get_position(current, &left, &up);
        *x += left;
        *y += up;
        current = sp_window_parent(current);
    }
    return true;
}

static void prependChild(GtkWidget *child, gpointer list) { *(GList **)list = g_list_prepend(*(GList **)list, child); }

// The deepest mapped widget of the tree of widget that holds the point (x, y) in the coordinates of window, or NULL when widget is
// not mapped or does not hold the point. GTK 3 has no public pick of a widget, so the search compares the allocations: the
// children of a container are tried from the last one that gtk_container_forall lists, which GTK draws last, so a child that
// overlaps an earlier one, as in a GtkOverlay or a GtkFixed, is found first. gtk_container_forall also lists the internal children.
// A widget in a GdkWindow other than the window of its parent, its own window or the window that GtkOverlay makes for an overlay
// child, holds the point as GDK routes the pointer of a person, as the injected input does (input_inject.c): only inside the input
// region of that window, and, when the window passes the pointer through, only where a widget in a window inside it holds the
// point, as the container and the surface hosts of a window composition do. Such a window has its origin at the top left of the
// widget, because the widget fills it. Sets *foundX and *foundY to the origin of the found widget in window (widgetOrigin).
static GtkWidget *widgetAt(GtkWidget *widget, GtkWidget *window, int x, int y, int *foundX, int *foundY) {
    int left = 0, top = 0;
    if (!gtk_widget_get_mapped(widget) || !widgetOrigin(widget, window, &left, &top)) return NULL;
    if (x < left || y < top || x >= left + gtk_widget_get_allocated_width(widget) ||
        y >= top + gtk_widget_get_allocated_height(widget))
        return NULL;
    GtkWidget *parent = gtk_widget_get_parent(widget);
    GdkWindow *own = widget != window && parent != NULL && gtk_widget_get_window(widget) != gtk_widget_get_window(parent)
        ? gtk_widget_get_window(widget) : NULL;
    if (own != NULL && !sp_window_input_holds(own, x - left, y - top)) return NULL;
    GtkWidget *found = NULL;
    if (GTK_IS_CONTAINER(widget)) {
        GList *children = NULL;
        gtk_container_forall(GTK_CONTAINER(widget), prependChild, &children);
        for (GList *item = children; item != NULL && found == NULL; item = item->next)
            found = widgetAt(item->data, window, x, y, foundX, foundY);
        g_list_free(children);
    }
    if (own != NULL && gdk_window_get_pass_through(own)) {
        return found != NULL && gtk_widget_get_window(found) != own ? found : NULL;
    }
    if (found != NULL) return found;
    *foundX = left;
    *foundY = top;
    return widget;
}

char *sp_window_hit(void *handle, void *surfaceView, double x, double y) {
    GtkWidget *window = realizedWindow(handle);
    GtkWidget *view = surfaceView;
    if (window == NULL || view == NULL || !GTK_IS_WIDGET(view) || gtk_widget_get_toplevel(view) != window) {
        sp_log_error("window facts", "the window is not realized or the view that holds its surfaces is not in it for a hit test");
        return NULL;
    }
    if (!isfinite(x) || !isfinite(y)) {
        sp_log_error("window facts", "the point of a hit test is not finite");
        return NULL;
    }
    // The point and the frame are window coordinates of the top-level window, as in the facts: a window around a foreign X window
    // lies at the place of that X window in its top-level window, and the widgets of the window are found relative to its own X
    // window.
    int placeX = 0, placeY = 0;
    char *failure = NULL;
    if (!sp_window_top_place(GTK_WINDOW(window), &placeX, &placeY, &failure)) {
        sp_log_error("window facts", failure);
        free(failure);
        return NULL;
    }
    int left = 0, top = 0;
    GtkWidget *hit = widgetAt(window, window, (int)floor(x) - placeX, (int)floor(y) - placeY, &left, &top);
    GtkWidget *owner = hit;
    while (owner != NULL && !WEBKIT_IS_WEB_VIEW(owner)) owner = gtk_widget_get_parent(owner);
    // The workbench is the registered main web view; a window without one draws its workbench in the widgets outside its web views
    // and outside the view that holds its surfaces.
    GtkWidget *registered = sp_window_main_webview(window);
    bool workbench = registered != NULL ? owner != NULL && owner == registered
        : hit != NULL && owner == NULL && hit != view && !gtk_widget_is_ancestor(hit, view);
    // The identifier of a widget is the name that gtk_widget_set_name gave it; GTK gives a widget without one the name of its type.
    const char *name = hit != NULL ? gtk_widget_get_name(hit) : "";
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    addMember(builder, "view");
    json_builder_add_int_value(builder, (gint64)(uintptr_t)owner);
    addMember(builder, "main");
    json_builder_add_boolean_value(builder, workbench);
    addMember(builder, "identifier");
    json_builder_add_string_value(builder, hit != NULL && strcmp(name, G_OBJECT_TYPE_NAME(hit)) != 0 ? name : "");
    addMember(builder, "hit");
    if (hit == NULL) {
        json_builder_add_null_value(builder);
    } else {
        json_builder_begin_object(builder);
        addMember(builder, "class");
        json_builder_add_string_value(builder, G_OBJECT_TYPE_NAME(hit));
        GdkRectangle frame = {
            left + placeX, top + placeY, gtk_widget_get_allocated_width(hit), gtk_widget_get_allocated_height(hit)};
        addMember(builder, "frame");
        addRect(builder, &frame);
        json_builder_end_object(builder);
    }
    json_builder_end_object(builder);
    return builderText(builder);
}

// The index of the RandR monitor that holds most of area, a rectangle in the pixels of the X server, in the list of XRRGetMonitors.
// When no monitor holds a part of area, it is the monitor nearest to the centre of area, the first one at the least sum of the
// horizontal and the vertical distance, as gdk_display_get_monitor_at_window and gdk_display_get_monitor_at_point of GDK 3 choose a
// monitor for a window outside every monitor; -1 when the X server lists no monitor. Returns -2 and sets *failure (freed with free)
// when the X server has no RandR 1.5, which lists the monitors.
static int profileMonitor(Display *display, Window root, const GdkRectangle *area, char **failure) {
    int major = 0, minor = 0;
    if (!XRRQueryVersion(display, &major, &minor) || major < 1 || (major == 1 && minor < 5)) {
        *failure = failureText("the X server has no RandR 1.5, which lists the monitors");
        return -2;
    }
    int count = 0;
    XRRMonitorInfo *monitors = XRRGetMonitors(display, root, True, &count);
    int best = -1, nearest = -1;
    long bestArea = 0, nearestDistance = 0;
    long x = area->x + area->width / 2, y = area->y + area->height / 2;
    for (int index = 0; index < count; index++) {
        GdkRectangle bounds = {monitors[index].x, monitors[index].y, monitors[index].width, monitors[index].height}, part;
        long right = (long)bounds.x + bounds.width, bottom = (long)bounds.y + bounds.height;
        long distance = (x < bounds.x ? bounds.x - x : x >= right ? x - right + 1 : 0)
            + (y < bounds.y ? bounds.y - y : y >= bottom ? y - bottom + 1 : 0);
        if (nearest == -1 || distance < nearestDistance) {
            nearest = index;
            nearestDistance = distance;
        }
        if (!gdk_rectangle_intersect(area, &bounds, &part)) continue;
        if ((long)part.width * part.height > bestArea) {
            bestArea = (long)part.width * part.height;
            best = index;
        }
    }
    if (best == -1) best = nearest;
    if (monitors != NULL) XRRFreeMonitors(monitors);
    return best;
}

// Reads the description of the ICC profile of bytes as UTF-8 into *name (freed with g_free). lcms2 2.14 gives the text of a
// profile as ASCII, which loses every other character, or as wchar_t, which GLib converts: wchar_t holds UCS-4 on Linux. Returns
// false and sets *failure (freed with free) when lcms2 reads no profile or the profile has no description.
static bool profileName(const unsigned char *bytes, unsigned long length, const char *property, char **name, char **failure) {
    cmsHPROFILE profile = cmsOpenProfileFromMem(bytes, (cmsUInt32Number)length);
    if (profile == NULL) {
        *failure = failureText("the property %s of the root window holds no ICC profile that lcms2 reads", property);
        return false;
    }
    cmsUInt32Number size = cmsGetProfileInfo(profile, cmsInfoDescription, "en", "US", NULL, 0);
    wchar_t *text = size > 0 ? g_malloc(size) : NULL;
    if (text != NULL) cmsGetProfileInfo(profile, cmsInfoDescription, "en", "US", text, size);
    cmsCloseProfile(profile);
    *name = text != NULL ? g_ucs4_to_utf8((const gunichar *)text, -1, NULL, NULL, NULL) : NULL;
    g_free(text);
    if (*name == NULL || **name == '\0') {
        g_free(*name);
        *failure = failureText("the ICC profile of the property %s of the root window has no description", property);
        return false;
    }
    return true;
}

char *sp_window_color_space_facts(void *handle) {
    GtkWidget *window = realizedWindow(handle);
    if (window == NULL) {
        sp_log_error("window color-space facts", "the window is gone");
        return NULL;
    }
    GdkWindow *native = gtk_widget_get_window(window);
    GdkDisplay *display = gdk_window_get_display(native);
    Display *xdisplay = GDK_DISPLAY_XDISPLAY(display);
    Window root = GDK_WINDOW_XID(gdk_screen_get_root_window(gdk_window_get_screen(native)));
    GdkRectangle area;
    int width = 0, height = 0;
    char *failure = NULL;
    if (!windowArea(window, &area, &width, &height, &failure)) {
        reportFailure("window color-space facts", failure);
        return NULL;
    }
    int scale = gdk_window_get_scale_factor(native);
    GdkRectangle pixels = {area.x * scale, area.y * scale, area.width * scale, area.height * scale};
    int monitor = profileMonitor(xdisplay, root, &pixels, &failure);
    if (monitor == -1) failure = failureText("the X server lists no monitor");
    if (failure != NULL) {
        reportFailure("window color-space facts", failure);
        return NULL;
    }
    // An X server gives a window no colour space. A colour manager declares the ICC profile of each monitor in a property of the
    // root window (ICC Profiles in X Specification 0.4): _ICC_PROFILE for the first monitor and _ICC_PROFILE_<n> for the monitor
    // n, numbered as the X server lists its monitors, so the colour space of the window is the profile of the monitor that holds
    // most of it, or of the monitor nearest to a window that no monitor holds. A monitor without the property has no declared colour space.
    char property[32];
    if (monitor == 0) snprintf(property, sizeof property, "_ICC_PROFILE");
    else snprintf(property, sizeof property, "_ICC_PROFILE_%d", monitor);
    Atom atom = XInternAtom(xdisplay, property, True);
    Atom type = None;
    int format = 0;
    unsigned long count = 0, after = 0;
    unsigned char *bytes = NULL;
    int code = 0;
    int status = Success;
    if (atom != None) {
        gdk_x11_display_error_trap_push(display);
        status = XGetWindowProperty(xdisplay, root, atom, 0, 0x1fffffff, False, AnyPropertyType, &type, &format, &count, &after,
            &bytes);
        code = gdk_x11_display_error_trap_pop(display);
    }
    if (code != 0 || status != Success) {
        reportFailure("window color-space facts",
            failureText("the X server gave no property %s of the root window (error %d)", property, code));
        return NULL;
    }
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    if (type == None) {
        addMember(builder, "name");
        json_builder_add_null_value(builder);
        addMember(builder, "iccSHA256");
        json_builder_add_null_value(builder);
        json_builder_end_object(builder);
        return builderText(builder);
    }
    char *name = NULL;
    if (type != XA_CARDINAL || format != 8 || after != 0) {
        char *typeName = XGetAtomName(xdisplay, type);
        failure = failureText("the property %s of the root window is %s of format %d with %lu bytes left, not the bytes of an ICC "
            "profile (CARDINAL of format 8)", property, typeName != NULL ? typeName : "an unnamed type", format, after);
        if (typeName != NULL) XFree(typeName);
    } else {
        profileName(bytes, count, property, &name, &failure);
    }
    if (failure != NULL) {
        XFree(bytes);
        g_object_unref(builder);
        reportFailure("window color-space facts", failure);
        return NULL;
    }
    gchar *digest = g_compute_checksum_for_data(G_CHECKSUM_SHA256, bytes, count);
    XFree(bytes);
    addMember(builder, "name");
    json_builder_add_string_value(builder, name);
    addMember(builder, "iccSHA256");
    json_builder_add_string_value(builder, digest);
    json_builder_end_object(builder);
    g_free(name);
    g_free(digest);
    return builderText(builder);
}
