// The parts of a document region on Linux that its files share (document_region.c, document_scheme.c, document_blur.c,
// document_page.c, document_binary.c, document_capture.c). The functions of document_view.h are the interface of the regions;
// this header holds their record and the functions between the files. Every function runs on the thread that runs the default
// GLib main context.
#pragma once

#include <gtk/gtk.h>
#include <json-glib/json-glib.h>
#include <stdbool.h>
#include <webkit2/webkit2.h>

#include "document_view.h"

// The scheme of the plugin files (docs/spec/native-host.md#application-addresses).
#define sp_document_scheme "soksak"

// The script world of the scripts of the host in a document.
extern const char *const sp_document_world;

// The record of a region, which its web view holds until it is finalized.
typedef struct {
    WebKitWebView *view;
    WebKitUserContentManager *manager;
    GtkWidget *surface;
    // The native plane of the surface host, whose size the region follows, and the widget that holds the web view: the plane for a
    // region, the surface host for a view (sp_surface_place_view). NULL after the plane was destroyed.
    GtkWidget *plane;
    GtkWidget *parent;
    sp_document_changed changed;
    void *context;
    // The id and the installed folder of the plugin whose surface owns the region, or NULL for none.
    char *plugin;
    char *folder;
    bool closed;
    // Whether the document is a view (docs/spec/native-surfaces.md#view-surfaces), whether it shares the WebContent process of the
    // views of its plugin, and whether its first document committed, which it keeps.
    bool isView, sharesProcess, viewCommitted;
    // Whether the page code of the current document of a view has sent a channel message other than view.ready, which tells that its
    // module graph no longer waits for a load (docs/spec/native-surfaces.md#view-surfaces).
    bool pageCodeStarted;
    // The path of the page that the view loaded last, which receives the view import map, or NULL.
    char *viewPage;
    // The outcome of each request of the current view page and of the files that it requested, by address, or NULL before the first
    // request. A request of the view page starts the table again (document_scheme.c).
    GHashTable *outcomes;
    // The receivers of the sok-view handler, of the end of the WebContent process and of its responsiveness of a view.
    sp_view_message viewMessage;
    void *viewMessageContext;
    sp_view_ended viewEnded;
    void *viewEndedContext;
    sp_view_responsiveness viewResponsiveness;
    void *viewResponsivenessContext;
    // The insets of the last placement and whether the page shows the region.
    bool placed, wanted;
    double left, top, right, bottom;
    // The text scale, applied as the zoom of the page.
    double zoom;
    // Whether a dialog blurs the document.
    bool blurred;
    // The idle source of the report of the state that waits, or 0.
    guint report;
    // A navigation that the host requested and that has not ended: it counts as loading, and its start is not counted again.
    bool requested, requestCounted;
    long navigations;
    // The error of the last failed load, or NULL.
    char *failure;
    // The address of the last committed main frame document, or NULL before the first commit.
    char *committed;
    // The address of the link under the pointer, or NULL.
    char *link;
    double scrollX, scrollY;
    // The handlers of the size of the plane and of its destroy, which ends them; 0 after they ended.
    gulong planeWidth, planeHeight, planeDestroy;
    // The receivers of the messages of a plugin document, of the streams and of the events (document_page.c).
    sp_document_message message;
    void *messageContext;
    sp_document_stream stream;
    void *streamContext;
    sp_document_event event;
    void *eventContext;
    // Whether the page script of the current document has said that it is ready to apply the streams.
    bool ready;
    // Whether each stream is on.
    bool elementsOn, requestsOn;
    // The element tree changed since the last snapshot, a snapshot is being taken, the seq of the last snapshot sent, and the
    // seq of the snapshot that waits for its acknowledgement or 0.
    bool dirty, taking;
    // A new document replaced the document of the snapshot that is being taken.
    bool replaced;
    unsigned long long lastSeq, unacknowledged;
    // The identifiers of the frames whose form is edited and not submitted.
    GHashTable *formFrames;
    // The binary store: each id with its bytes and content type, or NULL before the first id, and the bytes that it holds
    // (document_binary.c).
    GHashTable *binaries;
    gsize binaryTotal;
    // The captures of the region in the order of their requests: the first one runs, and the others wait for it, or NULL before the
    // first capture (document_capture.c). Each capture holds a reference of the web view, so the queue is empty when the record is
    // released.
    GQueue *captures;
    // The draw handler of the viewport marker, or 0 while the marker is off (document_viewport_marker.c).
    gulong viewportMarker;
} sp_document_region;

// The record of the open region handle, or NULL with an error record that names the operation for a handle of no open region.
sp_document_region *sp_document_region_of(void *handle, const char *operation);

// The record of the region of a web view that the scheme serves, or NULL for a web view of no open region.
sp_document_region *sp_document_region_of_view(WebKitWebView *view);

// Releases the record of a region when its web view is finalized.
void sp_document_region_free(gpointer data);

// Reports the state of the region in the next turn of the main context, once for the changes of a turn.
void sp_document_report(sp_document_region *region);

// Whether a region opens the address: an http, https, file or soksak address, or about:blank.
bool sp_document_web_address(const char *address);

// The compact JSON text of the root of builder, which the caller releases with g_free.
char *sp_document_json_text(JsonBuilder *builder);

// Registers the soksak scheme of the plugin files on the web context of a store (document_scheme.c).
void sp_document_scheme_register(WebKitWebContext *context);

// Adds the scripts of the host, their message handlers and the press handler to a new region (document_page.c).
void sp_document_scripts_add(sp_document_region *region);

// Resets the streams and the form flags when the main frame commits a new document (document_page.c).
void sp_document_committed(sp_document_region *region);

// Releases the parts of the page channel of a region when its record is released (document_page.c).
void sp_document_page_free(sp_document_region *region);

// Sets the content type and the length of a response of the scheme, as its fields and as its headers, and the header
// Access-Control-Allow-Origin when origin is not NULL (document_scheme.c).
void sp_document_response_headers(WebKitURISchemeResponse *response, const char *type, goffset length, const char *origin);

// Records the outcome of the request of address of a view, which the report of a file of the page that failed to load names
// (document_scheme.c). A region records nothing.
void sp_document_note(sp_document_region *region, const char *address, const char *outcome);

// The outcomes of the requests of the current page of a view as "<address> <outcome>" in the order of the addresses, joined by
// ", ", or "none", in a text that the caller releases with g_free (document_scheme.c).
char *sp_document_describe_outcomes(sp_document_region *region);

// Whether the path of a soksak address is a path of the binary store, which the scheme answers before it looks up a file
// (document_binary.c).
bool sp_document_binary_path(const char *path);

// Answers a request of the binary store of region at uri (document_binary.c).
void sp_document_binary_answer(sp_document_region *region, WebKitURISchemeRequest *request, GUri *uri);

// Releases every id of the binary store of region (document_binary.c).
void sp_document_binary_release(sp_document_region *region);

// Connects the drawing of the blur of a dialog to the web view of a new region, and draws the blur again after a change of the
// zoom (document_blur.c).
void sp_document_blur_install(sp_document_region *region);
void sp_document_blur_apply(sp_document_region *region);
