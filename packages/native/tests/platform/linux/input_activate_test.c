// The activation of a window makes it the virtual key window of an application that the X server does not focus, and answers
// after its web views heard the active state, so the page is focused when the answer comes (docs/spec/exposure.md#methods).
#include "host_api_input.h"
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
static int lastResult = -1;
static uintptr_t lastHandle;
static void activated(uintptr_t context, int result, char *frontmost) {
    (void)frontmost;
    lastHandle = context;
    lastResult = result;
    answers++;
    eventWake();
}
static bool answered(void *count) { return answers >= *(int *)count; }

static int activate(inputPage *page, uintptr_t handle) {
    int expected = answers + 1;
    activateWindowAt((uintptr_t)page->window, 50, 30, handle);
    eventWait("the answer of the activation", answered, &expected);
    return lastResult;
}

int main(int argc, char **argv) {
    inputPageStart(&argc, &argv);
    inputCallbacksInstall(NULL, activated, NULL);
    inputPage *first = inputPageOpen(0, 0);
    inputPage *second = inputPageOpen(420, 0);
    char *before = inputPageEvaluate(first, "return document.hasFocus()");
    check(strcmp(before, "false") == 0 && !gtk_window_is_active(first->window),
          "a window that the X server does not focus is not active before the activation", before);
    g_free(before);

    check(activate(first, 11) == SP_ACTIVATE_DONE && lastHandle == 11, "the activation of a window answers done with its handle",
          NULL);
    char *focused = inputPageEvaluate(first, "return document.hasFocus()");
    check(strcmp(focused, "true") == 0, "the page of the window is focused when the activation answers", focused);
    g_free(focused);
    check(gtk_window_is_active(first->window) && sp_input_virtual_is(first->window) && !sp_input_virtual_real_active(),
          "the window is the virtual key window of an application that is not really active", NULL);
    const char *focus = inputPageWait(first, "focus", 1);
    check(inputRecordHas(focus, "\"trusted\":true"), "the page hears a trusted focus", focus);

    check(activate(second, 12) == SP_ACTIVATE_DONE, "the activation of a second window answers done", NULL);
    const char *blur = inputPageWait(first, "blur", 1);
    check(inputRecordHas(blur, "\"focused\":false") && !gtk_window_is_active(first->window) && sp_input_virtual_is(second->window),
          "the virtual key window moves to the second window, and the first page hears the blur", blur);

    sp_input_virtual_end("the check ends the virtual key window");
    inputPageWait(second, "blur", 1);
    check(!gtk_window_is_active(second->window) && !sp_input_virtual_any(), "the end of the virtual key window makes no window active",
          NULL);
    const char *reason = sp_input_virtual_end_reason();
    check(reason && strcmp(reason, "the check ends the virtual key window") == 0, "the end keeps the reason of its ender", reason);

    gtk_widget_hide(GTK_WIDGET(second->window));
    check(activate(second, 13) == SP_ACTIVATE_NOT_KEY, "a window that is not shown is refused", NULL);

    inputPageClose(second);
    inputPageClose(first);
    mainWindowEnd();
    return failures ? 1 : 0;
}
