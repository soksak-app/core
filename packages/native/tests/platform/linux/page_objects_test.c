// The count of the objects of a page on Linux (webview_geometry.h, host_api_page_objects.h): the elements of the main document
// with the elements of every open shadow root in it, nested ones too, and the documents of the page, the document and its frames.
// The count of the page content world reads the page; the content world of document regions reads the same document. A web view
// that is no web view fails, and the host API answers through the diagnostic callback page_objects_counted.
#define _GNU_SOURCE
#include <stdio.h>
#include <string.h>
#include "host_api_page_objects.h"
#include "host_callbacks.h"
#include "support/event_wait.h"
#include "support/main_window.h"
#include "webview_geometry.h"

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_DIAGNOSTIC_CALLBACKS(UNUSED)

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// html, head and body, a div, an iframe, the script and a host div with an open shadow root of a b and a nested span host whose
// shadow root holds two elements: 11 elements and 2 documents.
static const char page[] =
    "<!doctype html><html><head></head><body><div></div><div id=host></div><iframe srcdoc='<p>frame</p>'></iframe><script>"
    "const outer = document.getElementById('host').attachShadow({mode: 'open'});"
    "outer.innerHTML = '<b></b><span id=inner></span>';"
    "outer.getElementById('inner').attachShadow({mode: 'open'}).innerHTML = '<i></i><u></u>';"
    "</script></body></html>";

typedef struct {
    int calls;
    long elements;
    long documents;
    char *error;
} counted;

static void done(void *context, long elements, long documents, const char *error) {
    counted *result = context;
    result->calls++;
    result->elements = elements;
    result->documents = documents;
    result->error = error ? g_strdup(error) : NULL;
}

static bool countedOnce(void *context) { return ((counted *)context)->calls > 0; }

static counted count(WebKitWebView *view, bool document) {
    counted result = {0};
    sp_webview_count_objects(view, document, done, &result);
    eventWait("the count of the page objects", countedOnce, &result);
    return result;
}

static uintptr_t hostContext;
static long hostElements = -1;
static long hostDocuments = -1;
static char *hostFailure;
static bool hostCounted;
static void pageCounted(uintptr_t context, long elements, long documents, char *failure) {
    hostContext = context;
    hostElements = elements;
    hostDocuments = documents;
    hostFailure = failure ? g_strdup(failure) : NULL;
    hostCounted = true;
}

static bool hostAnswered(void *unused) {
    (void)unused;
    return hostCounted;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    sp_host_diagnostic_callbacks diagnostics = {
#define UNUSED_ENTRY(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_DIAGNOSTIC_CALLBACKS(UNUSED_ENTRY)
    };
    diagnostics.page_objects_counted = pageCounted;
    check(sp_host_diagnostic_callbacks_install(&diagnostics) == NULL, "the diagnostic callback table installs");
    mainWindow window = mainWindowCreate(0, 0, 320, 240, page);
    mainWindowWaitLoaded(window);

    counted pageWorld = count(window.webview, false);
    printf("page content world: %ld elements, %ld documents, error %s\n", pageWorld.elements, pageWorld.documents,
        pageWorld.error ? pageWorld.error : "none");
    check(pageWorld.calls == 1 && pageWorld.error == NULL && pageWorld.elements == 11 && pageWorld.documents == 2,
        "the page content world counts the elements with those of the open shadow roots and the documents of the frames");
    counted documentWorld = count(window.webview, true);
    check(documentWorld.calls == 1 && documentWorld.error == NULL && documentWorld.elements == 11 && documentWorld.documents == 2,
        "the content world of document regions counts the same document");

    countPageObjects(window.webview, false, 53);
    eventWait("the answer of the host API", hostAnswered, NULL);
    check(hostContext == 53 && hostElements == 11 && hostDocuments == 2 && hostFailure == NULL,
        "countPageObjects answers its context with the counts");

    hostCounted = false;
    countPageObjects(window.window, false, 59);
    eventWait("the answer of the host API for no web view", hostAnswered, NULL);
    check(hostContext == 59 && hostElements == 0 && hostDocuments == 0 && hostFailure != NULL
            && strstr(hostFailure, "is no web view") != NULL,
        "a view that is no web view answers zero counts and the failure");
    mainWindowEnd();
    return failures ? 1 : 0;
}
