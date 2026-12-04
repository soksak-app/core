#pragma once

#include <stdbool.h>
#include <stdint.h>
#include <webkit2/webkit2.h>

// The observation of the end of the web process of a web view on Linux (docs/spec/hosts.md#linux-state), which every framework
// adapter uses for the page of its windows: WebKitGTK reports the end through the signal `web-process-terminated` of the
// WebKitWebView, and the web view then has no page until it loads one again. A change is a C function with a context pointer, as
// the observations of window_observation_linux.h take one.
typedef void (*sp_webview_process_ended)(void *context, const char *reason);
typedef void (*sp_webview_context_release)(void *context);

// Calls ended with context and the reason each time the web process of view ends, on the worker (main_thread_linux.h) while the
// main thread waits. The reason is `crashed`, `exceeded the memory limit` or `terminated by the API`
// (WebKitWebProcessTerminationReason), or `ended for an unknown reason` for a value that WebKitGTK does not declare. The
// observation ends when view is disposed, and the end calls release with context once on the worker, after which no end of the
// process calls ended. Each call adds an observation. Returns false, and keeps context, when view is no WebKitWebView. Call it on
// the thread of the default main context.
bool sp_webview_observe_process_end(WebKitWebView *view, sp_webview_process_ended ended, sp_webview_context_release release,
    void *context);

// sp_webview_observe_process_end for the language host libraries: view is the address of the WebKitWebView, and the observation
// starts on the thread of the default main context.
bool main_sp_webview_observe_process_end(uintptr_t view, sp_webview_process_ended ended, sp_webview_context_release release,
    void *context);
