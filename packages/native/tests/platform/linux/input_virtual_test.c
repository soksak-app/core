// A key that the library makes in the process makes its window the virtual key window of an application that the X server does not
// focus and reaches the focused element of the page as trusted key events with the key, the code and the text of a person's key;
// the end of the virtual key window takes the focus from the page (docs/spec/exposure.md#virtual-key-window).
#include "host_api_input.h"
#include "host_api_webview.h"
#include "input_virtual.h"
#include "support/event_wait.h"
#include "support/input_page.h"
#include "support/main_window.h"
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

// Presses and releases a key and waits until the page heard the release.
static int type(inputPage *page, const char *key, const char *text, unsigned modifiers) {
    int ups = inputPageCount(page, "keyup");
    int down = main_sp_input_key((uintptr_t)page->window, key, text, modifiers, true, NULL);
    int up = main_sp_input_key((uintptr_t)page->window, key, text, modifiers, false, NULL);
    if (down != SP_INPUT_DELIVERED) return down;
    if (up != SP_INPUT_DELIVERED) return up;
    inputPageWait(page, "keyup", ups + 1);
    return SP_INPUT_DELIVERED;
}

static char *fieldValue(inputPage *page) { return inputPageEvaluate(page, "return document.getElementById('field').value"); }

int main(int argc, char **argv) {
    inputPageStart(&argc, &argv);
    inputCallbacksInstall(delivered, NULL, NULL);
    inputPage *page = inputPageOpen(0, 0);
    char *failure = nativeWindowSetMainWebview((uintptr_t)page->window);
    free(failure);
    // A click in the text field gives it the focus of the document.
    int expected = answers + 2;
    injectPointer((uintptr_t)page->window, strdup("main"), 50, 215, 1, 0, 0, 0, 1, 1);
    injectPointer((uintptr_t)page->window, strdup("main"), 50, 215, 3, 0, 0, 0, 1, 1);
    eventWait("the click in the text field", answered, &expected);
    check(!gtk_window_is_active(page->window), "the window is not active before the first key", NULL);

    check(type(page, "a", NULL, 0) == SP_INPUT_DELIVERED, "a key of a character is delivered", NULL);
    const char *down = inputPageWait(page, "keydown", 1);
    check(inputRecordHas(down, "\"trusted\":true") && inputRecordHas(down, "\"key\":\"a\"") && inputRecordHas(down, "\"code\":\"KeyA\"")
          && inputRecordHas(down, "\"focused\":true"), "the focused page receives a trusted keydown with the key and its code", down);
    check(gtk_window_is_active(page->window) && sp_input_virtual_is(page->window),
          "the key makes the window the virtual key window", NULL);
    char *value = fieldValue(page);
    check(strcmp(value, "\"a\"") == 0, "the key types its character into the text field", value);
    g_free(value);

    check(type(page, "b", NULL, 1) == SP_INPUT_DELIVERED, "a key with Shift is delivered", NULL);
    const char *shifted = inputPageWait(page, "keydown", 2);
    check(inputRecordHas(shifted, "\"key\":\"B\"") && inputRecordHas(shifted, "\"shift\":true"),
          "Shift gives the key its upper case and the event its shift state", shifted);
    check(type(page, "a", "\xed\x95\x9c", 0) == SP_INPUT_DELIVERED, "a key with a stated text of one character is delivered", NULL);
    value = fieldValue(page);
    check(strcmp(value, "\"aB\xed\x95\x9c\"") == 0, "the key types its stated text", value);
    g_free(value);
    check(type(page, "Backspace", NULL, 0) == SP_INPUT_DELIVERED, "a named key is delivered", NULL);
    const char *named = inputPageWait(page, "keydown", 4);
    value = fieldValue(page);
    check(inputRecordHas(named, "\"key\":\"Backspace\"") && strcmp(value, "\"aB\"") == 0,
          "Backspace deletes the character before the caret", value);
    g_free(value);

    // Each refusal carries the reason that the library judged.
    const char *refusals[][3] = {
        {"Unknown", NULL, "unknown key name"},
        {"a", "ab", "a key types one character on linux; a longer text is a step of a composition (input.text)"},
        {"Enter", "x", "a named key types no stated text"},
    };
    for (size_t i = 0; i < sizeof refusals / sizeof refusals[0]; i++) {
        const char *reason = NULL;
        int result = main_sp_input_key((uintptr_t)page->window, refusals[i][0], refusals[i][1], 0, true, &reason);
        check(result == SP_INPUT_REJECTED && reason && strcmp(reason, refusals[i][2]) == 0, "a refused key carries its reason",
              reason ? reason : "no reason");
    }
    const char *delivered = NULL;
    int ups = inputPageCount(page, "keyup");
    check(main_sp_input_key((uintptr_t)page->window, "c", NULL, 0, true, &delivered) == SP_INPUT_DELIVERED && delivered
              && *delivered == 0, "a delivered key carries an empty reason", delivered ? delivered : "no reason");
    check(main_sp_input_key((uintptr_t)page->window, "c", NULL, 0, false, NULL) == SP_INPUT_DELIVERED, "its release is delivered", NULL);
    inputPageWait(page, "keyup", ups + 1);
    check(inputPageCount(page, "keydown") == 5, "a refused key reaches no page", NULL);

    main_sp_input_virtual_end("the check ends the virtual key window");
    const char *blur = inputPageWait(page, "blur", 1);
    check(inputRecordHas(blur, "\"focused\":false") && !gtk_window_is_active(page->window) && !sp_input_virtual_any(),
          "the end of the virtual key window takes the focus from the page", blur);
    check(strcmp(sp_input_virtual_end_reason(), "the check ends the virtual key window") == 0, "the end keeps the reason of its ender",
          sp_input_virtual_end_reason());

    inputPageClose(page);
    mainWindowEnd();
    return failures ? 1 : 0;
}
