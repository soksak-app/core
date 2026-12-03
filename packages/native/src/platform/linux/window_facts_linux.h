#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>
#include <webkit2/webkit2.h>

// The registration of the main web view of a window on Linux, beside sp_window_main_webview of window_facts.h, which returns the
// registered web view of a GtkWindow. The main web view is the web view of the framework that shows the main page in the window
// (docs/spec/hosts.md#linux-state).
//
// Registers main as the main web view of window. Returns false and sets *failure to a static text when main is not in window
// or window has another main web view. A second call with the registered web view returns true. The registration ends when
// main is finalized, so sp_window_main_webview never returns a web view that no longer exists. Call it on the thread that runs
// the default GLib main context.
bool sp_window_register_main(GtkWindow *window, WebKitWebView *main, const char **failure);
