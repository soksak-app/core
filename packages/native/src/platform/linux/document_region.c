// The document regions of the surfaces on Linux (document_view.h, docs/spec/native-surfaces.md#document-regions). A region is a
// WebKitWebView in the native plane of a surface host. The web views of one store directory share a WebKitWebContext whose
// WebKitWebsiteDataManager keeps its site data in that directory, and the context serves the soksak scheme of the plugin files
// (document_scheme.c). The state is read from the properties and the load signals of the web view and from the messages of the
// scripts of the region, which run in the script world of the host, so the scripts of the page do not reach their handlers.
#include "document_region_linux.h"

#include <errno.h>
#include <limits.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "application_log.h"
#include "webview_geometry.h"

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

// The web context of the store directory, made with its website data manager at the first use. The data manager keeps the site
// data, local storage and the databases in the directory and its caches in the folder cache inside it, and the cookie manager
// keeps the cookies in cookies.sqlite of the directory, because WebKitGTK keeps cookies in memory unless a file is set.
static WebKitWebContext *storeContext(const char *path) {
    char *directory = canonicalDirectory(path);
    if (!directory) {
        setCreationFailure(g_strdup_printf("the data store directory %s is not an absolute path with an existing parent", path));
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
    char *cookies = g_build_filename(directory, "cookies.sqlite", NULL);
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

// Combines the changes of one turn of the main context into one report.
void sp_document_report(sp_document_region *region) {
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
        if (!region->requestCounted) region->navigations++;
        region->requestCounted = false;
        g_clear_pointer(&region->failure, g_free);
        break;
    case WEBKIT_LOAD_COMMITTED:
        g_free(region->committed);
        region->committed = g_strdup(webkit_web_view_get_uri(region->view));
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

// Places the region at its insets in the native plane: the left and top insets are rounded to the logical pixels of GTK, which
// places a widget only at a whole logical pixel, and the region takes the whole pixels inside its insets. A region of no pixel, or
// one that the page hides, is hidden, so WebKit makes its document hidden. The page of a surface is the main page, whose CSS pixel is
// a logical pixel of the composition (webview_geometry.h).
static void applyInsets(sp_document_region *region) {
    if (!region->placed) return;
    int width = 0, height = 0;
    gtk_widget_get_size_request(region->plane, &width, &height);
    double regionWidth = floor(width - region->left - region->right), regionHeight = floor(height - region->top - region->bottom);
    int x = (int)lround(region->left), y = (int)lround(region->top);
    gtk_fixed_move(GTK_FIXED(region->plane), GTK_WIDGET(region->view), x, y);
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
    if (channel) return creationFails(g_strdup("a view is not implemented on linux"));
    if (sharesProcess) return creationFails(g_strdup("a document region does not share a process"));
    if ((folder == NULL) != (plugin == NULL)) return creationFails(g_strdup("the folder and the plugin are given together"));
    if (!GTK_IS_WIDGET(surface) || !GTK_IS_WINDOW(gtk_widget_get_toplevel(surface)))
        return creationFails(g_strdup("the surface is not in a window"));
    GtkWidget *plane = WEBKIT_IS_WEB_VIEW(surface) ? NULL : sp_surface_native_plane(surface);
    if (!plane) return creationFails(g_strdup("the surface has no native plane"));
    WebKitWebContext *web = storeContext(directory);
    if (!web) return NULL;

    WebKitUserContentManager *manager = webkit_user_content_manager_new();
    WebKitWebView *view = g_object_new(WEBKIT_TYPE_WEB_VIEW, "web-context", web, "user-content-manager", manager, NULL);
    g_object_unref(manager);
    sp_document_region *region = g_new0(sp_document_region, 1);
    region->view = view;
    region->manager = manager;
    region->surface = surface;
    region->plane = plane;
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

    g_signal_connect(view, "load-changed", G_CALLBACK(loadChanged), region);
    g_signal_connect(view, "load-failed", G_CALLBACK(loadFailed), region);
    g_signal_connect(view, "decide-policy", G_CALLBACK(decidePolicy), region);
    static const char *const observed[] = {"notify::uri", "notify::title", "notify::is-loading", "notify::estimated-load-progress"};
    for (size_t index = 0; index < G_N_ELEMENTS(observed); index++)
        g_signal_connect(view, observed[index], G_CALLBACK(stateChanged), region);
    g_signal_connect(webkit_web_view_get_back_forward_list(view), "changed", G_CALLBACK(historyChanged), region);
    region->planeWidth = g_signal_connect(plane, "notify::width-request", G_CALLBACK(planeResized), region);
    region->planeHeight = g_signal_connect(plane, "notify::height-request", G_CALLBACK(planeResized), region);
    sp_document_blur_install(region);

    // The region is hidden until the page places it as shown.
    gtk_widget_set_no_show_all(GTK_WIDGET(view), TRUE);
    gtk_fixed_put(GTK_FIXED(plane), GTK_WIDGET(view), 0, 0);
    if (!openRegions) openRegions = g_hash_table_new(NULL, NULL);
    g_hash_table_add(openRegions, view);
    return view;
}

bool sp_document_load(void *document, const char *url) {
    sp_document_region *region = sp_document_region_of(document, "the load");
    if (!region || !sp_document_web_address(url)) return false;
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
    region->closed = true;
    g_hash_table_remove(openRegions, document);
    if (region->report) g_source_remove(region->report);
    region->report = 0;
    g_signal_handler_disconnect(region->plane, region->planeWidth);
    g_signal_handler_disconnect(region->plane, region->planeHeight);
    g_signal_handlers_disconnect_by_data(region->manager, region);
    g_signal_handlers_disconnect_by_data(webkit_web_view_get_back_forward_list(region->view), region);
    g_signal_handlers_disconnect_by_data(region->view, region);
    webkit_web_view_stop_loading(region->view);
    sp_document_binary_release(region);
    // The plane holds the only reference to the web view, so its removal releases the view and its record.
    gtk_widget_destroy(GTK_WIDGET(region->view));
}

void sp_document_region_free(gpointer data) {
    sp_document_region *region = data;
    g_free(region->plugin);
    g_free(region->folder);
    g_free(region->failure);
    g_free(region->committed);
    g_free(region->link);
    sp_document_page_free(region);
    sp_document_binary_release(region);
    g_free(region);
}

void sp_document_store_close(const char *directory, sp_document_store_closed closed, void *context) {
    char *key = canonicalDirectory(directory);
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
    g_hash_table_remove(stores, key);
    g_free(key);
    closed(context, NULL);
}
