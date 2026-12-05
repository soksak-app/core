// The page channel of a document region on Linux (docs/spec/native-surfaces.md#document-regions, #document-streams, #box-query):
// the scripts of the host in the script world of the region, the messages of a plugin document, the post of the host, the element
// and request streams, the query of the memory saver, the box query and the press event. The scripts and their handlers are those
// of the macOS document_view.m; the handlers belong to the script world of the host, so a page script cannot post to them.
#include "document_region_linux.h"

#include <stdio.h>
#include <string.h>

#include "application_log.h"

static const char messageScript[] = "(() => {"
    "if (location.protocol !== 'soksak:') return;"
    "const refusal = (value, ancestors) => {"
    "if (value === null || typeof value === 'string' || typeof value === 'boolean') return '';"
    "if (typeof value === 'number') return Number.isFinite(value) ? '' : 'the message holds a number that is not finite, which is not JSON';"
    "if (typeof value !== 'object') return 'the message holds ' + (value === undefined ? 'undefined' : 'a ' + typeof value) + ', which is not JSON';"
    "const array = Array.isArray(value);"
    "const proto = Object.getPrototypeOf(value);"
    "if (proto !== null && proto !== (array ? Array.prototype : Object.prototype)) {"
    "const type = proto.constructor?.name || 'object';"
    "return 'the message holds ' + (/^[AEIO]/.test(type) ? 'an ' : 'a ') + type + ', which is not JSON';"
    "}"
    "if (ancestors.includes(value)) return 'the message holds a cycle, which is not JSON';"
    "const keys = Reflect.ownKeys(value).filter((key) => !(array && key === 'length'));"
    "if (keys.length !== Object.keys(value).length) return 'the message holds a property that JSON does not keep, which is not JSON';"
    "for (const item of array ? value : Object.values(value)) {"
    "const reason = refusal(item, [...ancestors, value]);"
    "if (reason) return reason;"
    "}"
    "return '';"
    "};"
    "addEventListener('message', (event) => {"
    "if (event.source !== window) return;"
    "let reason = '';"
    "try { reason = refusal(event.data, []); } catch (error) { reason = 'the message could not be read: ' + String(error); }"
    "window.webkit.messageHandlers.soksakDocumentMessage.postMessage("
    "reason ? { error: reason } : { message: JSON.stringify(event.data) });"
    "});"
    "})();";

static const char pageScript[] = "(() => {"
    "const post = (value) => window.webkit.messageHandlers.soksakDocumentPage.postMessage(value);"
    "let elements = false; let marked = false;"
    "const identities = new WeakMap(); let identity = 0;"
    "const identityOf = (element) => { let value = identities.get(element); if (value === undefined) { value = ++identity; identities.set(element, value); } return value; };"
    "const tree = new MutationObserver(() => { if (marked) return; marked = true; post({ changed: true }); });"
    "globalThis.soksakSnapshot = (seq) => {"
    "  marked = false; const nodes = []; let total = 0;"
    "  const walk = (element, depth) => {"
    "    total++;"
    "    if (nodes.length < 500) nodes.push({ node: identityOf(element), depth, tag: element.localName, id: element.getAttribute('id') ?? '',"
    "      class: element.getAttribute('class') ?? '' });"
    "    for (const child of element.children) walk(child, depth + 1);"
    "  };"
    "  if (document.documentElement) walk(document.documentElement, 0);"
    "  return JSON.stringify({ type: 'snapshot', seq, nodes, total, truncated: total > 500 });"
    "};"
    "let resources = null;"
    "const entry = (item) => ({ url: item.name, type: item.entryType === 'navigation' ? 'navigation' : (item.initiatorType || 'other'),"
    "  start: item.startTime, duration: item.duration });"
    "globalThis.soksakStream = (name, on) => {"
    "  if (name === 'elements') {"
    "    if (on === elements) return null;"
    "    elements = on;"
    "    if (on) { tree.observe(document, { childList: true, subtree: true, attributes: true, attributeFilter: ['id', 'class'] });"
    "      marked = true; post({ changed: true }); }"
    "    else { tree.disconnect(); marked = false; }"
    "    return null;"
    "  }"
    "  if (name === 'requests') {"
    "    if (on === (resources !== null)) return null;"
    "    if (on) {"
    "      post({ requests: JSON.stringify({ type: 'entries', entries: performance.getEntriesByType('navigation').map(entry) }) });"
    "      resources = new PerformanceObserver((list) => post({ requests: JSON.stringify({ type: 'entries', entries: list.getEntries().map(entry) }) }));"
    "      resources.observe({ type: 'resource', buffered: true });"
    "    } else { resources.disconnect(); resources = null; }"
    "    return null;"
    "  }"
    "  throw new Error(`unknown stream ${name}`);"
    "};"
    "let link = null;"
    "const point = (target) => {"
    "  const anchor = target instanceof Element ? target.closest('a[href]') : null;"
    "  const next = anchor ? anchor.href : null;"
    "  if (next !== link) { link = next; post({ link: link ?? '' }); }"
    "};"
    "addEventListener('mouseover', (event) => point(event.target), true);"
    "addEventListener('mouseout', (event) => { if (!event.relatedTarget) point(null); }, true);"
    "addEventListener('pagehide', () => point(null));"
    "addEventListener('pageshow', (event) => {"
    "  if (!event.persisted) return;"
    "  if (elements) { tree.disconnect(); elements = false; marked = false; }"
    "  if (resources !== null) { resources.disconnect(); resources = null; }"
    "  post({ ready: true });"
    "});"
    "post({ ready: true });"
    "})();";

static const char formScript[] = "(() => {"
    "const frame = crypto.randomUUID();"
    "const post = (edited) => window.webkit.messageHandlers.soksakDocumentForm.postMessage({ frame, edited });"
    "let edited = false;"
    "addEventListener('input', (event) => {"
    "  if (edited || !event.isTrusted) return;"
    "  const target = event.composedPath()[0];"
    "  if (!(target instanceof Element) || !(target.matches('input, textarea, select') || target.isContentEditable)) return;"
    "  edited = true; post(true);"
    "}, true);"
    "const clear = () => { if (!edited) return; edited = false; post(false); };"
    "addEventListener('submit', clear, true);"
    "addEventListener('pagehide', clear);"
    "})();";

// The fixed script of the box query, with the arguments selector and properties (the JSON text of the property names). The scripts
// return and post JSON text, because WebKitGTK passes an object to the host without the order of its members.
static const char boxesScript[] =
    "const measure = () => {"
    "let names; try { names = JSON.parse(properties); } catch (error) { return { error: 'properties must be a JSON array' }; }"
    "if (!Array.isArray(names)) return { error: 'properties must be an array' };"
    "for (const name of names) {"
    " if (typeof name !== 'string') return { error: 'property must be a string' };"
    " if (!/^[a-z][a-z0-9-]*$/.test(name) || !CSS.supports(name, 'inherit')) return { error: 'unknown style property ' + name };"
    "}"
    "let found; try { found = document.querySelectorAll(selector); }"
    " catch (error) { return { error: 'invalid selector ' + selector + ': ' + error.message }; }"
    "const boxes = [];"
    "for (const element of Array.prototype.slice.call(found, 0, 500)) {"
    " const rect = element.getBoundingClientRect();"
    " const computed = getComputedStyle(element);"
    " const style = {};"
    " for (const name of names) style[name] = computed.getPropertyValue(name);"
    " boxes.push({ x: rect.x, y: rect.y, width: rect.width, height: rect.height, style });"
    "}"
    "return { total: found.length, truncated: found.length > 500, boxes };"
    "};"
    "return JSON.stringify(measure());";

static void addScript(WebKitUserContentManager *manager, const char *source, WebKitUserContentInjectedFrames frames,
    WebKitUserScriptInjectionTime time) {
    WebKitUserScript *script = webkit_user_script_new_for_world(source, frames, time, sp_document_world, NULL, NULL);
    webkit_user_content_manager_add_script(manager, script);
    webkit_user_script_unref(script);
}

static void sendMessage(sp_document_region *region, const char *json) {
    if (!region->closed && region->message) region->message(region->messageContext, json);
}

static void sendError(sp_document_region *region, const char *reason) {
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "error");
    json_builder_add_string_value(builder, reason);
    json_builder_end_object(builder);
    char *json = sp_document_json_text(builder);
    g_object_unref(builder);
    sendMessage(region, json);
    g_free(json);
}

// A string member of a JavaScript object, or NULL; the caller releases it with g_free.
static char *stringMember(JSCValue *object, const char *name) {
    JSCValue *value = jsc_value_object_get_property(object, name);
    char *text = jsc_value_is_string(value) ? jsc_value_to_string(value) : NULL;
    g_object_unref(value);
    return text;
}

static bool booleanMember(JSCValue *object, const char *name, bool *flag) {
    JSCValue *value = jsc_value_object_get_property(object, name);
    bool is = jsc_value_is_boolean(value);
    if (is) *flag = jsc_value_to_boolean(value);
    g_object_unref(value);
    return is;
}

// {message} carries the JSON text of a value of the page, and {error} the reason that the value is not plain JSON.
static void messaged(WebKitUserContentManager *manager, WebKitJavascriptResult *result, gpointer data) {
    (void)manager;
    sp_document_region *region = data;
    JSCValue *body = webkit_javascript_result_get_js_value(result);
    char *text = jsc_value_is_object(body) ? stringMember(body, "message") : NULL;
    if (text) {
        char *json = g_strdup_printf("{\"message\":%s}", text);
        sendMessage(region, json);
        g_free(json);
        g_free(text);
        return;
    }
    char *reason = jsc_value_is_object(body) ? stringMember(body, "error") : NULL;
    char *line = g_strdup_printf("message without data: %s (%s)", reason ? reason : "the message has no data",
        region->committed ? region->committed : "(no document)");
    sp_log_info("document view", line);
    g_free(line);
    sendError(region, reason ? reason : "the message has no data");
    g_free(reason);
}

// Sends {"stream": name, "message": message} to the receiver of the streams. name is "elements" or "requests", and message is
// the JSON text of the message, which the script of the document makes, so its members keep the order that the script gives them.
static void sendStream(sp_document_region *region, const char *name, const char *message) {
    if (region->closed || !region->stream) return;
    char *json = g_strdup_printf("{\"stream\":\"%s\",\"message\":%s}", name, message);
    region->stream(region->streamContext, json);
    g_free(json);
}

typedef void (*scriptDone)(sp_document_region *region, JSCValue *value, GError *error, gpointer data);

typedef struct {
    WebKitWebView *view;
    sp_document_region *region;
    scriptDone done;
    gpointer data;
} scriptCall;

static void scriptFinished(GObject *source, GAsyncResult *result, gpointer data) {
    scriptCall *call = data;
    GError *error = NULL;
    JSCValue *value = webkit_web_view_call_async_javascript_function_finish(WEBKIT_WEB_VIEW(source), result, &error);
    // The call holds the web view, and the web view holds the record until it is finalized, so the record of a region that closed
    // meanwhile is still there and says that it is closed.
    call->done(call->region, value, error, call->data);
    if (value) g_object_unref(value);
    g_clear_error(&error);
    g_object_unref(call->view);
    g_free(call);
}

// Runs the body of an async function in the script world of the host, or in the page world when world is NULL.
static void runScript(sp_document_region *region, const char *body, GVariant *arguments, const char *world, scriptDone done,
    gpointer data) {
    scriptCall *call = g_new(scriptCall, 1);
    call->view = g_object_ref(region->view);
    call->region = region;
    call->done = done;
    call->data = data;
    webkit_web_view_call_async_javascript_function(region->view, body, -1, arguments, world, NULL, NULL, scriptFinished, call);
}

static void streamApplied(sp_document_region *region, JSCValue *value, GError *error, gpointer data) {
    (void)region;
    (void)value;
    if (!error) return;
    char *text = g_strdup_printf("%s: %s", (const char *)data, error->message);
    sp_log_error("document stream", text);
    g_free(text);
}

// Tells the script of the current document whether the stream is on. Before the script is ready there is nothing to tell; its
// ready message applies the streams.
static void applyStream(sp_document_region *region, const char *name) {
    if (region->closed || !region->ready) return;
    bool on = strcmp(name, "elements") == 0 ? region->elementsOn : region->requestsOn;
    GVariantDict arguments;
    g_variant_dict_init(&arguments, NULL);
    g_variant_dict_insert(&arguments, "name", "s", name);
    // The arguments of a function call of WebKitGTK take no boolean variant, so the switch is the number 1 or 0.
    g_variant_dict_insert(&arguments, "on", "d", on ? 1.0 : 0.0);
    runScript(region, "return soksakStream(name, on === 1);", g_variant_dict_end(&arguments), sp_document_world, streamApplied,
        on ? (strcmp(name, "elements") == 0 ? "elements on" : "requests on")
           : (strcmp(name, "elements") == 0 ? "elements off" : "requests off"));
}

static void takeSnapshot(sp_document_region *region);

// A snapshot of a document that a new document replaced meanwhile, or of a stream that turned off, is dropped, and a change of the
// new document that came while it was taken takes its own snapshot.
static void snapshotTaken(sp_document_region *region, JSCValue *value, GError *error, gpointer data) {
    unsigned long long seq = GPOINTER_TO_SIZE(data);
    region->taking = false;
    if (region->closed) return;
    if (!region->elementsOn || !region->ready || region->replaced) {
        region->replaced = false;
        takeSnapshot(region);
        return;
    }
    char *message = error || !jsc_value_is_string(value) ? NULL : jsc_value_to_string(value);
    if (!message) {
        char *text = g_strdup_printf("elements snapshot: %s", error ? error->message : "the result is not a JSON text");
        sp_log_error("document stream", text);
        g_free(text);
        return;
    }
    region->lastSeq = seq;
    region->unacknowledged = seq;
    sendStream(region, "elements", message);
    g_free(message);
}

// Takes a snapshot of the element tree when the stream is on, the tree changed and no snapshot is unacknowledged, so the walk runs
// once per acknowledged snapshot and not once per change.
static void takeSnapshot(sp_document_region *region) {
    if (region->closed || !region->ready || !region->elementsOn || !region->dirty || region->unacknowledged || region->taking) return;
    region->taking = true;
    region->dirty = false;
    GVariantDict arguments;
    g_variant_dict_init(&arguments, NULL);
    g_variant_dict_insert(&arguments, "seq", "d", (double)(region->lastSeq + 1));
    runScript(region, "return soksakSnapshot(seq);", g_variant_dict_end(&arguments), sp_document_world, snapshotTaken,
        GSIZE_TO_POINTER((gsize)(region->lastSeq + 1)));
}

static void pageMessaged(WebKitUserContentManager *manager, WebKitJavascriptResult *result, gpointer data) {
    (void)manager;
    sp_document_region *region = data;
    JSCValue *body = webkit_javascript_result_get_js_value(result);
    if (!jsc_value_is_object(body)) {
        sp_log_error("document view", "page message that is not an object");
        return;
    }
    bool flag = false;
    if (booleanMember(body, "ready", &flag) && flag) {
        region->ready = true;
        applyStream(region, "elements");
        applyStream(region, "requests");
    }
    if (booleanMember(body, "changed", &flag) && flag) {
        region->dirty = true;
        takeSnapshot(region);
    }
    JSCValue *requests = jsc_value_object_get_property(body, "requests");
    char *message = region->requestsOn && jsc_value_is_string(requests) ? jsc_value_to_string(requests) : NULL;
    if (message) sendStream(region, "requests", message);
    g_free(message);
    g_object_unref(requests);
    char *link = stringMember(body, "link");
    if (link) {
        g_free(region->link);
        region->link = link;
        sp_document_report(region);
    }
}

// The form flags come from every frame, each with the identifier that the form script of its frame document generates.
static void formMessaged(WebKitUserContentManager *manager, WebKitJavascriptResult *result, gpointer data) {
    (void)manager;
    sp_document_region *region = data;
    JSCValue *body = webkit_javascript_result_get_js_value(result);
    char *frame = jsc_value_is_object(body) ? stringMember(body, "frame") : NULL;
    bool edited = false;
    if (!frame || !booleanMember(body, "edited", &edited)) {
        sp_log_error("document view", "form message without frame or flag");
        g_free(frame);
        return;
    }
    if (edited) g_hash_table_add(region->formFrames, frame);
    else {
        g_hash_table_remove(region->formFrames, frame);
        g_free(frame);
    }
}

// A press of the left button on the region is the event click of the region.
static gboolean pressed(GtkWidget *widget, GdkEventButton *event, gpointer data) {
    (void)widget;
    sp_document_region *region = data;
    if (event->type == GDK_BUTTON_PRESS && event->button == 1 && region->event && !region->closed)
        region->event(region->eventContext, "{\"type\":\"click\"}");
    return FALSE;
}

void sp_document_scripts_add(sp_document_region *region) {
    region->formFrames = g_hash_table_new_full(g_str_hash, g_str_equal, g_free, NULL);
    WebKitUserContentManager *manager = region->manager;
    static const char *const handlers[] = {"soksakDocumentMessage", "soksakDocumentPage", "soksakDocumentForm"};
    for (size_t index = 0; index < G_N_ELEMENTS(handlers); index++)
        webkit_user_content_manager_register_script_message_handler_in_world(manager, handlers[index], sp_document_world);
    g_signal_connect(manager, "script-message-received::soksakDocumentMessage", G_CALLBACK(messaged), region);
    g_signal_connect(manager, "script-message-received::soksakDocumentPage", G_CALLBACK(pageMessaged), region);
    g_signal_connect(manager, "script-message-received::soksakDocumentForm", G_CALLBACK(formMessaged), region);
    addScript(manager, formScript, WEBKIT_USER_CONTENT_INJECT_ALL_FRAMES, WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START);
    addScript(manager, messageScript, WEBKIT_USER_CONTENT_INJECT_TOP_FRAME, WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START);
    addScript(manager, pageScript, WEBKIT_USER_CONTENT_INJECT_TOP_FRAME, WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_END);
    gtk_widget_add_events(GTK_WIDGET(region->view), GDK_BUTTON_PRESS_MASK);
    g_signal_connect(region->view, "button-press-event", G_CALLBACK(pressed), region);
}

// A new document replaces the earlier one: each stream that is on sends reset, an unacknowledged snapshot is dropped, the script of
// the new document asks for its streams again when it is ready, and every form flag is cleared, because a main frame commit
// replaces every frame document.
void sp_document_committed(sp_document_region *region) {
    g_hash_table_remove_all(region->formFrames);
    region->replaced = region->taking;
    region->ready = false;
    region->dirty = false;
    region->unacknowledged = 0;
    if (region->elementsOn) sendStream(region, "elements", "{\"type\":\"reset\"}");
    if (region->requestsOn) sendStream(region, "requests", "{\"type\":\"reset\"}");
}

void sp_document_page_free(sp_document_region *region) {
    if (region->formFrames) g_hash_table_unref(region->formFrames);
}

void sp_document_set_message(void *document, sp_document_message message, void *context) {
    sp_document_region *region = sp_document_region_of(document, "the message receiver");
    if (!region) return;
    region->message = message;
    region->messageContext = context;
}

void sp_document_set_stream(void *document, sp_document_stream stream, void *context) {
    sp_document_region *region = sp_document_region_of(document, "the stream receiver");
    if (!region) return;
    region->stream = stream;
    region->streamContext = context;
}

void sp_document_set_event(void *document, sp_document_event event, void *context) {
    sp_document_region *region = sp_document_region_of(document, "the event receiver");
    if (!region) return;
    region->event = event;
    region->eventContext = context;
}

static void posted(sp_document_region *region, JSCValue *value, GError *error, gpointer data) {
    (void)value;
    (void)data;
    if (!error) return;
    char *reason = g_strdup_printf("post failed: %s", error->message);
    sendError(region, reason);
    g_free(reason);
}

bool sp_document_post(void *document, const char *json) {
    sp_document_region *region = sp_document_region_of(document, "the post");
    if (!region || !json || !region->plugin || !region->committed || !g_utf8_validate(json, -1, NULL)) return false;
    // The address of the committed document decides whether it is a plugin document of the region's plugin: a load that has not
    // committed has not replaced the current document.
    GUri *uri = g_uri_parse(region->committed, G_URI_FLAGS_NONE, NULL);
    bool plugin = uri && g_ascii_strcasecmp(g_uri_get_scheme(uri), sp_document_scheme) == 0 && g_uri_get_host(uri) &&
        strcmp(g_uri_get_host(uri), region->plugin) == 0;
    if (uri) g_uri_unref(uri);
    if (!plugin) return false;
    // The document parses the text, so the host converts no value at a post.
    GVariantDict arguments;
    g_variant_dict_init(&arguments, NULL);
    g_variant_dict_insert(&arguments, "text", "s", json);
    runScript(region, "window.postMessage(JSON.parse(text), location.origin);", g_variant_dict_end(&arguments), NULL, posted, NULL);
    return true;
}

bool sp_document_stream_on(void *document, const char *stream, bool on) {
    sp_document_region *region = sp_document_region_of(document, "the stream switch");
    if (!region || !stream) return false;
    if (strcmp(stream, "elements") == 0) {
        if (region->elementsOn == on) return true;
        region->elementsOn = on;
        region->dirty = false;
        region->unacknowledged = 0;
    } else if (strcmp(stream, "requests") == 0) {
        if (region->requestsOn == on) return true;
        region->requestsOn = on;
    } else {
        return false;
    }
    applyStream(region, stream);
    return true;
}

bool sp_document_stream_ack(void *document, unsigned long long seq) {
    sp_document_region *region = sp_document_region_of(document, "the stream acknowledgement");
    if (!region) return false;
    // An acknowledgement of a snapshot sent before a reset releases nothing; one of a seq that was never sent is refused.
    if (seq == 0 || seq > region->lastSeq) {
        char *text = g_strdup_printf("the elements snapshot %llu of %s is not sent", seq,
            region->committed ? region->committed : "(no document)");
        sp_log_error("document stream", text);
        g_free(text);
        return false;
    }
    if (seq != region->unacknowledged) return true;
    region->unacknowledged = 0;
    takeSnapshot(region);
    return true;
}

void sp_document_query(void *document, sp_document_query_reply reply, void *context) {
    sp_document_region *region = sp_document_region_of(document, "the query");
    if (!region) {
        reply(context, "{\"error\":\"the document region is closed\"}");
        return;
    }
    WebKitWebView *view = region->view;
    bool capture = webkit_web_view_get_camera_capture_state(view) == WEBKIT_MEDIA_CAPTURE_STATE_ACTIVE ||
        webkit_web_view_get_microphone_capture_state(view) == WEBKIT_MEDIA_CAPTURE_STATE_ACTIVE;
    char *json = g_strdup_printf("{\"media\":%s,\"capture\":%s,\"form\":%s}", webkit_web_view_is_playing_audio(view) ? "true" : "false",
        capture ? "true" : "false", g_hash_table_size(region->formFrames) ? "true" : "false");
    reply(context, json);
    g_free(json);
}

typedef struct {
    sp_document_boxes_reply reply;
    void *context;
} boxesCall;

static void boxesMeasured(sp_document_region *region, JSCValue *value, GError *error, gpointer data) {
    boxesCall *call = data;
    if (region->closed) {
        call->reply(call->context, "{\"error\":\"the document region is closed\"}");
    } else if (error) {
        JsonBuilder *builder = json_builder_new();
        json_builder_begin_object(builder);
        json_builder_set_member_name(builder, "error");
        json_builder_add_string_value(builder, error->message);
        json_builder_end_object(builder);
        char *json = sp_document_json_text(builder);
        g_object_unref(builder);
        call->reply(call->context, json);
        g_free(json);
    } else {
        char *json = jsc_value_is_string(value) ? jsc_value_to_string(value) : NULL;
        call->reply(call->context, json ? json : "{\"error\":\"box query returned a value that is not JSON text\"}");
        g_free(json);
    }
    g_free(call);
}

// The reply comes after the call returns, also for a refusal, as the reply of the script does.
typedef struct {
    sp_document_boxes_reply reply;
    void *context;
    const char *json;
} boxesRefusal;

static gboolean refuseBoxes(gpointer data) {
    boxesRefusal *refusal = data;
    refusal->reply(refusal->context, refusal->json);
    g_free(refusal);
    return G_SOURCE_REMOVE;
}

static void refuseBoxesLater(sp_document_boxes_reply reply, void *context, const char *json) {
    boxesRefusal *refusal = g_new(boxesRefusal, 1);
    *refusal = (boxesRefusal){reply, context, json};
    g_idle_add(refuseBoxes, refusal);
}

void sp_document_boxes(void *document, const char *selector, const char *properties, sp_document_boxes_reply reply, void *context) {
    sp_document_region *region = sp_document_region_of(document, "the box query");
    if (!region) return refuseBoxesLater(reply, context, "{\"error\":\"the document region is closed\"}");
    if (!selector || !*selector) return refuseBoxesLater(reply, context, "{\"error\":\"selector must not be empty\"}");
    if (!region->committed) return refuseBoxesLater(reply, context, "{\"error\":\"the document region shows no page\"}");
    boxesCall *call = g_new(boxesCall, 1);
    *call = (boxesCall){reply, context};
    GVariantDict arguments;
    g_variant_dict_init(&arguments, NULL);
    g_variant_dict_insert(&arguments, "selector", "s", selector);
    g_variant_dict_insert(&arguments, "properties", "s", properties ? properties : "[]");
    runScript(region, boxesScript, g_variant_dict_end(&arguments), sp_document_world, boxesMeasured, call);
}
