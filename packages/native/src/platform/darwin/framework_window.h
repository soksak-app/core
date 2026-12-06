#pragma once

#include <stdbool.h>
#include <stdint.h>

// The NSWindow of a window that a framework creates, which the gpuikit framework adapter reads and changes
// (docs/spec/hosts.md#gpuikit-host). GPUI gives the adapter the NSView of a window, and wry gives it the WKWebView of a web view, so
// the adapter calls AppKit only through these functions. Each function runs on the main thread. A call on another thread, a
// missing window, view, text or result address and a failed operation return false, set *failure to the reason, a text that the
// caller frees with free, and change nothing; a call that succeeds sets *failure to NULL. Coordinates are those of AppKit: points,
// with the origin at the lower left of the primary screen for a frame of a window or a screen.

// The state of a window that sp_framework_window_read writes.
typedef struct {
    // The frame of the window: x, y, width, height.
    double frame[4];
    // The frame of the screen that holds the window, or of the main screen for a window that no screen holds; has_screen is false,
    // and screen holds zeros, when the system has no main screen either.
    double screen[4];
    bool has_screen;
    // The size of the frame of the content view: width, height.
    double content[2];
    double scale;
    bool key;
    bool zoomed;
    bool fullscreen;
    bool minimized;
} sp_framework_window_state;

// Reads the state of the window. A window without a content view is refused.
bool sp_framework_window_read(void *window, sp_framework_window_state *state, char **failure);
// The title of the window, a text that the caller frees with free.
bool sp_framework_window_title(void *window, char **title, char **failure);
bool sp_framework_window_set_title(void *window, const char *title, char **failure);
// Makes the window key and orders it front, and activates the application when it is not active.
bool sp_framework_window_focus(void *window, char **failure);
// Closes the window as its close button does (performClose:).
bool sp_framework_window_close(void *window, char **failure);
// Sets the size of the frame of the window and keeps the origin of the frame.
bool sp_framework_window_set_size(void *window, double width, double height, char **failure);
// Moves the origin of the frame of the window to (x, y).
bool sp_framework_window_set_origin(void *window, double x, double y, char **failure);
// Zooms the window when zoomed differs from its zoomed state (zoom:).
bool sp_framework_window_zoom(void *window, bool zoomed, char **failure);
// The content view of the window, which the window keeps.
bool sp_framework_window_content_view(void *window, void **view, char **failure);
// The window of the view with a reference for the caller, which keeps it as long as the process runs, so the address of a window
// stays valid after the framework closed it. A view outside a window is refused.
bool sp_framework_view_window(void *view, void **window, char **failure);
// Sets the autoresizing mask of the view: its width and its height follow its superview when resize is true, and none of its
// sizes and margins follows when resize is false.
bool sp_framework_view_autoresize(void *view, bool resize, char **failure);
// The configuration of the WKWebView with a reference for the caller, which passes it to the framework (the shared configuration of
// the web views of a window).
bool sp_framework_webview_configuration(void *webview, void **configuration, char **failure);

// The window events of sp_framework_windows_observe.
enum {
    SP_FRAMEWORK_WINDOW_RESIZED = 0,
    SP_FRAMEWORK_WINDOW_MOVED = 1,
    SP_FRAMEWORK_WINDOW_FOCUSED = 2,
    SP_FRAMEWORK_WINDOW_UNFOCUSED = 3,
    SP_FRAMEWORK_WINDOW_CLOSING = 4,
};

// Calls changed with context, the window and its event on the main thread for each resize, move, key change and close of any
// window of the application (NSWindowDidResizeNotification, NSWindowDidMoveNotification, NSWindowDidBecomeKeyNotification,
// NSWindowDidResignKeyNotification, NSWindowWillCloseNotification). The observation lasts as long as the process. A second call is
// refused, because one observation reports every window.
bool sp_framework_windows_observe(void (*changed)(void *context, void *window, int event), void *context, char **failure);
// The name of the AppKit notification of an event of sp_framework_windows_observe, NULL for another number. The name is a constant
// text of the library.
const char *sp_framework_window_event_notification(int event);
