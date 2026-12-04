// The soksak scheme of the document regions on Linux (docs/spec/native-surfaces.md#document-regions): soksak://<plugin>/<path>
// serves <path> from the installed folder of the plugin whose surface owns the region. An address of another owner, a path with an
// empty, . or .. segment and a missing file answer not found with an error record that names the address. A file is sent from its
// descriptor through a stream that WebKit reads in chunks, so the host holds no whole copy of the file.
#include "document_region_linux.h"

#include <errno.h>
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

// A stream of a plugin file that fails when the file ends before the length that its response declares, so the page does not take a
// shorter file as complete.
#define SP_TYPE_FILE_STREAM (sp_file_stream_get_type())
G_DECLARE_FINAL_TYPE(SPFileStream, sp_file_stream, SP, FILE_STREAM, GFilterInputStream)

struct _SPFileStream {
    GFilterInputStream parent;
    goffset remaining;
    char *url;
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
        return -1;
    }
    if (read > 0) file->remaining -= read;
    return read;
}

static void fileStreamFinalize(GObject *object) {
    g_free(SP_FILE_STREAM(object)->url);
    G_OBJECT_CLASS(sp_file_stream_parent_class)->finalize(object);
}

static void sp_file_stream_class_init(SPFileStreamClass *class) {
    G_INPUT_STREAM_CLASS(class)->read_fn = fileStreamRead;
    G_OBJECT_CLASS(class)->finalize = fileStreamFinalize;
}

static void sp_file_stream_init(SPFileStream *stream) { (void)stream; }

static void notFound(WebKitURISchemeRequest *request, const char *url) {
    char *text = g_strdup_printf("plugin file not found: %s", url);
    sp_log_error("document view", text);
    g_free(text);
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

static void schemeRequest(WebKitURISchemeRequest *request, gpointer data) {
    (void)data;
    const char *url = webkit_uri_scheme_request_get_uri(request);
    sp_document_region *region = sp_document_region_of_view(webkit_uri_scheme_request_get_web_view(request));
    GUri *uri = g_uri_parse(url, G_URI_FLAGS_NONE, NULL);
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
        notFound(request, url);
        return;
    }
    GInputStream *base = g_unix_input_stream_new(descriptor, TRUE);
    SPFileStream *stream = g_object_new(SP_TYPE_FILE_STREAM, "base-stream", base, NULL);
    g_object_unref(base);
    stream->remaining = facts.st_size;
    stream->url = g_strdup(url);
    WebKitURISchemeResponse *response = webkit_uri_scheme_response_new(G_INPUT_STREAM(stream), facts.st_size);
    g_object_unref(stream);
    webkit_uri_scheme_response_set_status(response, 200, NULL);
    sp_document_response_headers(response, contentType(file), facts.st_size);
    g_free(file);
    webkit_uri_scheme_request_finish_with_response(request, response);
    g_object_unref(response);
}

// WebKitGTK gives a page the headers that a response sets, and not its content type and length, so the response sets both as
// headers too.
void sp_document_response_headers(WebKitURISchemeResponse *response, const char *type, goffset length) {
    webkit_uri_scheme_response_set_content_type(response, type);
    SoupMessageHeaders *headers = soup_message_headers_new(SOUP_MESSAGE_HEADERS_RESPONSE);
    soup_message_headers_replace(headers, "Content-Type", type);
    soup_message_headers_set_content_length(headers, length);
    webkit_uri_scheme_response_set_http_headers(response, headers);
}

// The scheme is secure, so a plugin document is a secure context, in which WebKit gives the interfaces of secure contexts, such as
// crypto.randomUUID that the form script of a region calls.
void sp_document_scheme_register(WebKitWebContext *context) {
    webkit_web_context_register_uri_scheme(context, sp_document_scheme, schemeRequest, NULL, NULL);
    webkit_security_manager_register_uri_scheme_as_secure(webkit_web_context_get_security_manager(context), sp_document_scheme);
}
