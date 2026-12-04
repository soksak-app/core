// A step of a composition of the library (input_inject.h sp_input_text) on Linux: it goes to the focus of the window, the
// GtkIMContext of a focused image region (docs/spec/native-surfaces.md#image-regions), which reports it as an input transaction,
// or the WebKitInputMethodContext of a focused web view, which composes it in the focused editable element of the page.
#include "host_api_image.h"
#include "host_api_input.h"
#include "host_api_webview.h"
#include "support/event_wait.h"
#include "support/input_page.h"
#include "support/main_window.h"
#include "support/records.h"

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "(no detail)");
    if (!passed) failures++;
}

// The entries of the callback table that the check does not judge.
#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

// The events of the regions in their order, each prefixed with the context of its region and a space.
static GPtrArray *events;
static void imageChanged(uintptr_t context, char *json) {
    g_ptr_array_add(events, g_strdup_printf("%lu %s", (unsigned long)context, json));
    eventWake();
}

// The index of the first event at or after from of the region of context that holds every text of parts, or -1.
static int eventIndex(guint from, uintptr_t context, const char *const *parts) {
    char prefix[32];
    snprintf(prefix, sizeof prefix, "%lu ", (unsigned long)context);
    for (guint index = from; index < events->len; index++) {
        const char *event = g_ptr_array_index(events, index);
        if (strncmp(event, prefix, strlen(prefix)) != 0) continue;
        bool all = true;
        for (const char *const *part = parts; *part && all; part++) all = strstr(event, *part) != NULL;
        if (all) return (int)index;
    }
    return -1;
}

typedef struct {
    guint from;
    uintptr_t context;
    const char *const *parts;
} eventSearch;

static bool eventCame(void *context) {
    eventSearch *search = context;
    return eventIndex(search->from, search->context, search->parts) >= 0;
}

// Waits for an event of the region of context at or after from that holds every text of parts, and returns its index.
static int waitEvent(const char *what, guint from, uintptr_t context, const char *const *parts) {
    eventSearch search = {from, context, parts};
    eventWait(what, eventCame, &search);
    return eventIndex(from, context, parts);
}

static const char *eventAt(int index) { return index >= 0 ? g_ptr_array_index(events, index) : "(none)"; }

typedef struct {
    inputPage *page;
    char *member;
} valueSearch;

static bool valueCame(void *context) {
    valueSearch *search = context;
    for (guint index = 0; index < search->page->records->len; index++) {
        const char *record = g_ptr_array_index(search->page->records, index);
        if (inputRecordHas(record, "\"type\":\"input\"") && inputRecordHas(record, search->member)) return true;
    }
    return false;
}

// Waits until the page records an input event after which its field holds value. what names the wait. The page records each input
// event when the web process composes a step, so the check waits for the record and reads no state of the page.
static void waitField(inputPage *page, const char *value, const char *what) {
    g_ptr_array_set_size(page->records, 0);
    valueSearch search = {page, g_strdup_printf("\"value\":\"%s\"", value)};
    eventWait(what, valueCame, &search);
    g_free(search.member);
}

int main(int argc, char **argv) {
    inputPageStart(&argc, &argv);
    events = g_ptr_array_new_with_free_func(g_free);
#define FIELD(mode, result, name, parameters, arguments) .name = unused_##name,
    sp_host_callbacks table = {SP_HOST_CALLBACKS(FIELD)};
#undef FIELD
    table.image_changed = imageChanged;
    const char *installFailure = sp_host_callbacks_install(&table);
    if (installFailure) {
        fprintf(stderr, "FAIL: the callback table does not install: %s\n", installFailure);
        return 1;
    }
    if (!sp_event_set_boot("text-test")) {
        fprintf(stderr, "FAIL: the boot identifier is refused\n");
        return 1;
    }
    testRecordsStoreEverything();
    inputPage *page = inputPageOpen(0, 0);
    uintptr_t window = (uintptr_t)page->window;
    char *failure = nativeWindowSetMainWebview(window);
    check(!failure, "the window registers its main web view", failure);
    free(failure);

    void *surface = main_sp_surface_create(window);
    main_webviewSetFrame(surface, 150, 20, 200, 100);
    main_webviewSetSurfaceHidden(surface, false);
    void *region = imageCreate(surface, "screen", 1, 0);
    main_sp_region_place(region, 0, 0, 0, 0, true);
    main_sp_region_focus(region);
    check(gtk_window_get_focus(page->window) == region, "the region holds the keyboard", NULL);
    int index;
    guint from;

    // A step of a composition goes to the GtkIMContext of the region, as the input method gives it.
    from = events->len;
    check(main_sp_input_text(window, 0, "가", 1, 0, -1, 0) == SP_INPUT_DELIVERED, "a marked text is delivered to the region", NULL);
    const char *const marked[] = {"\"type\":\"input\"", "\"preedit\":{\"text\":\"가\",\"markedRange\":{\"location\":0,\"length\":1}",
        "\"selectedRange\":{\"location\":1,\"length\":0}", NULL};
    index = waitEvent("the preedit", from, 1, marked);
    check(index >= 0, "the region reports the marked text as the preedit", eventAt(index));
    from = events->len;
    check(main_sp_input_text(window, 0, "각", 1, 0, -1, 0) == SP_INPUT_DELIVERED, "a later marked text is delivered", NULL);
    check(main_sp_input_text(window, 1, "각", 0, 0, -1, 0) == SP_INPUT_DELIVERED, "an inserted text is delivered", NULL);
    const char *const inserted[] = {"{\"type\":\"insert\",\"text\":\"각\",\"replacementRange\":null,\"attributed\":false}",
        "\"preedit\":{\"text\":\"\",\"markedRange\":null", NULL};
    index = waitEvent("the insert", from, 1, inserted);
    check(index >= 0, "the insert commits the text and clears the preedit", eventAt(index));
    from = events->len;
    check(main_sp_input_text(window, 0, "abc", 1, 1, -1, 0) == SP_INPUT_DELIVERED &&
              main_sp_input_text(window, 0, "X", 1, 0, 1, 1) == SP_INPUT_DELIVERED,
        "a marked text that replaces a range of the marked buffer is delivered", NULL);
    const char *const replaced[] = {"\"preedit\":{\"text\":\"aXc\",\"markedRange\":{\"location\":0,\"length\":3}", NULL};
    index = waitEvent("the partial replacement", from, 1, replaced);
    check(index >= 0, "a partial replacement keeps the marked text on both sides", eventAt(index));
    check(main_sp_input_text(window, 0, "Y", 1, 0, 5, 1) == SP_INPUT_REJECTED,
        "a replacement outside the marked buffer is refused", NULL);
    from = events->len;
    check(main_sp_input_text(window, 2, NULL, 0, 0, -1, 0) == SP_INPUT_DELIVERED, "the end of the marked text is delivered", NULL);
    const char *const unmarked[] = {"{\"type\":\"insert\",\"text\":\"aXc\"", NULL};
    index = waitEvent("the commit of the marked text", from, 1, unmarked);
    check(index >= 0, "the end of the marked text commits it", eventAt(index));
    check(main_sp_input_text(window, 7, "x", 0, 0, -1, 0) == SP_INPUT_REJECTED, "an unknown phase is refused", NULL);
    check(main_sp_input_text(window, 0, "x", 3, 0, -1, 0) == SP_INPUT_REJECTED, "a selection outside the text is refused", NULL);

    // A step of a composition goes to the WebKitInputMethodContext of a focused web view, which composes it in the focused field.
    main_sp_region_close(region);
    check(gtk_window_get_focus(page->window) == GTK_WIDGET(page->view), "the page holds the keyboard", NULL);
    g_free(inputPageEvaluate(page, "document.getElementById('field').focus(); return true"));
    check(main_sp_input_text(window, 0, "가", 1, 0, -1, 0) == SP_INPUT_DELIVERED, "a marked text is delivered to the web view", NULL);
    waitField(page, "가", "the field shows the marked text");
    check(main_sp_input_text(window, 0, "각", 1, 0, -1, 0) == SP_INPUT_DELIVERED, "a later marked text is delivered", NULL);
    waitField(page, "각", "the later marked text replaces the earlier one");
    check(main_sp_input_text(window, 1, "각", 0, 0, -1, 0) == SP_INPUT_DELIVERED, "an inserted text is delivered", NULL);
    waitField(page, "각", "the insert of the text");
    check(main_sp_input_text(window, 0, "abc", 1, 0, -1, 0) == SP_INPUT_DELIVERED &&
              main_sp_input_text(window, 0, "X", 1, 0, 1, 1) == SP_INPUT_DELIVERED,
        "a marked text that replaces a range of the marked text is delivered", NULL);
    // The marked text follows the committed text, and a partial replacement keeps the marked text on both sides.
    waitField(page, "각aXc", "the partial replacement keeps the marked text on both sides");
    check(main_sp_input_text(window, 0, "Y", 1, 0, 5, 1) == SP_INPUT_REJECTED,
        "a replacement outside the marked text is refused", NULL);
    check(main_sp_input_text(window, 0, "ab", 0, 1, -1, 0) == SP_INPUT_REJECTED,
        "a selected length in a marked text of a web view is refused", NULL);
    check(main_sp_input_text(window, 2, NULL, 0, 0, -1, 0) == SP_INPUT_DELIVERED, "the end of the marked text is delivered", NULL);
    waitField(page, "각aXc", "the end of the marked text");
    check(main_sp_input_text(window, 1, "!", 0, 0, -1, 0) == SP_INPUT_DELIVERED, "a text after the commit is delivered", NULL);
    waitField(page, "각aXc!", "the text inserted after the commit follows it");
    testRecordsClear();
    check(main_sp_input_text(window, 7, "x", 0, 0, -1, 0) == SP_INPUT_REJECTED, "an unknown phase for the web view is refused",
        NULL);
    check(testRecordFind("native.record.error", NULL, NULL) != NULL, "a refused step is written to the log", NULL);

    main_sp_surface_close(surface);
    mainWindowEnd();
    return failures ? 1 : 0;
}
