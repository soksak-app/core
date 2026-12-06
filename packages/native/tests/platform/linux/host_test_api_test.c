// The native test interface of the host tests on Linux (support/host_test_api.h): the call function and the enter function that
// a test passes to the start of the main-thread protocol end the process with their name; a test window is a GtkWindow of its size that is shown where it is not on screen, its creation and its close
// refuse another thread, a size that is not positive and finite and a missing result, the titled window has the decorations of the
// window manager, the main web view fills the box of the window and loads a page of the fixture folder and refuses another name,
// its wait runs on a thread that is not the main thread, and the reads of the library refuse another thread and a missing window,
// and the end of the interface refuses an open window and leaves no child process of the test.
#define _GNU_SOURCE
#include "support/event_wait.h"
#include "support/host_test_api.h"
#include "support/main_window.h"
#include "window_facts.h"

#include <math.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "");
    if (!passed) failures++;
}

// Runs a function of the interface on a thread of its own, as a test goroutine runs it, and returns its message.
typedef struct {
    void *window;
    void *webview;
    const char *message;
    gint returned;
} offMainCall;

static gpointer createOffMain(gpointer data) {
    offMainCall *call = data;
    call->message = sp_host_test_window_create(100, 100, &call->window);
    return NULL;
}

static gpointer loadedOffMain(gpointer data) {
    offMainCall *call = data;
    call->message = sp_host_test_webview_loaded(call->webview);
    g_atomic_int_set(&call->returned, 1);
    eventWake();
    return NULL;
}

static gpointer regionsOffMain(gpointer data) {
    offMainCall *call = data;
    uint64_t count = 0;
    call->message = sp_host_test_window_image_regions((uintptr_t)call->window, &count);
    return NULL;
}

static gpointer endOffMain(gpointer data) {
    offMainCall *call = data;
    call->message = sp_host_test_end();
    return NULL;
}

// Runs a function that must end the process in a child, which must end with SIGABRT and write name to the standard error.
static void checkAborts(void (*run)(void), const char *name, const char *label) {
    int output[2];
    if (pipe(output) != 0) { perror("pipe"); exit(2); }
    fflush(NULL);
    pid_t child = fork();
    if (child < 0) { perror("fork"); exit(2); }
    if (child == 0) {
        close(output[0]);
        if (dup2(output[1], STDERR_FILENO) < 0) _exit(2);
        close(output[1]);
        run();
        _exit(3);
    }
    close(output[1]);
    char text[1024];
    size_t length = 0;
    for (;;) {
        ssize_t count = read(output[0], text + length, sizeof(text) - 1 - length);
        if (count < 0) { perror("read"); exit(2); }
        length += (size_t)count;
        if (count == 0 || length == sizeof(text) - 1) break;
    }
    text[length] = '\0';
    close(output[0]);
    int status = 0;
    if (waitpid(child, &status, 0) != child) { perror("waitpid"); exit(2); }
    check(WIFSIGNALED(status) && WTERMSIG(status) == SIGABRT && strstr(text, name) != NULL, label, text);
}

static void callWithoutHandoff(void) { sp_host_test_call_without_handoff(NULL); }
static void enterWithoutHandoff(void) { sp_host_test_enter_without_handoff(NULL, NULL, 0, 0); }

static bool returned(void *data) { return g_atomic_int_get(&((offMainCall *)data)->returned); }

static bool laidOut(void *view) { return gtk_widget_get_allocated_width(view) > 1; }

static void runOffMain(GThreadFunc function, offMainCall *call) {
    g_thread_join(g_thread_new("host-test-call", function, call));
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);

    checkAborts(callWithoutHandoff, "sp_host_test_call_without_handoff: the tests of the Go host install no handoff of purego",
                "the call function of the tests ends the process with its name");
    checkAborts(enterWithoutHandoff, "sp_host_test_enter_without_handoff: the tests of the Go host install no handoff of purego",
                "the enter function of the tests ends the process with its name");

    void *window = (void *)1;
    check(sp_host_test_window_create(0, 100, &window) != NULL && window == NULL, "a size that is not positive is refused", NULL);
    check(sp_host_test_window_create(NAN, 100, &window) != NULL && window == NULL, "a size that is not finite is refused", NULL);
    check(sp_host_test_window_create(100, 100, NULL) != NULL, "a missing result address is refused", NULL);
    offMainCall offMain = {.window = (void *)1};
    runOffMain(createOffMain, &offMain);
    check(offMain.message != NULL && offMain.window == NULL, "a creation off the main thread is refused", offMain.message);

    const char *message = sp_host_test_window_create(320, 200, &window);
    check(message == NULL && GTK_IS_WINDOW(window), "a window is created", message);
    GtkWidget *widget = window;
    check(gtk_widget_get_mapped(widget) && !gtk_window_get_decorated(window) && !sp_window_on_screen(window),
        "the window is borderless and shown where it is not on screen", NULL);
    GtkWidget *box = gtk_bin_get_child(GTK_BIN(window));
    check(GTK_IS_BOX(box) && gtk_widget_get_allocated_width(box) == 320 && gtk_widget_get_allocated_height(box) == 200,
        "the box of the window has the size of the window", NULL);

    void *titled = NULL;
    message = sp_host_test_window_create_titled(200, 100, &titled);
    check(message == NULL && GTK_IS_WINDOW(titled) && gtk_window_get_decorated(titled) && gtk_window_get_resizable(titled),
        "a titled window has the decorations of the window manager and a resizable frame", message);

    void *webview = (void *)1;
    check(sp_host_test_window_main_webview((uintptr_t)window, "../main-page.html", &webview) != NULL && webview == NULL,
        "a fixture name with a path is refused", NULL);
    check(sp_host_test_window_main_webview(0, "main-page.html", &webview) != NULL && webview == NULL, "a missing window is refused",
        NULL);
    message = sp_host_test_window_main_webview((uintptr_t)window, "main-page.html", &webview);
    check(message == NULL && WEBKIT_IS_WEB_VIEW(webview), "a main web view is created", message);
    check(sp_host_test_webview_loaded(webview) != NULL, "the wait for the load refuses the main thread", NULL);
    offMainCall load = {.webview = webview};
    GThread *waiter = g_thread_new("host-test-load", loadedOffMain, &load);
    eventWait("the wait for the main page returns", returned, &load);
    g_thread_join(waiter);
    check(load.message == NULL, "the main page loads", load.message);
    // GTK lays the new web view out in the next frame of the window.
    eventWait("the main web view is laid out", laidOut, webview);
    check(gtk_widget_get_parent(webview) == box && gtk_widget_get_allocated_width(webview) == 320
        && gtk_widget_get_allocated_height(webview) == 200, "the main web view fills the box of the window", NULL);
    const char *uri = webkit_web_view_get_uri(webview);
    check(uri && g_str_has_suffix(uri, "/tests/platform/linux/fixtures/main-page.html"), "the main page is the page of the fixture folder",
        uri);

    uint64_t count = 1;
    message = sp_host_test_window_image_regions((uintptr_t)window, &count);
    check(message == NULL && count == 0, "a window without a surface holds no image region", message);
    offMainCall regions = {.window = window};
    runOffMain(regionsOffMain, &regions);
    check(regions.message != NULL, "a read off the main thread is refused", NULL);
    bool waiting = true, decision = true, modal = true;
    message = sp_host_test_window_keys_wait((uintptr_t)window, &waiting, &decision, &modal);
    check(message == NULL && !waiting && !decision && !modal, "the keys of a new window do not wait", message);
    check(sp_host_test_window_keys_wait(0, &waiting, &decision, &modal) != NULL, "a read of a missing window is refused", NULL);
    check(sp_host_test_region_present_lease(window, 1, 2, 3) != NULL, "a present into a widget that is no region is refused", NULL);
    char refusal[64];
    check(sp_host_test_document_store_close("/", refusal, sizeof refusal) != NULL, "the end of a data store refuses the main thread",
        NULL);
    check(!sp_host_test_document_store_is_open("/"), "the query of a data store on the main thread reports false", NULL);

    check(sp_host_test_end() != NULL, "the end refuses a window that is not closed", NULL);
    check(sp_host_test_window_close(titled) == NULL, "the titled window closes", NULL);
    check(sp_host_test_window_close(window) == NULL, "the window closes", NULL);
    check(sp_host_test_window_close(NULL) != NULL, "a close of a missing window is refused", NULL);
    offMainCall end = {0};
    runOffMain(endOffMain, &end);
    check(end.message != NULL, "the end refuses a thread that is not the main thread", NULL);
    // The end releases the web context of the main web views and waits until the web and network processes of WebKit exited; the
    // test runner fails the test for each process that remains after its exit.
    message = sp_host_test_end();
    check(message == NULL, "the end of the interface ends the processes of the test", message);
    mainWindowEnd();
    return failures ? 1 : 0;
}
