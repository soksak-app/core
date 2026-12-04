#pragma once

#include <stdbool.h>

// The web process extension of the library (docs/spec/hosts.md#linux-state). WebKitGTK 4.1 gives the UI process no call that
// collects the JavaScript garbage of a web process, so the collection runs in a web process extension, the shared object
// web-process/libsoksak-linux-web-process.so beside the library, which the source web_process/extension.c builds. WebKitGTK
// loads the extensions of a web context into a web process when it starts it, so the library adds an emission hook to the
// signal `initialize-web-extensions` of every web context when the library is loaded, before a framework starts a web process,
// and the hook sets the extension folder on the context of each web process that starts. A web process that started before the
// load of the library, or whose context a framework gave another extension folder, has no extension, and its collection request
// fails.

// The name of the user message of a collection request and of its reply.
#define SP_WEB_PROCESS_COLLECT_GARBAGE "soksak.collect-garbage"

// Sends the collection request to the web process of view, a WebKitWebView, which runs a full collection of its JavaScript heap
// before it handles a later message of the web view, such as a script. Returns false after an error in the application log when
// view is no web view or the library has no extension folder; a reply that tells that the web process has no extension writes
// an error to the application log. Call it on the thread that runs the default GLib main context.
bool sp_webview_collect_garbage(void *view);
