// The web process extension of the library (web_process_extension.h): WebKitGTK loads it into each web process of a web context
// whose extension folder the library set. It answers the user message of a JavaScript garbage collection request of a page with
// a full collection of the heap of the web process and a reply of the same name, after the collection, and it reports the process
// id of the web process with the identifier of each page that the process creates and closes to the web context.
#include <string.h>
#include <unistd.h>
#include <webkit2/webkit-web-extension.h>

#include "../private/javascriptcore.h"
#include "../web_process_extension.h"

static gboolean messageReceived(WebKitWebPage *page, WebKitUserMessage *message, gpointer data) {
    (void)data;
    if (strcmp(webkit_user_message_get_name(message), SP_WEB_PROCESS_COLLECT_GARBAGE) != 0) return FALSE;
    // The pages of a web process share the one virtual machine of its main thread, so the context of the main frame names the
    // heap of every page of the process. WebKitGTK 4.1 gives the JSGlobalContextRef of a frame only through this deprecated
    // function; its successor returns a JSCContext, which has no public conversion to a JSContextRef.
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
    JSGlobalContextRef context = webkit_frame_get_javascript_global_context(webkit_web_page_get_main_frame(page));
#pragma GCC diagnostic pop
    JSSynchronousGarbageCollectForDebugging(context);
    webkit_user_message_send_reply(message, webkit_user_message_new(SP_WEB_PROCESS_COLLECT_GARBAGE, NULL));
    return TRUE;
}

// The page and the process of a page that the web process closes, which the extension reports when the page is finalized.
typedef struct {
    WebKitWebExtension *extension;
    guint64 page;
} pageRecord;

static void pageFinalized(gpointer data, GObject *page) {
    (void)page;
    pageRecord *record = data;
    webkit_web_extension_send_message_to_context(record->extension,
        webkit_user_message_new(SP_WEB_PROCESS_PAGE_ENDED, g_variant_new("(tu)", record->page, (guint32)getpid())), NULL, NULL,
        NULL);
    g_free(record);
}

static void pageCreated(WebKitWebExtension *extension, WebKitWebPage *page, gpointer data) {
    (void)data;
    g_signal_connect(page, "user-message-received", G_CALLBACK(messageReceived), NULL);
    // WebKitGTK 4.1 starts a web process in the process ID namespace of the UI process unless a framework enables its sandbox, so
    // getpid names the process as the UI process sees it. The message goes to the web context, because WebKit drops a message to
    // the web view from a page that is still provisional, as the page of a load in a new process is when it is created. The
    // message expects no reply.
    webkit_web_extension_send_message_to_context(extension,
        webkit_user_message_new(SP_WEB_PROCESS_IDENTITY, g_variant_new("(tu)", webkit_web_page_get_id(page), (guint32)getpid())),
        NULL, NULL, NULL);
    pageRecord *record = g_new(pageRecord, 1);
    *record = (pageRecord){extension, webkit_web_page_get_id(page)};
    g_object_weak_ref(G_OBJECT(page), pageFinalized, record);
}

G_MODULE_EXPORT void webkit_web_extension_initialize(WebKitWebExtension *extension) {
    g_signal_connect(extension, "page-created", G_CALLBACK(pageCreated), NULL);
}
