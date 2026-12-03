// The windows that the X server shows and the place of a window among them (host.window order), read through XCB
// (docs/spec/hosts.md#linux-state). The functions are defined in window_facts.c, as those of the darwin window_order.h are defined in
// its window_facts.m.
#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <sys/types.h>
#include <xcb/xcb.h>

// The XCB connection of the library to the X server of the default GdkDisplay, for the reads of the window facts and the stills
// that run off the main thread: XCB serves a connection from every thread and returns the error of a request to its caller, while
// the Xlib connection of GDK belongs to the main thread and reports an untrapped error through the error handler of GDK, which ends
// the process. The first call opens the connection with the name of the default GdkDisplay and needs the main thread; a later call
// returns the same connection from any thread. Returns NULL and sets *failure to an error that the caller frees with free when the
// connection does not open. The first call also asks the versions of the Composite and X-Resource extensions, which their protocols
// require before any other request; sp_window_server_composite and sp_window_rows with processes fail when the X server lacks
// one. The connection stays open for the life of the process, because the X server ends the Composite redirections of a client
// when its connection closes.
xcb_connection_t *sp_window_server(char **failure);

// Returns NULL when the X server of sp_window_server has Composite 0.2 or later, which names window pixmaps, and otherwise an error
// that the caller frees with free. Call it after a successful sp_window_server.
char *sp_window_server_composite(void);

// One window that the X server shows: a viewable InputOutput child of the root window, in root coordinates, with its border.
// overrideRedirect separates the two window levels of X11: override-redirect windows (menus, tooltips and the windows of a
// window manager's own) and managed windows. pid is the process of the client of its client window (ICCCM: the window itself or
// the first inferior that holds WM_STATE), or 0 when rows were read without processes or the X server names no process.
typedef struct {
    uint32_t window;
    int x;
    int y;
    int width;
    int height;
    bool overrideRedirect;
    pid_t pid;
} sp_window_row;

// Reads the windows that the X server shows on connection, the children of root, from front to back into *rows, which the caller
// frees with free, and their number into *count. With processes it also reads the process of each window through X-Resource, which
// only the connection of sp_window_server does. A window that is destroyed during the read is not shown. Returns false and sets
// *failure (freed with free) when the X server answers a request with another error.
bool sp_window_rows(xcb_connection_t *connection, uint32_t root, bool processes, sp_window_row **rows, size_t *count,
    char **failure);

// Sets *top to the child of the root window that holds window or is window: the frame of a window manager, or the window itself
// without one. Returns false and sets *failure (freed with free) when the X server knows no such window.
bool sp_window_top(xcb_connection_t *connection, uint32_t window, uint32_t *top, char **failure);

// The place of the window top among rows (sp_window_rows, front to back) as darwin's sp_window_order_in reads it: index is the
// number of windows of its level in front of it, so 0 is the front of the level, count the number of windows of its level, and
// otherInFront whether a window of another process than pid stands in front of it at that level over a part of its bounds.
// Returns false when rows holds no row of top.
typedef struct {
    size_t index;
    size_t count;
    bool otherInFront;
} sp_window_order;
bool sp_window_order_in(const sp_window_row *rows, size_t count, uint32_t top, pid_t pid, sp_window_order *order);
