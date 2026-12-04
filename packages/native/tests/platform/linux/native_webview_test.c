// The native web views of the host on Linux (host_api_webview.h, docs/spec/native-modals.md): a view is created only in a window
// with a registered main web view, in the window composition above the main web view and below the views made before it; it runs
// the script of the host at the start of each document, resolves an address against the address of the main page, reports each
// commit and each string message of a document of the origin of the main page and refuses any other message, takes a frame in
// the coordinates of the main page, shows and hides, receives the background flag and the scripts of the host, takes the input
// registration, rises above the other views and takes the keyboard as a modal, reports the end of its web process and ends with
// its close.
#include "host_api_webview.h"
#include "host_api_window.h"
#include "host_callbacks.h"
#include "webview_geometry.h"
#include "webview_input.h"
#include "support/event_wait.h"
#include "support/main_window.h"
#include "support/records.h"

#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <json-glib/json-glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "");
    if (!passed) failures++;
}

// The deliveries of the native callbacks, as "<identifier> <text>" in their order.
static GPtrArray *commits;
static GPtrArray *messages;
static GPtrArray *terminations;

static void nativeCommitted(unsigned long long identifier, char *url) {
    g_ptr_array_add(commits, g_strdup_printf("%llu %s", identifier, url ? url : "(none)"));
}
static void nativeMessage(unsigned long long identifier, char *message) {
    g_ptr_array_add(messages, g_strdup_printf("%llu %s", identifier, message));
}
static void nativeTerminated(unsigned long long identifier) { g_ptr_array_add(terminations, g_strdup_printf("%llu", identifier)); }

typedef struct {
    GPtrArray *list;
    const char *text;
} delivery;

static bool delivered(void *context) {
    delivery *wait = context;
    for (guint index = 0; index < wait->list->len; index++)
        if (strcmp(g_ptr_array_index(wait->list, index), wait->text) == 0) return true;
    return false;
}

static void waitDelivery(GPtrArray *list, const char *text) {
    delivery wait = {list, text};
    eventWait(text, delivered, &wait);
}

static bool logged(void *text) { return testRecordFind("native.record.error", "text", text) != NULL; }

// The text of the first error record whose text starts with prefix, or NULL.
static const char *loggedStart(const char *prefix) {
    testRecordsDrain();
    for (guint index = 0; index < testRecords->len; index++) {
        const test_record *record = g_ptr_array_index(testRecords, index);
        const char *text = strcmp(record->name, "native.record.error") == 0 ? testRecordString(record, "text") : NULL;
        if (text && g_str_has_prefix(text, prefix)) return text;
    }
    return NULL;
}
static bool loggedPrefix(void *prefix) { return loggedStart(prefix) != NULL; }

// The pages of the scheme app of the check.
static void serve(WebKitURISchemeRequest *request, gpointer data) {
    (void)data;
    const char *path = webkit_uri_scheme_request_get_path(request);
    const char *html = NULL;
    if (strcmp(path, "/index.html") == 0) {
        html = "<!doctype html><html><body style='margin:0;background:rgb(0,0,255)'></body></html>";
    } else if (strcmp(path, "/modal.html") == 0) {
        html = "<!doctype html><html><body style='margin:0;background:rgb(255,0,0)'><script>"
               "window.webkit.messageHandlers.soksak.postMessage('loaded ' + location.search + ' ' + window.started);"
               "</script></body></html>";
    } else if (strcmp(path, "/number.html") == 0) {
        html = "<!doctype html><html><body><script>window.webkit.messageHandlers.soksak.postMessage(5);</script></body></html>";
    }
    if (!html) {
        GError *error = g_error_new_literal(G_IO_ERROR, G_IO_ERROR_NOT_FOUND, "not found");
        webkit_uri_scheme_request_finish_error(request, error);
        g_error_free(error);
        return;
    }
    GInputStream *stream = g_memory_input_stream_new_from_data(g_strdup(html), (gssize)strlen(html), g_free);
    webkit_uri_scheme_request_finish(request, stream, (gint64)strlen(html), "text/html");
    g_object_unref(stream);
}

static bool loadedAt(void *view) {
    const char *uri = webkit_web_view_get_uri(view);
    return !webkit_web_view_is_loading(view) && uri && strcmp(uri, "app://host/index.html") == 0;
}

static bool mapped(void *widget) { return gtk_widget_get_mapped(widget); }

// The number that the page of the view writes to its title at each of its animation frames, or -1 before the first.
static long frameCount(WebKitWebView *view) {
    const char *title = webkit_web_view_get_title(view);
    return title && title[0] != '\0' ? strtol(title, NULL, 10) : -1;
}

typedef struct {
    WebKitWebView *view;
    long after;
} framesWait;

// Whether the page drew 3 animation frames after the count of the wait, a count that only a page that renders reaches.
static bool framesDrawn(void *context) {
    framesWait *wait = context;
    return frameCount(wait->view) >= wait->after + 3;
}

// The widget whose GdkWindow GDK gives a pointer at (x, y) of the window: the X server moves the pointer there, and GDK finds the
// window under it through the order and the input regions of its windows.
static GtkWidget *widgetAt(GtkWindow *window, int x, int y) {
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window));
    Display *display = GDK_WINDOW_XDISPLAY(surface);
    XWarpPointer(display, None, GDK_WINDOW_XID(surface), 0, 0, 0, 0, x, y);
    XSync(display, False);
    GdkDevice *pointer = gdk_seat_get_pointer(gdk_display_get_default_seat(gdk_display_get_default()));
    GdkWindow *under = gdk_device_get_window_at_position(pointer, NULL, NULL);
    gpointer data = NULL;
    if (under) gdk_window_get_user_data(under, &data);
    return data;
}

static bool inWidget(GtkWidget *widget, void *ancestor) {
    return widget && (widget == ancestor || gtk_widget_is_ancestor(widget, ancestor));
}

typedef struct {
    GtkWindow *window;
    int x, y;
    void *view;
} pointWait;

static bool pointIn(void *context) {
    pointWait *wait = context;
    return inWidget(widgetAt(wait->window, wait->x, wait->y), wait->view);
}

// The view of the hit test of the library at (x, y) of window.
static gint64 hitView(GtkWindow *window, double x, double y) {
    char *text = main_sp_window_hit((uintptr_t)window, x, y);
    if (!text) return 0;
    JsonParser *parser = json_parser_new();
    gint64 view = 0;
    if (json_parser_load_from_data(parser, text, -1, NULL))
        view = json_object_get_int_member(json_node_get_object(json_parser_get_root(parser)), "view");
    g_object_unref(parser);
    free(text);
    return view;
}

typedef struct {
    GtkWidget *view;
    GtkWidget *composition;
    int x, y, width, height;
} frameWait;

static bool framed(void *context) {
    frameWait *wait = context;
    int x = -1, y = -1;
    if (!gtk_widget_translate_coordinates(wait->view, wait->composition, 0, 0, &x, &y)) return false;
    return x == wait->x && y == wait->y && gtk_widget_get_allocated_width(wait->view) == wait->width &&
           gtk_widget_get_allocated_height(wait->view) == wait->height;
}

static const char script[] = "window.started = 'started';";

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    testRecordsStoreEverything();
    commits = g_ptr_array_new_with_free_func(g_free);
    messages = g_ptr_array_new_with_free_func(g_free);
    terminations = g_ptr_array_new_with_free_func(g_free);
    sp_host_callbacks callbacks = {
#define FIELD(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_CALLBACKS(FIELD)
#undef FIELD
    };
    callbacks.native_committed = nativeCommitted;
    callbacks.native_message = nativeMessage;
    callbacks.native_terminated = nativeTerminated;
    const char *installed = sp_host_callbacks_install(&callbacks);
    if (installed) {
        fprintf(stderr, "FAIL: the callbacks are not installed: %s\n", installed);
        return 1;
    }

    mainWindow window = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body></body></html>");
    mainWindowWaitLoaded(window);
    check(nativeWebviewCreate((uintptr_t)window.window, 1, "modal:none", script, 0, 0, 10, 10, false, false) == NULL,
          "a window without a registered main web view makes no native web view", NULL);
    check(logged("the window has no registered main web view"), "the refusal is in the log", NULL);

    webkit_web_context_register_uri_scheme(webkit_web_view_get_context(window.webview), "app", serve, NULL, NULL);
    webkit_web_view_load_uri(window.webview, "app://host/index.html");
    eventWait("the main page of the scheme app loads", loadedAt, window.webview);
    char *failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    check(failure == NULL, "the main web view is registered", failure);
    free(failure);
    gtk_widget_show(GTK_WIDGET(window.window));
    eventWait("the window is mapped", mapped, window.window);
    GtkWidget *composition = gtk_widget_get_parent(GTK_WIDGET(window.webview));

    WebKitWebView *first = nativeWebviewCreate((uintptr_t)window.window, 5, "modal:first", script, 10, 20, 100, 80, true, true);
    check(first != NULL && WEBKIT_IS_WEB_VIEW(first), "a native web view is created", NULL);
    check(gtk_widget_get_parent(GTK_WIDGET(first)) == composition, "the view stands in the window composition", NULL);
    check(!gtk_widget_get_visible(GTK_WIDGET(first)), "a view created hidden is hidden", NULL);
    check(strcmp(gtk_widget_get_name(GTK_WIDGET(first)), "modal:first") == 0, "the view carries its name", NULL);
    check(webkit_web_view_get_context(first) == webkit_web_view_get_context(window.webview),
          "the view shares the web context of the main web view", NULL);
    check(webkit_web_view_get_user_content_manager(first) != webkit_web_view_get_user_content_manager(window.webview),
          "the view has a user content manager of its own", NULL);
    check(webviewInputRegistered(first), "the view takes the input registration", NULL);
    GdkRGBA background;
    webkit_web_view_get_background_color(first, &background);
    check(background.alpha == 0, "a transparent view draws no background", NULL);

    check(nativeWebviewNavigate(first, "/modal.html?n=1"), "a navigation to a path of the main page runs", NULL);
    waitDelivery(commits, "5 app://host/modal.html?n=1");
    check(true, "the commit of the document reaches the host with its address", NULL);
    waitDelivery(messages, "5 loaded ?n=1 started");
    check(true, "the document runs the script of the host first and its message reaches the host", NULL);
    check(!nativeWebviewNavigate(first, "http://[::1"), "an address that does not resolve is refused", NULL);

    nativeWebviewBounds(first, 30.4, 40.6, 120, 90);
    nativeWebviewHidden(first, false);
    frameWait frame = {GTK_WIDGET(first), composition, 30, 41, 120, 90};
    eventWait("the view takes its frame", framed, &frame);
    check(true, "the view takes its frame rounded to logical pixels", NULL);
    pointWait inFirst = {window.window, 60, 70, first};
    eventWait("the pointer over the view reaches the view", pointIn, &inFirst);
    check(true, "the pointer over the view reaches the view", NULL);
    check(hitView(window.window, 60, 70) == (gint64)(uintptr_t)first, "the hit test finds the view", NULL);
    check(hitView(window.window, 20, 70) == (gint64)(uintptr_t)window.webview, "the hit test beside the view finds the main page",
          NULL);
    // The page of a modal does not give the modal the keyboard by itself: WebKitGTK focuses a web view for its page with
    // gtk_widget_grab_focus outside an input event, as this call does.
    GtkWidget *keyboardBefore = gtk_window_get_focus(window.window);
    gtk_widget_grab_focus(GTK_WIDGET(first));
    check(gtk_window_get_focus(window.window) == keyboardBefore &&
              testRecordFind("native.webview.page_focus_refused", NULL, NULL) != NULL,
          "a focus of the modal outside an input event leaves the keyboard where it is", NULL);
    // The corner radius of a modal clips its drawing, so the main page shows in its corners.
    mainWindowWaitPixel(window.window, 60, 70, 0xff0000, "the modal shows its page");
    unsigned long page = mainWindowPixel(window.window, 20, 70);
    modalViewConfigure(first, "First", 20);
    mainWindowWaitPixel(window.window, 31, 42, page, "the round corner of the modal shows the main page");
    check(mainWindowPixel(window.window, 60, 70) == 0xff0000, "the modal draws inside its round corners", NULL);
    modalViewConfigure(first, "First", 0);
    mainWindowWaitPixel(window.window, 31, 42, 0xff0000, "the radius 0 draws the square corners of the modal");
    check(true, "the modal with the radius 0 draws its square corners", NULL);
    // WebKitGTK renders a mapped web view of a window that another window covers, so a modal draws its animation frames while a
    // window covers its window, as the macOS library makes a modal render while its window is occluded.
    nativeWebviewEval(first,
        "(function frame(count) { document.title = String(count); requestAnimationFrame(() => frame(count + 1)); })(0); 0");
    framesWait started = {first, -1};
    eventWait("the modal draws animation frames", framesDrawn, &started);
    GtkWidget *cover = gtk_window_new(GTK_WINDOW_TOPLEVEL);
    gtk_window_set_default_size(GTK_WINDOW(cover), 400, 320);
    gtk_window_move(GTK_WINDOW(cover), 0, 0);
    gtk_widget_show(cover);
    eventWait("the cover window is mapped", mapped, cover);
    XSync(GDK_WINDOW_XDISPLAY(gtk_widget_get_window(cover)), False);
    check(mainWindowPixel(window.window, 60, 70) != 0xff0000, "the cover window covers the modal", NULL);
    framesWait covered = {first, frameCount(first)};
    eventWait("the covered modal draws animation frames", framesDrawn, &covered);
    check(true, "the page of a covered modal draws its animation frames", NULL);
    gtk_widget_destroy(cover);

    nativeWebviewBackground(first, true);
    nativeWebviewEval(first, "window.webkit.messageHandlers.soksak.postMessage('background ' + window.__soksakBackground)");
    waitDelivery(messages, "5 background true");
    check(true, "the document receives the background flag and the script of the host", NULL);
    check(nativeWebviewNavigate(first, "modal.html?n=2"), "a relative address runs", NULL);
    waitDelivery(messages, "5 loaded ?n=2 started");
    nativeWebviewEval(first, "window.webkit.messageHandlers.soksak.postMessage('again ' + window.__soksakBackground)");
    waitDelivery(messages, "5 again true");
    check(true, "a new document receives the background flag at its commit", NULL);
    nativeWebviewEval(first, "throw new Error('broken')");
    eventWait("the failed script is in the log", loggedPrefix, "a script of the host failed: ");
    const char *failed = loggedStart("a script of the host failed: ");
    check(strstr(failed, "broken") != NULL, "a script of the host that fails is in the log with its error", failed);

    WebKitWebView *second = nativeWebviewCreate((uintptr_t)window.window, 6, "modal:second", script, 30, 41, 120, 90, false, true);
    check(second != NULL, "a second view is created", NULL);
    frameWait secondFrame = {GTK_WIDGET(second), composition, 30, 41, 120, 90};
    eventWait("the second view takes its frame", framed, &secondFrame);
    check(widgetAt(window.window, 60, 70) != NULL && inWidget(widgetAt(window.window, 60, 70), first),
          "a new view stands below the views made before it", NULL);
    check(hitView(window.window, 60, 70) == (gint64)(uintptr_t)first, "the hit test finds the earlier view", NULL);
    modalViewConfigure(second, "Second", 8);
    check(strcmp(atk_object_get_name(gtk_widget_get_accessible(GTK_WIDGET(second))), "Second") == 0,
          "the modal carries its title for accessibility", NULL);
    modalViewFocus(second, 1);
    pointWait inSecond = {window.window, 60, 70, second};
    eventWait("the raised modal takes the pointer", pointIn, &inSecond);
    check(hitView(window.window, 60, 70) == (gint64)(uintptr_t)second, "the raised modal stands above the other view", NULL);
    check(gtk_window_get_focus(window.window) == GTK_WIDGET(second), "the raised modal takes the keyboard", NULL);
    modalViewFocus(second, 0);
    check(gtk_window_get_focus(window.window) == GTK_WIDGET(window.webview), "the keyboard returns to the workbench", NULL);

    check(nativeWebviewNavigate(second, "/number.html"), "the second view loads a page that posts a number", NULL);
    eventWait("the message that is not a string is refused", logged, "a message that is not a string is refused");
    check(true, "a message that is not a string is refused", NULL);
    check(nativeWebviewNavigate(second, "app://other/modal.html"), "the second view loads a page of another origin", NULL);
    eventWait("the message of another origin is refused", logged,
              "a message of a document outside the origin of the main page is refused");
    check(true, "a message of another origin is refused", NULL);
    for (guint index = 0; index < messages->len; index++)
        check(g_str_has_prefix(g_ptr_array_index(messages, index), "5 "), "no message of the second view reaches the host",
              g_ptr_array_index(messages, index));

    webkit_web_view_terminate_web_process(second);
    waitDelivery(terminations, "6");
    check(logged("the web process of a native web view was terminated by the API"), "the end of the web process is in the log",
          NULL);

    nativeWebviewHidden(first, true);
    check(!gtk_widget_get_visible(GTK_WIDGET(first)), "a view hides", NULL);
    g_object_ref(first);
    nativeWebviewClose(first);
    check(gtk_widget_get_parent(GTK_WIDGET(first)) == NULL, "the close removes the view from the composition", NULL);
    check(!webviewInputRegistered(first), "the close ends the input registration", NULL);
    g_object_unref(first);
    nativeWebviewHidden(first, false);
    check(logged("the visibility names no native web view"), "an operation on a closed view is refused", NULL);
    nativeWebviewClose(second);

    mainWindowEnd();
    if (failures) return 1;
    printf("PASS: native_webview_test\n");
    return 0;
}
