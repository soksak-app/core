// The native test interface of the host tests on Linux (host_test_api.h). It links the shared object libsoksak-linux.so and calls
// its functions; the steps that need the main thread from another thread run there through hostRunOnMain, which the host installed.
#define _GNU_SOURCE
#include "support/host_test_api.h"

#include "composition_window.h"
#include "document_view.h"
#include "image_region_linux.h"
#include "main_thread_linux.h"
#include "event_ring.h"
#include "stall_sample.h"
#include "stall_watch.h"
#include "view_presentation_fault.h"
#include "webview_geometry.h"
#include "window_keyboard.h"

#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <X11/Xutil.h>
#include <gdk/gdkx.h>
#include <glib-unix.h>
#include <gtk/gtk.h>
#include <math.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <sys/syscall.h>
#include <unistd.h>
#include <webkit2/webkit2.h>

#ifndef SP_HOST_TEST_FIXTURES
#error "SP_HOST_TEST_FIXTURES names the folder of the fixture pages (packages/native/tests/platform/linux/fixtures)"
#endif

// The main thread of the process is the thread whose identifier is the process identifier; it runs the default GLib main context.
static bool onMainThread(void) { return gettid() == getpid(); }

// The keys of the records of this library on the objects of GTK.
static const char *const boxKey = "soksak-host-test-box";
static const char *const loadKey = "soksak-host-test-load";

// The web context of the main web views of the interface. WebKit starts the web and network processes of a context as child
// processes of this process and ends them when the context is finalized; the default context of WebKit is never finalized, so its
// processes would outlive the test, and the interface makes a context of its own that sp_host_test_end releases.
static WebKitWebContext *testContext;

static const char *windowCreate(double width, double height, void **window, bool titled, bool shown) {
    if (!window) return "host test window result address is missing";
    *window = NULL;
    if (!onMainThread()) return "host test window creation requires the main thread";
    if (!(isfinite(width) && isfinite(height) && width > 0 && height > 0)) return "host test window size is not positive and finite";
    // A GLib critical message is a failed precondition of a GLib, GTK or WebKitGTK function, so it ends the test process as the
    // error messages do.
    g_log_set_always_fatal(G_LOG_FATAL_MASK | G_LOG_LEVEL_CRITICAL);
    // The framework initializes GTK on the X11 backend of GDK before it makes a window; the host tests run no framework, so the
    // first window initializes it as the framework does. The display is the X server of DISPLAY.
    if (!gdk_display_get_default()) {
        gdk_set_allowed_backends("x11");
        if (!gtk_init_check(NULL, NULL)) return "host test window needs GTK, which opens no X11 display of DISPLAY";
    }
    GtkWidget *created = gtk_window_new(GTK_WINDOW_TOPLEVEL);
    gtk_window_set_decorated(GTK_WINDOW(created), titled);
    if (titled) gtk_window_set_title(GTK_WINDOW(created), "host test window");
    gtk_window_set_resizable(GTK_WINDOW(created), titled);
    gtk_window_set_default_size(GTK_WINDOW(created), (int)width, (int)height);
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_container_add(GTK_CONTAINER(created), box);
    gtk_widget_show(box);
    g_object_set_data(G_OBJECT(created), boxKey, box);
    if (!shown) {
        *window = created;
        return NULL;
    }
    // GTK lays out, draws and presents only a mapped toplevel, and a web view of an unmapped window presents no frame, so the window
    // is mapped where no part of it lies on the screen: the left of the screen, which every screen has at 0. It is not on screen
    // (sp_window_on_screen), as a macOS test window that nothing ordered on screen. The show lays the window out at its size.
    gtk_window_move(GTK_WINDOW(created), -(int)ceil(width), 0);
    gtk_widget_show(created);
    *window = created;
    return NULL;
}

const char *sp_host_test_window_create(double width, double height, void **window) {
    return windowCreate(width, height, window, false, true);
}

const char *sp_host_test_window_create_titled(double width, double height, void **window) {
    return windowCreate(width, height, window, true, true);
}

const char *sp_host_test_window_create_unshown(double width, double height, void **window) {
    return windowCreate(width, height, window, false, false);
}

const char *sp_host_test_window_close(void *window) {
    if (!onMainThread()) return "host test window closing requires the main thread";
    if (!window || !GTK_IS_WINDOW(window)) return "host test window is missing";
    gtk_widget_destroy(window);
    return NULL;
}

// The load of a main web view, which sp_host_test_webview_loaded waits for: the main thread sets finished and failure, and the wait
// reads them under the lock.
typedef struct {
    GMutex lock;
    GCond changed;
    bool finished;
    char *failure;
} mainLoad;

static void loadFree(void *data) {
    mainLoad *load = data;
    g_mutex_clear(&load->lock);
    g_cond_clear(&load->changed);
    g_free(load->failure);
    g_free(load);
}

static void loadEnd(mainLoad *load, const char *failure) {
    g_mutex_lock(&load->lock);
    if (!load->finished) {
        load->finished = true;
        if (failure) load->failure = g_strdup_printf("the main page of the host test window did not load: %s", failure);
        g_cond_broadcast(&load->changed);
    }
    g_mutex_unlock(&load->lock);
}

// A failed load emits load-failed before the load-changed of WEBKIT_LOAD_FINISHED, so the failure is the end of the load.
static gboolean loadFailed(WebKitWebView *view, WebKitLoadEvent event, char *uri, GError *error, gpointer data) {
    (void)view, (void)event, (void)uri;
    loadEnd(data, error->message);
    return FALSE;
}

static void loadChanged(WebKitWebView *view, WebKitLoadEvent event, gpointer data) {
    (void)view;
    if (event == WEBKIT_LOAD_FINISHED) loadEnd(data, NULL);
}

const char *sp_host_test_window_main_webview(uintptr_t windowHandle, const char *fixture, void **webview) {
    // The window is the handle that the production native API takes (uintptr_t), as the hosts pass it.
    void *window = (void *)windowHandle;
    if (!webview) return "host test main web view result address is missing";
    *webview = NULL;
    if (!onMainThread()) return "host test main web view creation requires the main thread";
    if (!window || !GTK_IS_WINDOW(window)) return "host test window is missing";
    if (!fixture || fixture[0] == '\0' || strchr(fixture, '/') != NULL || strcmp(fixture, "..") == 0) {
        return "host test fixture name is not a file name of the fixture folder";
    }
    GtkWidget *box = g_object_get_data(G_OBJECT(window), boxKey);
    if (!box) return "host test window has no box";
    if (!testContext) testContext = webkit_web_context_new();
    GtkWidget *created = webkit_web_view_new_with_context(testContext);
    mainLoad *load = g_new0(mainLoad, 1);
    g_mutex_init(&load->lock);
    g_cond_init(&load->changed);
    g_object_set_data_full(G_OBJECT(created), loadKey, load, loadFree);
    g_signal_connect(created, "load-failed", G_CALLBACK(loadFailed), load);
    g_signal_connect(created, "load-changed", G_CALLBACK(loadChanged), load);
    gtk_box_pack_start(GTK_BOX(box), created, TRUE, TRUE, 0);
    gtk_widget_show(created);
    char *path = g_build_filename(SP_HOST_TEST_FIXTURES, fixture, NULL);
    char *uri = g_filename_to_uri(path, NULL, NULL);
    g_free(path);
    webkit_web_view_load_uri(WEBKIT_WEB_VIEW(created), uri);
    g_free(uri);
    *webview = created;
    return NULL;
}

const char *sp_host_test_webview_loaded(void *webview) {
    if (onMainThread()) return "host test main web view wait requires a thread that is not the main thread";
    if (!webview) return "host test main web view is missing";
    mainLoad *load = g_object_get_data(G_OBJECT(webview), loadKey);
    if (!load) return "host test web view is not the main web view of a host test window";
    g_mutex_lock(&load->lock);
    while (!load->finished) g_cond_wait(&load->changed, &load->lock);
    const char *failure = load->failure;
    g_mutex_unlock(&load->lock);
    return failure;
}

static void releaseOnMain(void *context) {
    (void)context;
    sp_view_presentation_fault_release();
}

static _Noreturn void withoutHandoff(const char *name) {
    fprintf(stderr, "%s: the tests of the Go host install no handoff of purego, so the main-thread protocol calls no function that "
                    "finishes a call or a callback\n", name);
    abort();
}

void sp_host_test_call_without_handoff(void *block) {
    (void)block;
    withoutHandoff("sp_host_test_call_without_handoff");
}

void sp_host_test_enter_without_handoff(void *function, void *frame, int count, uintptr_t context) {
    (void)function;
    (void)frame;
    (void)count;
    (void)context;
    withoutHandoff("sp_host_test_enter_without_handoff");
}

const char *sp_host_test_view_presentation_release(void) {
    hostRunOnMain(releaseOnMain, NULL);
    return NULL;
}

// Counts the image regions below widget, the internal children of the containers included.
static void countRegions(GtkWidget *widget, gpointer data) {
    if (sp_region_is(widget)) (*(uint64_t *)data)++;
    if (GTK_IS_CONTAINER(widget)) gtk_container_forall(GTK_CONTAINER(widget), countRegions, data);
}

const char *sp_host_test_window_image_regions(uintptr_t windowHandle, uint64_t *count) {
    // The window is the handle that the production native API takes (uintptr_t), as the hosts pass it.
    void *window = (void *)windowHandle;
    if (!count) return "host test image region count address is missing";
    *count = 0;
    if (!onMainThread()) return "host test read of the production library requires the main thread";
    if (!window || !GTK_IS_WINDOW(window)) return "host test window is missing";
    countRegions(window, count);
    return NULL;
}

const char *sp_host_test_window_keys_wait(uintptr_t windowHandle, bool *waiting, bool *decision, bool *modal) {
    // The window is the handle that the production native API takes (uintptr_t), as the hosts pass it.
    void *window = (void *)windowHandle;
    if (!waiting || !decision || !modal) return "host test key wait result address is missing";
    *waiting = *decision = *modal = false;
    if (!onMainThread()) return "host test read of the production library requires the main thread";
    if (!window || !GTK_IS_WINDOW(window)) return "host test window is missing";
    *waiting = sp_window_keys_wait_state(window, decision, modal);
    return NULL;
}

static char presentRefusal[160];

// A sealed memfd of width × height opaque pixels, as a supplier creates a frame (image_frame_linux.h), or -1.
static int frameFile(int width, int height) {
    size_t size = (size_t)width * 4 * height;
    int descriptor = memfd_create("soksak-host-test-frame", MFD_CLOEXEC | MFD_ALLOW_SEALING);
    if (descriptor < 0) return -1;
    if (ftruncate(descriptor, (off_t)size) != 0) {
        close(descriptor);
        return -1;
    }
    uint8_t *pixels = mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_SHARED, descriptor, 0);
    if (pixels == MAP_FAILED) {
        close(descriptor);
        return -1;
    }
    for (size_t at = 3; at < size; at += 4) pixels[at] = 0xff;
    munmap(pixels, size);
    if (fcntl(descriptor, F_ADD_SEALS, F_SEAL_SHRINK | F_SEAL_GROW) != 0) {
        close(descriptor);
        return -1;
    }
    return descriptor;
}

const char *sp_host_test_region_present_lease(void *region, uint64_t generation, uint64_t raster, int sequence) {
    if (!onMainThread()) return "host test read of the production library requires the main thread";
    if (!region || !GTK_IS_WIDGET(region) || !sp_region_is(region)) return "host test region is missing";
    double native[3] = {0};
    if (!sp_region_raster(region, native)) return "host test region has no native raster: it is not placed in a laid-out surface";
    int descriptor = frameFile((int)native[0], (int)native[1]);
    if (descriptor < 0) return "host test frame could not be created";
    bool accepted = sp_region_present(region, descriptor, NULL, native[0], native[1], native[2], generation, raster, sequence);
    close(descriptor);
    if (accepted) return NULL;
    snprintf(presentRefusal, sizeof presentRefusal, "host test region refused the frame of generation %llu, raster %llu, sequence %d",
        (unsigned long long)generation, (unsigned long long)raster, sequence);
    return presentRefusal;
}

// The end of one data store. The main thread writes it when the end answers, which is after the WebKit network process of the store
// ended, and the caller waits on its condition until then; open is the answer of an open store query, which hostRunOnMain waits for.
typedef struct {
    const char *directory;
    char *failure;
    bool open;
    bool ended;
    GMutex lock;
    GCond answered;
} storeCall;

static void storeEnded(void *context, const char *error) {
    storeCall *call = context;
    g_mutex_lock(&call->lock);
    if (error) call->failure = g_strdup(error);
    call->ended = true;
    g_cond_signal(&call->answered);
    g_mutex_unlock(&call->lock);
}

static void storeCloseOnMain(void *context) {
    storeCall *call = context;
    sp_document_store_close(call->directory, storeEnded, call);
}

static void storeIsOpenOnMain(void *context) {
    storeCall *call = context;
    call->open = sp_document_store_is_open(call->directory);
}

bool sp_host_test_document_store_is_open(const char *directory) {
    if (onMainThread() || !directory) return false;
    storeCall call = {.directory = directory};
    hostRunOnMain(storeIsOpenOnMain, &call);
    return call.open;
}

const char *sp_host_test_document_store_close(const char *directory, char *refusal, size_t size) {
    if (onMainThread()) return "host test data store end requires a thread that is not the main thread";
    if (!directory) return "host test data store directory is missing";
    if (!refusal || size < 4) return "host test data store refusal buffer is missing or shorter than 4 bytes";
    storeCall call = {.directory = directory};
    g_mutex_init(&call.lock);
    g_cond_init(&call.answered);
    hostRunOnMain(storeCloseOnMain, &call);
    g_mutex_lock(&call.lock);
    while (!call.ended) g_cond_wait(&call.answered, &call.lock);
    g_mutex_unlock(&call.lock);
    g_mutex_clear(&call.lock);
    g_cond_clear(&call.answered);
    if (!call.failure) return NULL;
    int length = snprintf(refusal, size, "the data store of %s did not end: %s", directory, call.failure);
    g_free(call.failure);
    // A refusal longer than the buffer of the caller ends in "..." so the cut is visible.
    if (length < 0 || (size_t)length >= size) memcpy(refusal + size - 4, "...", 4);
    return refusal;
}

// The child processes of this process, read from the process table of the kernel: each /proc/<pid>/stat whose parent is this
// process. The field after the name, which ends at the last parenthesis, is the state, and the parent follows it. It returns NULL
// and sets failure when the table cannot be read.
static GArray *childProcesses(const char **failure) {
    DIR *table = opendir("/proc");
    if (!table) {
        *failure = "host test end cannot read the process table /proc";
        return NULL;
    }
    GArray *children = g_array_new(FALSE, FALSE, sizeof(pid_t));
    for (struct dirent *entry; (entry = readdir(table));) {
        char *end;
        long pid = strtol(entry->d_name, &end, 10);
        if (*end != '\0' || pid <= 0) continue;
        char path[64], line[1024];
        snprintf(path, sizeof path, "/proc/%ld/stat", pid);
        FILE *stat = fopen(path, "r");
        // A process that ended after the read of the folder has no stat file.
        if (!stat) continue;
        size_t length = fread(line, 1, sizeof line - 1, stat);
        fclose(stat);
        line[length] = '\0';
        char *name = strrchr(line, ')');
        char state;
        long parent;
        if (!name || sscanf(name + 1, " %c %ld", &state, &parent) != 2) {
            closedir(table);
            g_array_free(children, TRUE);
            *failure = "host test end read a stat file of the process table that holds no parent";
            return NULL;
        }
        pid_t child = (pid_t)pid;
        if (parent == getpid()) g_array_append_val(children, child);
    }
    closedir(table);
    return children;
}

static gboolean childExited(int fd, GIOCondition condition, gpointer data) {
    (void)condition;
    close(fd);
    (*(int *)data)--;
    return G_SOURCE_REMOVE;
}

// Whether a window of the interface, which holds the box of the interface, still exists.
static bool windowsRemain(void) {
    GList *toplevels = gtk_window_list_toplevels();
    bool remain = false;
    for (GList *item = toplevels; item && !remain; item = item->next) remain = g_object_get_data(item->data, boxKey) != NULL;
    g_list_free(toplevels);
    return remain;
}

const char *sp_host_test_end(void) {
    if (!onMainThread()) return "host test end requires the main thread";
    if (gdk_display_get_default() && windowsRemain()) return "host test end requires that every host test window is closed";
    // A pidfd becomes readable when its process exits and does not reap it, so GLib, which started the processes for WebKit, still
    // takes their wait status. The table is read before the release, so each process of the context is in it.
    const char *failure = NULL;
    GArray *children = childProcesses(&failure);
    if (!children) return failure;
    int running = 0;
    for (guint index = 0; index < children->len; index++) {
        int fd = (int)syscall(SYS_pidfd_open, g_array_index(children, pid_t, index), 0);
        // A process that ended after the read of the table has no pidfd.
        if (fd < 0 && errno == ESRCH) continue;
        if (fd < 0) {
            failure = "host test end could not open a pidfd of a child process";
            break;
        }
        running++;
        g_unix_fd_add_full(G_PRIORITY_DEFAULT, fd, G_IO_IN, childExited, &running, NULL);
    }
    g_array_free(children, TRUE);
    if (testContext) g_object_unref(testContext);
    testContext = NULL;
    // Each iteration blocks until a source of the default context is ready and dispatches it, so the count is judged after each
    // exit; the sources of the pidfds that were added before a failure still remove themselves when their processes exit.
    while (running > 0) g_main_context_iteration(NULL, TRUE);
    return failure;
}

// The text into refusal of size bytes, ended with "..." when it is longer.
static const char *refusalText(char *refusal, size_t size, const char *text) {
    if (!refusal || size == 0) return "host test refusal buffer is missing";
    int written = snprintf(refusal, size, "%s", text);
    if (written >= 0 && (size_t)written >= size && size > 3) memcpy(refusal + size - 4, "...", 4);
    return refusal;
}

static GMutex toolkitLock;
static GPtrArray *toolkitMessages;

static GLogWriterOutput toolkitWriter(GLogLevelFlags level, const GLogField *fields, gsize count, gpointer data) {
    (void)data;
    const char *domain = NULL, *message = NULL;
    for (gsize index = 0; index < count; index++) {
        if (fields[index].length >= 0) continue;
        if (strcmp(fields[index].key, "GLIB_DOMAIN") == 0) domain = fields[index].value;
        if (strcmp(fields[index].key, "MESSAGE") == 0) message = fields[index].value;
    }
    if ((level & (G_LOG_LEVEL_WARNING | G_LOG_LEVEL_CRITICAL)) && domain &&
        (strcmp(domain, "Gdk") == 0 || strcmp(domain, "Gtk") == 0)) {
        g_mutex_lock(&toolkitLock);
        if (toolkitMessages) g_ptr_array_add(toolkitMessages, g_strdup_printf("%s: %s", domain, message ? message : ""));
        g_mutex_unlock(&toolkitLock);
    }
    return g_log_writer_default(level, fields, count, data);
}

const char *sp_host_test_toolkit_messages_watch(void) {
    if (!onMainThread()) return "host test toolkit message watch requires the main thread";
    static gsize writer;
    if (g_once_init_enter(&writer)) {
        g_log_set_writer_func(toolkitWriter, NULL, NULL);
        g_once_init_leave(&writer, 1);
    }
    g_mutex_lock(&toolkitLock);
    if (toolkitMessages) g_ptr_array_unref(toolkitMessages);
    toolkitMessages = g_ptr_array_new_with_free_func(g_free);
    g_mutex_unlock(&toolkitLock);
    return NULL;
}

const char *sp_host_test_toolkit_messages_take(char *messages, size_t size, uint64_t *count) {
    if (!onMainThread()) return "host test toolkit message take requires the main thread";
    if (!messages || size == 0 || !count) return "host test toolkit message address is missing";
    g_mutex_lock(&toolkitLock);
    GPtrArray *taken = toolkitMessages;
    toolkitMessages = NULL;
    g_mutex_unlock(&toolkitLock);
    if (!taken) return "host test toolkit messages are not watched";
    *count = taken->len;
    GString *text = g_string_new(NULL);
    for (guint index = 0; index < taken->len; index++) g_string_append_printf(text, "%s\n", (char *)taken->pdata[index]);
    refusalText(messages, size, text->str);
    g_string_free(text, TRUE);
    g_ptr_array_unref(taken);
    return NULL;
}

const char *sp_host_test_toolkit_events_read(void) {
    if (!onMainThread()) return "host test toolkit event read requires the main thread";
    GdkDisplay *display = gdk_display_get_default();
    if (!display) return "host test toolkit event read requires a display of GDK";
    gdk_display_sync(display);
    while (g_main_context_pending(NULL)) g_main_context_iteration(NULL, FALSE);
    return NULL;
}

const char *sp_host_test_main_context_iterate(bool wait) {
    if (!onMainThread()) return "host test main context iteration requires the main thread";
    g_main_context_iteration(NULL, wait);
    return NULL;
}

// The answer of the next panel (sp_host_test_panel_answer) and its report.
static struct {
    char *folder;
    GtkResponseType response;
    bool answered;
    char *title;
    unsigned long transient;
    char *error;
} panel;

// The one GtkFileChooserDialog that shows, or NULL with error.
static GtkDialog *shownDialog(char **error) {
    GList *toplevels = gtk_window_list_toplevels();
    GtkDialog *found = NULL;
    int shown = 0;
    for (GList *item = toplevels; item; item = item->next) {
        if (GTK_IS_FILE_CHOOSER_DIALOG(item->data) && gtk_widget_get_visible(item->data)) {
            found = item->data;
            shown++;
        }
    }
    g_list_free(toplevels);
    if (shown == 1) return found;
    *error = g_strdup_printf("%d file chooser dialogs show, expected one", shown);
    return NULL;
}

static gboolean panelRespond(gpointer data) {
    gtk_dialog_response(data, panel.response);
    g_object_unref(data);
    return G_SOURCE_REMOVE;
}

static bool panelInFolder(GtkFileChooser *chooser) {
    char *current = gtk_file_chooser_get_current_folder(chooser);
    bool same = current && strcmp(current, panel.folder) == 0;
    g_free(current);
    return same;
}

static void panelFolderChanged(GtkFileChooser *chooser, gpointer data) {
    (void)data;
    if (!panelInFolder(chooser)) return;
    g_signal_handlers_disconnect_by_func(chooser, panelFolderChanged, NULL);
    g_idle_add(panelRespond, g_object_ref(chooser));
}

static void panelFail(char *error) {
    panel.error = error;
    // The panel ends with a cancel when the test cannot answer it, so the panel answers.
    GList *toplevels = gtk_window_list_toplevels();
    for (GList *item = toplevels; item; item = item->next)
        if (GTK_IS_FILE_CHOOSER_DIALOG(item->data)) gtk_dialog_response(item->data, GTK_RESPONSE_CANCEL);
    g_list_free(toplevels);
}

static gboolean panelAnswer(gpointer data) {
    (void)data;
    panel.answered = true;
    char *error = NULL;
    GtkDialog *dialog = shownDialog(&error);
    if (!dialog) {
        panelFail(error);
        return G_SOURCE_REMOVE;
    }
    panel.title = g_strdup(gtk_window_get_title(GTK_WINDOW(dialog)));
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(dialog));
    Window transient = None;
    if (!surface || !GDK_IS_X11_WINDOW(surface) ||
        !XGetTransientForHint(GDK_WINDOW_XDISPLAY(surface), GDK_WINDOW_XID(surface), &transient)) {
        panelFail(g_strdup("the dialog window has no WM_TRANSIENT_FOR"));
        return G_SOURCE_REMOVE;
    }
    panel.transient = transient;
    GtkFileChooser *chooser = GTK_FILE_CHOOSER(dialog);
    if (panelInFolder(chooser)) {
        g_idle_add(panelRespond, g_object_ref(dialog));
        return G_SOURCE_REMOVE;
    }
    g_signal_connect(chooser, "current-folder-changed", G_CALLBACK(panelFolderChanged), NULL);
    if (!gtk_file_chooser_set_current_folder(chooser, panel.folder)) {
        g_signal_handlers_disconnect_by_func(chooser, panelFolderChanged, NULL);
        panelFail(g_strdup_printf("the dialog did not take the folder %s", panel.folder));
    }
    return G_SOURCE_REMOVE;
}

const char *sp_host_test_panel_answer(const char *folder, bool accept) {
    if (!onMainThread()) return "host test panel answer requires the main thread";
    if (!folder) return "host test panel folder is missing";
    g_free(panel.folder);
    g_free(panel.title);
    g_free(panel.error);
    panel.folder = g_strdup(folder);
    panel.response = accept ? GTK_RESPONSE_ACCEPT : GTK_RESPONSE_CANCEL;
    panel.answered = false;
    panel.title = NULL;
    panel.transient = None;
    panel.error = NULL;
    g_idle_add(panelAnswer, NULL);
    return NULL;
}

const char *sp_host_test_panel_report(char *title, unsigned long *transient, char *refusal, size_t size) {
    if (!onMainThread()) return "host test panel report requires the main thread";
    if (!title || !transient || !refusal || size == 0) return "host test panel report address is missing";
    if (!panel.answered) return "host test panel was not answered";
    snprintf(title, size, "%s", panel.title ? panel.title : "");
    *transient = panel.transient;
    return panel.error ? refusalText(refusal, size, panel.error) : NULL;
}

const char *sp_host_test_panel_cancel(void) {
    if (!onMainThread()) return "host test panel cancel requires the main thread";
    char *error = NULL;
    GtkDialog *dialog = shownDialog(&error);
    if (!dialog) {
        g_free(error);
        return "host test panel cancel found not exactly one file chooser dialog";
    }
    gtk_dialog_response(dialog, GTK_RESPONSE_CANCEL);
    return NULL;
}

// The reply of the Open call of sp_host_test_application_open.
static struct {
    GDBusConnection *connection;
    bool replied;
    char *error;
} openCall;

static void openReplied(GObject *source, GAsyncResult *result, gpointer data) {
    (void)data;
    GError *error = NULL;
    GVariant *reply = g_dbus_connection_call_finish(G_DBUS_CONNECTION(source), result, &error);
    if (reply) g_variant_unref(reply);
    if (error) {
        openCall.error = g_strdup(error->message);
        g_error_free(error);
    }
    openCall.replied = true;
}

const char *sp_host_test_application_open(const char *name, const char *path, const char *uri, int timeout) {
    if (!onMainThread()) return "host test application open requires the main thread";
    if (!name || !path || !uri) return "host test application open argument is missing";
    const char *address = g_getenv("DBUS_SESSION_BUS_ADDRESS");
    if (!address) return "host test application open requires DBUS_SESSION_BUS_ADDRESS";
    if (openCall.connection) g_object_unref(openCall.connection);
    g_free(openCall.error);
    openCall.replied = false;
    openCall.error = NULL;
    openCall.connection = g_dbus_connection_new_for_address_sync(address,
        G_DBUS_CONNECTION_FLAGS_AUTHENTICATION_CLIENT | G_DBUS_CONNECTION_FLAGS_MESSAGE_BUS_CONNECTION, NULL, NULL, NULL);
    if (!openCall.connection) return "host test application open could not connect to the session bus";
    GVariantBuilder uris;
    g_variant_builder_init(&uris, G_VARIANT_TYPE("as"));
    g_variant_builder_add(&uris, "s", uri);
    g_dbus_connection_call(openCall.connection, name, path, "org.freedesktop.Application", "Open",
        g_variant_new("(asa{sv})", &uris, NULL), NULL, G_DBUS_CALL_FLAGS_NONE, timeout, NULL, openReplied, NULL);
    return NULL;
}

const char *sp_host_test_application_open_reply(bool *replied, char *refusal, size_t size) {
    if (!onMainThread()) return "host test application open reply requires the main thread";
    if (!replied || !refusal || size == 0) return "host test application open reply address is missing";
    *replied = openCall.replied;
    return openCall.replied && openCall.error ? refusalText(refusal, size, openCall.error) : NULL;
}

// The menu bar of a composition window, the first child of its box, or NULL.
static GtkWidget *compositionMenuBar(GtkWindow *window, GList **children) {
    GtkWidget *box = gtk_bin_get_child(GTK_BIN(window));
    if (!box || !GTK_IS_BOX(box)) return NULL;
    *children = gtk_container_get_children(GTK_CONTAINER(box));
    return *children && GTK_IS_MENU_BAR((*children)->data) ? (*children)->data : NULL;
}

const char *sp_host_test_composition_menu_bar(void *window, uint64_t *children, int *y, int *height) {
    if (!onMainThread()) return "host test composition menu bar requires the main thread";
    if (!window || !children || !y || !height) return "host test composition menu bar address is missing";
    if (!GTK_IS_WINDOW(window) || !sp_composition_window_is(window)) return "host test window is no composition window";
    GList *list = NULL;
    GtkWidget *bar = compositionMenuBar(window, &list);
    *children = g_list_length(list);
    g_list_free(list);
    if (!bar) return "the first child of the box of the composition window is not a menu bar";
    GtkAllocation place;
    gtk_widget_get_allocation(bar, &place);
    *y = place.y;
    *height = place.height;
    return NULL;
}

const char *sp_host_test_composition_menu_item_activate(void *window) {
    if (!onMainThread()) return "host test composition menu item requires the main thread";
    if (!window || !GTK_IS_WINDOW(window) || !sp_composition_window_is(window)) return "host test window is no composition window";
    GList *list = NULL;
    GtkWidget *bar = compositionMenuBar(window, &list);
    g_list_free(list);
    if (!bar) return "the first child of the box of the composition window is not a menu bar";
    GList *menus = gtk_container_get_children(GTK_CONTAINER(bar));
    GtkWidget *menu = menus && GTK_IS_MENU_ITEM(menus->data) ? gtk_menu_item_get_submenu(menus->data) : NULL;
    g_list_free(menus);
    GList *items = menu ? gtk_container_get_children(GTK_CONTAINER(menu)) : NULL;
    GtkWidget *item = items && GTK_IS_MENU_ITEM(items->data) ? items->data : NULL;
    g_list_free(items);
    if (!item) return "the first menu of the bar holds no item";
    gtk_menu_item_activate(GTK_MENU_ITEM(item));
    return NULL;
}

const char *sp_host_test_window_accelerator(void *window, const char *accelerator, bool *pressed) {
    if (!onMainThread()) return "host test window accelerator requires the main thread";
    if (!window || !GTK_IS_WINDOW(window) || !accelerator || !pressed) return "host test window accelerator argument is missing";
    guint key = 0;
    GdkModifierType modifiers = 0;
    gtk_accelerator_parse(accelerator, &key, &modifiers);
    if (key == 0) return "host test accelerator names no key";
    *pressed = gtk_accel_groups_activate(G_OBJECT(window), key, modifiers);
    return NULL;
}

const char *sp_host_test_object_watch(void *object, void **slot) {
    if (!onMainThread()) return "host test object watch requires the main thread";
    if (!object || !G_IS_OBJECT(object) || !slot) return "host test object watch argument is missing";
    *slot = object;
    g_object_add_weak_pointer(object, slot);
    return NULL;
}

// The drag signals that the web view of sp_host_test_composition_webview received.
static uint64_t compositionMotions, compositionDrops;

static gboolean compositionMotion(GtkWidget *widget, GdkDragContext *context, int x, int y, guint time, gpointer unused) {
    (void)widget, (void)context, (void)x, (void)y, (void)time, (void)unused;
    compositionMotions++;
    return FALSE;
}

static gboolean compositionDrop(GtkWidget *widget, GdkDragContext *context, int x, int y, guint time, gpointer unused) {
    (void)widget, (void)context, (void)x, (void)y, (void)time, (void)unused;
    compositionDrops++;
    return FALSE;
}

const char *sp_host_test_composition_webview(void *window, double x, double y, double width, double height) {
    if (!onMainThread()) return "host test composition web view requires the main thread";
    if (!window || !GTK_IS_WINDOW(window) || !sp_composition_window_is(window)) return "host test window is no composition window";
    if (!(width > 0) || !(height > 0)) return "host test composition web view size is not positive";
    GtkWidget *composition = sp_window_composition(window);
    GtkWidget *surface = composition ? sp_surface_create(composition) : NULL;
    if (!surface) return "the composition window holds no composition";
    if (!testContext) testContext = webkit_web_context_new();
    GtkWidget *view = webkit_web_view_new_with_context(testContext);
    gtk_widget_set_size_request(view, (int)width, (int)height);
    g_signal_connect(view, "drag-motion", G_CALLBACK(compositionMotion), NULL);
    g_signal_connect(view, "drag-drop", G_CALLBACK(compositionDrop), NULL);
    compositionMotions = compositionDrops = 0;
    sp_surface_place_view(surface, view);
    gtk_widget_show(view);
    webviewSetFrame(surface, x, y, width, height);
    webviewSetSurfaceHidden(surface, false);
    return NULL;
}

const char *sp_host_test_composition_drags(uint64_t *motions, uint64_t *drops) {
    if (!onMainThread()) return "host test composition drags requires the main thread";
    if (!motions || !drops) return "host test composition drags address is missing";
    *motions = compositionMotions;
    *drops = compositionDrops;
    return NULL;
}

// The drag source of sp_host_test_file_drag_source, its URI list and the state of its drag.
static struct {
    GtkWidget *window;
    char **uris;
    bool ended, failed;
} fileDrag;

static void fileDragData(GtkWidget *widget, GdkDragContext *context, GtkSelectionData *data, guint info, guint time, gpointer unused) {
    (void)widget, (void)context, (void)info, (void)time, (void)unused;
    gtk_selection_data_set_uris(data, fileDrag.uris);
}

static void fileDragEnd(GtkWidget *widget, GdkDragContext *context, gpointer unused) {
    (void)widget, (void)context, (void)unused;
    fileDrag.ended = true;
}

static gboolean fileDragFailed(GtkWidget *widget, GdkDragContext *context, GtkDragResult result, gpointer unused) {
    (void)widget, (void)context, (void)result, (void)unused;
    fileDrag.failed = true;
    return FALSE;
}

const char *sp_host_test_file_drag_source(int x, int y, int width, int height, const char *uris, unsigned long *window) {
    if (!onMainThread()) return "host test file drag source requires the main thread";
    if (!uris || !window) return "host test file drag source argument is missing";
    if (width <= 0 || height <= 0) return "host test file drag source size is not positive";
    if (fileDrag.window) return "host test file drag source already exists";
    fileDrag.uris = g_strsplit(uris, "\n", -1);
    fileDrag.ended = fileDrag.failed = false;
    fileDrag.window = gtk_window_new(GTK_WINDOW_TOPLEVEL);
    gtk_window_set_decorated(GTK_WINDOW(fileDrag.window), FALSE);
    gtk_window_set_default_size(GTK_WINDOW(fileDrag.window), width, height);
    gtk_window_move(GTK_WINDOW(fileDrag.window), x, y);
    GtkWidget *source = gtk_event_box_new();
    gtk_drag_source_set(source, GDK_BUTTON1_MASK, NULL, 0, GDK_ACTION_COPY);
    gtk_drag_source_add_uri_targets(source);
    g_signal_connect(source, "drag-data-get", G_CALLBACK(fileDragData), NULL);
    g_signal_connect(source, "drag-end", G_CALLBACK(fileDragEnd), NULL);
    g_signal_connect(source, "drag-failed", G_CALLBACK(fileDragFailed), NULL);
    gtk_container_add(GTK_CONTAINER(fileDrag.window), source);
    gtk_widget_show_all(fileDrag.window);
    gdk_display_sync(gdk_display_get_default());
    *window = GDK_WINDOW_XID(gtk_widget_get_window(fileDrag.window));
    return NULL;
}

const char *sp_host_test_file_drag_report(bool *ended, bool *failed) {
    if (!onMainThread()) return "host test file drag report requires the main thread";
    if (!ended || !failed) return "host test file drag report address is missing";
    if (!fileDrag.window) return "host test file drag source is missing";
    *ended = fileDrag.ended;
    *failed = fileDrag.failed;
    return NULL;
}

const char *sp_host_test_file_drag_close(void) {
    if (!onMainThread()) return "host test file drag close requires the main thread";
    if (!fileDrag.window) return "host test file drag source is missing";
    gtk_widget_destroy(fileDrag.window);
    g_strfreev(fileDrag.uris);
    fileDrag.window = NULL;
    fileDrag.uris = NULL;
    return NULL;
}

// The sampler of the stack pointer of the main thread (host_test_api.h).
#define SAMPLER_PHASES SP_HOST_TEST_SAMPLER_PHASES

static pid_t samplerMain;
static uintptr_t samplerLow, samplerHigh;
static int samplerSyscallFile = -1;
static pthread_t samplerThread;
static atomic_bool samplerRunning;
static _Atomic int samplerPhase = -1;
static _Atomic uint64_t samplerSamples[SAMPLER_PHASES];
static _Atomic uint64_t samplerWaiting[SAMPLER_PHASES];
static _Atomic uint64_t samplerOutside[SAMPLER_PHASES];
static _Atomic uintptr_t samplerFirstOutside[SAMPLER_PHASES];
static _Atomic uint64_t samplerFailures;
static _Atomic int samplerLastFailure;
// The count of samples that sp_host_test_sampler_await_samples waits for in each phase, 0 for none, and the condition that the
// sample which reaches it signals.
static _Atomic uint64_t samplerAwaited[SAMPLER_PHASES];
static GMutex samplerLock;
static GCond samplerSampled;

// Reads the stack pointer of the main thread. The kernel writes the user registers of a thread that waits in it into the file
// syscall of the thread: the system call number, its six arguments, the stack pointer and the program counter, or -1, the stack
// pointer and the program counter for a thread that waits outside a system call, and "running" for a thread that runs
// (proc_pid_syscall of fs/proc/base.c). A thread that runs answers the sample signal. Returns 0 or the negative error number.
static int samplerRead(uintptr_t *sp, bool *waiting) {
    char text[256];
    ssize_t length = pread(samplerSyscallFile, text, sizeof text - 1, 0);
    if (length < 0) return -errno;
    text[length] = '\0';
    if (strncmp(text, "running", 7) == 0) {
        *waiting = false;
        return sp_stall_sample_stack_pointer_for_test(samplerMain, (uintptr_t *)sp);
    }
    // The stack pointer is the second of the last two fields.
    char *fields[9];
    int count = 0;
    char *rest = text, *field;
    while (count < 9 && (field = strtok_r(rest, " \n", &rest)) != NULL) fields[count++] = field;
    if (count != 3 && count != 9) return -EPROTO;
    char *end;
    errno = 0;
    unsigned long long value = strtoull(fields[count - 2], &end, 16);
    if (errno != 0 || *end != '\0') return -EPROTO;
    *sp = (uintptr_t)value;
    *waiting = true;
    return 0;
}

// The loop paces its reads by the clock, every 20 microseconds as the sampler of macOS, because the main thread reports no event
// when it changes stacks.
static void *samplerLoop(void *unused) {
    (void)unused;
    while (atomic_load(&samplerRunning)) {
        int phase = atomic_load(&samplerPhase);
        if (phase >= 0 && phase < SAMPLER_PHASES) {
            uintptr_t sp = 0;
            bool waiting = false;
            int failure = samplerRead(&sp, &waiting);
            if (failure != 0) {
                atomic_fetch_add(&samplerFailures, 1);
                atomic_store(&samplerLastFailure, failure);
            } else {
                if (waiting) atomic_fetch_add(&samplerWaiting[phase], 1);
                if (sp < samplerLow || sp >= samplerHigh) {
                    if (atomic_fetch_add(&samplerOutside[phase], 1) == 0) atomic_store(&samplerFirstOutside[phase], sp);
                }
                uint64_t taken = atomic_fetch_add(&samplerSamples[phase], 1) + 1;
                if (taken == atomic_load(&samplerAwaited[phase])) {
                    g_mutex_lock(&samplerLock);
                    g_cond_broadcast(&samplerSampled);
                    g_mutex_unlock(&samplerLock);
                }
            }
        }
        usleep(20);
    }
    return NULL;
}

int sp_host_test_sampler_capture_main(void) {
    if (!onMainThread()) return 0;
    pthread_attr_t attributes;
    if (pthread_getattr_np(pthread_self(), &attributes) != 0) return 0;
    void *address = NULL;
    size_t size = 0;
    int read = pthread_attr_getstack(&attributes, &address, &size);
    pthread_attr_destroy(&attributes);
    if (read != 0) return 0;
    samplerLow = (uintptr_t)address;
    samplerHigh = (uintptr_t)address + size;
    samplerMain = gettid();
    return 1;
}

int sp_host_test_sampler_start(void) {
    if (samplerMain == 0) return -1;
    char path[64];
    snprintf(path, sizeof path, "/proc/self/task/%d/syscall", (int)samplerMain);
    samplerSyscallFile = open(path, O_RDONLY | O_CLOEXEC);
    if (samplerSyscallFile < 0) return errno;
    atomic_store(&samplerRunning, true);
    int result = pthread_create(&samplerThread, NULL, samplerLoop, NULL);
    if (result != 0) {
        atomic_store(&samplerRunning, false);
        close(samplerSyscallFile);
        samplerSyscallFile = -1;
    }
    return result;
}

int sp_host_test_sampler_stop(void) {
    atomic_store(&samplerPhase, -1);
    atomic_store(&samplerRunning, false);
    int result = pthread_join(samplerThread, NULL);
    close(samplerSyscallFile);
    samplerSyscallFile = -1;
    return result;
}

void sp_host_test_sampler_set_phase(int phase) { atomic_store(&samplerPhase, phase); }
uint64_t sp_host_test_sampler_phase_samples(int phase) { return atomic_load(&samplerSamples[phase]); }

void sp_host_test_sampler_await_samples(int phase, uint64_t count) {
    g_mutex_lock(&samplerLock);
    atomic_store(&samplerAwaited[phase], count);
    // A sample that reached the count before the store above is seen here; one after it signals under the lock.
    while (atomic_load(&samplerSamples[phase]) < count) g_cond_wait(&samplerSampled, &samplerLock);
    atomic_store(&samplerAwaited[phase], 0);
    g_mutex_unlock(&samplerLock);
}

uint64_t sp_host_test_sampler_phase_waiting(int phase) { return atomic_load(&samplerWaiting[phase]); }
uint64_t sp_host_test_sampler_phase_outside(int phase) { return atomic_load(&samplerOutside[phase]); }
uintptr_t sp_host_test_sampler_phase_first_outside(int phase) { return atomic_load(&samplerFirstOutside[phase]); }
uint64_t sp_host_test_sampler_failure_count(void) { return atomic_load(&samplerFailures); }
int sp_host_test_sampler_failure_last(void) { return atomic_load(&samplerLastFailure); }
uintptr_t sp_host_test_sampler_stack_low(void) { return samplerLow; }
uintptr_t sp_host_test_sampler_stack_high(void) { return samplerHigh; }

// The recorder of the main run loop (host_test_api.h). The poll hook of the stall watch calls recorderHeard on the main thread
// alone, so each entry has one writer: it reserves its index, writes its fields and then marks the entry written.
typedef struct {
    uint64_t at;
    int32_t activity;
    int32_t hasTimer;
    int64_t timerIn;
    uint64_t sentInWait;
    uint64_t answered;
    atomic_bool written;
} RecorderEntry;

static RecorderEntry recorderEntries[SP_HOST_TEST_RECORDER_CAPACITY];
static _Atomic uint64_t recorderCount;
static _Atomic uint64_t recorderDropped;

static void recorderHeard(bool wake, int timeout) {
    uint64_t now = sp_mono_ns();
    uint64_t sent, sentInWait, answered;
    sp_stall_counts(&sent, &sentInWait, &answered);
    uint64_t index = atomic_fetch_add(&recorderCount, 1);
    if (index >= SP_HOST_TEST_RECORDER_CAPACITY) {
        atomic_fetch_add(&recorderDropped, 1);
        return;
    }
    RecorderEntry *entry = &recorderEntries[index];
    entry->at = now;
    entry->activity = wake ? SP_HOST_TEST_RUN_LOOP_AFTER_WAITING : SP_HOST_TEST_RUN_LOOP_BEFORE_WAITING;
    entry->hasTimer = !wake && timeout > 0;
    entry->timerIn = entry->hasTimer ? (int64_t)timeout * 1000000 : 0;
    entry->sentInWait = sentInWait;
    entry->answered = answered;
    atomic_store_explicit(&entry->written, true, memory_order_release);
}

void sp_host_test_recorder_start(void) {
    sp_stall_set_poll_hook_for_test(NULL);
    for (uint64_t index = 0; index < SP_HOST_TEST_RECORDER_CAPACITY; index++) atomic_store(&recorderEntries[index].written, false);
    atomic_store(&recorderCount, 0);
    atomic_store(&recorderDropped, 0);
    sp_stall_set_poll_hook_for_test(recorderHeard);
}

uint64_t sp_host_test_recorder_stop(void) {
    sp_stall_set_poll_hook_for_test(NULL);
    uint64_t count = atomic_load(&recorderCount);
    return count < SP_HOST_TEST_RECORDER_CAPACITY ? count : SP_HOST_TEST_RECORDER_CAPACITY;
}

uint64_t sp_host_test_recorder_dropped(void) { return atomic_load(&recorderDropped); }

int sp_host_test_recorder_entry_at(uint64_t index, uint64_t *at, int32_t *activity, int32_t *default_mode, int32_t *has_timer,
    int64_t *timer_in, uint64_t *sent_in_wait, uint64_t *answered) {
    if (index >= SP_HOST_TEST_RECORDER_CAPACITY) return 0;
    RecorderEntry *entry = &recorderEntries[index];
    if (!atomic_load_explicit(&entry->written, memory_order_acquire)) return 0;
    *at = entry->at;
    *activity = entry->activity;
    *default_mode = 1;
    *has_timer = entry->hasTimer;
    *timer_in = entry->timerIn;
    *sent_in_wait = entry->sentInWait;
    *answered = entry->answered;
    return 1;
}
