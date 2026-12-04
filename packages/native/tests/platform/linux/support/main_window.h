// The window of a framework for the window checks: a GtkWindow whose child box holds a WebKitWebView that fills it, as the Wails
// framework builds its windows on GTK 3.
#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>
#include <webkit2/webkit2.h>

typedef struct {
    GtkWindow *window;
    WebKitWebView *webview;
} mainWindow;

/// Selects the X11 backend, initializes GTK and installs main-thread functions that run the task on the calling thread, because
/// the main thread of the check calls the operations. Ends the check when GTK opens no display. Makes each GLib critical message
/// fatal, as GLib makes its error messages fatal, so a check that leads the library to a critical message fails.
void mainWindowStart(int *argc, char ***argv);

/// Creates a window of width × height at (x, y) of the screen whose web view loads html, with its widgets visible and the window
/// not shown. The web views of the check share one web context of the check, so mainWindowEnd ends their processes.
mainWindow mainWindowCreate(int x, int y, int width, int height, const char *html);

/// Waits until the web view of window finished its load.
void mainWindowWaitLoaded(mainWindow window);

/// Reads the pixel of the X window of window at (x, y) of its client area as 0xRRGGBB. The window must be mapped and the point
/// must be inside it.
unsigned long mainWindowPixel(GtkWindow *window, int x, int y);

/// Waits until the pixel of window at (x, y) is rgb, judged after each iteration of the default main context, which runs the
/// paint of each frame of the window.
void mainWindowWaitPixel(GtkWindow *window, int x, int y, unsigned long rgb, const char *what);

/// Destroys every toplevel window, ends the web context of the check and waits until each child process of the check, the web
/// and network processes of WebKit, has exited, so the check leaves no process behind. Call it at the end of the check.
void mainWindowEnd(void);
