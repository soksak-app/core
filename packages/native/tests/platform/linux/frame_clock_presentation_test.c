// Measures whether the after-paint signal of the frame clock of a toplevel GtkWindow, after a script changed the DOM of its
// WebKitWebView, shows that change in the pixels of the X window. The presentation wait of the Linux host needs a signal that
// ends after the window shows a DOM change; this test records, for each change, every after-paint from the script call until
// the window shows the change: the frame counter of the frame clock, the time since the script call, whether the script reply
// had arrived, and the pixel that XGetImage reads from the X window of the toplevel on the display connection of GDK, so the
// read follows every drawing request of that paint.
//
// Two pages run: an idle page, whose only rendering update after a script change is the change itself, and a busy page, whose
// requestAnimationFrame callback moves a box in every frame, so the frame clock paints the window in every display frame. On the
// busy page each change starts when the page reports the start of a rendering update, so the script runs while an update
// without the change is in flight; a change started at an arbitrary time meets that state only by timing. The test makes no
// assumption about the refresh rate: it counts the frames that the frame clock delivered and reports the refresh
// interval that the frame clock read.
//
// The test passes when every change becomes visible at an after-paint within its time limit, and when on the busy page an
// after-paint after the script reply still shows the earlier color: the decision that the presentation wait of the Linux host
// ends at the end of the next presentation update that a patch of the WebKit fork adds, and not at the next after-paint, rests
// on that fact. It prints one line for each after-paint and a summary for each page: the number of changes whose first
// after-paint after the script reply showed the change, and the number of after-paints after the reply that still showed the
// earlier color.
#include <gdk/gdkx.h>
#include <gtk/gtk.h>
#include <errno.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/wait.h>
#include <unistd.h>
#include <webkit2/webkit2.h>
#include <X11/Xlib.h>
#include <X11/Xutil.h>

enum { WIDTH = 240, HEIGHT = 160, SAMPLE_X = 120, SAMPLE_Y = 100, CHANGES = 12 };
// Time limit of one page; an earlier end of the measurement removes it.
enum { PAGE_LIMIT_SECONDS = 30 };

static const uint32_t COLORS[2] = {0xff0000, 0x0000ff};

// The idle page: one color fills the page.
static const char *IDLE_PAGE =
    "<!doctype html><html><body style='margin:0;background:rgb(255,0,0)'></body></html>";
// The busy page: the same fill, and a box in the top 20 pixels that each animation frame moves, so every display frame has a
// rendering update. The sampled pixel is outside the box. Each animation frame callback posts the message "frame", which the
// web process sends at the start of its rendering update.
static const char *BUSY_PAGE =
    "<!doctype html><html><body style='margin:0;background:rgb(255,0,0)'>"
    "<div id=box style='position:absolute;left:0;top:0;width:20px;height:20px;background:rgb(0,255,0)'></div>"
    "<script>let x=0;function step(){x=(x+1)%200;box.style.left=x+'px';"
    "window.webkit.messageHandlers.frame.postMessage(x);requestAnimationFrame(step)}"
    "requestAnimationFrame(step)</script></body></html>";

typedef enum { STATE_LOADING, STATE_SETTLING, STATE_WAITING, STATE_DONE } State;

typedef struct {
    const char *name;
    const char *html;
    bool expect_stale;     // the page draws in every frame, and each change starts while a rendering update is in flight
    bool armed;            // the next "frame" message of the page starts the next change
    GtkWidget *window;
    WebKitWebView *view;
    GdkFrameClock *clock;
    gulong paint_handler;
    guint limit;
    State state;
    int change;            // index of the change that the measurement waits for
    uint32_t expected;     // the color that the change sets
    int64_t called;        // monotonic time of the script call, microseconds
    int64_t replied;       // monotonic time of the script reply, 0 before it
    int64_t call_frame;    // frame counter at the script call
    int64_t reply_frame;   // frame counter at the script reply
    int paints_after_reply;
    // Summary over the changes.
    int first_after_reply_shows;
    int stale_after_reply;
    int max_stale_after_reply;
    int64_t max_visible_us;
    int visible_changes;
    bool failed;
    int pending;           // script calls whose reply has not arrived
    GMainLoop *loop;
} Page;

static int failures;

static void check(bool condition, const char *page, const char *message) {
    fprintf(condition ? stdout : stderr, "%s: %s: %s\n", condition ? "PASS" : "FAIL", page, message);
    if (!condition) failures++;
}

// Reads one pixel of the X window of the toplevel as 0xRRGGBB, on the display connection of GDK.
static bool read_pixel(Page *page, uint32_t *rgb) {
    GdkWindow *gdk_window = gtk_widget_get_window(page->window);
    Display *display = GDK_WINDOW_XDISPLAY(gdk_window);
    Window xid = GDK_WINDOW_XID(gdk_window);
    gdk_x11_display_error_trap_push(gdk_window_get_display(gdk_window));
    XImage *image = XGetImage(display, xid, SAMPLE_X, SAMPLE_Y, 1, 1, AllPlanes, ZPixmap);
    int error = gdk_x11_display_error_trap_pop(gdk_window_get_display(gdk_window));
    if (image == NULL || error != 0) {
        if (image) XDestroyImage(image);
        fprintf(stderr, "%s: XGetImage failed with X error %d\n", page->name, error);
        return false;
    }
    unsigned long pixel = XGetPixel(image, 0, 0);
    unsigned long masks[3] = {image->red_mask, image->green_mask, image->blue_mask};
    uint32_t value = 0;
    for (int i = 0; i < 3; i++) {
        unsigned long mask = masks[i];
        if (mask == 0) {
            XDestroyImage(image);
            fprintf(stderr, "%s: the image of the window has no color masks\n", page->name);
            return false;
        }
        int shift = __builtin_ctzl(mask);
        unsigned long max = mask >> shift;
        uint32_t channel = (uint32_t)(((pixel & mask) >> shift) * 255 / max);
        value = (value << 8) | channel;
    }
    XDestroyImage(image);
    *rgb = value;
    return true;
}

// Ends the measurement of the page. The main loop of the page then runs until every script reply has arrived, so no reply
// arrives after the web view is destroyed.
static void finish(Page *page) {
    page->state = STATE_DONE;
    if (page->paint_handler) g_signal_handler_disconnect(page->clock, page->paint_handler);
    page->paint_handler = 0;
    // A reply that arrives after a failed measurement ended finds no main loop.
    if (page->loop) g_main_loop_quit(page->loop);
}

static gboolean page_limit(gpointer data) {
    Page *page = data;
    page->limit = 0;
    fprintf(stderr, "%s: the measurement did not end within %d seconds (state %d, change %d, %d replies pending)\n",
            page->name, PAGE_LIMIT_SECONDS, page->state, page->change, page->pending);
    page->failed = true;
    finish(page);
    return G_SOURCE_REMOVE;
}

// The change that one script call makes, so that a reply that arrives after the window showed its change, and after the next
// change started, is not counted for the next change.
typedef struct {
    Page *page;
    int change;
} Call;

static void script_replied(GObject *object, GAsyncResult *result, gpointer data) {
    Call *call = data;
    Page *page = call->page;
    int change = call->change;
    g_free(call);
    page->pending--;
    GError *error = NULL;
    JSCValue *value = webkit_web_view_evaluate_javascript_finish(WEBKIT_WEB_VIEW(object), result, &error);
    if (value == NULL) {
        fprintf(stderr, "%s: the script of change %d failed: %s\n", page->name, change, error->message);
        g_error_free(error);
        page->failed = true;
        finish(page);
        return;
    }
    g_object_unref(value);
    if (page->state == STATE_DONE) {
        printf("%s change %d reply: after the measurement ended\n", page->name, change);
        if (page->pending == 0 && page->loop) g_main_loop_quit(page->loop);
        return;
    }
    if (page->state != STATE_WAITING || change != page->change || page->called == 0) {
        printf("%s change %d reply: after the window showed the change\n", page->name, change);
        return;
    }
    page->replied = g_get_monotonic_time();
    page->reply_frame = gdk_frame_clock_get_frame_counter(page->clock);
    printf("%s change %d reply: %.3f ms after the call, frame %" G_GINT64_FORMAT "\n", page->name, change,
           (page->replied - page->called) / 1000.0, page->reply_frame);
}

static gboolean start_change(gpointer data) {
    Page *page = data;
    page->expected = COLORS[(page->change + 1) % 2];
    page->replied = 0;
    page->paints_after_reply = 0;
    page->state = STATE_WAITING;
    char script[128];
    snprintf(script, sizeof script, "document.body.style.background='#%06x'", page->expected);
    page->called = g_get_monotonic_time();
    page->call_frame = gdk_frame_clock_get_frame_counter(page->clock);
    printf("%s change %d call: color %06x, frame %" G_GINT64_FORMAT "\n", page->name, page->change, page->expected,
           page->call_frame);
    Call *call = g_new(Call, 1);
    call->page = page;
    call->change = page->change;
    page->pending++;
    webkit_web_view_evaluate_javascript(page->view, script, -1, NULL, NULL, NULL, script_replied, call);
    return G_SOURCE_REMOVE;
}

// Starts the next change outside the after-paint handler: on the idle page at the next idle of the main loop, and on the busy
// page at the next "frame" message, so the script runs in the web process after a rendering update that does not hold the
// change has started.
static void next_change(Page *page) {
    if (page->expect_stale) {
        page->armed = true;
    } else {
        g_idle_add(start_change, page);
    }
}

static void frame_message(WebKitUserContentManager *manager, WebKitJavascriptResult *result, gpointer data) {
    (void)manager;
    (void)result;
    Page *page = data;
    if (!page->armed || page->state != STATE_WAITING) return;
    page->armed = false;
    start_change(page);
}

static void after_paint(GdkFrameClock *clock, gpointer data) {
    Page *page = data;
    if (page->state == STATE_LOADING || page->state == STATE_DONE) return;
    uint32_t rgb;
    if (!read_pixel(page, &rgb)) {
        page->failed = true;
        finish(page);
        return;
    }
    int64_t now = g_get_monotonic_time();
    int64_t frame = gdk_frame_clock_get_frame_counter(clock);
    if (page->state == STATE_SETTLING) {
        // The first change starts after an after-paint that shows the color of the loaded page.
        if (rgb == COLORS[0]) {
            gint64 interval = 0, presentation = 0;
            gdk_frame_clock_get_refresh_info(clock, gdk_frame_clock_get_frame_time(clock), &interval, &presentation);
            printf("%s settled: frame %" G_GINT64_FORMAT ", refresh interval read from the frame clock %" G_GINT64_FORMAT
                   " us\n", page->name, frame, interval);
            page->state = STATE_WAITING;
            page->change = 0;
            next_change(page);
        }
        return;
    }
    if (page->called == 0 || page->state != STATE_WAITING || page->expected == 0) return;
    bool visible = rgb == page->expected;
    bool after_reply = page->replied != 0;
    if (after_reply) page->paints_after_reply++;
    printf("%s change %d paint: frame %" G_GINT64_FORMAT " (call +%" G_GINT64_FORMAT "), %.3f ms after the call, %s the "
           "reply, pixel %06x, %s\n", page->name, page->change, frame, frame - page->call_frame,
           (now - page->called) / 1000.0, after_reply ? "after" : "before", rgb,
           visible ? "shows the change" : "does not show the change");
    if (after_reply && !visible) page->stale_after_reply++;
    if (!visible) return;
    if (!after_reply) {
        // The window can show the change before the reply of the script arrives; the reply then counts no stale paint.
        printf("%s change %d: the window shows the change before the script reply\n", page->name, page->change);
    }
    if (after_reply && page->paints_after_reply == 1) page->first_after_reply_shows++;
    int stale = after_reply ? page->paints_after_reply - 1 : 0;
    if (stale > page->max_stale_after_reply) page->max_stale_after_reply = stale;
    if (now - page->called > page->max_visible_us) page->max_visible_us = now - page->called;
    page->visible_changes++;
    page->called = 0;
    page->expected = 0;
    page->change++;
    if (page->change == CHANGES) {
        finish(page);
        return;
    }
    next_change(page);
}

static void load_changed(WebKitWebView *view, WebKitLoadEvent event, gpointer data) {
    (void)view;
    Page *page = data;
    if (event != WEBKIT_LOAD_FINISHED || page->state != STATE_LOADING) return;
    page->state = STATE_SETTLING;
    // A paint after the load is needed to read the settled color; the frame clock paints the window when the web view draws.
    gtk_widget_queue_draw(page->window);
}

static gboolean load_failed(WebKitWebView *view, WebKitLoadEvent event, char *uri, GError *error, gpointer data) {
    (void)view;
    (void)event;
    (void)uri;
    Page *page = data;
    fprintf(stderr, "%s: the page did not load: %s\n", page->name, error->message);
    page->failed = true;
    finish(page);
    return TRUE;
}

static void measure(Page *page) {
    page->loop = g_main_loop_new(NULL, FALSE);
    page->window = gtk_window_new(GTK_WINDOW_TOPLEVEL);
    gtk_window_set_default_size(GTK_WINDOW(page->window), WIDTH, HEIGHT);
    gtk_window_set_decorated(GTK_WINDOW(page->window), FALSE);
    page->view = WEBKIT_WEB_VIEW(webkit_web_view_new());
    WebKitUserContentManager *manager = webkit_web_view_get_user_content_manager(page->view);
    g_signal_connect(manager, "script-message-received::frame", G_CALLBACK(frame_message), page);
    if (!webkit_user_content_manager_register_script_message_handler(manager, "frame")) {
        fprintf(stderr, "%s: the script message handler frame cannot be registered\n", page->name);
        failures++;
        gtk_widget_destroy(page->window);
        g_main_loop_unref(page->loop);
        page->loop = NULL;
        return;
    }
    gtk_container_add(GTK_CONTAINER(page->window), GTK_WIDGET(page->view));
    g_signal_connect(page->view, "load-changed", G_CALLBACK(load_changed), page);
    g_signal_connect(page->view, "load-failed", G_CALLBACK(load_failed), page);
    gtk_widget_show_all(page->window);
    page->clock = gtk_widget_get_frame_clock(page->window);
    if (page->clock == NULL) {
        fprintf(stderr, "%s: the toplevel has no frame clock after it was shown\n", page->name);
        failures++;
        gtk_widget_destroy(page->window);
        g_main_loop_unref(page->loop);
        return;
    }
    page->paint_handler = g_signal_connect(page->clock, "after-paint", G_CALLBACK(after_paint), page);
    page->limit = g_timeout_add_seconds(PAGE_LIMIT_SECONDS, page_limit, page);
    webkit_web_view_load_html(page->view, page->html, "about:blank");
    g_main_loop_run(page->loop);
    while (page->pending > 0 && !page->failed) g_main_loop_run(page->loop);
    if (page->limit) g_source_remove(page->limit);
    page->limit = 0;

    static const char *policies[] = {"on demand", "always", "never"};
    WebKitHardwareAccelerationPolicy policy =
        webkit_settings_get_hardware_acceleration_policy(webkit_web_view_get_settings(page->view));
    printf("%s: WebKitGTK %u.%u.%u, GTK %u.%u.%u, hardware acceleration policy %s\n", page->name,
           webkit_get_major_version(), webkit_get_minor_version(), webkit_get_micro_version(), gtk_get_major_version(),
           gtk_get_minor_version(), gtk_get_micro_version(), policy <= 2 ? policies[policy] : "unknown");
    printf("%s summary: %d of %d changes visible; the first after-paint after the script reply showed the change for %d "
           "changes; %d after-paints after the reply did not show the change, at most %d for one change; the slowest change "
           "was visible %.3f ms after the call\n",
           page->name, page->visible_changes, CHANGES, page->first_after_reply_shows, page->stale_after_reply,
           page->max_stale_after_reply, page->max_visible_us / 1000.0);
    check(!page->failed && page->visible_changes == CHANGES, page->name, "every DOM change is visible at an after-paint");
    if (page->expect_stale) {
        // The decision that the presentation wait cannot end at the next after-paint rests on this fact.
        check(page->stale_after_reply > 0, page->name,
              "an after-paint after the script reply shows the earlier color while a rendering update is in flight");
    }
    gtk_widget_destroy(page->window);
    g_main_loop_unref(page->loop);
    page->loop = NULL;
}

static int measure_pages(int argc, char **argv) {
    gtk_init(&argc, &argv);
    if (!GDK_IS_X11_DISPLAY(gdk_display_get_default())) {
        fprintf(stderr, "FAIL: the display of GDK is not an X11 display\n");
        return 1;
    }
    Page idle = {.name = "idle", .html = IDLE_PAGE};
    measure(&idle);
    Page busy = {.name = "busy", .html = BUSY_PAGE, .expect_stale = true};
    measure(&busy);
    return failures ? 1 : 0;
}

// The measurement runs in a child process. The web and network processes of WebKit end when the connection to the process that
// started them closes, which happens after that process exits, so a test that measured in its own process would exit while they
// still run. This process is the subreaper of its descendants: the WebKit processes become its children when the measurement
// process ends, and it waits for every child, so the test ends after the last process it started.
int main(int argc, char **argv) {
    if (prctl(PR_SET_CHILD_SUBREAPER, 1) != 0) {
        fprintf(stderr, "FAIL: the test process cannot become the subreaper of its descendants: %s\n", strerror(errno));
        return 1;
    }
    fflush(NULL);
    pid_t measurement = fork();
    if (measurement < 0) {
        fprintf(stderr, "FAIL: the measurement process cannot start: %s\n", strerror(errno));
        return 1;
    }
    if (measurement == 0) {
        int status = measure_pages(argc, argv);
        fflush(NULL);
        _exit(status);
    }
    int result = -1;
    for (;;) {
        int status;
        pid_t pid = waitpid(-1, &status, 0);
        if (pid < 0) {
            if (errno == EINTR) continue;
            if (errno == ECHILD) break;
            fprintf(stderr, "FAIL: waiting for the processes of the test failed: %s\n", strerror(errno));
            return 1;
        }
        if (pid == measurement) {
            if (WIFEXITED(status)) {
                result = WEXITSTATUS(status);
            } else {
                fprintf(stderr, "FAIL: the measurement process ended by signal %d\n", WTERMSIG(status));
                result = 1;
            }
        } else if (WIFEXITED(status)) {
            printf("WebKit process %d ended with status %d\n", (int)pid, WEXITSTATUS(status));
        } else {
            printf("WebKit process %d ended by signal %d\n", (int)pid, WTERMSIG(status));
        }
    }
    if (result < 0) {
        fprintf(stderr, "FAIL: the measurement process was not among the ended children\n");
        return 1;
    }
    return result;
}
