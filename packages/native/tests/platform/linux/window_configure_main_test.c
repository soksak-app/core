// The host makes the main web view draw no background of its own and fits the theme of the window to the dark or the light
// scheme (packages/native/src/platform/linux/webview.c).
#include "host_api_webview.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static bool preferDark(GtkWindow *window) {
    gboolean dark = FALSE;
    g_object_get(gtk_widget_get_settings(GTK_WIDGET(window)), "gtk-application-prefer-dark-theme", &dark, NULL);
    return dark;
}

typedef struct {
    bool done;
    char *value;
} scriptResult;

static void evaluated(GObject *source, GAsyncResult *result, gpointer data) {
    scriptResult *answer = data;
    GError *error = NULL;
    JSCValue *value = webkit_web_view_evaluate_javascript_finish(WEBKIT_WEB_VIEW(source), result, &error);
    answer->value = value ? jsc_value_to_string(value) : g_strdup(error->message);
    if (value) g_object_unref(value);
    if (error) g_error_free(error);
    answer->done = true;
}
static bool scriptDone(void *context) { return ((scriptResult *)context)->done; }

// Reads the color scheme that the page sees.
static char *pageScheme(WebKitWebView *webview) {
    scriptResult answer = {0};
    const char *script = "matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'";
    webkit_web_view_evaluate_javascript(webview, script, -1, NULL, NULL, NULL, evaluated, &answer);
    eventWait("the page answers its color scheme", scriptDone, &answer);
    return answer.value;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    mainWindow window = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body></body></html>");
    check(!nativeWindowConfigureMain((uintptr_t)window.window, true),
          "a window without a registered main web view is not configured");

    char *failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    if (failure) {
        fprintf(stderr, "FAIL: the main web view is not registered: %s\n", failure);
        return 1;
    }
    gtk_widget_show(GTK_WIDGET(window.window));
    mainWindowWaitLoaded(window);

    check(nativeWindowConfigureMain((uintptr_t)window.window, true), "the window with a main web view is configured");
    GdkRGBA background;
    webkit_web_view_get_background_color(window.webview, &background);
    check(background.alpha == 0, "the main web view draws no background of its own");
    check(preferDark(window.window), "the dark scheme selects the dark variant of the theme of the window");
    char *scheme = pageScheme(window.webview);
    check(strcmp(scheme, "dark") == 0, "the page of the main web view sees the dark scheme");
    g_free(scheme);

    check(nativeWindowConfigureMain((uintptr_t)window.window, false), "the window is configured again for the light scheme");
    check(!preferDark(window.window), "the light scheme selects the light variant of the theme of the window");
    scheme = pageScheme(window.webview);
    check(strcmp(scheme, "light") == 0, "the page of the main web view sees the light scheme");
    g_free(scheme);

    mainWindowEnd();
    return failures ? 1 : 0;
}
