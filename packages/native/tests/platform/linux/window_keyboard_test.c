// The keyboard of the workbench of a window (docs/spec/native-surfaces.md#keyboard-of-a-surface,
// docs/spec/native-modals.md#keyboard): the keys of a window wait for the decision of the workbench and for a modal, injected keys
// and keys of the X server alike, and go to the page in their order when the last wait ends; a press ends the decision and goes
// after the keys; the close of the window drops the keys; the workbench takes the keyboard unless a modal web view holds it, and the
// close of a modal returns the keyboard to the last move; a move waits for the release of an open left press; the host gives the
// keyboard to a modal web view.
#include "host_api_input.h"
#include "host_api_webview.h"
#include "window_keyboard.h"
#include "support/event_wait.h"
#include "support/input_page.h"
#include "support/main_window.h"
#include "support/records.h"
#include <X11/extensions/XTest.h>
#include <gdk/gdkx.h>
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

// The value of the text field, after a round trip to the web process, which handled every key that the web view sent before.
static char *fieldValue(inputPage *page) { return inputPageEvaluate(page, "return document.getElementById('field').value"); }

// Checks that the text field holds expected, and that the page received keydown events of count keys when count is not negative.
static void checkValue(inputPage *page, const char *expected, int count, const char *name) {
    char *value = fieldValue(page);
    bool passed = strcmp(value, expected) == 0 && (count < 0 || inputPageCount(page, "keydown") == count);
    check(passed, name, value);
    g_free(value);
}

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

typedef struct {
    const char *step;
    const char *kind;
    int count;
} heldWait;

static bool heldCounted(void *context) {
    heldWait *wait = context;
    testRecordsDrain();
    int count = 0;
    for (guint index = 0; index < testRecords->len; index++) {
        const test_record *record = g_ptr_array_index(testRecords, index);
        const char *step = testRecordString(record, "step"), *kind = testRecordString(record, "kind");
        if (strcmp(record->name, "native.input.held") == 0 && step && kind && strcmp(step, wait->step) == 0
            && strcmp(kind, wait->kind) == 0) {
            count++;
        }
    }
    return count >= wait->count;
}

// The index of the last record of the page of type whose record holds text, or -1.
static int recordIndex(inputPage *page, const char *type, const char *text) {
    char prefix[64];
    snprintf(prefix, sizeof prefix, "{\"type\":\"%s\"", type);
    for (guint index = page->records->len; index > 0; index--) {
        const char *record = g_ptr_array_index(page->records, index - 1);
        if (strncmp(record, prefix, strlen(prefix)) == 0 && strstr(record, text)) return (int)index - 1;
    }
    return -1;
}

static GtkWidget *focusOf(inputPage *page) { return gtk_window_get_focus(page->window); }

typedef struct {
    inputPage *page;
    GtkWidget *widget;
} focusWait;

static bool focusIs(void *context) {
    focusWait *wait = context;
    return focusOf(wait->page) == wait->widget;
}

// Moves the pointer of the X server to the point x, y of the main web view of page.
static void movePersonTo(Display *display, inputPage *page, int x, int y) {
    int originX = 0, originY = 0;
    gdk_window_get_origin(gtk_widget_get_window(GTK_WIDGET(page->view)), &originX, &originY);
    XTestFakeMotionEvent(display, -1, originX + x, originY + y, CurrentTime);
    XSync(display, False);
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
    int expected = answers + 2;
    injectPointer(window, strdup("main"), 50, 215, 1, 0, 0, 0, 1, 1);
    injectPointer(window, strdup("main"), 50, 215, 3, 0, 0, 0, 1, 1);
    eventWait("the click in the text field", answered, &expected);

    // Without a wait, the end of the decision and of the page change nothing, and a key goes to the page at once.
    main_sp_window_keys_page_ended(window);
    main_sp_window_keys_decided(window);
    check(type(page, "a"), "a key without a wait is accepted", NULL);
    inputPageWait(page, "keyup", 1);
    checkValue(page, "\"a\"", -1, "a key without a wait reaches the page at once");

    // A modal hold keeps the keys of the window until its end, which gives them to the page in their order.
    main_sp_window_modal_hold(window);
    check(type(page, "b") && type(page, "c"), "the keys that wait for a modal are accepted", NULL);
    checkValue(page, "\"a\"", 1, "the keys wait while the modal hold is open");
    check(countRecords("native.input.held", "step", "waited") == 4, "each key that waits records its wait", NULL);
    main_sp_window_modal_hold_end(window);
    inputPageWait(page, "keyup", 3);
    checkValue(page, "\"abc\"", -1, "the end of the modal hold gives the keys to the page in their order");
    check(countRecords("native.input.held", "step", "ran") == 4, "each key that waited records its run", NULL);
    main_sp_window_modal_hold_end(window);

    // The keys wait while the decision of the workbench or the modal waits.
    sp_window_keys_wait_for_decision(page->window);
    main_sp_window_modal_hold(window);
    bool decision = false, modal = false;
    check(sp_window_keys_wait_state(page->window, &decision, &modal) && decision && modal,
          "the decision and the modal wait in one key wait", NULL);
    check(type(page, "d"), "a key that waits for both is accepted", NULL);
    main_sp_window_keys_decided(window);
    checkValue(page, "\"abc\"", -1, "the decision leaves the keys waiting while the modal waits");
    main_sp_window_modal_hold_end(window);
    inputPageWait(page, "keyup", 4);
    checkValue(page, "\"abcd\"", -1, "the end of the modal gives the keys after the decision");

    sp_window_keys_wait_for_decision(page->window);
    main_sp_window_modal_hold(window);
    check(type(page, "e"), "a key that waits for the end of the page is accepted", NULL);
    main_sp_window_modal_hold_end(window);
    checkValue(page, "\"abcd\"", -1, "the end of the modal leaves the keys waiting for the decision");
    main_sp_window_keys_page_ended(window);
    inputPageWait(page, "keyup", 5);
    checkValue(page, "\"abcde\"", -1, "the end of the page gives the keys that waited for its decision");
    check(!sp_window_keys_wait_state(page->window, &decision, &modal), "no key wait stays open after its ends", NULL);

    // A press of the window ends the decision: the keys go first and the press after them.
    sp_window_keys_wait_for_decision(page->window);
    check(type(page, "f"), "a key that waits for the decision before a press is accepted", NULL);
    expected = answers + 2;
    injectPointer(window, strdup("main"), 60, 215, 1, 0, 0, 0, 1, 1);
    injectPointer(window, strdup("main"), 60, 215, 3, 0, 0, 0, 1, 1);
    eventWait("the click that ends the decision", answered, &expected);
    inputPageWait(page, "keyup", 6);
    int key = recordIndex(page, "keydown", "\"key\":\"f\""), press = recordIndex(page, "pointerdown", "\"trusted\":true");
    check(key >= 0 && press > key, "a press gives the keys that wait for the decision before itself", NULL);

    // A key of the X server waits as an injected key does.
    Display *display = gdk_x11_display_get_xdisplay(gdk_display_get_default());
    XSetInputFocus(display, gdk_x11_window_get_xid(gtk_widget_get_window(GTK_WIDGET(page->window))), RevertToParent, CurrentTime);
    main_sp_window_modal_hold(window);
    KeyCode g = XKeysymToKeycode(display, XStringToKeysym("g"));
    XTestFakeKeyEvent(display, g, True, CurrentTime);
    XTestFakeKeyEvent(display, g, False, CurrentTime);
    XSync(display, False);
    heldWait person = {"waited", "event", 2};
    eventWait("the two key events of the X server wait", heldCounted, &person);
    checkValue(page, "\"abcdef\"", -1, "a key of the X server waits for the modal");
    main_sp_window_modal_hold_end(window);
    inputPageWait(page, "keyup", 7);
    checkValue(page, "\"abcdefg\"", -1, "the end of the modal gives the key of the X server to the page");

    // The workbench takes the keyboard unless a modal web view holds it, and the close of the modal returns the keyboard.
    GtkWidget *box = gtk_bin_get_child(GTK_BIN(page->window));
    GtkWidget *other = webkit_web_view_new_with_related_view(page->view);
    gtk_widget_set_size_request(other, 20, 10);
    gtk_box_pack_start(GTK_BOX(box), other, FALSE, FALSE, 0);
    gtk_widget_show(other);
    char *error = NULL;
    check(sp_window_focus_webview(other, &error) && focusOf(page) == other, "the host gives the keyboard to a modal web view", error);
    free(error);
    main_sp_window_focus_workbench(window);
    check(focusOf(page) == other, "a modal web view keeps the keyboard from the workbench", NULL);
    check(!sp_window_keyboard_after_modal(page->window, NULL), "the keyboard stays with a modal web view that does not close",
          NULL);
    check(focusOf(page) == other, "a refused return leaves the keyboard with the modal web view", NULL);
    check(sp_window_keyboard_after_modal(page->window, other), "the close of the modal returns the keyboard", NULL);
    check(focusOf(page) == GTK_WIDGET(page->view), "the keyboard returns to the main web view", NULL);
    gtk_widget_destroy(other);
    GtkWidget *loose = g_object_ref_sink(webkit_web_view_new_with_related_view(page->view));
    error = NULL;
    check(!sp_window_focus_webview(loose, &error) && error && strcmp(error, "the web view is not in a shown window") == 0,
          "a web view outside a shown window does not take the keyboard", error);
    free(error);
    gtk_widget_destroy(loose);
    g_object_unref(loose);

    GtkWidget *entry = gtk_entry_new();
    gtk_box_pack_start(GTK_BOX(box), entry, FALSE, FALSE, 0);
    gtk_widget_show(entry);
    gtk_widget_grab_focus(entry);
    main_sp_window_focus_workbench(window);
    check(focusOf(page) == GTK_WIDGET(page->view), "the workbench takes the keyboard from another widget", NULL);
    gtk_widget_grab_focus(entry);
    main_sp_window_modal_hold(window);
    main_sp_window_focus_workbench(window);
    check(focusOf(page) == entry, "a modal hold records the move of the keyboard and leaves the keyboard", NULL);
    main_sp_window_modal_hold_end(window);
    check(focusOf(page) == GTK_WIDGET(page->view), "the end of the modal hold runs the recorded move", NULL);
    check(type(page, "h"), "a key after the move is accepted", NULL);
    const char *moved = inputPageWait(page, "keydown", 8);
    check(inputRecordHas(moved, "\"key\":\"h\"") && inputRecordHas(moved, "\"focused\":true"),
          "the page of the workbench receives the key after the move", moved);

    // A move of the keyboard waits for the release of an open left press of a pointer, and the release runs it before its delivery
    // returns.
    int clicks = inputPageCount(page, "click");
    expected = answers + 1;
    injectPointer(window, strdup("main"), 50, 30, 1, 0, 0, 0, 1, 1);
    eventWait("the press on the page", answered, &expected);
    gtk_widget_grab_focus(entry);
    main_sp_window_focus_workbench(window);
    check(focusOf(page) == entry, "a move of the keyboard waits while a left press of a pointer is open", NULL);
    expected = answers + 1;
    injectPointer(window, strdup("main"), 50, 30, 3, 0, 0, 0, 1, 1);
    eventWait("the release on the page", answered, &expected);
    check(focusOf(page) == GTK_WIDGET(page->view), "the release of the press runs the move that waits", NULL);
    inputPageWait(page, "click", clicks + 1);
    check(inputPageCount(page, "click") == clicks + 1, "the press and its release make one click of the page", NULL);

    // A move waits for the release of a person's left press as well. The window holds the focus of the X server since the key of
    // the X server above, so the press belongs to the application.
    movePersonTo(display, page, 50, 30);
    XTestFakeButtonEvent(display, 1, True, CurrentTime);
    XSync(display, False);
    focusWait onPage = {page, GTK_WIDGET(page->view)};
    eventWait("the person's press gives the page the keyboard", focusIs, &onPage);
    gtk_widget_grab_focus(entry);
    main_sp_window_focus_workbench(window);
    check(focusOf(page) == entry, "a move of the keyboard waits while a person's left press is open", NULL);
    XTestFakeButtonEvent(display, 1, False, CurrentTime);
    XSync(display, False);
    eventWait("the release of the person's press runs the move that waits", focusIs, &onPage);
    inputPageWait(page, "click", clicks + 2);

    // A window without a main web view gives the keyboard to the first widget of its content that takes it.
    GtkWidget *plain = gtk_window_new(GTK_WINDOW_TOPLEVEL);
    GtkWidget *column = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    GtkWidget *label = gtk_label_new("label");
    GtkWidget *first = gtk_entry_new(), *second = gtk_entry_new();
    gtk_container_add(GTK_CONTAINER(plain), column);
    gtk_box_pack_start(GTK_BOX(column), label, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(column), first, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(column), second, FALSE, FALSE, 0);
    gtk_widget_show_all(plain);
    gtk_widget_grab_focus(second);
    main_sp_window_focus_workbench((uintptr_t)plain);
    check(gtk_window_get_focus(GTK_WINDOW(plain)) == first,
          "a window without a main web view gives the keyboard to the first widget that takes it", NULL);
    gtk_widget_destroy(plain);

    // The close of the window drops the keys that wait and records their number.
    main_sp_window_modal_hold(window);
    check(type(page, "i"), "a key that waits before the close is accepted", NULL);
    inputPageClose(page);
    const test_record *dropped = testRecordFind("native.keyboard.wait_dropped", "reason", "closed");
    check(dropped && json_object_get_int_member(dropped->object, "count") == 2,
          "the close of the window drops the keys and records their number", dropped ? dropped->fields : "no record");
    check(countRecords("native.input.held", "step", "dropped") == 2, "each dropped key records its drop", NULL);

    mainWindowEnd();
    return failures ? 1 : 0;
}
