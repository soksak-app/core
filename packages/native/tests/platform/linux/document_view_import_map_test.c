// The view import map and the core root of Linux (document_view.h, docs/spec/plugin-processes.md, rule 4): the shared cases of the
// insertion (VIEW_PAGE_CASES, packages/plugin-api/contract/view-page.json) run through sp_view_page_insert, a view page is served
// with the map that main_sp_view_import_map_set set and refused without one, and coreRootSet makes the core root resolver call the
// host callback core_root_serve with its context.
#define _GNU_SOURCE
#include <json-glib/json-glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "document_view.h"
#include "host_api_document.h"
#include "host_api_ui_queue.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static void directly(sp_main_thread_task task, void *context) { task(context); }

static const char *member(JsonObject *object, const char *name) {
    return json_object_has_member(object, name) ? json_object_get_string_member(object, name) : NULL;
}

// Runs each shared case through sp_view_page_insert and returns the map of the fixture.
static char *runCases(void) {
    JsonParser *parser = json_parser_new();
    GError *error = NULL;
    if (!json_parser_load_from_file(parser, VIEW_PAGE_CASES, &error)) {
        fprintf(stderr, "FAIL: the view page cases cannot be read from %s: %s\n", VIEW_PAGE_CASES, error->message);
        exit(1);
    }
    JsonObject *fixture = json_node_get_object(json_parser_get_root(parser));
    char *map = g_strdup(member(fixture, "map"));
    JsonArray *cases = json_object_get_array_member(fixture, "cases");
    for (guint index = 0; index < json_array_get_length(cases); index++) {
        JsonObject *entry = json_array_get_object_element(cases, index);
        const char *caseMap = member(entry, "map");
        const char *expectedOutput = member(entry, "output");
        const char *expectedError = member(entry, "error");
        char *output = NULL;
        char *reason = NULL;
        bool inserted = sp_view_page_insert(member(entry, "input"), caseMap ? caseMap : map, &output, &reason);
        bool passed = expectedOutput ? inserted && strcmp(output, expectedOutput) == 0 && !reason
                                     : !inserted && !output && reason && strcmp(reason, expectedError) == 0;
        if (!passed) fprintf(stderr, "the case gives %s\n", output ? output : reason ? reason : "nothing");
        check(passed, member(entry, "name"));
        free(output);
        free(reason);
    }
    g_object_unref(parser);
    return map;
}

static uintptr_t servedContext;
static char servedPlugin[64];
static char servedPath[128];
static char servedBytes[] = "export const core = true;";

static bool coreRootServe(uintptr_t context, char *plugin, char *path, void **bytes, size_t *length, char **type) {
    servedContext = context;
    g_strlcpy(servedPlugin, plugin, sizeof servedPlugin);
    g_strlcpy(servedPath, path, sizeof servedPath);
    if (strcmp(path, "/modules/soksak/dist/index.js") != 0) return false;
    *bytes = servedBytes;
    *length = strlen(servedBytes);
    *type = strdup("text/javascript");
    return true;
}

int main(void) {
    installMainThread((uintptr_t)directly, (uintptr_t)directly);
    sp_host_callbacks callbacks = {
#define UNUSED_ENTRY(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_CALLBACKS(UNUSED_ENTRY)
    };
    callbacks.core_root_serve = coreRootServe;
    check(sp_host_callbacks_install(&callbacks) == NULL, "the callback table installs");

    char *map = runCases();
    const char page[] = "<!doctype html><title>view</title>";
    char *output = NULL;
    char *reason = NULL;
    check(!sp_view_page_serve(page, &output, &reason) && strcmp(reason, "the view import map is not set") == 0,
        "a view page is refused before the view import map is set");
    free(reason);
    main_sp_view_import_map_set(map);
    char *expected = g_strdup_printf("<!doctype html><script type=\"importmap\">%s</script><title>view</title>", map);
    check(sp_view_page_serve(page, &output, &reason) && strcmp(output, expected) == 0,
        "a view page is served with the view import map that the host set");
    free(output);
    main_sp_view_import_map_set(NULL);
    reason = NULL;
    check(!sp_view_page_serve(page, &output, &reason) && reason, "a cleared view import map refuses the view page again");
    free(reason);

    void *bytes = NULL;
    size_t length = 0;
    char *type = NULL;
    check(!sp_core_root_resolve("example", "/modules/soksak/dist/index.js", &bytes, &length, &type),
        "no core file is served before the resolver is set");
    coreRootSet(42);
    check(sp_core_root_resolve("example", "/modules/soksak/dist/index.js", &bytes, &length, &type) && bytes == servedBytes
            && length == strlen(servedBytes) && strcmp(type, "text/javascript") == 0,
        "the core root resolver serves the file that the host callback gives");
    check(servedContext == 42 && strcmp(servedPlugin, "example") == 0 && strcmp(servedPath, "/modules/soksak/dist/index.js") == 0,
        "the host callback receives the context of coreRootSet, the plugin and the path");
    free(type);
    check(!sp_core_root_resolve("example", "/missing.js", &bytes, &length, &type), "a path that the host does not serve is refused");
    g_free(expected);
    g_free(map);
    return failures ? 1 : 0;
}
