// The keyboard of a surface (docs/spec/native-surfaces.md#keyboard-of-a-surface): a surface that declared an image region holds the
// keyboard itself and keeps up to 256 keys that its page does not see; a surface without a region gives the keyboard to the main web
// view, whose page its surface module is; a move waits for the release of an open left press, and a surface that closed while its
// move waited leaves the keyboard to the workbench; a surface that closes with the keyboard gives it to the workbench; the close of a
// surface records the keys that it kept as dropped.
#include "host_api_input.h"
#include "host_api_webview.h"
#include "support/event_wait.h"
#include "support/input_page.h"
#include "support/main_window.h"
#include "support/records.h"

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
    return failures ? 1 : 0;
}
