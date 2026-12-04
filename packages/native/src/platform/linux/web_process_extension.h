#pragma once

#include <stdbool.h>
#include <sys/types.h>

// The web process extension of the library (docs/spec/hosts.md#linux-state). WebKitGTK 4.1 gives the UI process no call that
// collects the JavaScript garbage of a web process and no call that names the process id of a web process, so the collection and
// the report of the process id run in a web process extension, the shared object web-process/libsoksak-linux-web-process.so
// beside the library, which the source web_process/extension.c builds. WebKitGTK
// loads the extensions of a web context into a web process when it starts it, so the library adds an emission hook to the
// signal `initialize-web-extensions` of every web context when the library is loaded, before a framework starts a web process,
// and the hook sets the extension folder on the context of each web process that starts. A web process that started before the
// load of the library, or whose context a framework gave another extension folder, has no extension: its collection request
// fails and its web views report no process.

// The name of the user message that the extension sends to the web context for each page that the web process creates, with the
// identifier of the page and the process id of the web process as a GVariant of type (tu). The library records the process of the
// web view whose page has that identifier (webkit_web_view_get_page_id), and removes the record when the web process of the web view
// ends.
#define SP_WEB_PROCESS_IDENTITY "soksak.web-process"

// The name of the user message that the extension sends to the web context when the web process closes a page, as for a closed web
// view or a load that moved the page to another process, with the same value. The library removes the record of the page when it
// names that process, so the close of a page in its former process leaves the record of its new process.
#define SP_WEB_PROCESS_PAGE_ENDED "soksak.web-process-page-ended"

// The name of the user message of a collection request and of its reply.
#define SP_WEB_PROCESS_COLLECT_GARBAGE "soksak.collect-garbage"

// Sends the collection request to the web process of view, a WebKitWebView, which runs a full collection of its JavaScript heap
// before it handles a later message of the web view, such as a script. Returns false after an error in the application log when
// view is no web view or the library has no extension folder; a reply that tells that the web process has no extension writes
// an error to the application log. Call it on the thread that runs the default GLib main context.
bool sp_webview_collect_garbage(void *view);

// The process id of the web process of the page of view, a WebKitWebView, which the extension reported, or 0 before the extension
// reported one and after the end of that process. Call it on the thread that runs the default GLib main context.
pid_t sp_webview_web_process(void *view);

// The reason that the library cannot report the web processes of its web views, or NULL when the registration of the extension
// succeeded.
const char *sp_web_process_extension_failure(void);
