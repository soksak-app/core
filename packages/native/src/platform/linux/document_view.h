#pragma once

#include <stdbool.h>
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
// NULL folder serves nothing. channel is NULL for a document region; a view (a channel that is not NULL) is not created on Linux
// and fails with its cause. label is the display label of the WebContent process, which WebKitGTK gives no public interface to
// set (docs/spec/hosts.md#linux-state). Returns NULL and keeps the cause for sp_document_last_error when the region is not created.
void *sp_document_create(void *surface, const char *directory, const char *folder, const char *plugin, const char *label,
    const char *channel, bool sharesProcess, sp_document_changed changed, void *context);

// The cause of the last creation that returned NULL, which names the failed step, or "" when the last creation did not fail.
const char *sp_document_last_error(void);

// Makes the next creation fail with cause, as a failed creation of the native layer does. Only the owning tests call it.
void sp_document_fail_creation_for_test(const char *cause);

// Opens an http, https, file or soksak address. Refuses another address and returns false.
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

// Removes and releases the web view. changed is not called afterward.
void sp_document_close(void *document);

// Called when the data store of a directory has ended. error is NULL, or the reason that the store did not end; it is released
// when the call returns.
typedef void (*sp_document_store_closed)(void *context, const char *error);

// Ends the web context and the website data manager of directory: closed is called with NULL when the context is released, or
// with the reason that it is not: a directory without a store, as given, or an open document of the directory.
void sp_document_store_close(const char *directory, sp_document_store_closed closed, void *context);
