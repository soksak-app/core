// The document regions of the surfaces on Linux (document_view.h, docs/spec/native-surfaces.md#document-regions). A region is a
// WebKitWebView in the native plane of a surface host. The web views of one store directory share a WebKitWebContext whose
// WebKitWebsiteDataManager keeps its site data in that directory, and the context serves the soksak scheme of the plugin files
// (document_scheme.c). The state is read from the properties and the load signals of the web view and from the messages of the
// scripts of the region, which run in the script world of the host, so the scripts of the page do not reach their handlers. A view
// (docs/spec/native-surfaces.md#view-surfaces) is a web view of the same kind in the surface host below the native plane, whose
// channel script and sok-view handler belong to the page world; a view that shares its process is created with the related view
// of an open view of its plugin.
#include "document_region_linux.h"

#include <errno.h>
#include <limits.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "application_log.h"
#include "process_exit.h"
#include "surface_layout_linux.h"
#include "webview_geometry.h"
#include "webview_input.h"
#include "webview_paint.h"
#include "window_keyboard.h"

// The script world of the host in a document.
const char *const sp_document_world = "soksak-document";

// The script message handler of the scroll position, in the script world of the host.
static const char scrollMessage[] = "soksakDocumentScroll";
static const char scrollScript[] = "(() => {"
    "const post = () => window.webkit.messageHandlers.soksakDocumentScroll.postMessage({ x: window.scrollX, y: window.scrollY });"
    "addEventListener('scroll', post, { capture: true, passive: true });"
    "addEventListener('load', post);"
    "post();"
    "})();";

// The key of the record of a region on its web view.
static const char *const regionKey = "soksak-document-region";

// The open regions, so a call with the handle of a closed region is refused instead of reading freed memory.
static GHashTable *openRegions;

// One web context per store directory, by the canonical directory. Two contexts of one directory would write the same files
// separately, so the documents of one directory share one context. A store stays until sp_document_store_close ends it.
static GHashTable *stores;

// The stores that sp_document_store_close is ending, by the canonical directory: the end of each (storeEnd). A store that is ending
// creates no document and refuses a second end.
static GHashTable *endingStores;

// The cause of the last failed creation, and the cause that the next creation fails with (sp_document_fail_creation_for_test).
static char *creationFailure;
static char *injectedFailure;

static void setCreationFailure(char *cause) {
    g_free(creationFailure);
    creationFailure = cause;
}

void sp_document_fail_creation_for_test(const char *cause) {
    g_free(injectedFailure);
    injectedFailure = g_strdup(cause);
}

const char *sp_document_last_error(void) { return creationFailure ? creationFailure : ""; }

sp_document_region *sp_document_region_of(void *handle, const char *operation) {
    sp_document_region *region = openRegions && g_hash_table_contains(openRegions, handle)
        ? g_object_get_data(G_OBJECT(handle), regionKey) : NULL;
    if (!region) {
        char *text = g_strdup_printf("%s names no open document region", operation);
        sp_log_error("document view", text);
        g_free(text);
    }
    return region;
}

sp_document_region *sp_document_region_of_view(WebKitWebView *view) {
    sp_document_region *region = g_object_get_data(G_OBJECT(view), regionKey);
    return region && !region->closed ? region : NULL;
}

// The key of a store: the directory with its parent resolved, so every spelling of one folder has one key. The parent resolves
// before the folder exists, so the key is the same before the folder is made and after. NULL when the path is not absolute or its
// parent does not exist.
static char *canonicalDirectory(const char *path) {
    if (!path || !g_path_is_absolute(path)) return NULL;
    char *parent = g_path_get_dirname(path);
    char *name = g_path_get_basename(path);
    char resolved[PATH_MAX];
    char *key = realpath(parent, resolved) ? g_build_filename(resolved, name, NULL) : NULL;
    g_free(parent);
    g_free(name);
    return key;
}

// The cookie database of the store of directory, a canonical directory.
static char *cookieDatabase(const char *directory) { return g_build_filename(directory, "cookies.sqlite", NULL); }

// The web context of the store directory, made with its website data manager at the first use. The data manager keeps the site
// data, local storage and the databases in the directory and its caches in the folder cache inside it, and the cookie manager
// keeps the cookies in cookies.sqlite of the directory, because WebKitGTK keeps cookies in memory unless a file is set.
static WebKitWebContext *storeContext(const char *path) {
    char *directory = canonicalDirectory(path);
    if (!directory) {
        setCreationFailure(g_strdup_printf("the data store directory %s is not an absolute path with an existing parent", path));
        return NULL;
    }
    if (endingStores && g_hash_table_contains(endingStores, directory)) {
        setCreationFailure(g_strdup_printf("the data store of the directory %s is ending", directory));
        g_free(directory);
        return NULL;
    }
    if (!stores) stores = g_hash_table_new_full(g_str_hash, g_str_equal, g_free, g_object_unref);
    WebKitWebContext *context = g_hash_table_lookup(stores, directory);
    if (context) {
        g_free(directory);
        return context;
    }
    if (g_mkdir_with_parents(directory, 0700) != 0) {
        setCreationFailure(g_strdup_printf("cannot create the data store directory %s: %s", directory, g_strerror(errno)));
        g_free(directory);
        return NULL;
    }
    char *cache = g_build_filename(directory, "cache", NULL);
    WebKitWebsiteDataManager *manager =
        webkit_website_data_manager_new("base-data-directory", directory, "base-cache-directory", cache, NULL);
    g_free(cache);
    context = webkit_web_context_new_with_website_data_manager(manager);
    char *cookies = cookieDatabase(directory);
    webkit_cookie_manager_set_persistent_storage(webkit_website_data_manager_get_cookie_manager(manager), cookies,
        WEBKIT_COOKIE_PERSISTENT_STORAGE_SQLITE);
    g_free(cookies);
    g_object_unref(manager);
    sp_document_scheme_register(context);
    g_hash_table_insert(stores, directory, context);
    return context;
}

// Whether the address is one that a region opens: http, https, file and soksak addresses, and about:blank.
bool sp_document_web_address(const char *address) {
    if (!address) return false;
    if (strcmp(address, "about:blank") == 0) return true;
    GUri *uri = g_uri_parse(address, G_URI_FLAGS_NONE, NULL);
    if (!uri) return false;
    const char *scheme = g_uri_get_scheme(uri);
    bool web = g_ascii_strcasecmp(scheme, "http") == 0 || g_ascii_strcasecmp(scheme, "https") == 0 ||
        g_ascii_strcasecmp(scheme, "file") == 0 || g_ascii_strcasecmp(scheme, sp_document_scheme) == 0;
    g_uri_unref(uri);
    return web;
}

static void deliver(sp_document_region *region);

static gboolean deliverReport(gpointer data) {
    sp_document_region *region = data;
    region->report = 0;
    deliver(region);
    return G_SOURCE_REMOVE;
}

static void endHeldCloses(void);

// Combines the changes of one turn of the main context into one report. Every change of the load state of a document is reported,
// so the report also ends the held closes that no load holds any more.
void sp_document_report(sp_document_region *region) {
    endHeldCloses();
    if (region->closed || region->report) return;
    region->report = g_idle_add(deliverReport, region);
}

static void addHistoryEntry(JsonBuilder *builder, WebKitBackForwardListItem *item) {
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "url");
    json_builder_add_string_value(builder, item ? webkit_back_forward_list_item_get_uri(item) : "");
    json_builder_set_member_name(builder, "title");
    const char *title = item ? webkit_back_forward_list_item_get_title(item) : NULL;
    json_builder_add_string_value(builder, title ? title : "");
    json_builder_end_object(builder);
}

// The session history: the entries from the oldest to the newest and the position of the current entry, or no entry and -1 before
// the first load.
static void addHistory(JsonBuilder *builder, WebKitWebView *view) {
    WebKitBackForwardList *list = webkit_web_view_get_back_forward_list(view);
    WebKitBackForwardListItem *current = webkit_back_forward_list_get_current_item(list);
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "entries");
    json_builder_begin_array(builder);
    gint64 index = -1;
    if (current) {
        GList *back = webkit_back_forward_list_get_back_list(list);
        GList *forward = webkit_back_forward_list_get_forward_list(list);
        int backs = (int)g_list_length(back), forwards = (int)g_list_length(forward);
        g_list_free(back);
        g_list_free(forward);
        for (int offset = -backs; offset <= forwards; offset++)
            addHistoryEntry(builder, webkit_back_forward_list_get_nth_item(list, offset));
        index = backs;
    }
    json_builder_end_array(builder);
    json_builder_set_member_name(builder, "index");
    json_builder_add_int_value(builder, index);
    json_builder_end_object(builder);
}

static void deliver(sp_document_region *region) {
    if (region->closed) return;
    WebKitWebView *view = region->view;
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "url");
    const char *uri = webkit_web_view_get_uri(view);
    json_builder_add_string_value(builder, uri ? uri : "");
    json_builder_set_member_name(builder, "title");
    const char *title = webkit_web_view_get_title(view);
    json_builder_add_string_value(builder, title ? title : "");
    json_builder_set_member_name(builder, "loading");
    json_builder_add_boolean_value(builder, webkit_web_view_is_loading(view) || region->requested);
    json_builder_set_member_name(builder, "progress");
    json_builder_add_double_value(builder, webkit_web_view_get_estimated_load_progress(view));
    json_builder_set_member_name(builder, "canGoBack");
    json_builder_add_boolean_value(builder, webkit_web_view_can_go_back(view));
    json_builder_set_member_name(builder, "canGoForward");
    json_builder_add_boolean_value(builder, webkit_web_view_can_go_forward(view));
    json_builder_set_member_name(builder, "error");
    if (region->failure) json_builder_add_string_value(builder, region->failure);
    else json_builder_add_null_value(builder);
    json_builder_set_member_name(builder, "scroll");
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "x");
    json_builder_add_double_value(builder, region->scrollX);
    json_builder_set_member_name(builder, "y");
    json_builder_add_double_value(builder, region->scrollY);
    json_builder_end_object(builder);
    json_builder_set_member_name(builder, "history");
    addHistory(builder, view);
    json_builder_set_member_name(builder, "link");
    json_builder_add_string_value(builder, region->link ? region->link : "");
    json_builder_set_member_name(builder, "navigations");
    json_builder_add_int_value(builder, region->navigations);
    json_builder_end_object(builder);
    char *text = sp_document_json_text(builder);
    g_object_unref(builder);
    region->changed(region->context, text);
    g_free(text);
}

char *sp_document_json_text(JsonBuilder *builder) {
    JsonNode *root = json_builder_get_root(builder);
    char *text = json_to_string(root, FALSE);
    json_node_unref(root);
    return text;
}

// A navigation that the host requests is counted when it is requested and reported as loading until it ends, because the web view
// reports no load until the navigation starts. The start of the requested navigation is then not counted again.
static void request(sp_document_region *region) {
    region->navigations++;
    region->requested = true;
    region->requestCounted = true;
    sp_document_report(region);
}

static void loadChanged(WebKitWebView *view, WebKitLoadEvent event, gpointer data) {
    (void)view;
    sp_document_region *region = data;
    switch (event) {
    case WEBKIT_LOAD_STARTED:
        // A view keeps its first document: the main page holds the registrations of that document under the source generation of
        // the view, and a replacement document would register them again under the same generation
        // (docs/spec/native-surfaces.md#view-surfaces). WebKitGTK names no frame in a navigation decision, so the view refuses at
        // the start of the provisional load of its main frame, which the load-changed signal reports alone; a navigation to a
        // fragment of the document starts no load. The stop cancels the provisional load before it commits, because the web process
        // asks this process for the document of the soksak scheme only after it reported the start.
        if (region->isView && region->viewCommitted) {
            const char *target = webkit_web_view_get_uri(region->view);
            g_free(region->failure);
            region->failure =
                g_strdup_printf("a view keeps its first document: navigation to %s refused", target ? target : "(no address)");
            sp_log_error("document view", region->failure);
            region->requested = false;
            region->requestCounted = false;
            webkit_web_view_stop_loading(region->view);
            break;
        }
        if (!region->requestCounted) region->navigations++;
        region->requestCounted = false;
        g_clear_pointer(&region->failure, g_free);
        break;
    case WEBKIT_LOAD_COMMITTED:
        g_free(region->committed);
        region->committed = g_strdup(webkit_web_view_get_uri(region->view));
        if (region->isView) region->viewCommitted = true;
        region->pageCodeStarted = false;
        sp_document_committed(region);
        break;
    case WEBKIT_LOAD_FINISHED:
        region->requested = false;
        break;
    case WEBKIT_LOAD_REDIRECTED:
        break;
    }
    sp_document_report(region);
}

// A failed load sets the error of the state. A navigation that a later navigation cancelled is no failure. The handler stops the
// default handler, which would load an error page of WebKit into the region.
static gboolean loadFailed(WebKitWebView *view, WebKitLoadEvent event, char *uri, GError *error, gpointer data) {
    (void)view;
    (void)event;
    sp_document_region *region = data;
    region->requested = false;
    region->requestCounted = false;
    if (g_error_matches(error, WEBKIT_NETWORK_ERROR, WEBKIT_NETWORK_ERROR_CANCELLED)) {
        sp_document_report(region);
        return TRUE;
    }
    g_free(region->failure);
    region->failure = g_strdup(error->message);
    char *text = g_strdup_printf("navigation failed: %s (%s %d) %s", error->message, g_quark_to_string(error->domain), error->code,
        uri ? uri : "(no address)");
    sp_log_info("document view", text);
    g_free(text);
    sp_document_report(region);
    return TRUE;
}

static void stateChanged(GObject *object, GParamSpec *property, gpointer data) {
    (void)object;
    (void)property;
    sp_document_report(data);
}

static void historyChanged(WebKitBackForwardList *list, WebKitBackForwardListItem *added, gpointer removed, gpointer data) {
    (void)list;
    (void)added;
    (void)removed;
    sp_document_report(data);
}

// A region opens web, file and plugin addresses only, and a navigation that asks for a new window opens in the region itself.
static gboolean decidePolicy(WebKitWebView *view, WebKitPolicyDecision *decision, WebKitPolicyDecisionType type, gpointer data) {
    (void)view;
    sp_document_region *region = data;
    if (type == WEBKIT_POLICY_DECISION_TYPE_RESPONSE) return FALSE;
    WebKitNavigationAction *action =
        webkit_navigation_policy_decision_get_navigation_action(WEBKIT_NAVIGATION_POLICY_DECISION(decision));
    const char *uri = webkit_uri_request_get_uri(webkit_navigation_action_get_request(action));
    if (!sp_document_web_address(uri)) {
        g_free(region->failure);
        region->failure = g_strdup_printf("%s is not a web address", uri);
        char *text = g_strdup_printf("navigation refused: %s", region->failure);
        sp_log_info("document view", text);
        g_free(text);
        if (type == WEBKIT_POLICY_DECISION_TYPE_NAVIGATION_ACTION) {
            region->requested = false;
            region->requestCounted = false;
        }
        sp_document_report(region);
        webkit_policy_decision_ignore(decision);
        return TRUE;
    }
    if (type == WEBKIT_POLICY_DECISION_TYPE_NEW_WINDOW_ACTION) {
        webkit_policy_decision_ignore(decision);
        webkit_web_view_load_request(region->view, webkit_navigation_action_get_request(action));
        request(region);
        return TRUE;
    }
    return FALSE;
}

// The script message of the scroll position: {x, y}.
static void scrolled(WebKitUserContentManager *manager, WebKitJavascriptResult *result, gpointer data) {
    (void)manager;
    sp_document_region *region = data;
    JSCValue *value = webkit_javascript_result_get_js_value(result);
    if (!jsc_value_is_object(value)) return;
    JSCValue *x = jsc_value_object_get_property(value, "x"), *y = jsc_value_object_get_property(value, "y");
    if (jsc_value_is_number(x) && jsc_value_is_number(y)) {
        double left = jsc_value_to_double(x), top = jsc_value_to_double(y);
        if (left != region->scrollX || top != region->scrollY) {
            region->scrollX = left;
            region->scrollY = top;
            sp_document_report(region);
        }
    }
    g_object_unref(x);
    g_object_unref(y);
}

// Places the region at its insets in the native plane, and a view at its insets in its surface host, whose size is that of the
// plane: the left and top insets are rounded to the logical pixels of GTK, which
// places a widget only at a whole logical pixel, and the region takes the whole pixels inside its insets. A region of no pixel, or
// one that the page hides, is hidden, so WebKit makes its document hidden. The page of a surface is the main page, whose CSS pixel is
// a logical pixel of the composition (webview_geometry.h).
static void applyInsets(sp_document_region *region) {
    if (!region->placed || !region->plane) return;
    int width = 0, height = 0;
    gtk_widget_get_size_request(region->plane, &width, &height);
    double regionWidth = floor(width - region->left - region->right), regionHeight = floor(height - region->top - region->bottom);
    int x = (int)lround(region->left), y = (int)lround(region->top);
    gtk_fixed_move(GTK_FIXED(region->parent), GTK_WIDGET(region->view), x, y);
    gtk_widget_set_size_request(GTK_WIDGET(region->view), (int)fmax(regionWidth, 1), (int)fmax(regionHeight, 1));
    gtk_widget_set_visible(GTK_WIDGET(region->view), region->wanted && regionWidth >= 1 && regionHeight >= 1);
}

static void planeResized(GObject *plane, GParamSpec *property, gpointer data) {
    (void)plane;
    (void)property;
    applyInsets(data);
}

static void *creationFails(char *cause) {
    setCreationFailure(cause);
    return NULL;
}

// The script message handler of the view channel (docs/spec/native-surfaces.md#view-surfaces). It belongs to the page world, where
// the channel script runs, so the page posts to it.
static const char viewMessageName[] = "sok-view";

// The first number of value that the JSON writer of JavaScriptCore writes as null, NaN, Infinity or -Infinity, as "<path> is
// <number>" with its path from the root named path, or NULL when value holds none (docs/spec/native-surfaces.md#view-surfaces, view
// channel item 8). The caller wrote value as JSON before, so value holds no cycle; the walk reads the items of an array and the
// enumerable properties of another object, as the JSON writer does.
static char *nonFiniteNumber(JSCValue *value, const char *path) {
    if (jsc_value_is_number(value)) {
        double number = jsc_value_to_double(value);
        if (isnan(number)) return g_strdup_printf("%s is NaN", path);
        if (isinf(number)) return g_strdup_printf("%s is %s", path, number > 0 ? "Infinity" : "-Infinity");
        return NULL;
    }
    if (!jsc_value_is_object(value) || jsc_value_is_function(value)) return NULL;
    char *found = NULL;
    if (jsc_value_is_array(value)) {
        JSCValue *length = jsc_value_object_get_property(value, "length");
        // default: an array always has a numeric length; another value reads as no items.
        guint count = jsc_value_is_number(length) ? (guint)jsc_value_to_double(length) : 0;
        g_object_unref(length);
        for (guint index = 0; index < count && !found; index++) {
            JSCValue *item = jsc_value_object_get_property_at_index(value, index);
            char *child = g_strdup_printf("%s[%u]", path, index);
            found = nonFiniteNumber(item, child);
            g_free(child);
            g_object_unref(item);
        }
        return found;
    }
    char **names = jsc_value_object_enumerate_properties(value);
    for (char **name = names; name && *name && !found; name++) {
        JSCValue *item = jsc_value_object_get_property(value, *name);
        char *child = g_strdup_printf("%s.%s", path, *name);
        found = nonFiniteNumber(item, child);
        g_free(child);
        g_object_unref(item);
    }
    g_strfreev(names);
    return found;
}

// Whether the member name of the object value is an integer of a JSON message, which *number receives: a number without a fraction
// that a double holds exactly, as the ids of the view channel are. JavaScriptCore keeps a boolean apart from a number.
static bool messageInteger(JSCValue *value, const char *name, double *number) {
    JSCValue *member = jsc_value_object_get_property(value, name);
    bool integer = jsc_value_is_number(member);
    if (integer) {
        *number = jsc_value_to_double(member);
        integer = isfinite(*number) && *number == floor(*number) && fabs(*number) <= 9007199254740991.0;
    }
    g_object_unref(member);
    return integer;
}

// Whether the member name of the object value is the number 1, or a string when string is true.
static bool messageMember(JSCValue *value, const char *name, bool string) {
    JSCValue *member = jsc_value_object_get_property(value, name);
    bool matches = string ? jsc_value_is_string(member) : jsc_value_is_number(member) && jsc_value_to_double(member) == 1;
    g_object_unref(member);
    return matches;
}

// The JSON text of the node that builder built, which the caller releases with g_free; the builder is released.
static char *builtText(JsonBuilder *builder) {
    JsonNode *root = json_builder_get_root(builder);
    char *text = json_to_string(root, FALSE);
    json_node_unref(root);
    g_object_unref(builder);
    return text;
}

// The JSON text of {sok: 1, <idName>: id, error: {code, message}}, inside {"message": ...} when wrapped is true.
static char *errorAnswer(const char *idName, double id, int code, const char *message, bool wrapped) {
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    if (wrapped) {
        json_builder_set_member_name(builder, "message");
        json_builder_begin_object(builder);
    }
    json_builder_set_member_name(builder, "sok");
    json_builder_add_int_value(builder, 1);
    json_builder_set_member_name(builder, idName);
    json_builder_add_int_value(builder, (gint64)id);
    json_builder_set_member_name(builder, "error");
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "code");
    json_builder_add_int_value(builder, code);
    json_builder_set_member_name(builder, "message");
    json_builder_add_string_value(builder, message);
    json_builder_end_object(builder);
    if (wrapped) json_builder_end_object(builder);
    json_builder_end_object(builder);
    return builtText(builder);
}

// The JSON text of {"error": reason}.
static char *errorObject(const char *reason) {
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "error");
    json_builder_add_string_value(builder, reason);
    json_builder_end_object(builder);
    return builtText(builder);
}

// Writes the error of an answer of a refused call that the page world did not take; data is the description of the answer.
static void refusedCallAnswered(GObject *source, GAsyncResult *result, gpointer data) {
    GError *error = NULL;
    JSCValue *value = webkit_web_view_call_async_javascript_function_finish(WEBKIT_WEB_VIEW(source), result, &error);
    if (value) g_object_unref(value);
    if (error) {
        char *text = g_strdup_printf("%s was not posted: %s", (const char *)data, error->message);
        sp_log_error("document view", text);
        g_free(text);
        g_error_free(error);
    }
    g_free(data);
}

// The text that the receiver of the view takes for a message that holds a number JSON writes as null, found, which names its path
// (docs/spec/native-surfaces.md#view-surfaces, view channel item 8), as on darwin: a call request {sok: 1, id, command} is answered
// in the page world as the host posts its messages, so the call ends; a reply {sok: 1, reply, ...} is passed on as the error of the
// reply, so the request of the page ends, and its reason is written here, because the host receives no error for it; any other
// message is {"error": reason}, where the reason names the view.
static char *refusedViewMessage(sp_document_region *region, JSCValue *value, const char *found) {
    char *reason = g_strdup_printf("the view channel message is not JSON: %s", found);
    const char *address = webkit_web_view_get_uri(region->view);
    // default: a view without a plugin or an address is named by what it has.
    char *named = g_strdup_printf("view %s %s: %s", region->plugin ? region->plugin : "(no plugin)", address ? address : "(no address)",
        reason);
    bool envelope = jsc_value_is_object(value) && messageMember(value, "sok", false);
    double call = 0, reply = 0;
    bool isReply = envelope && messageInteger(value, "reply", &reply);
    if (envelope && messageInteger(value, "id", &call) && messageMember(value, "command", true)) {
        char *answer = errorAnswer("id", call, -32602, named, false);
        GVariantDict arguments;
        g_variant_dict_init(&arguments, NULL);
        g_variant_dict_insert(&arguments, "text", "s", answer);
        char *what = g_strdup_printf("view %s: the answer of refused call %.0f", region->plugin ? region->plugin : "(no plugin)", call);
        webkit_web_view_call_async_javascript_function(region->view, "window.postMessage(JSON.parse(text), location.origin);", -1,
            g_variant_dict_end(&arguments), NULL, NULL, NULL, refusedCallAnswered, what);
        g_free(answer);
    } else if (isReply) {
        sp_log_error("document view", named);
    }
    char *text = isReply ? errorAnswer("reply", reply, -32000, reason, true) : errorObject(named);
    g_free(named);
    g_free(reason);
    return text;
}

// A message of the sok-view handler of a view: the receiver takes {"message": <value>}, or {"error": <reason>} for a value that is not
// JSON. A script message of WebKitGTK names no frame, so the view takes each message as a message of its main frame
// (docs/spec/hosts.md#linux-state). A page names no cause for a file that failed to load, so a view.error report of such a file also
// writes the outcome of each request of the page.
static void viewMessaged(WebKitUserContentManager *manager, WebKitJavascriptResult *result, gpointer data) {
    (void)manager;
    sp_document_region *region = data;
    JSCValue *value = webkit_javascript_result_get_js_value(result);
    char *eventText = NULL;
    if (jsc_value_is_object(value)) {
        JSCValue *event = jsc_value_object_get_property(value, "event");
        JSCValue *reason = jsc_value_object_get_property(value, "reason");
        eventText = jsc_value_is_string(event) ? jsc_value_to_string(event) : NULL;
        char *reasonText = jsc_value_is_string(reason) ? jsc_value_to_string(reason) : NULL;
        if (g_strcmp0(eventText, "view.error") == 0 && reasonText && g_str_has_suffix(reasonText, " failed to load")) {
            char *requests = sp_document_describe_outcomes(region);
            char *text = g_strdup_printf("%s: requests of the page: %s", reasonText, requests);
            sp_log_error("document view", text);
            g_free(text);
            g_free(requests);
        }
        g_free(reasonText);
        g_object_unref(event);
        g_object_unref(reason);
    }
    // The channel script sends view.ready before the page code runs, so the first other message tells that the code of the page
    // runs and its module graph no longer waits for a load of another page of its process.
    if (!region->pageCodeStarted && g_strcmp0(eventText, "view.ready") != 0) {
        region->pageCodeStarted = true;
        endHeldCloses();
    }
    g_free(eventText);
    char *json = jsc_value_to_json(value, 0);
    JSCContext *context = jsc_value_get_context(value);
    if (jsc_context_get_exception(context)) jsc_context_clear_exception(context);
    // The JSON writer of JavaScriptCore writes NaN, Infinity and -Infinity as null, so a text with null is read for such a number
    // before the message passes on; a getter that the walk runs may throw, and the exception is not the page's.
    char *found = json && strstr(json, "null") ? nonFiniteNumber(value, "message") : NULL;
    if (jsc_context_get_exception(context)) jsc_context_clear_exception(context);
    char *text = found ? refusedViewMessage(region, value, found)
        : json ? g_strdup_printf("{\"message\":%s}", json) : g_strdup("{\"error\":\"the view channel message is not JSON\"}");
    g_free(found);
    g_free(json);
    if (region->viewMessage) region->viewMessage(region->viewMessageContext, text);
    else sp_log_error("document view", "view channel message without a receiver");
    g_free(text);
}

// The WebContent process of the document ended. The web view stays without a document, and the state reports the failure to the
// page that owns the region; a view then calls its ended receiver, before the host closes it (docs/spec/plugin-processes.md, rule 5).
static void processTerminated(WebKitWebView *view, WebKitWebProcessTerminationReason reason, gpointer data) {
    (void)reason;
    sp_document_region *region = data;
    const char *address = webkit_web_view_get_uri(view);
    char *text = g_strdup_printf("web content process terminated: %s", address ? address : "(no address)");
    sp_log_error("document view", text);
    g_free(text);
    g_clear_pointer(&region->committed, g_free);
    g_free(region->failure);
    region->failure = g_strdup("the web content process ended");
    region->requested = false;
    region->requestCounted = false;
    sp_document_report(region);
    if (region->viewEnded) region->viewEnded(region->viewEndedContext);
}

// WebKit reports that the WebContent process of the document stopped answering its responsiveness check, or answers again. The
// notice ends neither the view nor its calls; the host records it (docs/spec/plugin-processes.md, rule 6).
static void responsivenessChanged(GObject *object, GParamSpec *property, gpointer data) {
    (void)property;
    sp_document_region *region = data;
    if (region->viewResponsiveness)
        region->viewResponsiveness(region->viewResponsivenessContext,
            webkit_web_view_get_is_web_process_responsive(WEBKIT_WEB_VIEW(object)));
}

// The open view of plugin in the web context web whose WebContent process a new sharing view uses: a view that shares its process when
// there is one, otherwise any open view of the plugin, so a view opened after the setting changed joins the views already open; NULL
// when the plugin has no open view (docs/spec/plugin-processes.md#view-processes).
static WebKitWebView *sharingView(const char *plugin, WebKitWebContext *web) {
    if (!openRegions) return NULL;
    WebKitWebView *found = NULL;
    GHashTableIter iterator;
    gpointer key;
    g_hash_table_iter_init(&iterator, openRegions);
    while (g_hash_table_iter_next(&iterator, &key, NULL)) {
        sp_document_region *open = sp_document_region_of_view(key);
        if (!open || !open->isView || strcmp(open->plugin, plugin) != 0 || webkit_web_view_get_context(key) != web) continue;
        if (open->sharesProcess) return key;
        if (!found) found = key;
    }
    return found;
}

// Ends the observation of the plane by the region. The plane of a view is a sibling of the web view in the surface host, so the
// destroy of the host can destroy and free the plane before the web view, whose destroy ends the document: the observation ends at
// the destroy of the plane, while the plane still holds its handlers, or at the end of the document, whichever comes first.
static void endPlaneObservation(sp_document_region *region) {
    if (!region->planeDestroy) return;
    g_signal_handler_disconnect(region->plane, region->planeWidth);
    g_signal_handler_disconnect(region->plane, region->planeHeight);
    g_signal_handler_disconnect(region->plane, region->planeDestroy);
    region->planeWidth = region->planeHeight = region->planeDestroy = 0;
}

static void planeDestroyed(GtkWidget *plane, gpointer data) {
    (void)plane;
    sp_document_region *region = data;
    endPlaneObservation(region);
    region->plane = NULL;
}

// Ends the document of a region: it leaves the open documents, reports nothing after it, receives no message of its page and no
// signal of its web view, and releases its binary ids, so no record of an open document keeps a web view that ended.
static void endDocument(sp_document_region *region) {
    region->closed = true;
    g_hash_table_remove(openRegions, region->view);
    if (region->report) g_source_remove(region->report);
    region->report = 0;
    endPlaneObservation(region);
    g_signal_handlers_disconnect_by_data(region->manager, region);
    g_signal_handlers_disconnect_by_data(webkit_web_view_get_back_forward_list(region->view), region);
    g_signal_handlers_disconnect_by_data(region->view, region);
    sp_document_binary_release(region);
}

// The closed views whose page stays until no view that shares their WebContent process loads (sp_document_close). The array holds a
// reference to each web view, which is out of its surface host.
static GPtrArray *heldCloses;

// Whether an open view that shares the WebContent process of the closing view loads its page. Views share a process when both were
// created with sharesProcess for the same plugin and web context (sharingView).
static bool loadsBesideClosing(sp_document_region *closing) {
    if (!closing->sharesProcess || !openRegions) return false; // silent: a view with its own process gives no other view its loads
    GHashTableIter iterator;
    gpointer key;
    g_hash_table_iter_init(&iterator, openRegions);
    while (g_hash_table_iter_next(&iterator, &key, NULL)) {
        sp_document_region *open = sp_document_region_of_view(key);
        if (!open || open == closing || !open->isView || !open->sharesProcess || strcmp(open->plugin, closing->plugin) != 0 ||
            webkit_web_view_get_context(key) != webkit_web_view_get_context(closing->view))
            continue;
        // WebKit ends the load of a page while its module graph still waits for a module load that another page of the process
        // runs, so a page whose code has not started counts as a page that loads.
        if (webkit_web_view_is_loading(key) || open->requested || !open->pageCodeStarted) return true;
    }
    return false; // silent: no view of the process loads, so the close stops the view at once
}

static void writeHeldClose(sp_document_region *region, const char *what) {
    const char *address = webkit_web_view_get_uri(region->view);
    char *text = g_strdup_printf("%s page %s: %s", region->plugin, address ? address : "(no page)", what);
    sp_log_info("document view", text);
    g_free(text);
}

// Ends the held closes whose process has no view that loads: each page stops and its web view is destroyed and released. The change
// of the load state of a view, the first message of its page code and the close of a view call it, because each can end the loads
// of a process.
static void endHeldCloses(void) {
    if (!heldCloses) return;
    for (guint at = 0; at < heldCloses->len;) {
        WebKitWebView *view = g_ptr_array_index(heldCloses, at);
        sp_document_region *region = g_object_get_data(G_OBJECT(view), regionKey);
        if (loadsBesideClosing(region)) {
            at++;
            continue;
        }
        writeHeldClose(region, "the held close ends");
        g_ptr_array_remove_index(heldCloses, at);
        webkit_web_view_stop_loading(view);
        gtk_widget_destroy(GTK_WIDGET(view));
        g_object_unref(view);
    }
}

int sp_document_held_closes_for_test(void) { return heldCloses ? (int)heldCloses->len : 0; }

// The web view of a document is destroyed, by the close of the document or by the end of its surface host, which destroys the web
// views that it holds: the document ends and stops its load, and the held closes that waited for a load of it are judged again.
static void documentDestroyed(GtkWidget *widget, gpointer data) {
    (void)widget;
    sp_document_region *region = data;
    endDocument(region);
    webkit_web_view_stop_loading(region->view);
    endHeldCloses();
}

void *sp_document_create(void *surface, const char *directory, const char *folder, const char *plugin, const char *label,
    const char *channel, bool sharesProcess, sp_document_changed changed, void *context) {
    // WebKitGTK gives the WebContent process no display label through a public interface (docs/spec/hosts.md#linux-state).
    (void)label;
    setCreationFailure(NULL);
    if (injectedFailure) {
        setCreationFailure(injectedFailure);
        injectedFailure = NULL;
        return NULL;
    }
    // Every argument and the native plane of the surface are checked before a web view is made.
    if (!surface) return creationFails(g_strdup("the surface is missing"));
    if (!directory) return creationFails(g_strdup("the data store directory is missing"));
    if (!changed) return creationFails(g_strdup("the change callback is missing"));
    bool isView = channel != NULL;
    if (isView && !folder) return creationFails(g_strdup("the view has no folder"));
    if (isView && !plugin) return creationFails(g_strdup("the view has no plugin"));
    if (!isView && sharesProcess) return creationFails(g_strdup("a document region does not share a process"));
    if (isView && !g_utf8_validate(channel, -1, NULL)) return creationFails(g_strdup("the channel of the view is not UTF-8"));
    if ((folder == NULL) != (plugin == NULL)) return creationFails(g_strdup("the folder and the plugin are given together"));
    if (!GTK_IS_WIDGET(surface) || !GTK_IS_WINDOW(gtk_widget_get_toplevel(surface)))
        return creationFails(g_strdup("the surface is not in a window"));
    GtkWidget *plane = WEBKIT_IS_WEB_VIEW(surface) ? NULL : sp_surface_native_plane(surface);
    if (!plane) return creationFails(g_strdup("the surface has no native plane"));
    WebKitWebContext *web = storeContext(directory);
    if (!web) return NULL;

    WebKitUserContentManager *manager = webkit_user_content_manager_new();
    // WebKit gives a new page the WebContent process of its related page (WebProcessPool::createWebPage), and the related view also
    // gives the new view its web context; the first load of soksak://<plugin> stays in that process as a navigation within the same
    // scheme and host. The property related-view is public.
    WebKitWebView *related = isView && sharesProcess ? sharingView(plugin, web) : NULL;
    WebKitWebView *view = related
        ? g_object_new(WEBKIT_TYPE_WEB_VIEW, "related-view", related, "user-content-manager", manager, NULL)
        : g_object_new(WEBKIT_TYPE_WEB_VIEW, "web-context", web, "user-content-manager", manager, NULL);
    g_object_unref(manager);
    // The page of a document does not give its web view the keyboard of the window, as on macOS: a press of a person and a move of
    // the library do (docs/spec/native-surfaces.md#document-regions).
    char *pageFocus = NULL;
    if (!sp_webview_ignore_page_focus(view, &pageFocus)) {
        char *cause = g_strdup_printf("the page focus of the document stays allowed: %s", pageFocus);
        free(pageFocus);
        g_object_unref(g_object_ref_sink(view));
        return creationFails(cause);
    }
    sp_document_region *region = g_new0(sp_document_region, 1);
    region->view = view;
    region->manager = manager;
    region->surface = surface;
    region->plane = plane;
    region->parent = isView ? surface : plane;
    region->isView = isView;
    region->sharesProcess = sharesProcess;
    region->changed = changed;
    region->context = context;
    region->plugin = g_strdup(plugin);
    region->folder = g_strdup(folder);
    region->zoom = 1;
    g_object_set_data_full(G_OBJECT(view), regionKey, region, sp_document_region_free);

    webkit_user_content_manager_register_script_message_handler_in_world(manager, scrollMessage, sp_document_world);
    g_signal_connect(manager, "script-message-received::soksakDocumentScroll", G_CALLBACK(scrolled), region);
    WebKitUserScript *script = webkit_user_script_new_for_world(scrollScript, WEBKIT_USER_CONTENT_INJECT_TOP_FRAME,
        WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_END, sp_document_world, NULL, NULL);
    webkit_user_content_manager_add_script(manager, script);
    webkit_user_script_unref(script);
    sp_document_scripts_add(region);
    if (isView) {
        // The channel script and its handler run in the page world, so the page reads the host messages through window.sokView
        // (docs/spec/native-surfaces.md#view-surfaces).
        webkit_user_content_manager_register_script_message_handler(manager, viewMessageName);
        g_signal_connect(manager, "script-message-received::sok-view", G_CALLBACK(viewMessaged), region);
        WebKitUserScript *channelScript = webkit_user_script_new(channel, WEBKIT_USER_CONTENT_INJECT_TOP_FRAME,
            WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START, NULL, NULL);
        webkit_user_content_manager_add_script(manager, channelScript);
        webkit_user_script_unref(channelScript);
    }

    g_signal_connect(view, "load-changed", G_CALLBACK(loadChanged), region);
    g_signal_connect(view, "web-process-terminated", G_CALLBACK(processTerminated), region);
    g_signal_connect(view, "notify::is-web-process-responsive", G_CALLBACK(responsivenessChanged), region);
    g_signal_connect(view, "load-failed", G_CALLBACK(loadFailed), region);
    g_signal_connect(view, "decide-policy", G_CALLBACK(decidePolicy), region);
    g_signal_connect(view, "destroy", G_CALLBACK(documentDestroyed), region);
    static const char *const observed[] = {"notify::uri", "notify::title", "notify::is-loading", "notify::estimated-load-progress"};
    for (size_t index = 0; index < G_N_ELEMENTS(observed); index++)
        g_signal_connect(view, observed[index], G_CALLBACK(stateChanged), region);
    g_signal_connect(webkit_web_view_get_back_forward_list(view), "changed", G_CALLBACK(historyChanged), region);
    region->planeWidth = g_signal_connect(plane, "notify::width-request", G_CALLBACK(planeResized), region);
    region->planeHeight = g_signal_connect(plane, "notify::height-request", G_CALLBACK(planeResized), region);
    region->planeDestroy = g_signal_connect(plane, "destroy", G_CALLBACK(planeDestroyed), region);
    sp_document_blur_install(region);
    // The blur draws the full web view first when it applies; otherwise a region drawn again shows the page in its place.
    sp_webview_paint_install(view);

    // The region is hidden until the page places it as shown. A view draws the declared overlays of its composition in its own
    // document, so it stands in its surface host below the native plane, which the overlay mask cuts.
    gtk_widget_set_no_show_all(GTK_WIDGET(view), TRUE);
    if (isView) sp_surface_place_view(surface, GTK_WIDGET(view));
    else gtk_fixed_put(GTK_FIXED(plane), GTK_WIDGET(view), 0, 0);
    if (!openRegions) openRegions = g_hash_table_new(NULL, NULL);
    g_hash_table_add(openRegions, view);
    return view;
}

bool sp_document_load(void *document, const char *url) {
    sp_document_region *region = sp_document_region_of(document, "the load");
    if (!region || !sp_document_web_address(url)) return false;
    // A view loads its page from its plugin: the path of the load is the page that receives the view import map.
    if (region->isView) {
        GUri *uri = g_uri_parse(url, G_URI_FLAGS_NONE, NULL);
        g_free(region->viewPage);
        region->viewPage = uri ? g_strdup(g_uri_get_path(uri)) : NULL;
        if (uri) g_uri_unref(uri);
    }
    webkit_web_view_load_uri(region->view, url);
    request(region);
    return true;
}

bool sp_document_go(void *document, int action, int offset) {
    sp_document_region *region = sp_document_region_of(document, "the history move");
    if (!region) return false;
    WebKitWebView *view = region->view;
    switch (action) {
    case 0:
        if (!webkit_web_view_can_go_back(view)) return false;
        webkit_web_view_go_back(view);
        break;
    case 1:
        if (!webkit_web_view_can_go_forward(view)) return false;
        webkit_web_view_go_forward(view);
        break;
    case 2:
        if (!webkit_web_view_get_uri(view)) return false;
        webkit_web_view_reload(view);
        break;
    case 3:
        webkit_web_view_stop_loading(view);
        return true;
    case 4: {
        WebKitBackForwardListItem *item =
            offset == 0 ? NULL : webkit_back_forward_list_get_nth_item(webkit_web_view_get_back_forward_list(view), offset);
        if (!item) return false;
        webkit_web_view_go_to_back_forward_list_item(view, item);
        break;
    }
    default:
        return false;
    }
    request(region);
    return true;
}

void sp_document_place(void *document, double left, double top, double right, double bottom, bool visible) {
    sp_document_region *region = sp_document_region_of(document, "the placement");
    if (!region) return;
    if (!(isfinite(left) && isfinite(top) && isfinite(right) && isfinite(bottom))) {
        sp_log_error("document view", "the insets of a document region are not finite");
        return;
    }
    region->left = left;
    region->top = top;
    region->right = right;
    region->bottom = bottom;
    region->wanted = visible;
    region->placed = true;
    applyInsets(region);
}

bool sp_document_zoom(void *document, double zoom) {
    if (!isfinite(zoom) || zoom <= 0) return false;
    sp_document_region *region = sp_document_region_of(document, "the zoom");
    if (!region) return false;
    region->zoom = zoom;
    webkit_web_view_set_zoom_level(region->view, zoom);
    sp_document_blur_apply(region);
    return true;
}

void sp_document_appearance(void *document, bool dark) {
    sp_document_region *region = sp_document_region_of(document, "the appearance");
    if (!region) return;
    g_object_set(gtk_widget_get_settings(GTK_WIDGET(region->view)), "gtk-application-prefer-dark-theme", dark, NULL);
}

char *sp_document_interaction_state(void *document) {
    sp_document_region *region = sp_document_region_of(document, "the interaction state");
    if (!region) return NULL;
    // A region that has loaded nothing has no history entry, and a restore of its serialized state restores no entry, so the
    // region returns no state.
    if (!webkit_back_forward_list_get_current_item(webkit_web_view_get_back_forward_list(region->view))) return strdup("");
    WebKitWebViewSessionState *state = webkit_web_view_get_session_state(region->view);
    GBytes *bytes = webkit_web_view_session_state_serialize(state);
    webkit_web_view_session_state_unref(state);
    gsize length = 0;
    const guchar *data = g_bytes_get_data(bytes, &length);
    char *encoded = length ? g_base64_encode(data, length) : NULL;
    g_bytes_unref(bytes);
    char *text = strdup(encoded ? encoded : "");
    g_free(encoded);
    return text;
}

// Whether text is base64 of the standard alphabet with its padding. g_base64_decode skips characters outside the alphabet and
// decodes a text of any length, so it tells no text that is not base64.
static bool isBase64(const char *text) {
    size_t length = strlen(text);
    if (!length || length % 4) return false;
    size_t padding = text[length - 1] == '=' ? (text[length - 2] == '=' ? 2 : 1) : 0;
    for (size_t index = 0; index < length - padding; index++)
        if (!g_ascii_isalnum(text[index]) && text[index] != '+' && text[index] != '/') return false;
    return true;
}

const char *sp_document_restore(void *document, const char *state) {
    sp_document_region *region = sp_document_region_of(document, "the restore");
    if (!region) return "the document region is closed";
    WebKitBackForwardList *list = webkit_web_view_get_back_forward_list(region->view);
    if (webkit_back_forward_list_get_current_item(list)) return "the document region has already loaded a document";
    if (!state || !isBase64(state)) return "the interactionState is not base64";
    gsize length = 0;
    guchar *data = g_base64_decode(state, &length);
    GBytes *bytes = g_bytes_new_take(data, length);
    WebKitWebViewSessionState *session = webkit_web_view_session_state_new(bytes);
    g_bytes_unref(bytes);
    if (!session) return "the web view refused the interactionState";
    webkit_web_view_restore_session_state(region->view, session);
    webkit_web_view_session_state_unref(session);
    WebKitBackForwardListItem *current = webkit_back_forward_list_get_current_item(list);
    if (!current) return "the web view refused the interactionState";
    // The restore loads no page, so the region loads the current entry of the restored history.
    webkit_web_view_go_to_back_forward_list_item(region->view, current);
    request(region);
    return NULL;
}

void sp_document_close(void *document) {
    sp_document_region *region = sp_document_region_of(document, "the close");
    if (!region) return;
    // GTK unsets the focus of the window when the web view that holds it leaves the window, so the keyboard is read before.
    GtkWidget *view = GTK_WIDGET(region->view);
    GtkWidget *surface = region->surface;
    GtkWidget *top = gtk_widget_get_toplevel(view);
    GtkWidget *focus = GTK_IS_WINDOW(top) ? gtk_window_get_focus(GTK_WINDOW(top)) : NULL;
    bool holdsKeyboard = focus && (focus == view || gtk_widget_is_ancestor(focus, view));
    // A view out of its window never presents and receives no input, so its close ends its layout joins and its input waits in this
    // turn, also when its page stays.
    sp_surface_layout_view_closed(region->view);
    webviewInputClosed(region->view);
    if (region->isView && loadsBesideClosing(region)) {
        // WebKit gives a page that loads a resource the load of the same address that another page of its WebContent process runs
        // (CachedResourceLoader::determineRevalidationPolicy uses a resource that is still loading), and the stop of the page that
        // runs that load fails the load for both pages. The destroy of a web view closes its page, so this view ends its document and
        // leaves its surface host but keeps its web view until no view that shares its process loads
        // (docs/spec/native-surfaces.md#view-surfaces).
        endDocument(region);
        if (!heldCloses) heldCloses = g_ptr_array_new();
        g_ptr_array_add(heldCloses, g_object_ref(region->view));
        gtk_container_remove(GTK_CONTAINER(region->parent), view);
        writeHeldClose(region, "the close waits for the loads of the views of its process");
    } else {
        // The plane, or the surface host of a view, holds the only reference to the web view, so its removal releases the view and
        // its record; its destroy ends the document (documentDestroyed).
        gtk_widget_destroy(view);
    }
    // The keyboard of a document that closes goes on inside its surface, which stays open, as that of an image region that closes,
    // after the release of an open left press.
    if (holdsKeyboard) sp_window_focus_surface_after_close(surface);
}

void sp_document_region_free(gpointer data) {
    sp_document_region *region = data;
    g_free(region->plugin);
    g_free(region->folder);
    g_free(region->failure);
    g_free(region->committed);
    g_free(region->link);
    g_free(region->viewPage);
    if (region->outcomes) g_hash_table_unref(region->outcomes);
    sp_document_page_free(region);
    sp_document_binary_release(region);
    if (region->captures) g_queue_free(region->captures);
    g_free(region);
}

void sp_document_set_view_message(void *document, sp_view_message message, void *context) {
    sp_document_region *region = sp_document_region_of(document, "the view message receiver");
    if (!region) return;
    region->viewMessage = message;
    region->viewMessageContext = context;
}

void sp_document_set_view_ended(void *document, sp_view_ended ended, void *context) {
    sp_document_region *region = sp_document_region_of(document, "the view end receiver");
    if (!region) return;
    region->viewEnded = ended;
    region->viewEndedContext = context;
}

void sp_document_set_view_responsiveness(void *document, sp_view_responsiveness receiver, void *context) {
    sp_document_region *region = sp_document_region_of(document, "the view responsiveness receiver");
    if (!region) return;
    region->viewResponsiveness = receiver;
    region->viewResponsivenessContext = context;
}

void sp_document_add_user_script(void *document, const char *source) {
    sp_document_region *region = sp_document_region_of(document, "the user script");
    if (!region) return;
    if (!source || !g_utf8_validate(source, -1, NULL)) {
        sp_log_error("document view", "the user script is missing or is not UTF-8");
        return;
    }
    // The page world, where the view channel script runs, so the first script of the page reads the value.
    WebKitUserScript *script =
        webkit_user_script_new(source, WEBKIT_USER_CONTENT_INJECT_TOP_FRAME, WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START, NULL, NULL);
    webkit_user_content_manager_add_script(region->manager, script);
    webkit_user_script_unref(script);
}

// The end of one data store: the canonical directory, the receiver of the end, and the WebKit network process that it waits for.
typedef struct {
    char *directory;
    sp_document_store_closed closed;
    void *context;
    pid_t network;
} storeEnd;

// Removes the end from the ending stores, reports error or the end to its receiver and releases the end.
static void finishStoreEnd(storeEnd *end, const char *error) {
    g_hash_table_remove(endingStores, end->directory);
    end->closed(end->context, error);
    g_free(end->directory);
    g_free(end);
}

static void networkProcessExited(void *context, bool exited) {
    storeEnd *end = context;
    if (exited) {
        finishStoreEnd(end, NULL);
        return;
    }
    char *text = g_strdup_printf("the exit of the WebKit network process %d of the store is not observed", (int)end->network);
    finishStoreEnd(end, text);
    g_free(text);
}

// The child process of this process that holds the file path open, or 0 when none does; error receives the cause when the process
// table of the kernel cannot be read. A child that ends while its descriptors are listed holds nothing.
static pid_t childHolding(const char *path, char **error) {
    GError *failure = NULL;
    GDir *processes = g_dir_open("/proc", 0, &failure);
    if (!processes) {
        *error = g_strdup_printf("the process table /proc is not read: %s", failure->message);
        g_error_free(failure);
        return 0;
    }
    pid_t self = getpid(), holder = 0;
    for (const char *name; !holder && (name = g_dir_read_name(processes));) {
        if (!g_ascii_isdigit(name[0])) continue;
        char *statPath = g_build_filename("/proc", name, "stat", NULL);
        char *stat = NULL;
        bool child = false;
        if (g_file_get_contents(statPath, &stat, NULL, NULL)) {
            // The name of the command stands in parentheses and can hold any character, so the fields start after the last one.
            const char *fields = strrchr(stat, ')');
            int parent = 0;
            child = fields && sscanf(fields + 1, " %*c %d", &parent) == 1 && parent == self;
        }
        g_free(stat);
        g_free(statPath);
        if (!child) continue;
        char *descriptorPath = g_build_filename("/proc", name, "fd", NULL);
        GDir *descriptors = g_dir_open(descriptorPath, 0, NULL);
        for (const char *descriptor; descriptors && !holder && (descriptor = g_dir_read_name(descriptors));) {
            char *link = g_build_filename(descriptorPath, descriptor, NULL);
            char *target = g_file_read_link(link, NULL);
            if (target && strcmp(target, path) == 0) holder = (pid_t)strtol(name, NULL, 10);
            g_free(target);
            g_free(link);
        }
        if (descriptors) g_dir_close(descriptors);
        g_free(descriptorPath);
    }
    g_dir_close(processes);
    return holder;
}

// The answer of the network process of the store to the fetch. The network process handles the messages of the store in order, so
// by this answer it has created the session of the store and holds the cookie database of the store open. WebKitGTK starts one
// network process for each website data manager and ends it when the manager is finalized, which the release of the web context
// of the store does once no web view holds the context; the end waits for the exit of that process, after which nothing writes
// into the directory.
static void storeFetched(GObject *source, GAsyncResult *result, gpointer data) {
    storeEnd *end = data;
    GError *failure = NULL;
    GList *records = webkit_website_data_manager_fetch_finish(WEBKIT_WEBSITE_DATA_MANAGER(source), result, &failure);
    g_list_free_full(records, (GDestroyNotify)webkit_website_data_unref);
    if (failure) {
        char *text = g_strdup_printf("the website data of the store is not fetched: %s", failure->message);
        g_error_free(failure);
        finishStoreEnd(end, text);
        g_free(text);
        return;
    }
    char *cookies = cookieDatabase(end->directory);
    char *error = NULL;
    end->network = childHolding(cookies, &error);
    if (!end->network) {
        char *text = error ? error : g_strdup_printf("no WebKit network process holds the cookie database %s of the store", cookies);
        g_free(cookies);
        finishStoreEnd(end, text);
        g_free(text);
        return;
    }
    g_free(cookies);
    g_hash_table_remove(stores, end->directory);
    sp_process_when_exited(end->network, networkProcessExited, end);
}

bool sp_document_store_is_open(const char *directory) {
    char *key = canonicalDirectory(directory);
    bool open = key && ((stores && g_hash_table_contains(stores, key)) || (endingStores && g_hash_table_contains(endingStores, key)));
    g_free(key);
    return open;
}

void sp_document_store_close(const char *directory, sp_document_store_closed closed, void *context) {
    char *key = canonicalDirectory(directory);
    if (key && endingStores && g_hash_table_contains(endingStores, key)) {
        g_free(key);
        closed(context, "the store of the directory is already ending");
        return;
    }
    WebKitWebContext *web = key && stores ? g_hash_table_lookup(stores, key) : NULL;
    if (!web) {
        char *text = g_strdup_printf("no data store of the directory %s is open", directory ? directory : "(none)");
        closed(context, text);
        g_free(text);
        g_free(key);
        return;
    }
    if (openRegions) {
        GHashTableIter iterator;
        gpointer view;
        g_hash_table_iter_init(&iterator, openRegions);
        while (g_hash_table_iter_next(&iterator, &view, NULL)) {
            if (webkit_web_view_get_context(view) != web) continue;
            closed(context, "a document of the directory is open");
            g_free(key);
            return;
        }
    }
    if (!endingStores) endingStores = g_hash_table_new(g_str_hash, g_str_equal);
    storeEnd *end = g_new0(storeEnd, 1);
    *end = (storeEnd){.directory = key, .closed = closed, .context = context};
    g_hash_table_insert(endingStores, key, end);
    webkit_website_data_manager_fetch(webkit_web_context_get_website_data_manager(web), WEBKIT_WEBSITE_DATA_COOKIES, NULL,
        storeFetched, end);
}
