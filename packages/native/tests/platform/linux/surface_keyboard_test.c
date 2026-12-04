// The keyboard of a surface (docs/spec/native-surfaces.md#keyboard-of-a-surface): a surface that declared an image region holds the
// keyboard itself and keeps up to 256 keys that its page does not see; a surface without a region gives the keyboard to the main web
// view, whose page its surface module is, and a surface that holds a view gives it to that view; the close of a view or of a
// document region that holds the keyboard gives it to its surface, at the release of an open left press; a move waits for the
// release of an open left press, and a surface that closed while its move waited leaves the keyboard to the workbench; a surface
// that closes with the keyboard gives it to the workbench; the close of a surface records the keys that it kept as dropped. The page
// of a view or of a document region does not give its web view the keyboard (docs/spec/native-surfaces.md#document-regions):
// WebKitGTK focuses a web view for its page with gtk_widget_grab_focus outside an input event, and the test makes that call.
#include "document_view.h"
#include "host_api_document.h"
#include "host_api_input.h"
#include "host_api_webview.h"
#include "support/event_wait.h"
#include "support/input_page.h"
#include "support/main_window.h"
#include "support/records.h"
#include "webview_input.h"

#include <glib/gstdio.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "");
    if (!passed) failures++;
}

static int answers;
static void delivered(uintptr_t context, int result, sp_input_held *held, uintptr_t view) {
    (void)context;
    (void)result;
    (void)held;
    (void)view;
    answers++;
    eventWake();
}
static bool answered(void *count) { return answers >= *(int *)count; }

// Presses and releases a key through the library and reports whether both were accepted.
static bool type(inputPage *page, const char *key) {
    int down = main_sp_input_key((uintptr_t)page->window, key, NULL, 0, true, NULL);
    int up = main_sp_input_key((uintptr_t)page->window, key, NULL, 0, false, NULL);
    return down == SP_INPUT_DELIVERED && up == SP_INPUT_DELIVERED;
}

static GtkWidget *focusOf(inputPage *page) { return gtk_window_get_focus(page->window); }

// The number of the records named name whose member is value, or of every record of name when member is NULL.
static int countRecords(const char *name, const char *member, const char *value) {
    testRecordsDrain();
    int count = 0;
    for (guint index = 0; index < testRecords->len; index++) {
        const test_record *record = g_ptr_array_index(testRecords, index);
        if (strcmp(record->name, name) != 0) continue;
        const char *found = member ? testRecordString(record, member) : NULL;
        if (!member || (found && strcmp(found, value) == 0)) count++;
    }
    return count;
}

// The count of the first record named name whose reason is reason, or -1.
static gint64 recordCount(const char *name, const char *reason) {
    const test_record *record = testRecordFind(name, "reason", reason);
    return record ? json_object_get_int_member(record->object, "count") : -1;
}

// Whether the surface kept 256 keys and recorded the key over the limit: a key that makes the window the virtual key window waits
// until the page heard the active state, so the keys reach the surface after their calls return.
static bool keysKept(void *context) {
    (void)context;
    return countRecords("native.surface.key_kept", NULL, NULL) >= 256 && recordCount("native.surface.keys_dropped", "full") >= 1;
}

static char storeEnd[256];
static void storeClosed(void *context, const char *error) {
    (void)context;
    g_strlcpy(storeEnd, error ? error : "closed", sizeof storeEnd);
}
static bool stored(void *data) { return ((const char *)data)[0] != '\0'; }

// Removes the folder path and everything in it.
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
    if (g_remove(path) != 0) {
        fprintf(stderr, "FAIL: %s is not removed\n", path);
        failures++;
    }
}

// A shown surface host at (300, 10) of the main web view.
static void *shownSurface(uintptr_t window) {
    void *surface = main_sp_surface_create(window);
    main_webviewSetFrame(surface, 300, 10, 50, 50);
    main_webviewSetSurfaceHidden(surface, false);
    return surface;
}

// Presses (phase 1) or releases (phase 3) the left button of the pointer of the library on the page and waits for the answer.
static void press(inputPage *page, int phase) {
    int expected = answers + 1;
    injectPointer((uintptr_t)page->window, strdup("main"), 50, 30, phase, 0, 0, 0, 1, 1);
    eventWait(phase == 1 ? "the press on the page" : "the release on the page", answered, &expected);
}

int main(int argc, char **argv) {
    inputPageStart(&argc, &argv);
    inputCallbacksInstall(delivered, NULL, NULL);
    testRecordsStoreEverything();
    inputPage *page = inputPageOpen(0, 0);
    uintptr_t window = (uintptr_t)page->window;
    char *failure = nativeWindowSetMainWebview(window);
    check(!failure, "the window registers its main web view", failure);
    free(failure);
    GtkWidget *main = GTK_WIDGET(page->view);
    void *region = shownSurface(window);
    void *plain = shownSurface(window);

    // A surface that awaits its region holds the keyboard and keeps the keys, which its page does not see.
    main_sp_surface_focus_for_region(region);
    check(focusOf(page) == region, "a surface that awaits its region holds the keyboard", NULL);
    testRecordsClear();
    int keys = inputPageCount(page, "keydown");
    bool accepted = true;
    for (int index = 0; index < 257; index++) accepted = type(page, "a") && accepted;
    check(accepted, "the keys for the surface are accepted", NULL);
    eventWait("the surface keeps its keys", keysKept, NULL);
    check(countRecords("native.surface.key_kept", NULL, NULL) == 256, "the surface keeps 256 keys", NULL);
    check(recordCount("native.surface.keys_dropped", "full") == 1, "a key over the limit is dropped and recorded", NULL);
    char *value = inputPageEvaluate(page, "return document.getElementById('field').value");
    check(inputPageCount(page, "keydown") == keys, "the page sees no key that the surface keeps", value);
    g_free(value);

    // A surface without a region gives the keyboard to the main web view, whose page its surface module is; a later region call
    // takes the keyboard back to the surface.
    main_sp_surface_focus(plain);
    check(focusOf(page) == main, "a surface without a region gives the keyboard to the main web view", NULL);
    main_sp_surface_focus_for_region(region);
    check(focusOf(page) == region, "a later region call gives the keyboard back to the surface", NULL);

    // A surface that holds a view gives the keyboard to its view, so the main web view sees none of its keys. The web view of a view
    // is no modal web view, so a later move gives the keyboard on.
    char *store = g_dir_make_tmp("surface-keyboard-XXXXXX", NULL);
    void *viewed = shownSurface(window);
    void *view = documentCreate(viewed, store, store, "probe", "label", "", false, 0);
    check(view != NULL, "the view of the surface is created", main_sp_document_last_error());
    main_sp_document_place(view, 0, 0, 0, 0, true);
    main_sp_surface_focus(viewed);
    check(focusOf(page) == view, "a surface that holds a view gives the keyboard to its view", NULL);
    keys = inputPageCount(page, "keydown");
    check(type(page, "b"), "the key for the view is accepted", NULL);
    // The answer of a script of the main page comes after the records of the keys that reached that page before it.
    g_free(inputPageEvaluate(page, "return 0"));
    check(inputPageCount(page, "keydown") == keys, "the main web view sees no key of the view", NULL);
    main_sp_surface_focus(plain);
    check(focusOf(page) == main, "a move from the view of a surface gives the keyboard on", NULL);
    testRecordsClear();
    gtk_widget_grab_focus(view);
    check(focusOf(page) == main && testRecordFind("native.webview.page_focus_refused", NULL, NULL) != NULL,
          "the page of a view does not give its view the keyboard", NULL);

    // The close of a view that holds the keyboard gives the keyboard to its surface, which stays open: the surface has no view and
    // no region then, so its page is the main web view.
    main_sp_surface_focus(viewed);
    check(focusOf(page) == view, "the view that will close holds the keyboard", NULL);
    main_sp_document_close(view);
    check(focusOf(page) == main, "the close of a view that holds the keyboard gives the keyboard to its surface", NULL);

    // The close of a view that holds the keyboard during an open left press moves the keyboard to its surface at the release, as
    // each move of the keyboard waits for it. The press on the page gives the page the keyboard, so the view takes it during the
    // press as a click of a person gives it: GTK moves the focus of the window to the widget. The test moves it through the library,
    // because a move outside an input event is a page focus, which the view ignores.
    void *pressedView = documentCreate(viewed, store, store, "probe", "label", "", false, 0);
    check(pressedView != NULL, "the view that closes during a press is created", main_sp_document_last_error());
    main_sp_document_place(pressedView, 0, 0, 0, 0, true);
    press(page, 1);
    sp_widget_take_focus(pressedView);
    check(focusOf(page) == pressedView, "the view takes the keyboard during the press", NULL);
    main_sp_document_close(pressedView);
    check(focusOf(page) == NULL, "the close of a view that holds the keyboard during a press leaves the move to the release", NULL);
    press(page, 3);
    check(focusOf(page) == main, "the release gives the keyboard of the closed view to its surface", NULL);
    main_sp_window_keys_decided(window);

    // The close of a document region that holds the keyboard gives the keyboard to its surface, which stays open and holds a view:
    // the view of the surface takes it. The region takes the keyboard as a click of a person gives it: GTK moves the focus of the
    // window to the widget. The test moves it through the library, because a move outside an input event is a page focus, which the
    // region ignores.
    void *regioned = shownSurface(window);
    void *regionedView = documentCreate(regioned, store, store, "probe", "label", "", false, 0);
    void *documentRegion = documentCreate(regioned, store, store, "probe", "label", NULL, false, 0);
    check(regionedView && documentRegion, "the view and the document region of a surface are created", main_sp_document_last_error());
    main_sp_document_place(regionedView, 0, 0, 0, 0, true);
    main_sp_document_place(documentRegion, 10, 10, 10, 10, true);
    main_sp_surface_focus(regioned);
    check(focusOf(page) == regionedView, "the surface of the document region gives the keyboard to its view", NULL);
    testRecordsClear();
    gtk_widget_grab_focus(documentRegion);
    check(focusOf(page) == regionedView && testRecordFind("native.webview.page_focus_refused", NULL, NULL) != NULL,
          "the page of a document region does not give its region the keyboard", NULL);
    sp_widget_take_focus(documentRegion);
    check(focusOf(page) == documentRegion, "the document region takes the keyboard", NULL);
    main_sp_document_close(documentRegion);
    check(focusOf(page) == regionedView, "the close of a document region that holds the keyboard gives the keyboard to its surface",
          NULL);
    main_sp_surface_close(regioned);
    sp_document_store_close(store, storeClosed, NULL);
    eventWait("the data store of the view ends", stored, storeEnd);
    check(strcmp(storeEnd, "closed") == 0, "the data store of the view ends after the view closes", storeEnd);
    main_sp_surface_close(viewed);

    // A move waits for the release of an open left press; the press on the page gives the keyboard to the main web view.
    press(page, 1);
    main_sp_surface_focus_for_region(region);
    check(focusOf(page) == main, "a move of the keyboard waits while a left press is open", NULL);
    press(page, 3);
    check(focusOf(page) == region, "the release of the press runs the move that waits", NULL);

    // A surface that closes while its move waits leaves the keyboard to the workbench at the release.
    void *closing = shownSurface(window);
    main_sp_surface_focus_for_region(region);
    press(page, 1);
    main_sp_surface_focus_for_region(closing);
    main_sp_surface_close(closing);
    press(page, 3);
    check(focusOf(page) == main, "a surface that closed while its move waited leaves the keyboard to the workbench", NULL);

    // A surface that closes while it holds the keyboard gives the keyboard to the workbench.
    void *holding = shownSurface(window);
    main_sp_surface_focus_for_region(holding);
    check(focusOf(page) == holding, "the surface that will close holds the keyboard", NULL);
    main_sp_surface_close(holding);
    check(focusOf(page) == main, "a surface that closes with the keyboard gives it to the workbench", NULL);

    // The close of a surface records the keys that it kept as dropped.
    testRecordsClear();
    main_sp_surface_close(region);
    check(recordCount("native.surface.keys_dropped", "closed") == 256, "the close records the kept keys as dropped", NULL);

    mainWindowEnd();
    removeTree(store);
    g_free(store);
    return failures ? 1 : 0;
}
