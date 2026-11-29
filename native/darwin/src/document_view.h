#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

// A webview that shows an external document in one region of a surface document.
//
// The document webview is a child view of the surface webview, so it moves, hides, and closes together with the
// surface. It does not share
// the bridge, injected scripts, or data store of the application. Every function is called on the main thread.

// Called when the document state changes. state is the JSON object
//   {url, title, loading, progress, canGoBack, canGoForward, error, scroll: {x, y}, history, link, navigations}
// and is released when the call returns. Called on the main thread.
typedef void (*sp_document_changed)(void *context, const char *state);

// Called when a native document input event occurs. json represents a JSON object and is released when the call
// returns. Called on the main thread.
typedef void (*sp_document_event)(void *context, const char *json);

// A message of a plugin document: the JSON object {"message": <value>} for each message that the document posts to
// its own window, or {"error": <reason>} when its data is not JSON or a post of the page fails. json is released when
// the call returns. Called on the main thread.
typedef void (*sp_document_message)(void *context, const char *json);

// A message of a document stream (docs/spec/native-surfaces.md#document-streams): the JSON object
// {"stream": "elements" | "requests", "message": {...}} where message is {type: "snapshot", seq, nodes, total, truncated},
// {type: "entries", entries} or {type: "reset"}. json is released when the call returns. Called on the main thread.
typedef void (*sp_document_stream)(void *context, const char *json);

// A message of a view page through the sok-view handler (docs/spec/native-surfaces.md#view-surfaces): the JSON object
// {"message": <value>} for each message that the page posts, or {"error": <reason>} when the message comes from a frame that
// is not the main frame. json is released when the call returns. Called on the main thread.
typedef void (*sp_view_message)(void *context, const char *json);

// Creates a document webview hidden inside the surface webview. directory is the absolute path where the persistent
// data store keeps
// site data, and it is created if missing. Documents with the same directory use the same store. folder and plugin
// name
// the installed
// folder and the id of the plugin whose surface owns the region; soksak://<plugin>/<path> serves <path> from that folder,
// and NULL folder serves nothing. channel is NULL for a document region, which receives no core root grant
// (docs/spec/plugin-processes.md, rule 4). A non-NULL channel is the text of the view channel script of a view
// configuration: the script runs at document start in the page world, the sok-view handler is registered, and the
// configuration may request soksak://core/<path> from the core root resolver (sp_core_root_set_resolver). A view needs
// folder and plugin. label is the display label of the WebContent process of the document, which the host composes
// (docs/spec/plugin-processes.md#operating-system-display-labels), and NULL gives the process no label of its own. Returns NULL
// if the webview cannot be created. A view with sharesProcess uses the WebContent process of an open view of the same plugin and
// directory, one created with sharesProcess first, and starts one when the plugin has no open view; a view without it starts its own process
// (docs/spec/plugin-processes.md#view-processes). A document region does not share a process, so sharesProcess with a NULL channel
// fails.
void *sp_document_create(void *surface, const char *directory, const char *folder, const char *plugin, const char *label, const char *channel,
    bool sharesProcess, sp_document_changed changed, void *context);

// The cause of the last creation of a document region or view web view that returned NULL on the main thread, as a UTF-8
// string that names the failed step and the native error text. It is "" when the last creation did not fail, and the next
// creation clears it.
const char *sp_document_last_error(void);

// Makes the next creation of a document region or view web view fail with cause, as a failed creation of the native
// layer does, so that the host unit tests of the creation error text run without a failing data store. Only the owning tests
// call it.
void sp_document_fail_creation_for_test(const char *cause);

// Called when the WebContent process of a view ends, before the host closes the view (docs/spec/plugin-processes.md, rule 5). It
// is not called for a closed view. Called on the main thread.
typedef void (*sp_view_ended)(void *context);

// Sets the receiver of the end of the WebContent process of a view. NULL reports none. A document region has no receiver, so its
// process end is handled only by its own state. The caller keeps context while the document lives.
void sp_document_set_view_ended(void *document, sp_view_ended ended, void *context);

// Called when WebKit reports that the WebContent process of a view stops (responsive false) or resumes (responsive true) answering its
// responsiveness check (docs/spec/plugin-processes.md, rule 6). The notice does not end the view or its calls. Called on the main thread.
typedef void (*sp_view_responsiveness)(void *context, bool responsive);

// Sets the receiver of the responsiveness notices of a view. NULL reports none. A document region has no receiver. The caller keeps
// context while the document lives.
void sp_document_set_view_responsiveness(void *document, sp_view_responsiveness receiver, void *context);

// Adds a user script that runs at document start in the page world of the main frame, before any page script, for each load of the
// document from now on (docs/spec/native-surfaces.md#view-surfaces). The host adds the theme script of a view before it loads the page.
// The source is copied. Call it on the main thread before the view loads a page.
void sp_document_add_user_script(void *document, const char *source);

// Sets the receiver of the messages of the sok-view handler of a view. NULL reports none. The caller keeps context while the
// document lives.
void sp_document_set_view_message(void *document, sp_view_message message, void *context);

// Resolves a request of the core root (docs/spec/plugin-processes.md, rule 4) of a view of plugin for the URL path path,
// which names a file of the core host. When the path is served, it returns true and sets bytes to a buffer of
// sp_core_root_buffer_create that holds the file, length to the size of the file, and type to its content type that the caller
// releases with free; the caller owns the buffer. It returns false for a path that is not served, and a resolver that created a
// buffer and then fails releases it with sp_core_root_buffer_release first. Called on the main thread.
typedef bool (*sp_core_root_resolver)(void *context, const char *plugin, const char *path, void **bytes, size_t *length,
    char **type);

// Creates the buffer of a core root file of length bytes as its own virtual memory, so the scheme releases the pages of the
// file that it has sent while it sends the rest (docs/spec/native-surfaces.md#document-regions). It returns NULL when the
// memory is not allocated and writes the reason to the application log. Any thread may call it.
void *sp_core_root_buffer_create(size_t length);

// Releases a buffer of sp_core_root_buffer_create of length bytes that a resolver does not hand to the scheme. Any thread may
// call it.
void sp_core_root_buffer_release(void *buffer, size_t length);

// Sets the core root resolver of the application. NULL serves no core file. The caller keeps context while the application
// runs. Called on the main thread.
void sp_core_root_set_resolver(sp_core_root_resolver resolver, void *context);

// Sets the view import map of the application to the JSON text map (docs/spec/plugin-processes.md, rule 4). The text is
// copied. NULL clears it, and a view page is then refused. Called on the main thread.
void sp_view_import_map_set(const char *map);

// Inserts the import map text map directly after the doctype of the view page html (docs/spec/plugin-processes.md, rule 4).
// It returns true and sets output to the page after the insertion, or it returns false and sets error to the reason of the
// refusal. Each of output and error is a copy that the caller releases with free.
bool sp_view_page_insert(const char *html, const char *map, char **output, char **error);

// Sets the receiver of the messages of plugin documents. NULL reports none. The caller keeps context while the
// document lives.
void sp_document_set_message(void *document, sp_document_message message, void *context);

// Posts the JSON text json to the window of the current plugin document of the region's plugin, which parses it. Returns
// false and posts nothing when the current document is not such a document or json is not UTF-8; a text that is not JSON
// is reported through the message receiver as {error: "post failed: <reason>"}.
bool sp_document_post(void *document, const char *json);

// Sets the receiver of the messages of the document streams. NULL reports none. The caller keeps context while the
// document lives.
void sp_document_set_stream(void *document, sp_document_stream stream, void *context);

// Scrolls the main document of the region to the CSS pixel position and reports the settled position once. The reply is
// {"x": x, "y": y} with the position that the document took, or {"error": reason} for a closed region.
typedef void (*sp_document_scrolled)(void *context, const char *json);
void sp_document_scroll_to(void *document, double x, double y, sp_document_scrolled reply, void *context);

// Shows a confirmation panel that names the kind, the origin and the summary, and reports the answer of the person
// once. The panel blocks no thread: it appears as a floating panel of the window of the region and the reply arrives
// as the click of its button. The reply is {"granted": true} or {"granted": false}.
typedef void (*sp_document_confirm_reply)(void *context, const char *json);
void sp_document_confirm(void *document, const char *kind, const char *origin, const char *summary,
    sp_document_confirm_reply reply, void *context);

// Reads the value of the operable element ref of the frame at path and reports it once. Without the grant the reply is
// {"origin": origin} alone, so the host learns the origin of the frame that it gates on; with the grant the reply is
// {"value": value, "origin": origin}, where a sensitive element answers a null value. The error reply names a closed
// region, an unknown path or a read that failed.
typedef void (*sp_document_read_reply)(void *context, const char *json);
void sp_document_read(void *document, const char *path, int ref, bool granted, sp_document_read_reply reply, void *context);

// Runs one narrow action on the operable element ref of the frame at path. Without the grant the reply names the
// origin of the frame and whether the element is a form submit control or a field of a form, so the host gates on the
// classification of the element it is about to act on; with the grant the reply names the outcome. The action is
// 0 click, 1 fill, 2 press, 3 select; the fill and select actions take a value.
typedef void (*sp_document_act_reply)(void *context, const char *json);
void sp_document_act(void *document, const char *path, int ref, int action, const char *value, bool granted,
    sp_document_act_reply reply, void *context);

// Evaluates a JavaScript expression in the content world of the frame at path and reports the result once. Without
// the grant the reply names the origin of the frame alone; with the grant it names the value of the expression as
// JSON. The error reply names a closed region, an unknown path or a failure of the evaluation.
typedef void (*sp_document_eval_reply)(void *context, const char *json);
void sp_document_eval(void *document, const char *path, const char *source, bool await_promise, bool granted,
    sp_document_eval_reply reply, void *context);

// Dispatches one coordinate input action on the region viewport and reports the outcome once. The action is
// 0 click, 1 move, 2 drag, 3 press, 4 scroll; the reply is {ok: true} or {error: reason}.
typedef void (*sp_document_input_reply)(void *context, const char *json);
void sp_document_input(void *document, int action, double x, double y, double dx, double dy, const char *key,
    sp_document_input_reply reply, void *context);

// Captures the region and reports the result once. The mode is 0 still, 1 sequence, 2 scroll, 3 video. Still
// replies {path} of one PNG of the viewport. Sequence replies {frames, count, limited} of a folder of PNGs at the
// interval. Scroll replies {path} of one stitched PNG of the whole document. Video replies {path, frames, durationMs}
// of one mp4. The interval in milliseconds and the count or duration limit the sequence and video modes. The reply
// is {error: reason} for a closed region or a failure.
typedef void (*sp_document_capture_reply)(void *context, const char *json);
void sp_document_capture(void *document, int mode, int every_ms, int count, int for_ms,
    sp_document_capture_reply reply, void *context);

// Turns the stream "elements" or "requests" of the document on or off; the host turns a stream on while it has a
// subscriber. A stream that is off collects nothing. Turning the element stream on sends a snapshot; turning it off drops
// an unacknowledged snapshot. Returns false for another stream name or a closed document.
bool sp_document_stream_on(void *document, const char *stream, bool on);

// Acknowledges the element snapshot seq. The document sends no further snapshot until the snapshot that it sent last is
// acknowledged, and then one snapshot if the tree changed meanwhile. An acknowledgement of a snapshot sent before a reset
// releases nothing. Returns false for a seq that the document has not sent.
bool sp_document_stream_ack(void *document, unsigned long long seq);

// Sets the receiver of the native events of the document. If event is NULL, no event is reported.
// The caller keeps context while the document lives.
void sp_document_set_event(void *document, sp_document_event event, void *context);

// Opens an http, https, file or soksak address. Refuses another address and returns false.
bool sp_document_load(void *document, const char *url);

// action: 0 back, 1 forward, 2 reload, 3 stop, 4 the session history entry offset entries away from the current
// entry.
// offset is used only with 4; it returns false if offset is 0 or outside the history.
bool sp_document_go(void *document, int action, int offset);

// Sets the region by the CSS pixel margins (left, top, right, bottom) of the surface viewport. The margins are kept
// when the surface size changes.
void sp_document_place(void *document, double left, double top, double right, double bottom, bool visible);
// With draw, makes the document regions of window show their documents and render while the window is occluded
// (sp_webview_render_occluded), so a still capture of the covered window holds them; without, ends that, and a covered region
// hides its document again. The window keeps the state for a region created later in it until draw is false or the window
// closes; the regions of other windows and the views keep theirs. Returns false when a region cannot take the state. Call it
// on the main thread.
bool sp_document_draw_covered(void *window, bool draw);
// Adds or removes a diagnostic viewport marker on the document view. The marker is a cyan 2-point layer border.
// All three output pointers are required. On failure, error receives an allocated UTF-8 message for the caller to free.
bool sp_document_viewport_marker(void *document, bool enabled, uint8_t *rgb3, double *borderWidthPt, char **error);

// Writes the region in window coordinates and the visibility {x, y, width, height, visible} to out[0..4].
void sp_document_frame(void *document, double *out);

// Sets the page zoom of the document to the text scale zoom (docs/spec/text-size.md). It is kept when the layout and
// the
// surface scale change. Returns false and changes nothing if zoom is not a finite positive number.
bool sp_document_zoom(void *document, double zoom);

// Dims the document while a dialog is open.
void sp_document_background(void *document, bool enabled);

// Sets the native appearance that the document webview and its web content use.
void sp_document_appearance(void *document, bool dark);

// Sets the time in seconds that a document region stays hidden before it clears its back-forward cache
// (docs/spec/native-surfaces.md#document-regions). It is 300 until it is set; a region that is hidden at the call keeps the
// time it started with. Returns false and changes nothing if seconds is not a finite positive number.
bool sp_document_set_hidden_clear_delay(double seconds);

// Clears the back-forward cache of every open document region that has one when the level is `warn` or `critical`; the level
// `normal` clears nothing. The memory pressure owner (memory_pressure.h) calls it on the main thread with each report.
void sp_document_memory_pressure(const char *level);

// The reply of sp_document_query: the JSON object {"media": bool, "capture": bool, "form": bool}, or {"error": <reason>} when
// the region cannot answer. json is released when the call returns. Called once on the main thread.
typedef void (*sp_document_query_reply)(void *context, const char *json);

// Reads the state that the memory saver decides with (docs/spec/plugins.md#memory-saver): media is whether a media element of
// the page plays audible media (the private _isPlayingAudio of the web view), capture is whether the public camera or
// microphone capture state is active, and form is whether a frame document of the region holds a form flag. reply is called
// once before the call returns.
void sp_document_query(void *document, sp_document_query_reply reply, void *context);

// The reply of sp_document_boxes: the JSON object {"total", "truncated", "boxes"} of docs/spec/native-surfaces.md#box-query, or
// {"error": <text>}. json is released when the call returns. Called once on the main thread, after sp_document_boxes returns.
typedef void (*sp_document_boxes_reply)(void *context, const char *json);

// Measures the elements of the main frame document of the region that match selector: properties is a JSON array of CSS property
// names. A fixed script of the document world runs the measurement, so the page supplies no code. reply is called once.
void sp_document_boxes(void *document, const char *selector, const char *properties, sp_document_boxes_reply reply, void *context);

// The reply of sp_document_capture: the JSON object {"path": <file>} of the PNG that was written, or {"error": <text>}. json is
// released when the call returns. Called once on the main thread, after sp_document_capture returns.
typedef void (*sp_document_capture_reply)(void *context, const char *json);

// Writes the image of the web view of the region to path as a PNG, through the public takeSnapshotWithConfiguration:completionHandler:
// of WKWebView. options is the JSON object of the capture options; its mode is still or scroll, and any other mode replies with an
// error and writes no file. A still takes the viewport. A scroll takes the viewport at each step from the top to the bottom of the
// document and stitches the steps into one PNG of the whole document, with the width of the region, and restores the scroll
// position; a document no taller than the region takes one still. The image has the region rectangle at device pixels: its width
// is the width of the region in points, and the bitmap has the backing scale of the window. A region that is not shown, a closed
// region and a region with no document reply with their error text without writing a file. A capture that starts while another
// capture of the region runs waits for it. The caller creates the folder of path. reply is called once.
void sp_document_capture(void *document, const char *options, const char *path, sp_document_capture_reply reply, void *context);

// Returns the public interactionState of the region (serialized session history) as base64 in a string that the caller
// releases with free, an empty string when the region has loaded nothing or the web view yields no state, or NULL for a
// closed region.
char *sp_document_interaction_state(void *document);

// Restores the session history state, base64 of an interactionState, into a region that has loaded nothing yet, which then
// loads the current entry of that history. Returns NULL, or a static error text: the region has already loaded a document,
// the state is not base64, or the web view refused it.
const char *sp_document_restore(void *document, const char *state);

// Removes and releases the webview, of a document region or of a view surface. changed is not called afterward.
void sp_document_close(void *document);

// Takes the bytes that the binary store of the region keeps under id (docs/spec/native-surfaces.md#document-regions) and
// releases the id. On success it sets bytes to a copy that the caller releases with free, sets length to its size, and
// returns NULL. It returns a static error text and sets nothing when the region is closed or the id is not stored.
const char *sp_document_binary_take(void *document, const char *id, void **bytes, size_t *length);

// Stores length bytes with their content type in the binary store of the document, a region or a view, under a new id
// (docs/spec/native-surfaces.md#document-regions), with the bounds of an upload: the bytes are not empty, at most 16 MiB,
// and the store holds at most 64 MiB with them. The id is released as an uploaded id is: by a download, by a take or when
// the document closes. On success it writes the 32-character id and its terminating NUL into id and returns NULL. It
// returns an error text that the caller releases with free, and stores nothing, when the document is closed, the bytes are
// empty or over a bound, or the type is not given.
char *sp_document_binary_put(void *document, const void *bytes, size_t length, const char *type, char id[33]);

// Returns the number of ids that the binary store of the region holds. A closed region holds none, so it returns 0.
size_t sp_document_binary_count(void *document);

// Called when the data store of a directory has ended. error is NULL, or the reason the store did not end; it is released
// when the call returns. Called on the main thread.
typedef void (*sp_document_store_closed)(void *context, const char *error);

// Ends the persistent data store of directory, so its folder can be removed: closed is called after the session of the store
// is removed and the WebKit network and GPU processes, which the documents of other stores start again, have ended, so nothing
// writes to the directory any more. Every document of the directory must be closed first. directory is an absolute path whose
// parent exists; it is keyed by its canonical form, so any spelling of the folder ends the same store. A directory without a
// store is refused, not ended: closed reports that no data store of the directory is open, with the directory as given.
// Documents of a directory whose store is ending are not created. closed also reports an error for a directory that is not an
// absolute path, a store that is already ending, an open document of the directory, or a network process that holds the
// session of the store and has no identifier. A session that is in no network process, because its process ended before the
// end asked it, ends without an error.
void sp_document_store_close(const char *directory, sp_document_store_closed closed, void *context);
// Returns whether a data store of directory is open, keyed as sp_document_store_close keys it. A store that is ending counts as open.
bool sp_document_store_is_open(const char *directory);
