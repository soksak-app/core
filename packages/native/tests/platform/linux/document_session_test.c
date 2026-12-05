// The session history of a document region of Linux (docs/spec/native-surfaces.md#document-regions): a region returns its session
// state as base64, or an empty string before its first document; a region that has loaded nothing restores that state and loads
// its current entry; a region that has loaded a document, a value that is not base64 and a value from which WebKit restores no
// history are refused with their texts, and a closed region has no state.
#define _GNU_SOURCE
#include "document_view.h"
#include "host_api_document.h"
#include "host_api_webview.h"
#include "host_api_window.h"
#include "host_callbacks.h"
#include "webview_geometry.h"
#include "support/event_wait.h"
#include "support/main_window.h"
#include "support/records.h"

#include <glib/gstdio.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "");
    if (!passed) failures++;
}

// The last state of each region, by the context of its callback.
static char *states[4];

static void documentChanged(uintptr_t context, char *state) {
    if (context >= G_N_ELEMENTS(states)) {
        fprintf(stderr, "FAIL: a callback names the context %lu\n", (unsigned long)context);
        exit(1);
    }
    g_free(states[context]);
    states[context] = g_strdup(state);
}

typedef struct {
    uintptr_t context;
    const char *url;
} loadWait;

// Whether the last state of the region shows the address with no load. The address of the state is its first member.
static bool loadEnded(void *data) {
    loadWait *wait = data;
    const char *state = states[wait->context];
    char *address = g_strdup_printf("{\"url\":\"%s\"", wait->url);
    bool ended = state && g_str_has_prefix(state, address) && strstr(state, "\"loading\":false");
    g_free(address);
    return ended;
}

static void waitLoaded(uintptr_t context, const char *url) {
    loadWait wait = {context, url};
    eventWait(url, loadEnded, &wait);
}

static void writeFile(const char *folder, const char *name, const char *content) {
    char *path = g_build_filename(folder, name, NULL);
    if (!g_file_set_contents(path, content, -1, NULL)) {
        fprintf(stderr, "FAIL: %s is not written\n", path);
        exit(1);
    }
    g_free(path);
}

static void removeTree(const char *path) {
    if (g_file_test(path, G_FILE_TEST_IS_DIR) && !g_file_test(path, G_FILE_TEST_IS_SYMLINK)) {
        GDir *dir = g_dir_open(path, 0, NULL);
        for (const char *name; dir && (name = g_dir_read_name(dir));) {
            char *child = g_build_filename(path, name, NULL);
            removeTree(child);
            g_free(child);
        }
        if (dir) g_dir_close(dir);
    }
    if (g_remove(path) != 0) fprintf(stderr, "FAIL: %s is not removed\n", path);
}

static char storeEnd[256];
static void storeClosed(void *context, const char *error) {
    (void)context;
    g_strlcpy(storeEnd, error ? error : "closed", sizeof storeEnd);
}
static bool stored(void *data) { return ((const char *)data)[0] != '\0'; }

static bool sameText(const char *found, const char *expected) { return found && strcmp(found, expected) == 0; }

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    testRecordsStoreEverything();
    sp_host_callbacks callbacks = {
#define FIELD(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_CALLBACKS(FIELD)
#undef FIELD
    };
    callbacks.document_changed = documentChanged;
    const char *installed = sp_host_callbacks_install(&callbacks);
    if (installed) {
        fprintf(stderr, "FAIL: the callbacks are not installed: %s\n", installed);
        return 1;
    }

    char *root = g_dir_make_tmp("document-session-XXXXXX", NULL);
    char *store = g_build_filename(root, "document-data", NULL);
    char *folder = g_build_filename(root, "plugin", NULL);
    g_mkdir(folder, 0700);
    writeFile(folder, "first.html", "<!doctype html><html><head><title>first</title></head><body>first</body></html>");
    writeFile(folder, "second.html", "<!doctype html><html><head><title>second</title></head><body>second</body></html>");

    mainWindow window = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body style='margin:0'></body></html>");
    char *failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    free(failure);
    gtk_widget_show(GTK_WIDGET(window.window));
    mainWindowWaitLoaded(window);
    void *surface = main_sp_surface_create((uintptr_t)window.window);
    main_webviewSetFrame(surface, 0, 0, 320, 240);
    main_webviewSetSurfaceHidden(surface, false);

    void *source = documentCreate(surface, store, folder, "demo", "label", NULL, false, 1);
    check(source != NULL, "the first region is created", main_sp_document_last_error());
    char *empty = main_sp_document_interaction_state(source);
    check(sameText(empty, ""), "a region that has loaded nothing has an empty state", empty);
    free(empty);
    main_sp_document_load(source, "soksak://demo/first.html");
    waitLoaded(1, "soksak://demo/first.html");
    main_sp_document_load(source, "soksak://demo/second.html");
    waitLoaded(1, "soksak://demo/second.html");
    char *state = main_sp_document_interaction_state(source);
    gsize decoded = 0;
    guchar *bytes = state && *state ? g_base64_decode(state, &decoded) : NULL;
    check(bytes && decoded > 0, "a region with a history returns its state as base64", state);
    g_free(bytes);

    // A region that has loaded nothing restores the state and loads its current entry.
    void *target = documentCreate(surface, store, folder, "demo", "label", NULL, false, 2);
    const char *restored = main_sp_document_restore(target, state ? state : "");
    check(restored == NULL, "a region that has loaded nothing restores the state", restored);
    waitLoaded(2, "soksak://demo/second.html");
    check(strstr(states[2], "\"canGoBack\":true") && strstr(states[2], "\"history\":{\"entries\":[{\"url\":\"soksak://demo/first.html\"") &&
              strstr(states[2], "\"index\":1"),
          "the restored region has the history of the state at its current entry", states[2]);
    restored = main_sp_document_restore(target, state ? state : "");
    check(sameText(restored, "the document region has already loaded a document"), "a region with a document refuses a restore",
          restored);
    free(state);

    // A value that is not base64, and a value from which WebKit restores no history, are refused.
    void *blank = documentCreate(surface, store, folder, "demo", "label", NULL, false, 3);
    static const char *const notBase64[] = {"", "!!!!", "aGVsbG8", "aGVs bG8=", "aGVsbG8=="};
    for (size_t index = 0; index < G_N_ELEMENTS(notBase64); index++) {
        restored = main_sp_document_restore(blank, notBase64[index]);
        check(sameText(restored, "the interactionState is not base64"), "a value that is not base64 is refused", notBase64[index]);
    }
    restored = main_sp_document_restore(blank, "aGVsbG8=");
    check(sameText(restored, "the web view refused the interactionState"), "a value that holds no session state is refused",
          restored);
    empty = main_sp_document_interaction_state(blank);
    check(sameText(empty, ""), "a refused restore leaves the region without a document", empty);
    free(empty);

    main_sp_document_close(source);
    main_sp_document_close(target);
    main_sp_document_close(blank);
    check(main_sp_document_interaction_state(source) == NULL, "a closed region has no state", NULL);
    restored = main_sp_document_restore(source, "aGVsbG8=");
    check(sameText(restored, "the document region is closed"), "a closed region refuses a restore", restored);

    sp_document_store_close(store, storeClosed, NULL);
    eventWait("the store ends", stored, storeEnd);
    mainWindowEnd();
    removeTree(root);
    for (size_t index = 0; index < G_N_ELEMENTS(states); index++) g_free(states[index]);
    return failures ? 1 : 0;
}
