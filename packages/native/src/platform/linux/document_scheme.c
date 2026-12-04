// The soksak scheme of the document regions on Linux (docs/spec/native-surfaces.md#document-regions): soksak://<plugin>/<path>
// serves <path> from the installed folder of the plugin whose surface owns the region. An address of another owner, a path with an
// empty, . or .. segment and a missing file answer not found with an error record that names the address. A file is sent from its
// descriptor through a stream that WebKit reads in chunks, so the host holds no whole copy of the file. A view
// (docs/spec/native-surfaces.md#view-surfaces) also requests soksak://core/<path> from the core root resolver, receives its page with
// the view import map, and keeps the outcome of each request of its page for the report of a file that failed to load.
#include "document_region_linux.h"

#include <errno.h>
#include <stdlib.h>
#include <fcntl.h>
#include <gio/gunixinputstream.h>
#include <libsoup/soup.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include "application_log.h"

// The content type of a plugin file by its extension; any other extension is application/octet-stream.
static const char *contentType(const char *path) {
    static const char *const types[][2] = {
        {".html", "text/html"}, {".js", "text/javascript"}, {".mjs", "text/javascript"}, {".css", "text/css"},
        {".json", "application/json"}, {".wasm", "application/wasm"}, {".svg", "image/svg+xml"}, {".png", "image/png"},
        {".jpg", "image/jpeg"}, {".jpeg", "image/jpeg"}, {".webp", "image/webp"}, {".ico", "image/x-icon"},
        {".woff2", "font/woff2"}, {".woff", "font/woff"}, {".ttf", "font/ttf"}, {".otf", "font/otf"}, {".txt", "text/plain"},
    };
    const char *dot = strrchr(path, '.');
    const char *slash = strrchr(path, '/');
    if (dot && (!slash || dot > slash)) {
        for (size_t index = 0; index < G_N_ELEMENTS(types); index++)
            if (g_ascii_strcasecmp(dot, types[index][0]) == 0) return types[index][1];
    }
    return "application/octet-stream";
}

// The host of the core root of the views (docs/spec/plugin-processes.md, rule 4).
static const char coreHost[] = "core";

void sp_document_note(sp_document_region *region, const char *address, const char *outcome) {
    if (!region->isView) return;
    if (!region->outcomes) region->outcomes = g_hash_table_new_full(g_str_hash, g_str_equal, g_free, g_free);
    g_hash_table_replace(region->outcomes, g_strdup(address), g_strdup(outcome));
}

char *sp_document_describe_outcomes(sp_document_region *region) {
    if (!region->outcomes || g_hash_table_size(region->outcomes) == 0) return g_strdup("none");
    GList *addresses = g_list_sort(g_hash_table_get_keys(region->outcomes), (GCompareFunc)strcmp);
    GString *text = g_string_new(NULL);
    for (GList *address = addresses; address; address = address->next) {
        if (text->len) g_string_append(text, ", ");
        g_string_append_printf(text, "%s %s", (const char *)address->data,
            (const char *)g_hash_table_lookup(region->outcomes, address->data));
    }
    g_list_free(addresses);
    return g_string_free(text, FALSE);
}

// An outcome of a request that a stream of the scheme reaches. WebKit reads and closes a stream on a thread of its own, so the
// outcome is recorded in a turn of the default main context, which owns the regions.
typedef struct {
    GWeakRef view;
    char *url;
    char *outcome;
    // Whether WebKit closed the stream before its end, a stop of the request, which the log names with the page of the request.
    bool stopped;
} streamOutcome;

static gboolean recordOutcome(gpointer data) {
    streamOutcome *noted = data;
    WebKitWebView *view = g_weak_ref_get(&noted->view);
    sp_document_region *region = view ? sp_document_region_of_view(view) : NULL;
    // silent: a request of a closed view or of a region has no table to record in.
    if (region && region->isView) {
        const char *before = region->outcomes ? g_hash_table_lookup(region->outcomes, noted->url) : NULL;
        char *outcome = noted->stopped ? (before ? g_strdup_printf("stopped after %s", before) : g_strdup("stopped"))
                                       : g_strdup(noted->outcome);
        sp_document_note(region, noted->url, outcome);
        // WebKit shares the load of a resource between the pages of one WebContent process, so the stop of a request of one page
        // can fail the load of another page; the record names the page whose request stopped
        // (docs/spec/native-surfaces.md#view-surfaces).
        if (noted->stopped) {
            const char *page = webkit_web_view_get_uri(view);
            char *text = g_strdup_printf("%s page %s: request %s %s", region->plugin, page ? page : "(no page)", noted->url, outcome);
            sp_log_info("document view", text);
            g_free(text);
        }
        g_free(outcome);
    }
    if (view) g_object_unref(view);
    g_weak_ref_clear(&noted->view);
    g_free(noted->url);
    g_free(noted->outcome);
    g_free(noted);
    return G_SOURCE_REMOVE;
}

// Records outcome, which the record takes, for the request url of the web view of view in a turn of the default main context. Any
// thread may call it.
static void noteLater(GWeakRef *view, const char *url, char *outcome, bool stopped) {
    streamOutcome *noted = g_new0(streamOutcome, 1);
    WebKitWebView *held = g_weak_ref_get(view);
    g_weak_ref_init(&noted->view, held);
    if (held) g_object_unref(held);
    noted->url = g_strdup(url);
    noted->outcome = outcome;
    noted->stopped = stopped;
    g_main_context_invoke(NULL, recordOutcome, noted);
}

// A stream of a plugin file that fails when the file ends before the length that its response declares, so the page does not take a
// shorter file as complete. For a view it records the end of the file, a file that ends before its length, and a close before the
// end, which is a stop of the request, as the outcome of the request.
#define SP_TYPE_FILE_STREAM (sp_file_stream_get_type())
G_DECLARE_FINAL_TYPE(SPFileStream, sp_file_stream, SP, FILE_STREAM, GFilterInputStream)

struct _SPFileStream {
    GFilterInputStream parent;
    goffset length, remaining;
    char *url;
    GWeakRef view;
    // Whether the stream recorded its end or its failure, after which a close records no stop.
    bool ended;
};

G_DEFINE_TYPE(SPFileStream, sp_file_stream, G_TYPE_FILTER_INPUT_STREAM)

static gssize fileStreamRead(GInputStream *stream, void *buffer, gsize count, GCancellable *cancellable, GError **error) {
    SPFileStream *file = SP_FILE_STREAM(stream);
    if (file->remaining == 0) return 0;
    if ((goffset)count > file->remaining) count = (gsize)file->remaining;
    GInputStream *base = g_filter_input_stream_get_base_stream(G_FILTER_INPUT_STREAM(stream));
    gssize read = g_input_stream_read(base, buffer, count, cancellable, error);
    if (read == 0) {
        char *text = g_strdup_printf("plugin file ended before its length: %s", file->url);
        sp_log_error("document view", text);
        g_set_error(error, G_IO_ERROR, G_IO_ERROR_PARTIAL_INPUT, "%s ended before its length", file->url);
        g_free(text);
        file->ended = true;
        noteLater(&file->view, file->url, g_strdup("ended before its length"), false);
        return -1;
    }
    if (read > 0) file->remaining -= read;
    if (file->remaining == 0 && !file->ended) {
        file->ended = true;
        noteLater(&file->view, file->url, g_strdup_printf("served %" G_GOFFSET_FORMAT " bytes", file->length), false);
    }
    return read;
}

static gboolean fileStreamClose(GInputStream *stream, GCancellable *cancellable, GError **error) {
    SPFileStream *file = SP_FILE_STREAM(stream);
    if (!file->ended) {
        file->ended = true;
        noteLater(&file->view, file->url, NULL, true);
    }
    return G_INPUT_STREAM_CLASS(sp_file_stream_parent_class)->close_fn(stream, cancellable, error);
}

static void fileStreamFinalize(GObject *object) {
    SPFileStream *file = SP_FILE_STREAM(object);
    g_free(file->url);
    g_weak_ref_clear(&file->view);
    G_OBJECT_CLASS(sp_file_stream_parent_class)->finalize(object);
}

static void sp_file_stream_class_init(SPFileStreamClass *class) {
    G_INPUT_STREAM_CLASS(class)->read_fn = fileStreamRead;
    G_INPUT_STREAM_CLASS(class)->close_fn = fileStreamClose;
    G_OBJECT_CLASS(class)->finalize = fileStreamFinalize;
}

static void sp_file_stream_init(SPFileStream *stream) { g_weak_ref_init(&stream->view, NULL); }

// A stream of a core root buffer (sp_core_root_buffer_create) that releases the pages of the buffer that it has sent while it sends
// the rest, and the rest of the buffer when it is finalized, so the host holds at most the part of the file that it has not sent.
#define SP_TYPE_CORE_STREAM (sp_core_stream_get_type())
G_DECLARE_FINAL_TYPE(SPCoreStream, sp_core_stream, SP, CORE_STREAM, GInputStream)

struct _SPCoreStream {
    GInputStream parent;
    unsigned char *buffer;
    size_t length, offset, released;
};

G_DEFINE_TYPE(SPCoreStream, sp_core_stream, G_TYPE_INPUT_STREAM)

static gssize coreStreamRead(GInputStream *stream, void *buffer, gsize count, GCancellable *cancellable, GError **error) {
    (void)cancellable;
    (void)error;
    SPCoreStream *core = SP_CORE_STREAM(stream);
    size_t left = core->length - core->offset;
    if (count > left) count = left;
    if (count == 0) return 0;
    memcpy(buffer, core->buffer + core->offset, count);
    core->offset += count;
    core->released = sp_core_root_buffer_release_sent(core->buffer, core->length, core->released, core->offset);
    return (gssize)count;
}

static void coreStreamFinalize(GObject *object) {
    SPCoreStream *core = SP_CORE_STREAM(object);
    sp_core_root_buffer_release_sent(core->buffer, core->length, core->released, core->length);
    G_OBJECT_CLASS(sp_core_stream_parent_class)->finalize(object);
}

static void sp_core_stream_class_init(SPCoreStreamClass *class) {
    G_INPUT_STREAM_CLASS(class)->read_fn = coreStreamRead;
    G_OBJECT_CLASS(class)->finalize = coreStreamFinalize;
}

static void sp_core_stream_init(SPCoreStream *stream) { (void)stream; }

static void notFound(sp_document_region *region, WebKitURISchemeRequest *request, const char *url) {
    char *text = g_strdup_printf("plugin file not found: %s", url);
    sp_log_error("document view", text);
    g_free(text);
    if (region) sp_document_note(region, url, "not found");
    GError *error = g_error_new(G_IO_ERROR, G_IO_ERROR_NOT_FOUND, "%s is not found", url);
    webkit_uri_scheme_request_finish_error(request, error);
    g_error_free(error);
}

// The file of the plugin of region at the path of uri, or NULL for an address of another owner or a path with an empty, . or ..
// segment.
static char *pluginFile(sp_document_region *region, GUri *uri) {
    const char *host = g_uri_get_host(uri);
    const char *path = g_uri_get_path(uri);
    if (!region->folder || !host || strcmp(host, region->plugin) != 0 || path[0] != '/') return NULL;
    char **parts = g_strsplit(path + 1, "/", -1);
    bool inside = parts[0] != NULL;
    for (char **part = parts; inside && *part; part++)
        inside = (*part)[0] != '\0' && strcmp(*part, ".") != 0 && strcmp(*part, "..") != 0;
    g_strfreev(parts);
    return inside ? g_build_filename(region->folder, path + 1, NULL) : NULL;
}

// Answers a request of the core root of a view with the resolver of the application. A served file carries the header
// Access-Control-Allow-Origin of the plugin of the view, so the module import or the fetch of the page succeeds. A refused path
// answers not found with no such header, so the request of the page fails; the resolver writes the refusal to the application log.
static void answerCore(sp_document_region *region, WebKitURISchemeRequest *request, GUri *uri) {
    const char *url = webkit_uri_scheme_request_get_uri(request);
    void *bytes = NULL;
    size_t length = 0;
    char *type = NULL;
    if (!sp_core_root_resolve(region->plugin, g_uri_get_path(uri), &bytes, &length, &type)) {
        sp_document_note(region, url, "not found");
        GError *error = g_error_new(G_IO_ERROR, G_IO_ERROR_NOT_FOUND, "%s is not found", url);
        webkit_uri_scheme_request_finish_error(request, error);
        g_error_free(error);
        return;
    }
    SPCoreStream *stream = g_object_new(SP_TYPE_CORE_STREAM, NULL);
    stream->buffer = bytes;
    stream->length = length;
    WebKitURISchemeResponse *response = webkit_uri_scheme_response_new(G_INPUT_STREAM(stream), (gint64)length);
    g_object_unref(stream);
    webkit_uri_scheme_response_set_status(response, 200, NULL);
    char *origin = g_strdup_printf("%s://%s", sp_document_scheme, region->plugin);
    sp_document_response_headers(response, type, (goffset)length, origin);
    g_free(origin);
    free(type);
    webkit_uri_scheme_request_finish_with_response(request, response);
    g_object_unref(response);
    char *outcome = g_strdup_printf("served %zu bytes", length);
    sp_document_note(region, url, outcome);
    g_free(outcome);
}

// Answers the page of a view with the view import map inserted after its doctype (docs/spec/plugin-processes.md, rule 4). A page that
// is not read, is not UTF-8 or that the insertion refuses is refused with an error record that names its address and the reason; a
// served page writes the SHA-256 of the map that it holds. The length of the response is that of the page after the insertion.
static void answerViewPage(sp_document_region *region, WebKitURISchemeRequest *request, const char *file) {
    const char *url = webkit_uri_scheme_request_get_uri(request);
    char *html = NULL;
    char *page = NULL;
    char *reason = NULL;
    GError *readError = NULL;
    if (!g_file_get_contents(file, &html, NULL, &readError)) {
        reason = strdup(readError->message);
        g_error_free(readError);
    } else if (!g_utf8_validate(html, -1, NULL)) {
        reason = strdup("view page is not UTF-8");
    } else {
        sp_view_page_serve(html, &page, &reason);
    }
    g_free(html);
    if (!page) {
        char *text = g_strdup_printf("view page %s: %s", url, reason);
        sp_log_error("document view", text);
        g_free(text);
        free(reason);
        sp_document_note(region, url, "refused");
        GError *error = g_error_new(G_IO_ERROR, G_IO_ERROR_INVALID_DATA, "%s is refused", url);
        webkit_uri_scheme_request_finish_error(request, error);
        g_error_free(error);
        return;
    }
    char *digest = sp_view_import_map_digest();
    char *text = g_strdup_printf("view page %s holds the import map sha256 %s", url, digest);
    sp_log_info("document view", text);
    g_free(text);
    g_free(digest);
    size_t length = strlen(page);
    GBytes *bytes = g_bytes_new_with_free_func(page, length, free, page);
    GInputStream *stream = g_memory_input_stream_new_from_bytes(bytes);
    g_bytes_unref(bytes);
    WebKitURISchemeResponse *response = webkit_uri_scheme_response_new(stream, (gint64)length);
    g_object_unref(stream);
    webkit_uri_scheme_response_set_status(response, 200, NULL);
    sp_document_response_headers(response, contentType(file), (goffset)length, NULL);
    webkit_uri_scheme_request_finish_with_response(request, response);
    g_object_unref(response);
    char *outcome = g_strdup_printf("served %zu bytes", length);
    sp_document_note(region, url, outcome);
    g_free(outcome);
}

static void schemeRequest(WebKitURISchemeRequest *request, gpointer data) {
    (void)data;
    const char *url = webkit_uri_scheme_request_get_uri(request);
    WebKitWebView *web = webkit_uri_scheme_request_get_web_view(request);
    sp_document_region *region = sp_document_region_of_view(web);
    GUri *uri = g_uri_parse(url, G_URI_FLAGS_NONE, NULL);
    bool view = region && region->isView && uri;
    bool core = view && g_strcmp0(g_uri_get_host(uri), coreHost) == 0;
    bool viewPage = view && !core && g_strcmp0(g_uri_get_path(uri), region->viewPage) == 0;
    // A request of the view page starts the table of the outcomes again, so the table holds the requests of one page.
    if (viewPage && region->outcomes) g_hash_table_remove_all(region->outcomes);
    if (core) {
        answerCore(region, request, uri);
        g_uri_unref(uri);
        return;
    }
    if (region && uri && sp_document_binary_path(g_uri_get_path(uri))) {
        sp_document_binary_answer(region, request, uri);
        g_uri_unref(uri);
        return;
    }
    char *file = region && uri ? pluginFile(region, uri) : NULL;
    if (uri) g_uri_unref(uri);
    int descriptor = file ? open(file, O_RDONLY | O_CLOEXEC) : -1;
    struct stat facts;
    if (descriptor < 0 || fstat(descriptor, &facts) != 0 || !S_ISREG(facts.st_mode)) {
        if (descriptor >= 0) close(descriptor);
        g_free(file);
        notFound(region, request, url);
        return;
    }
    if (viewPage) {
        close(descriptor);
        answerViewPage(region, request, file);
        g_free(file);
        return;
    }
    GInputStream *base = g_unix_input_stream_new(descriptor, TRUE);
    SPFileStream *stream = g_object_new(SP_TYPE_FILE_STREAM, "base-stream", base, NULL);
    g_object_unref(base);
    stream->length = facts.st_size;
    stream->remaining = facts.st_size;
    stream->url = g_strdup(url);
    g_weak_ref_set(&stream->view, web);
    // An empty file has no read that reaches its end, so it is served when it is answered.
    stream->ended = facts.st_size == 0;
    WebKitURISchemeResponse *response = webkit_uri_scheme_response_new(G_INPUT_STREAM(stream), facts.st_size);
    g_object_unref(stream);
    webkit_uri_scheme_response_set_status(response, 200, NULL);
    sp_document_response_headers(response, contentType(file), facts.st_size, NULL);
    g_free(file);
    sp_document_note(region, url, facts.st_size == 0 ? "served 0 bytes" : "started");
    webkit_uri_scheme_request_finish_with_response(request, response);
    g_object_unref(response);
}

// WebKitGTK gives a page the headers that a response sets, and not its content type and length, so the response sets both as
// headers too.
void sp_document_response_headers(WebKitURISchemeResponse *response, const char *type, goffset length, const char *origin) {
    webkit_uri_scheme_response_set_content_type(response, type);
    SoupMessageHeaders *headers = soup_message_headers_new(SOUP_MESSAGE_HEADERS_RESPONSE);
    soup_message_headers_replace(headers, "Content-Type", type);
    soup_message_headers_set_content_length(headers, length);
    if (origin) soup_message_headers_replace(headers, "Access-Control-Allow-Origin", origin);
    webkit_uri_scheme_response_set_http_headers(response, headers);
}

// The scheme is secure, so a plugin document is a secure context, in which WebKit gives the interfaces of secure contexts, such as
// crypto.randomUUID that the form script of a region calls. The scheme is CORS enabled, so the page of a view imports and fetches the
// core root, another origin of the scheme, under the header Access-Control-Allow-Origin of the response.
void sp_document_scheme_register(WebKitWebContext *context) {
    webkit_web_context_register_uri_scheme(context, sp_document_scheme, schemeRequest, NULL, NULL);
    WebKitSecurityManager *security = webkit_web_context_get_security_manager(context);
    webkit_security_manager_register_uri_scheme_as_secure(security, sp_document_scheme);
    webkit_security_manager_register_uri_scheme_as_cors_enabled(security, sp_document_scheme);
}
