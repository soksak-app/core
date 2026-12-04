// The binary store of a document region on Linux (docs/spec/native-surfaces.md#document-regions): the bytes that the host puts in
// native code, under ids that the host mints. The binary path answers only a request that a document of the plugin of the region
// sends. A download of soksak://<plugin>/.binary/<id> and a native take release the id. An upload to /.binary is refused on Linux
// (sp_document_binary_answer). Each refusal of a request answers its status with {error} in application/json and writes the
// reason to the application log.
#include "document_region_linux.h"

#include <stdlib.h>
#include <string.h>

#include "application_log.h"

// The upload and download paths. The scheme answers them before it looks up a file, so a plugin release refuses a .binary path
// segment.
static const char uploadPath[] = "/.binary";
static const char downloadPrefix[] = "/.binary/";
// The bytes of one put, the bound of an upload, and of the store of a region.
enum { putLimit = 16 * 1024 * 1024 };
static const gsize storeLimit = (gsize)64 * 1024 * 1024;

typedef struct {
    GBytes *bytes;
    char *type;
} binaryEntry;

static void entryFree(gpointer data) {
    binaryEntry *entry = data;
    g_bytes_unref(entry->bytes);
    g_free(entry->type);
    g_free(entry);
}

static void storeAdd(sp_document_region *region, GBytes *bytes, const char *type, char id[33]) {
    if (!region->binaries) region->binaries = g_hash_table_new_full(g_str_hash, g_str_equal, g_free, entryFree);
    // A random UUID without its dashes is 32 lowercase hexadecimal characters.
    char *uuid = g_uuid_string_random();
    size_t length = 0;
    for (const char *character = uuid; *character; character++)
        if (*character != '-') id[length++] = *character;
    id[length] = '\0';
    g_free(uuid);
    binaryEntry *entry = g_new(binaryEntry, 1);
    entry->bytes = g_bytes_ref(bytes);
    entry->type = g_strdup(type);
    region->binaryTotal += g_bytes_get_size(bytes);
    g_hash_table_insert(region->binaries, g_strdup(id), entry);
}

// The entry of id, which the caller takes and releases with entryFree, or NULL when the id is not stored.
static binaryEntry *storeTake(sp_document_region *region, const char *id) {
    binaryEntry *entry = NULL;
    char *key = NULL;
    if (!region->binaries || !g_hash_table_steal_extended(region->binaries, id, (gpointer *)&key, (gpointer *)&entry)) return NULL;
    g_free(key);
    region->binaryTotal -= g_bytes_get_size(entry->bytes);
    return entry;
}

void sp_document_binary_release(sp_document_region *region) {
    g_clear_pointer(&region->binaries, g_hash_table_unref);
    region->binaryTotal = 0;
}

// The refusal of bytes that the store cannot take, or NULL when the store takes them. The caller releases the text with g_free.
static char *putRefusal(sp_document_region *region, gsize length) {
    if (!length) return g_strdup("the put holds no bytes");
    if (length > putLimit) return g_strdup("the put is over the limit of 16777216 bytes");
    if (region->binaryTotal + length > storeLimit)
        return g_strdup_printf("the binary store of the page would hold %" G_GSIZE_FORMAT " bytes, over the limit of 67108864 bytes",
            region->binaryTotal + length);
    return NULL;
}

static void respond(WebKitURISchemeRequest *request, guint status, const char *type, GBytes *bytes) {
    GInputStream *stream = g_memory_input_stream_new_from_bytes(bytes);
    WebKitURISchemeResponse *response = webkit_uri_scheme_response_new(stream, (gint64)g_bytes_get_size(bytes));
    g_object_unref(stream);
    webkit_uri_scheme_response_set_status(response, status, NULL);
    sp_document_response_headers(response, type, (goffset)g_bytes_get_size(bytes), NULL);
    webkit_uri_scheme_request_finish_with_response(request, response);
    g_object_unref(response);
}

static void refuse(WebKitURISchemeRequest *request, guint status, char *reason) {
    sp_log_error("document view", reason);
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "error");
    json_builder_add_string_value(builder, reason);
    json_builder_end_object(builder);
    char *json = sp_document_json_text(builder);
    g_object_unref(builder);
    GBytes *bytes = g_bytes_new_take(json, strlen(json));
    respond(request, status, "application/json", bytes);
    g_bytes_unref(bytes);
    g_free(reason);
}

// The origin that sent the request, which the caller releases with g_free: the Origin header, which WebKit gives a request of
// another origin, or else the origin of the main document of the web view, because WebKitGTK 2.52 gives a request of the origin of
// the document, a GET or a POST, and an image load no Origin header and gives no frame of a request. NULL when the request without
// an Origin header is for the address of the main document, which is a load of the main document that no document sends.
static char *senderOrigin(WebKitURISchemeRequest *request) {
    SoupMessageHeaders *headers = webkit_uri_scheme_request_get_http_headers(request);
    const char *origin = headers ? soup_message_headers_get_one(headers, "Origin") : NULL;
    if (origin) return g_strdup(origin);
    const char *page = webkit_web_view_get_uri(webkit_uri_scheme_request_get_web_view(request));
    if (page && strcmp(page, webkit_uri_scheme_request_get_uri(request)) == 0) return NULL;
    GUri *uri = page ? g_uri_parse(page, G_URI_FLAGS_NONE, NULL) : NULL;
    if (!uri) return g_strdup("(no document)");
    const char *scheme = g_uri_get_scheme(uri), *host = g_uri_get_host(uri);
    int port = g_uri_get_port(uri);
    char *text = !host ? g_strdup("null")
                 : port == -1 ? g_strdup_printf("%s://%s", scheme, host)
                              : g_strdup_printf("%s://%s:%d", scheme, host, port);
    g_uri_unref(uri);
    return text;
}

bool sp_document_binary_path(const char *path) {
    return strcmp(path, uploadPath) == 0 || g_str_has_prefix(path, downloadPrefix);
}

void sp_document_binary_answer(sp_document_region *region, WebKitURISchemeRequest *request, GUri *uri) {
    const char *url = webkit_uri_scheme_request_get_uri(request);
    const char *path = g_uri_get_path(uri);
    const char *host = g_uri_get_host(uri);
    const char *method = webkit_uri_scheme_request_get_http_method(request);
    bool upload = strcmp(path, uploadPath) == 0;
    if (!region->plugin || !host || strcmp(host, region->plugin) != 0)
        return refuse(request, 403,
            g_strdup_printf("%s is not a binary path of plugin %s", url, region->plugin ? region->plugin : "none"));
    char *sender = senderOrigin(request);
    if (!sender)
        return refuse(request, 403,
            g_strdup_printf("%s is a load of the main document, not a request of a document of plugin %s", url, region->plugin));
    char *owner = g_strdup_printf("%s://%s", sp_document_scheme, region->plugin);
    bool owned = strcmp(sender, owner) == 0;
    g_free(owner);
    if (!owned) {
        char *reason = g_strdup_printf("%s is sent by %s, not by a document of plugin %s", url, sender, region->plugin);
        g_free(sender);
        return refuse(request, 403, reason);
    }
    g_free(sender);
    if (!method || strcmp(method, upload ? "POST" : "GET") != 0)
        return refuse(request, 405, g_strdup_printf("%s does not take %s", url, method ? method : "(no method)"));
    // webkit_uri_scheme_request_get_http_body of WebKitGTK 2.52 ends the process when the body holds a Blob, and no public
    // interface tells such a body from another, so the host reads no upload body until WebKit reads a Blob body
    // (docs/spec/hosts.md#linux-state).
    if (upload) return refuse(request, 501, g_strdup_printf("%s: an upload is not implemented on linux", url));
    const char *id = path + strlen(downloadPrefix);
    binaryEntry *entry = storeTake(region, id);
    if (!entry) return refuse(request, 404, g_strdup_printf("binary id %s is not stored", id));
    // The response holds the bytes, so the id is released when the response is given.
    respond(request, 200, entry->type, entry->bytes);
    entryFree(entry);
}

const char *sp_document_binary_take(void *document, const char *id, void **bytes, size_t *length) {
    sp_document_region *region = sp_document_region_of(document, "the binary take");
    if (!region) return "the document region is closed";
    if (!id || !bytes || !length) return "the binary id is not given";
    binaryEntry *entry = region->binaries ? g_hash_table_lookup(region->binaries, id) : NULL;
    if (!entry) return "the binary id is not stored";
    gsize size = 0;
    const void *data = g_bytes_get_data(entry->bytes, &size);
    // The id stays stored when the copy fails, so a later take can still return the bytes.
    void *copy = malloc(size);
    if (!copy) return "the bytes cannot be copied";
    memcpy(copy, data, size);
    *bytes = copy;
    *length = size;
    entryFree(storeTake(region, id));
    return NULL;
}

char *sp_document_binary_put(void *document, const void *bytes, size_t length, const char *type, char id[33]) {
    sp_document_region *region = sp_document_region_of(document, "the binary put");
    if (!region) return strdup("the document region is closed");
    if (!id) return strdup("the put has no id buffer");
    if (!type) return strdup("the put has no content type");
    if (!g_utf8_validate(type, -1, NULL)) return strdup("the content type of the put is not UTF-8");
    char *refusal = putRefusal(region, bytes ? length : 0);
    if (refusal) {
        char *text = strdup(refusal);
        g_free(refusal);
        return text;
    }
    GBytes *data = g_bytes_new(bytes, length);
    storeAdd(region, data, type, id);
    g_bytes_unref(data);
    return NULL;
}
