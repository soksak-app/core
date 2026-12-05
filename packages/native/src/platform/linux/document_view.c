#include "document_view.h"

#include "application_log.h"

#include <errno.h>
#include <glib.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

// The core root resolver of the application (sp_core_root_set_resolver) and its context. The main thread reads and writes them.
static sp_core_root_resolver coreRootResolver;
static void *coreRootContext;

// The view import map of the application: the JSON text that sp_view_import_map_set sets. The main thread reads and writes it.
static char *viewImportMap;

void sp_core_root_set_resolver(sp_core_root_resolver resolver, void *context) {
    coreRootResolver = resolver;
    coreRootContext = context;
}

bool sp_core_root_resolve(const char *plugin, const char *path, void **bytes, size_t *length, char **type) {
    if (!coreRootResolver) return false;
    return coreRootResolver(coreRootContext, plugin, path, bytes, length, type);
}

// The size of the mapping of a core root buffer of length bytes: whole pages, and one page for an empty file, so every buffer is a
// mapping of its own.
static size_t coreBufferSize(size_t length) {
    size_t page = (size_t)sysconf(_SC_PAGESIZE);
    size_t bytes = length > 0 ? length : 1;
    return (bytes + page - 1) / page * page;
}

void *sp_core_root_buffer_create(size_t length) {
    void *buffer = mmap(NULL, coreBufferSize(length), PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (buffer == MAP_FAILED) {
        char *text = g_strdup_printf("core root buffer of %zu bytes is not allocated: %s", length, g_strerror(errno));
        sp_log_error("document view", text);
        g_free(text);
        return NULL;
    }
    return buffer;
}

void sp_core_root_buffer_release(void *buffer, size_t length) {
    if (munmap(buffer, coreBufferSize(length)) != 0) {
        char *text = g_strdup_printf("core root buffer of %zu bytes is not released: %s", length, g_strerror(errno));
        sp_log_error("document view", text);
        g_free(text);
    }
}

size_t sp_core_root_buffer_release_sent(void *buffer, size_t length, size_t released, size_t sent) {
    size_t page = (size_t)sysconf(_SC_PAGESIZE);
    size_t end = sent >= length ? coreBufferSize(length) : sent / page * page;
    if (end <= released) return released;
    if (munmap((char *)buffer + released, end - released) != 0) {
        char *text = g_strdup_printf("core root buffer pages at %zu of %zu bytes are not released: %s", released, end - released,
            g_strerror(errno));
        sp_log_error("document view", text);
        g_free(text);
    }
    return end;
}

char *sp_view_import_map_digest(void) {
    return viewImportMap ? g_compute_checksum_for_string(G_CHECKSUM_SHA256, viewImportMap, -1) : NULL;
}

void sp_view_import_map_set(const char *map) {
    free(viewImportMap);
    viewImportMap = map ? strdup(map) : NULL;
}

// The patterns of the plugin-api function insertViewImportMap: a doctype at the start, an import map element with quoted or unquoted
// attributes, and the end of a script element, each without regard to case.
static GRegex *doctypePattern;
static GRegex *importMapPattern;
static GRegex *scriptEndPattern;

static void compilePatterns(void) {
    static gsize once;
    if (!g_once_init_enter(&once)) return;
    // The patterns are constants of this file, so a compile error is a defect of the file and g_regex_new returns no NULL for them.
    doctypePattern = g_regex_new("^<!doctype[^>]*>", G_REGEX_CASELESS, G_REGEX_MATCH_ANCHORED, NULL);
    importMapPattern = g_regex_new("<script\\b[^>]*\\btype\\s*=\\s*[\"']?importmap\\b", G_REGEX_CASELESS, 0, NULL);
    scriptEndPattern = g_regex_new("</script", G_REGEX_CASELESS, 0, NULL);
    g_once_init_leave(&once, 1);
}

static bool refuse(char **error, const char *reason) {
    *error = strdup(reason);
    return false;
}

// Inserts map after the doctype of html with the rule of the plugin-api function insertViewImportMap (docs/spec/plugin-processes.md,
// rule 4). The checks run in the order of that function, and the reasons are the texts of the shared cases of contract/view-page.json.
bool sp_view_page_insert(const char *html, const char *map, char **output, char **error) {
    *output = NULL;
    *error = NULL;
    if (!html) return refuse(error, "view page is missing");
    if (!map) return refuse(error, "the view import map is not set");
    compilePatterns();
    GMatchInfo *doctype = NULL;
    if (!g_regex_match(doctypePattern, html, 0, &doctype)) {
        g_match_info_free(doctype);
        return refuse(error, "view page has no doctype at its start");
    }
    int end = 0;
    g_match_info_fetch_pos(doctype, 0, NULL, &end);
    g_match_info_free(doctype);
    if (g_regex_match(importMapPattern, html, 0, NULL)) return refuse(error, "view page has an import map");
    if (map[0] == '\0') return refuse(error, "the view import map is empty");
    if (g_regex_match(scriptEndPattern, map, 0, NULL)) return refuse(error, "import map text ends a script element");
    char *page = g_strdup_printf("%.*s<script type=\"importmap\">%s</script>%s", end, html, map, html + end);
    *output = strdup(page);
    g_free(page);
    return true;
}

bool sp_view_page_serve(const char *html, char **output, char **error) {
    return sp_view_page_insert(html, viewImportMap, output, error);
}
