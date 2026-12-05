// The native test interface of the host tests on Linux (host_test_api.h). It links the shared object libsoksak-linux.so and calls
// its functions; the steps that need the main thread from another thread run there through hostRunOnMain, which the host installed.
#define _GNU_SOURCE
#include "support/host_test_api.h"

#include "document_view.h"
#include "image_region_linux.h"
#include "main_thread_linux.h"
#include "view_presentation_fault.h"
#include "window_keyboard.h"

#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <glib-unix.h>
#include <gtk/gtk.h>
#include <math.h>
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

void sp_host_test_run_directly(sp_main_thread_task task, void *context) { task(context); }

// A call that sp_host_test_run_on_main hands to the main thread: the main thread sets ran under the lock after the call returned,
// and the caller waits on the condition until then.
typedef struct {
    sp_main_thread_task task;
    void *context;
    bool ran;
    GMutex lock;
    GCond answered;
} mainCall;

static gboolean mainCallRun(gpointer data) {
    mainCall *call = data;
    call->task(call->context);
    g_mutex_lock(&call->lock);
    call->ran = true;
    g_cond_signal(&call->answered);
    g_mutex_unlock(&call->lock);
    return G_SOURCE_REMOVE;
}

void sp_host_test_run_on_main(sp_main_thread_task task, void *context) {
    if (onMainThread()) {
        task(context);
        return;
    }
    mainCall call = {.task = task, .context = context};
    g_mutex_init(&call.lock);
    g_cond_init(&call.answered);
    // g_idle_add_full adds the source to the default main context and wakes it; the source runs once, on the thread that runs
    // that context. A call of g_main_context_invoke would run the call on this thread when no thread runs the context.
    g_idle_add_full(G_PRIORITY_DEFAULT, mainCallRun, &call, NULL);
    g_mutex_lock(&call.lock);
    while (!call.ran) g_cond_wait(&call.answered, &call.lock);
    g_mutex_unlock(&call.lock);
    g_mutex_clear(&call.lock);
    g_cond_clear(&call.answered);
}

bool sp_host_test_is_worker(void) { return onMainThread(); }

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
