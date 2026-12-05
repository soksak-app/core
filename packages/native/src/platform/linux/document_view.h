#pragma once

#include <stdbool.h>
#include <stdint.h>
#include <stddef.h>

// Resolves a request of the core root (docs/spec/plugin-processes.md, rule 4) of a view of plugin for the URL path path, which names a
// file of the core host. When the path is served, it returns true and sets bytes to a buffer of sp_core_root_buffer_create that holds
// the file, length to the size of the file, and type to its content type that the caller releases with free; the caller owns the
// buffer. It returns false for a path that is not served, and a resolver that created a buffer and then fails releases it with
// sp_core_root_buffer_release first. Called on the thread of the default GLib main context.
typedef bool (*sp_core_root_resolver)(void *context, const char *plugin, const char *path, void **bytes, size_t *length,
    char **type);

// Creates the buffer of a core root file of length bytes as an anonymous mapping of its own, of whole pages and one page for an
// empty file, so the scheme of the views can release the pages of the file that it has sent while it sends the rest
// (docs/spec/native-surfaces.md#document-regions). It returns NULL when the memory is not mapped and writes the reason to the
// application log. Any thread may call it.
void *sp_core_root_buffer_create(size_t length);

// Releases a buffer of sp_core_root_buffer_create of length bytes. A failure is a defect of the owner of the buffer and is written
// to the application log. Any thread may call it.
void sp_core_root_buffer_release(void *buffer, size_t length);

// Releases the whole pages of a core root buffer of length bytes from the offset released, which a previous call returned or 0, up
// to the page that holds the offset sent, or to the end of the buffer when sent is length, so the pages of the part that the scheme
// has sent leave the process while it sends the rest. Returns the offset up to which the buffer is released. A failure is written to
// the application log.
size_t sp_core_root_buffer_release_sent(void *buffer, size_t length, size_t released, size_t sent);

// Sets the core root resolver of the application. NULL serves no core file. The caller keeps context while the application runs.
// Called on the thread of the default GLib main context.
void sp_core_root_set_resolver(sp_core_root_resolver resolver, void *context);

// Resolves a request of the core root with the resolver of the application, as sp_core_root_resolver states. Returns false when no
// resolver is set. Called on the thread of the default GLib main context by the scheme of the views.
bool sp_core_root_resolve(const char *plugin, const char *path, void **bytes, size_t *length, char **type);

// Sets the view import map of the application to the JSON text map (docs/spec/plugin-processes.md, rule 4). The text is copied. NULL
// clears it, and a view page is then refused. Called on the thread of the default GLib main context.
void sp_view_import_map_set(const char *map);

// Inserts the import map text map directly after the doctype of the view page html (docs/spec/plugin-processes.md, rule 4). It returns
// true and sets output to the page after the insertion, or it returns false and sets error to the reason of the refusal. Each of
// output and error is a copy that the caller releases with free.
bool sp_view_page_insert(const char *html, const char *map, char **output, char **error);

// Inserts the view import map of the application (sp_view_import_map_set) into the view page html, as sp_view_page_insert does with
// that map. Called on the thread of the default GLib main context by the scheme of the views.
bool sp_view_page_serve(const char *html, char **output, char **error);

// The document web views of the surfaces (docs/spec/native-surfaces.md#document-regions), as the functions of the same names of
// the macOS document_view.h. A document handle is the WebKitWebView of the document. Call every function on the thread that runs
// the default GLib main context.

// Called when the document state changes. state is the JSON object
//   {url, title, loading, progress, canGoBack, canGoForward, error, scroll: {x, y}, history, link, navigations}
// and is released when the call returns.
typedef void (*sp_document_changed)(void *context, const char *state);

// Creates a document region, hidden, in the native plane of the surface host surface (webview_geometry.h). directory is the
// absolute path of the folder in which the website data manager of the region keeps its site data; the folder is created when it
// is missing, and the documents of one directory share one web context and its data manager. folder and plugin name the installed
// folder and the id of the plugin whose surface owns the region: soksak://<plugin>/<path> serves <path> from that folder, and a
// NULL folder serves nothing. channel is NULL for a document region, which receives no core root grant
// (docs/spec/plugin-processes.md, rule 4). A channel that is not NULL is the text of the view channel script of a view
// (docs/spec/native-surfaces.md#view-surfaces): the script runs at document start in the page world of the main frame, the sok-view
// handler is registered in the page world, the view may request soksak://core/<path> from the core root resolver, the page that the
// view loads receives the view import map, and the view keeps its first document. A view needs folder and plugin and is placed in
// its surface host below the native plane (sp_surface_place_view). A view with sharesProcess is related to an open view of the same
// plugin and directory, one created with sharesProcess first, so WebKit gives it the WebContent process of that view, and starts a
// process when the plugin has no open view; a view without it starts its own process (docs/spec/plugin-processes.md#view-processes).
// A document region does not share a process, so sharesProcess with a NULL channel fails. label is the display label of the
// WebContent process, which WebKitGTK gives no public interface to set (docs/spec/hosts.md#linux-state). Returns NULL and keeps the
// cause for sp_document_last_error when the region is not created.
void *sp_document_create(void *surface, const char *directory, const char *folder, const char *plugin, const char *label,
    const char *channel, bool sharesProcess, sp_document_changed changed, void *context);

// The cause of the last creation that returned NULL, which names the failed step, or "" when the last creation did not fail.
const char *sp_document_last_error(void);

// Makes the next creation fail with cause, as a failed creation of the native layer does. Only the owning tests call it.
void sp_document_fail_creation_for_test(const char *cause);

// The number of closed views whose page waits for the loads of the views of its WebContent process (sp_document_close). Only the
// owning tests call it.
int sp_document_held_closes_for_test(void);

// A message of a view page through the sok-view handler (docs/spec/native-surfaces.md#view-surfaces): the JSON object
// {"message": <value>} for each message that the page posts, or {"error": <reason>} when the value is not JSON. A script message of
// WebKitGTK names no frame, so every message counts as a message of the main frame (docs/spec/hosts.md#linux-state). json is
// released when the call returns.
typedef void (*sp_view_message)(void *context, const char *json);

// Sets the receiver of the messages of the sok-view handler of a view. NULL reports none. The caller keeps context while the view
// lives.
void sp_document_set_view_message(void *document, sp_view_message message, void *context);

// Called when the WebContent process of a view ends ("web-process-terminated"), before the host closes the view
// (docs/spec/plugin-processes.md, rule 5). It is not called for a closed view.
typedef void (*sp_view_ended)(void *context);

// Sets the receiver of the end of the WebContent process of a view. NULL reports none. A document region has no receiver, so its
// process end is handled only by its own state. The caller keeps context while the document lives.
void sp_document_set_view_ended(void *document, sp_view_ended ended, void *context);

// Called when the property is-web-process-responsive of the web view of a view changes: false when the WebContent process stops
// answering, true when it answers again (docs/spec/plugin-processes.md, rule 6). The notice ends neither the view nor its calls.
typedef void (*sp_view_responsiveness)(void *context, bool responsive);

// Sets the receiver of the responsiveness notices of a view. NULL reports none. A document region has no receiver. The caller keeps
// context while the document lives.
void sp_document_set_view_responsiveness(void *document, sp_view_responsiveness receiver, void *context);

// Adds a user script that runs at document start in the page world of the main frame, before any page script, for each load of the
// document from now on (docs/spec/native-surfaces.md#view-surfaces). The host adds the theme script of a view before it loads the
// page. The source is copied; a NULL source or one that is not UTF-8 is refused with an error record.
void sp_document_add_user_script(void *document, const char *source);

// The SHA-256 of the view import map of the application as lowercase hexadecimal text that the caller releases with g_free, or NULL
// when no map is set. The scheme of the views writes it beside each served view page.
char *sp_view_import_map_digest(void);

// Opens an http, https, file or soksak address. Refuses another address and returns false. The path of a load of a view names the
// page that receives the view import map.
bool sp_document_load(void *document, const char *url);

// action: 0 back, 1 forward, 2 reload, 3 stop, 4 the session history entry offset entries away from the current entry. offset is
// used only with 4. Returns whether the action ran: false when there is no entry to go to, offset is 0 or the action is unknown.
bool sp_document_go(void *document, int action, int offset);

// Sets the region by the CSS pixel insets (left, top, right, bottom) of the native plane of its surface and whether it is shown.
// The insets apply again when the size of the plane changes.
void sp_document_place(void *document, double left, double top, double right, double bottom, bool visible);

// Sets the zoom of the page to the text scale zoom (docs/spec/text-size.md). Returns false and changes nothing when zoom is not a
// finite positive number.
bool sp_document_zoom(void *document, double zoom);

// Blurs the document while a dialog is open, with the radius of the blur of the surface documents.
void sp_document_background(void *document, bool enabled);

// Sets the appearance that the document uses. GTK 3 has one theme for the windows of a process, so the call sets the preference
// of the dark theme of the GtkSettings of the screen of the document, from which WebKitGTK derives prefers-color-scheme.
void sp_document_appearance(void *document, bool dark);

// Makes the document regions of window, also those created in it later, keep their documents shown and rendering while another
// window covers it, or ends that state (docs/spec/native-surfaces.md#document-regions). WebKitGTK 4.1 on GTK 3 hides the document
// of a web view only while the X window of its toplevel is unmapped, as a window manager unmaps an iconified window, and not
// while another window covers it, so a document region of a covered window shows its document in either state and the call
// changes nothing of a region. An unmapped X window has no pixels to draw into, so no state keeps the document of an iconified
// window shown. Returns false after an error in the application log when window is no GtkWindow.
bool sp_document_draw_covered(void *window, bool draw);

// Starts or stops the diagnostic viewport marker of the region (docs/spec/native-surfaces.md#document-regions): an opaque cyan
// border of 2 logical pixels that the web view of the region draws inside its bounds, above its page, after each of its draws. It
// changes no allocation, visibility or input of the web view, and the end of the web view at the close of the region removes it.
// Writes the color of the marker to rgb3 and its width to *borderWidth. A repeated start or stop succeeds and changes nothing, and
// a stop without a region succeeds. Returns false with an error text in *error, which the caller releases with free, when an
// output is missing, a start names no region or the handle names no open region.
bool sp_document_viewport_marker(void *document, bool enabled, uint8_t *rgb3, double *borderWidth, char **error);

// Returns the serialized session state of the region (webkit_web_view_session_state_serialize) as base64 in a string that the
// caller releases with free, an empty string when the region has loaded nothing, or NULL for a closed region.
char *sp_document_interaction_state(void *document);

// Restores the session state, base64 of a serialized session state, into a region that has loaded nothing yet, which then loads
// the current entry of that history. Returns NULL, or a static error text: the region is closed or has already loaded a document,
// the state is not base64, or the web view restores no history entry from it.
const char *sp_document_restore(void *document, const char *state);

// Removes and releases the web view. changed is not called afterward. A web view that holds the keyboard of its window gives it to
// its surface (sp_surface_give_keyboard). The close ends the layout joins and the input waits of the web view in its turn. A view
// that closes while another view of its WebContent process loads keeps its page, out of its surface host and without its channel,
// until no view of that process loads (docs/spec/native-surfaces.md#view-surfaces). The end of the surface host of the document
// (sp_surface_close) closes the document as well, so a later call with its handle names no open document.
void sp_document_close(void *document);

// Called when the data store of a directory has ended. error is NULL, or the reason that the store did not end; it is released
// when the call returns.
typedef void (*sp_document_store_closed)(void *context, const char *error);

// Ends the web context and the website data manager of directory, so its folder can be removed: closed is called with NULL after
// the context is released and the WebKit network process of the store, which WebKitGTK ends when the website data manager is
// finalized, has exited, so nothing writes into the directory any more. A web view that a caller still holds keeps the context,
// and the end waits until it is released. Documents of a directory whose store is ending are not created. closed is called with
// the reason that the store does not end: a directory without a store, as given, a store that is already ending, an open document
// of the directory, a failed fetch of the website data of the store, no network process that holds the cookie database of the
// store, or an exit of that process that is not observed.
void sp_document_store_close(const char *directory, sp_document_store_closed closed, void *context);

// Whether a data store of directory is open: a document of the directory created it and no sp_document_store_close ended it. A
// store that is ending counts as open.
bool sp_document_store_is_open(const char *directory);

// A message of a plugin document: the JSON object {"message": <value>} for each message that the document posts to its own
// window, or {"error": <reason>} when its data is not JSON or a post of the host fails. json is released when the call returns.
typedef void (*sp_document_message)(void *context, const char *json);

// A message of a document stream (docs/spec/native-surfaces.md#document-streams): the JSON object
// {"stream": "elements" | "requests", "message": {...}} where message is {type: "snapshot", seq, nodes, total, truncated},
// {type: "entries", entries} or {type: "reset"}. json is released when the call returns.
typedef void (*sp_document_stream)(void *context, const char *json);

// A native input event of the document: the JSON object {"type": "click"} for a press of the left button on the region. json is
// released when the call returns.
typedef void (*sp_document_event)(void *context, const char *json);

// Sets the receiver of the messages of the plugin documents of the region. NULL reports none. The caller keeps context while the
// region lives.
void sp_document_set_message(void *document, sp_document_message message, void *context);

// Posts the JSON text json to the window of the committed plugin document of the region's plugin, which parses it. Returns false
// and posts nothing when the committed document is not such a document or json is not UTF-8; a text that is not JSON is reported
// through the message receiver as {error: "post failed: <reason>"}.
bool sp_document_post(void *document, const char *json);

// Sets the receiver of the messages of the document streams. NULL reports none. The caller keeps context while the region lives.
void sp_document_set_stream(void *document, sp_document_stream stream, void *context);

// Turns the stream "elements" or "requests" of the document on or off. Turning the element stream on sends a snapshot; turning it
// off drops an unacknowledged snapshot. Returns false for another stream name or a closed region.
bool sp_document_stream_on(void *document, const char *stream, bool on);

// Acknowledges the element snapshot seq. The document sends no further snapshot until the snapshot that it sent last is
// acknowledged, and then one snapshot if the tree changed meanwhile. An acknowledgement of a snapshot sent before a reset releases
// nothing. Returns false for a seq that the region has not sent.
bool sp_document_stream_ack(void *document, unsigned long long seq);

// Sets the receiver of the native events of the region. NULL reports none. The caller keeps context while the region lives.
void sp_document_set_event(void *document, sp_document_event event, void *context);

// The reply of sp_document_query: the JSON object {"media": bool, "capture": bool, "form": bool}, or {"error": <reason>} when the
// region cannot answer. json is released when the call returns.
typedef void (*sp_document_query_reply)(void *context, const char *json);

// Reads the state that the memory saver decides with (docs/spec/plugins.md#memory-saver): media is whether the page plays audio
// (webkit_web_view_is_playing_audio), capture is whether the camera or microphone capture state is active, and form is whether a
// frame document of the region holds a form flag. reply is called once before the call returns.
void sp_document_query(void *document, sp_document_query_reply reply, void *context);

// The reply of sp_document_boxes: the JSON object {"total", "truncated", "boxes"} of docs/spec/native-surfaces.md#box-query, or
// {"error": <text>}. json is released when the call returns. Called once, after sp_document_boxes returns.
typedef void (*sp_document_boxes_reply)(void *context, const char *json);

// Measures the elements of the main frame document of the region that match selector: properties is a JSON array of CSS property
// names. A fixed script of the script world of the host runs the measurement, so the page supplies no code. reply is called once.
void sp_document_boxes(void *document, const char *selector, const char *properties, sp_document_boxes_reply reply, void *context);

// The reply of sp_document_capture: the JSON object {"path": <file>} of the PNG that was written, {"frames": [<file>, ...],
// "count": <n>} of a sequence, or {"error": <text>}. json is released when the call returns. Called once, after sp_document_capture
// returns.
typedef void (*sp_document_capture_reply)(void *context, const char *json);

// Writes the image of the web view of the region to path as a PNG, through webkit_web_view_get_snapshot
// (docs/spec/native-surfaces.md#region-capture). options is the JSON object of the capture options; its mode is still, scroll or
// sequence, and any other mode replies with an error and writes no file. A still takes the viewport. A scroll takes the viewport at
// each step from the top to the bottom of the document, stitches the steps into one PNG of the whole document with the width of
// the region, and restores the scroll position; a document no taller than the region takes one still. A sequence takes a still
// every `every` milliseconds at the frames of the frame clock of the window, at most `count` of them and for at most `for`
// milliseconds, writes frame n beside path as <stem>-<n>.png and replies with the frames; its minimum every is one frame of the
// refresh rate that the monitor of the window reports at the request, and a monitor that reports none refuses every sequence. The
// image has the region rectangle at device pixels. A region that is not shown, a closed region and a region with no document reply
// with their error text without writing a file. A capture that starts while another capture of the region runs waits for it. The
// caller creates the folder of path. reply is called once.
void sp_document_capture(void *document, const char *options, const char *path, sp_document_capture_reply reply, void *context);

// Takes the bytes that the binary store of the region keeps under id and releases the id (docs/spec/native-surfaces.md#document-regions).
// Returns NULL and sets bytes to a copy that the caller releases with free and length to its size, or returns the static reason of
// the failure: a closed region, an id that is not given or not stored, or a copy that fails.
const char *sp_document_binary_take(void *document, const char *id, void **bytes, size_t *length);

// Stores length bytes with the content type type in the binary store of the region under an id that it mints and writes to id with
// its terminating NUL. Returns NULL, or the reason of the refusal, which the caller releases with free: a closed region, a missing
// id buffer or content type, a content type that is not UTF-8, no bytes, more than 16 MiB, or a store that would hold over 64 MiB.
char *sp_document_binary_put(void *document, const void *bytes, size_t length, const char *type, char id[33]);
