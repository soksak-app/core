#include "support/input_page.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "support/event_wait.h"
#include "support/main_window.h"

// The entries of the callback table that a check does not judge.
#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

void inputCallbacksInstall(void (*delivered)(uintptr_t, int, sp_input_held *, uintptr_t), void (*activated)(uintptr_t, int, char *),
    void (*buttons)(uintptr_t, unsigned long long)) {
#define FIELD(mode, result, name, parameters, arguments) .name = unused_##name,
    sp_host_callbacks table = {SP_HOST_CALLBACKS(FIELD)};
#undef FIELD
    if (delivered) table.input_delivered = delivered;
    if (activated) table.input_activated = activated;
    if (buttons) table.mouse_buttons_changed = buttons;
    const char *failure = sp_host_callbacks_install(&table);
    if (failure) {
        fprintf(stderr, "FAIL: the callback table does not install: %s\n", failure);
        exit(1);
    }
}

void inputPageStart(int *argc, char ***argv) { mainWindowStart(argc, argv); }

static const char pageSource[] =
    "<!doctype html><html><body style='margin:0;height:3000px'>"
    "<div id=target style='position:absolute;left:10px;top:10px;width:100px;height:50px;background:#888'></div>"
    "<input id=field style='position:absolute;left:10px;top:200px;width:200px;height:30px;box-sizing:border-box'>"
    "<script>"
    "const types = ['pointerdown', 'pointerup', 'pointermove', 'click', 'dblclick', 'keydown', 'keyup', 'input', 'focus', 'blur',"
    " 'scroll', 'scrollend', 'wheel'];"
    "for (const type of types) addEventListener(type, (event) => {"
    " window.webkit.messageHandlers.record.postMessage(JSON.stringify({type: event.type, trusted: event.isTrusted,"
    " x: event.clientX ?? null, y: event.clientY ?? null, button: event.button ?? null, buttons: event.buttons ?? null,"
    " detail: event.detail ?? null, key: event.key ?? null, code: event.code ?? null, shift: event.shiftKey ?? null,"
    " scrollY: window.scrollY, focused: document.hasFocus(), value: document.getElementById('field').value}));"
    "}, true);"
    "addEventListener('contextmenu', (event) => event.preventDefault());"
    "</script></body></html>";

static void recordReceived(WebKitUserContentManager *manager, WebKitJavascriptResult *result, inputPage *page) {
    (void)manager;
    JSCValue *value = webkit_javascript_result_get_js_value(result);
    g_ptr_array_add(page->records, jsc_value_to_string(value));
    eventWake();
}

inputPage *inputPageCreate(int x, int y) {
    inputPage *page = g_new0(inputPage, 1);
    page->records = g_ptr_array_new_with_free_func(g_free);
    mainWindow created = mainWindowCreate(x, y, 400, 300, pageSource);
    page->window = created.window;
    page->view = created.webview;
    // The page looks up the handler at each event, which comes after the load, so the handler is registered in time.
    WebKitUserContentManager *manager = webkit_web_view_get_user_content_manager(page->view);
    webkit_user_content_manager_register_script_message_handler(manager, "record");
    g_signal_connect(manager, "script-message-received::record", G_CALLBACK(recordReceived), page);
    return page;
}

void inputPageWaitLoaded(inputPage *page) { mainWindowWaitLoaded((mainWindow){page->window, page->view}); }

inputPage *inputPageOpen(int x, int y) {
    inputPage *page = inputPageCreate(x, y);
    gtk_widget_show(GTK_WIDGET(page->window));
    inputPageWaitLoaded(page);
    return page;
}

static const char *typeOf(const char *record, char *buffer, size_t size) {
    const char *start = strstr(record, "\"type\":\"");
    if (!start) return "";
    start += 8;
    const char *end = strchr(start, '"');
    size_t length = end ? (size_t)(end - start) : 0;
    if (length >= size) length = size - 1;
    memcpy(buffer, start, length);
    buffer[length] = '\0';
    return buffer;
}

int inputPageCount(inputPage *page, const char *type) {
    int count = 0;
    char buffer[32];
    for (guint index = 0; index < page->records->len; index++) {
        if (strcmp(typeOf(g_ptr_array_index(page->records, index), buffer, sizeof buffer), type) == 0) count++;
    }
    return count;
}

typedef struct {
    inputPage *page;
    const char *type;
    int count;
} recordWait;

static bool recorded(void *context) {
    recordWait *wait = context;
    return inputPageCount(wait->page, wait->type) >= wait->count;
}

const char *inputPageWait(inputPage *page, const char *type, int count) {
    recordWait wait = {page, type, count};
    char *what = g_strdup_printf("record %d of %s", count, type);
    eventWait(what, recorded, &wait);
    g_free(what);
    char buffer[32];
    for (guint index = page->records->len; index > 0; index--) {
        const char *record = g_ptr_array_index(page->records, index - 1);
        if (strcmp(typeOf(record, buffer, sizeof buffer), type) == 0) return record;
    }
    return "";
}

bool inputRecordHas(const char *record, const char *text) { return record && strstr(record, text) != NULL; }

typedef struct {
    char *json;
    bool done;
} evaluation;

static void evaluated(GObject *source, GAsyncResult *result, gpointer data) {
    evaluation *answer = data;
    GError *error = NULL;
    JSCValue *value = webkit_web_view_call_async_javascript_function_finish(WEBKIT_WEB_VIEW(source), result, &error);
    if (value) {
        answer->json = jsc_value_to_json(value, 0);
        g_object_unref(value);
    } else {
        answer->json = g_strdup_printf("error: %s", error->message);
        g_error_free(error);
    }
    answer->done = true;
}

static bool answered(void *context) { return ((evaluation *)context)->done; }

char *inputPageEvaluate(inputPage *page, const char *script) {
    evaluation answer = {0};
    webkit_web_view_call_async_javascript_function(page->view, script, -1, NULL, NULL, NULL, NULL, evaluated, &answer);
    eventWait("the answer of a script", answered, &answer);
    return answer.json;
}

static bool destroyed;
static void viewDestroyed(GtkWidget *widget, gpointer data) {
    (void)widget;
    (void)data;
    destroyed = true;
}
static bool isDestroyed(void *context) { (void)context; return destroyed; }

void inputPageClose(inputPage *page) {
    destroyed = false;
    g_signal_connect(page->view, "destroy", G_CALLBACK(viewDestroyed), NULL);
    gtk_widget_destroy(GTK_WIDGET(page->window));
    eventWait("the destruction of the web view", isDestroyed, NULL);
    inputPageForget(page);
}

void inputPageForget(inputPage *page) {
    g_ptr_array_free(page->records, TRUE);
    g_free(page);
}
