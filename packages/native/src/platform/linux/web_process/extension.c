// The web process extension of the library (web_process_extension.h): WebKitGTK loads it into each web process of a web context
// whose extension folder the library set. It answers the user message of a JavaScript garbage collection request of a page with
// a full collection of the heap of the web process and a reply of the same name, after the collection.
#include <string.h>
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

static void pageCreated(WebKitWebExtension *extension, WebKitWebPage *page, gpointer data) {
    (void)extension;
    (void)data;
    g_signal_connect(page, "user-message-received", G_CALLBACK(messageReceived), NULL);
}

G_MODULE_EXPORT void webkit_web_extension_initialize(WebKitWebExtension *extension) {
    g_signal_connect(extension, "page-created", G_CALLBACK(pageCreated), NULL);
}
