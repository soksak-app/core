#pragma once

#include <stdbool.h>
#include <stdint.h>

// The state and the operations of a foreign top-level window: a top-level X window that another client of the X server created and
// maps, such as the window of GPUI, which draws through a connection of its own (docs/spec/hosts.md#linux-state). GDK keeps no
// GtkWindow for such a window, so the functions take its X window id and act on it through the Xlib connection of the default
// GdkDisplay after its pending requests, the connection through which the window facts read the GPUI window of a composition
// window (window_facts_linux.h). The requests go through the XCB connection of that Xlib connection, so the error of a request
// returns to the caller instead of reaching the error handler of GDK. The changes follow the Extended Window Manager Hints and
// ICCCM as GPUI sends them for the same requests (gpui-pre-linux 0.3.15, `src/linux/x11/window.rs`), so a window manager answers
// them as it answers GPUI. Each function returns false and sets *failure to a text that the caller frees with free when no X11
// display is open or the X server answers a request with an error, such as for a window that it no longer knows; on success
// *failure is NULL. Call every function on the thread that runs the default GLib main context.

// The state of a foreign top-level window in the pixels of the X server.
typedef struct {
    // The top left of the window in the coordinates of the root window.
    int32_t x;
    int32_t y;
    // The size of the window without its border.
    uint32_t width;
    uint32_t height;
    // Whether the input focus of the X server lies in the window or in a window inside it, such as a composition window.
    bool focused;
    // Whether _NET_WM_STATE of the window holds both _NET_WM_STATE_MAXIMIZED_VERT and _NET_WM_STATE_MAXIMIZED_HORZ, which a window
    // manager sets on a maximized client window.
    bool maximized;
    // Whether _NET_WM_STATE of the window holds _NET_WM_STATE_FULLSCREEN.
    bool fullscreen;
    // Whether _NET_WM_STATE of the window holds _NET_WM_STATE_HIDDEN, which a window manager sets on a minimized client window.
    bool hidden;
} sp_foreign_top_state;

// Reads the state of top into *state. A window without _NET_WM_STATE, as under no window manager, holds none of its states.
bool sp_foreign_top_read(uint32_t top, sp_foreign_top_state *state, char **failure);

// Sets *title to the UTF-8 text of _NET_WM_NAME of top, which the caller frees with free, and to an empty text when top has no
// _NET_WM_NAME of the type UTF8_STRING. A title that is no valid UTF-8 is refused.
bool sp_foreign_top_title(uint32_t top, char **title, char **failure);

// Sets WM_NAME and _NET_WM_NAME of top to the UTF-8 text title, as GPUI sets the title of its window.
bool sp_foreign_top_set_title(uint32_t top, const char *title, char **failure);

// Raises top and gives it the input focus as the show of a composition window activates its GPUI window
// (sp_window_activate_top of window_reveal.h): through _NET_ACTIVE_WINDOW when a window manager supports it, and from the X server
// otherwise.
bool sp_foreign_top_focus(uint32_t top, char **failure);

// Sets *focused to whether the input focus of the X server lies in top or in a window inside it, read along the window tree from
// the focus toward the root window; the focus None or PointerRoot names no window. It is the focused member of
// sp_foreign_top_read, which the window facts also read for the GPUI window of a composition window (window_facts_linux.h).
bool sp_foreign_top_focused(uint32_t top, bool *focused, char **failure);

// Sends WM_DELETE_WINDOW of WM_PROTOCOLS to top, the close request of a window manager, which the client of top answers.
bool sp_foreign_top_close(uint32_t top, char **failure);

// Changes the size of top to width × height with ConfigureWindow, which a window manager that manages top receives as a request.
bool sp_foreign_top_resize(uint32_t top, uint32_t width, uint32_t height, char **failure);

// Moves the top left of top to (x, y) of its parent with ConfigureWindow, which a window manager that manages top receives as a
// request.
bool sp_foreign_top_move(uint32_t top, int32_t x, int32_t y, char **failure);

// Asks the window manager to add (maximized true) or remove both maximized states of top with the _NET_WM_STATE client message to
// the root window, from an application (source 1). Without a window manager no client answers the request.
bool sp_foreign_top_maximize(uint32_t top, bool maximized, char **failure);

// The changes of a foreign top-level window that sp_foreign_top_observe reports.
enum {
    // A ConfigureNotify of top gave a size that differs from the last one, or the first size.
    SP_FOREIGN_TOP_RESIZED = 0,
    // A ConfigureNotify of top gave a position that differs from the last one, or the first position.
    SP_FOREIGN_TOP_MOVED = 1,
    // top received the input focus from outside it.
    SP_FOREIGN_TOP_FOCUSED = 2,
    // The input focus left top for a window outside it.
    SP_FOREIGN_TOP_UNFOCUSED = 3,
    // The X server destroyed top; no change of it follows.
    SP_FOREIGN_TOP_DESTROYED = 4,
};

// The call of a change of top.
typedef void (*sp_foreign_top_changed)(void *context, uint32_t top, int change);

// Reports each change of top to changed(context, top, change) in a task of hostRunOnWorker (main_thread_linux.h) while the thread
// that runs the default GLib main context waits, until the X server destroys top. The function selects the structure and focus events of top on the connection of GDK, which leaves the event
// selection of every other client of the window as it is, and reads them in a filter of the GdkWindow that GDK makes for top
// (source `foreign_top.changes`). A focus change counts as GDK counts the focus of a toplevel: the XInput 2 details Ancestor,
// Virtual, Nonlinear and NonlinearVirtual; a focus change between windows inside top changes no focus of top. A ConfigureNotify
// reports RESIZED before MOVED when it gives both. A later call for the same top replaces changed and context. Returns false when
// the X server has no X Input extension or GDK makes no GdkWindow for top, for a window that the X server no longer knows.
bool sp_foreign_top_observe(uint32_t top, sp_foreign_top_changed changed, void *context, char **failure);

// Sets *parent to a GtkWindow whose GdkWindow is the foreign GdkWindow that GDK makes for top, realized and never shown, for which the
// file panels (file_panel.h) make a dialog of the toolkit transient: GTK makes a dialog transient only for a GtkWindow, sets
// WM_TRANSIENT_FOR of the dialog to the GdkWindow of that window, and gives the file chooser portal the X window id of that
// GdkWindow (gtk_window_export_handle). GTK holds the window as a toplevel until sp_foreign_top_parent_release, which the caller
// calls once. Returns false with *parent NULL when GDK makes no GdkWindow for top, for a window that the X server does not know.
bool sp_foreign_top_parent(uint32_t top, void **parent, char **failure);

// Releases a parent that sp_foreign_top_parent made without destroying its GdkWindow: GDK destroys a foreign GdkWindow by
// unmapping it, reparenting it to the root window and sending it WM_DELETE_WINDOW (gdk_x11_window_destroy_foreign), so the
// function marks the window as not realized, removes its GdkWindow, releases the reference that the window held of it and destroys
// the window. Returns false for a window that sp_foreign_top_parent did not make, which it leaves as it is.
bool sp_foreign_top_parent_release(void *parent, char **failure);

// A rectangle of a region of a foreign top-level window in the pixels of the X server, from its top left.
typedef struct {
    int16_t x;
    int16_t y;
    uint16_t width;
    uint16_t height;
} sp_foreign_top_rect;

// Stacks top directly above sibling, a window with the same parent, through a ConfigureWindow with the sibling and the stack mode
// Above, which the X server applies at once to an override-redirect window such as the top layer of a GPUI window.
bool sp_foreign_top_stack_above(uint32_t top, uint32_t sibling, char **failure);

// Sets the input region of top to the union of the count rectangles of rects, and with bounding its bounding shape too, through the
// SHAPE extension; count 0 leaves top without input and, with bounding, without a drawn pixel.
bool sp_foreign_top_shape(uint32_t top, const sp_foreign_top_rect *rects, uint32_t count, bool bounding, char **failure);

// Sets *composited to whether a compositing manager runs on the screen of top: the selection _NET_WM_CM_S<screen> has an owner.
bool sp_foreign_top_composited(uint32_t top, bool *composited, char **failure);

// Names layer as the top layer of top, a window that the window above top shows over it, which a still or a recording that takes
// top takes after it in the order of the stack; layer 0 names none. Any thread may call it.
void sp_foreign_top_set_layer(uint32_t top, uint32_t layer);

// The top layer of top that sp_foreign_top_set_layer named, or 0. Any thread may call it.
uint32_t sp_foreign_top_layer(uint32_t top);

// The functions above for the framework adapters, which run them on the thread of the default main context (main_thread_linux.h).
bool main_sp_foreign_top_read(uint32_t top, sp_foreign_top_state *state, char **failure);
bool main_sp_foreign_top_title(uint32_t top, char **title, char **failure);
bool main_sp_foreign_top_set_title(uint32_t top, const char *title, char **failure);
bool main_sp_foreign_top_focus(uint32_t top, char **failure);
bool main_sp_foreign_top_close(uint32_t top, char **failure);
bool main_sp_foreign_top_resize(uint32_t top, uint32_t width, uint32_t height, char **failure);
bool main_sp_foreign_top_move(uint32_t top, int32_t x, int32_t y, char **failure);
bool main_sp_foreign_top_maximize(uint32_t top, bool maximized, char **failure);
bool main_sp_foreign_top_observe(uint32_t top, sp_foreign_top_changed changed, void *context, char **failure);
bool main_sp_foreign_top_stack_above(uint32_t top, uint32_t sibling, char **failure);
bool main_sp_foreign_top_shape(uint32_t top, const sp_foreign_top_rect *rects, uint32_t count, bool bounding, char **failure);
bool main_sp_foreign_top_composited(uint32_t top, bool *composited, char **failure);
