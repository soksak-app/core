#pragma once

#include <stdbool.h>

// The file drop of a window on Linux (docs/spec/hosts.md#linux-state), with the form of sp_window_file_drop of the macOS
// implementation. The main web view of the window takes each drag of GTK whose data is a `text/uri-list` of file URIs before
// WebKitGTK sees it, and gives the drop to the receiver instead of the page; every other drag goes to WebKitGTK.
//
// Receives the files dropped on mainWebview, a WebKitWebView. event receives {"urls":[file URL...],"x":..,"y":..}, the point in
// the coordinates of the web view, which are the coordinates of its page. A release that is not NULL is called once with context
// on the thread of the default GLib main context when the web view no longer uses context: when the next registration replaces the
// receiver, or when the web view is disposed. Returns false, and calls neither, when mainWebview is no web view or event is
// missing; context then stays with the caller. Call it on the thread of the default GLib main context, which runs event.
typedef void (*sp_file_drop_event)(void *context, const char *json);
typedef void (*sp_file_drop_release)(void *context);
bool sp_window_file_drop(void *mainWebview, sp_file_drop_event event, sp_file_drop_release release, void *context);
