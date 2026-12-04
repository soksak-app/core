// The dialogs of the pages of a window on Linux (docs/spec/exposure.md#dialogs): the file chooser of a file input and the
// destination of a download. While the host holds the dialogs of a window, each is a request that the host answers; otherwise the
// file chooser is the one of the framework or of WebKitGTK, and a download goes where the framework puts it or, without one, into
// the download folder. Every function runs on the thread of the default GLib main context, which also runs each callback.
#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <webkit2/webkit2.h>

/// Receives a request of a held window: its number and its JSON `{kind, suggestedName, directory, multiple, directories, url}`,
/// kind `open` or `download`. The JSON is borrowed for the call.
typedef void (*sp_dialog_requested)(void *context, uint64_t request, const char *json);

/// Receives the end of an answer: NULL when the answer was applied, which for a download is when the file was written, or the
/// reason it failed. The text is borrowed for the call.
typedef void (*sp_dialog_answered)(void *context, const char *error);

/// Routes the file choosers of view and the downloads of its web context through the dialogs of its window. A second call for the
/// same view does nothing. The route connects its handlers after the handlers that the framework connected before it, which
/// decide first; the route stores `native.record.error` for each such handler it finds, because a hold does not reach a request
/// that such a handler takes.
void sp_webview_route_dialogs(WebKitWebView *view);

/// Holds the dialogs of window: a request of a routed web view of the window shows no chooser and goes to requested. It returns
/// the hold, which sp_window_release_dialogs ends, or NULL when the window is missing or already has one. The hold keeps a
/// reference to the window until it ends, so it ends also after the window was destroyed.
void *sp_window_hold_dialogs(GtkWindow *window, sp_dialog_requested requested, void *context);

/// Ends a hold of sp_window_hold_dialogs: each request of it that waits for its answer is answered as cancelled.
void sp_window_release_dialogs(void *hold);

/// Answers request with the count paths, or cancels it when cancel is true. An open receives the files; a download is written to
/// the one path, an existing file there is replaced, and answered runs when the download ended. answered runs once, also for a
/// request that waits no more, whose cancel changes nothing and is applied.
void sp_dialog_answer(uint64_t request, const char *const *paths, size_t count, bool cancel, sp_dialog_answered answered,
    void *context);

/// Sets the folder of the downloads of a web view whose framework places none. Without it they go into the download folder of the
/// user (G_USER_DIRECTORY_DOWNLOAD), and a native check that downloads sets a folder of its own.
void sp_dialogs_set_download_folder(const char *folder);
