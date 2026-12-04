// A window of a check of input: the window of a framework (main_window.h) whose web view shows a page that records the events it
// receives (docs/spec/verification.md). The page sends each record to the check as a script message the moment it records it, so
// a check waits for a record as an event and reads no state of the page by polling.
#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>
#include <webkit2/webkit2.h>

#include "host_callbacks.h"

typedef struct {
    GtkWindow *window;
    WebKitWebView *view;
    GPtrArray *records; // JSON texts of the records in their order: {type, trusted, x, y, button, buttons, detail, key, code,
                        // shift, scrollY, focused}
} inputPage;

// Starts the check as mainWindowStart does; the check ends with mainWindowEnd, which ends the processes of WebKit.
void inputPageStart(int *argc, char ***argv);

// Installs the native callback table with the given callbacks of input and functions that take their arguments for the others.
// Ends the check when the table does not install.
void inputCallbacksInstall(void (*delivered)(uintptr_t, int, sp_input_held *, uintptr_t), void (*activated)(uintptr_t, int, char *),
    void (*buttons)(uintptr_t, unsigned long long));

// Opens a shown window of width 400 and height 300 at the screen point (x, y) whose web view shows the recording page, and waits
// until the page loaded. The page is 3000 points high, has a text field `field` at (10, 200) of size 200 × 30 and a button-like
// element `target` at (10, 10) of size 100 × 50. The page prevents its context menu, so a press of the right button opens no
// menu that would take the release.
inputPage *inputPageOpen(int x, int y);

// Creates the window of inputPageOpen without showing it, so a check can compose it first, as foreignContainer of
// foreign_window.h does, and then waits with inputPageWaitLoaded.
inputPage *inputPageCreate(int x, int y);

// Waits until the page of page loaded.
void inputPageWaitLoaded(inputPage *page);

// Waits until the page recorded count records of type, and returns the last of them (owned by the page).
const char *inputPageWait(inputPage *page, const char *type, int count);

// The number of records of type.
int inputPageCount(inputPage *page, const char *type);

// Whether the JSON text of a record holds the member text, such as "\"trusted\":true".
bool inputRecordHas(const char *record, const char *text);

// Runs script as the body of an asynchronous function in the page and returns the value that it returns, after a promise
// settled, as JSON, which the caller frees with g_free. Waits for the answer.
char *inputPageEvaluate(inputPage *page, const char *script);

// Destroys the window and waits until its web view was destroyed, which ends the presses and the waits of its input.
void inputPageClose(inputPage *page);

// Frees page, whose window was destroyed by another function, such as foreignContainerEnd of foreign_window.h.
void inputPageForget(inputPage *page);
