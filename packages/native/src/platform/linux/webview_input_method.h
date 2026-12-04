// The input method context of a WebKitGTK web view of the library (WebKitInputMethodContext). WebKitGTK gives each key of a web
// view to the WebKitInputMethodContext of the view and composes the text of the focused editable element from its preedit and
// commit signals. The library installs its own context on a web view at the first step of a composition that it gives the web
// view (sp_input_text of input_inject.h): the context passes keys, focus, the cursor area and the surrounding text to a
// GtkIMMulticontext of the input method of the system, as the default context of WebKitGTK does, and gives the web view the
// preedit and the commits of the system and the steps of the library in the order they come.
#pragma once

#include <webkit2/webkit2.h>

#include "input_inject.h"

// Gives one step of a composition to view, as the input method of the system gives it. Ranges count UTF-16 code units. A web
// view takes the caret of a marked text and no selected length, and a replacement range only inside the marked text: WebKitGTK
// composes from a preedit and its caret offset and replaces no range of the document at a commit. Returns SP_INPUT_REJECTED and
// sets *why to a static reason for a step that the web view refuses. Main thread.
sp_input_result sp_webview_input_text(WebKitWebView *view, sp_input_text_phase phase, const char *text, long selectionStart,
    long selectionLength, long replacementStart, long replacementLength, const char **why);
