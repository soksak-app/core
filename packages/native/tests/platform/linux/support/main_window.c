#include "support/main_window.h"
#include "support/event_wait.h"
#include "main_thread_linux.h"

#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <dirent.h>
#include <errno.h>
#include <gdk/gdkx.h>
#include <glib-unix.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/syscall.h>
#include <unistd.h>

static WebKitWebContext *checkContext;

static void direct(sp_main_thread_task task, void *context) { task(context); }

void mainWindowStart(int *argc, char ***argv) {
    gdk_set_allowed_backends("x11");
    if (!gtk_init_check(argc, argv)) {
        fprintf(stderr, "FAIL: GTK opens no X11 display; the Linux checks run under xvfb-run, which sets DISPLAY\n");
        exit(1);
    }
    hostInstallMainThread(direct, direct);
    // A GLib critical message is a failed precondition of a GLib, GTK or WebKitGTK function, so it ends the check as the error
    // messages do.
    g_log_set_always_fatal(G_LOG_FATAL_MASK | G_LOG_LEVEL_CRITICAL);
    checkContext = webkit_web_context_new();
}

static void loadChanged(WebKitWebView *webview, WebKitLoadEvent event, gpointer data) {
    (void)webview;
    if (event == WEBKIT_LOAD_FINISHED) *(bool *)data = true;
}

mainWindow mainWindowCreate(int x, int y, int width, int height, const char *html) {
    mainWindow created;
    created.window = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    gtk_window_move(created.window, x, y);
    gtk_window_set_default_size(created.window, width, height);
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_container_add(GTK_CONTAINER(created.window), box);
    created.webview = WEBKIT_WEB_VIEW(webkit_web_view_new_with_context(checkContext));
    gtk_box_pack_start(GTK_BOX(box), GTK_WIDGET(created.webview), TRUE, TRUE, 0);
    gtk_widget_show(box);
    gtk_widget_show(GTK_WIDGET(created.webview));
    bool *loaded = g_new0(bool, 1);
    g_object_set_data_full(G_OBJECT(created.webview), "loaded", loaded, g_free);
    g_signal_connect(created.webview, "load-changed", G_CALLBACK(loadChanged), loaded);
    webkit_web_view_load_html(created.webview, html, NULL);
    return created;
}

static bool loaded(void *context) { return *(bool *)context; }

void mainWindowWaitLoaded(mainWindow window) {
    eventWait("the load of the web view finishes", loaded, g_object_get_data(G_OBJECT(window.webview), "loaded"));
}

unsigned long mainWindowPixel(GtkWindow *window, int x, int y) {
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window));
    XImage *image = XGetImage(GDK_WINDOW_XDISPLAY(surface), GDK_WINDOW_XID(surface), x, y, 1, 1, AllPlanes, ZPixmap);
    if (!image) {
        fprintf(stderr, "FAIL: the X server gives no image of the window\n");
        exit(1);
    }
    unsigned long pixel = XGetPixel(image, 0, 0) & 0xffffff;
    XDestroyImage(image);
    return pixel;
}

typedef struct {
    GtkWindow *window;
    int x, y;
    unsigned long rgb;
} pixelWait;

static bool pixelShown(void *context) {
    pixelWait *wait = context;
    return gtk_widget_get_mapped(GTK_WIDGET(wait->window)) && mainWindowPixel(wait->window, wait->x, wait->y) == wait->rgb;
}

void mainWindowWaitPixel(GtkWindow *window, int x, int y, unsigned long rgb, const char *what) {
    pixelWait wait = {window, x, y, rgb};
    eventWait(what, pixelShown, &wait);
}

// The child processes of the check, read from the process table of the kernel: each /proc/<pid>/stat whose parent is this
// process. The field after the name, which ends at the last parenthesis, is the state, and the parent follows it.
static GArray *childProcesses(void) {
    GArray *children = g_array_new(FALSE, FALSE, sizeof(pid_t));
    DIR *table = opendir("/proc");
    if (!table) {
        perror("FAIL: the process table cannot be read");
        exit(1);
    }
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
            fprintf(stderr, "FAIL: %s holds no parent: %s\n", path, line);
            exit(1);
        }
        pid_t child = (pid_t)pid;
        if (parent == getpid()) g_array_append_val(children, child);
    }
    closedir(table);
    return children;
}

static gboolean exited(int fd, GIOCondition condition, gpointer data) {
    (void)condition;
    close(fd);
    (*(int *)data)--;
    return G_SOURCE_REMOVE;
}
static bool allExited(void *running) { return *(int *)running == 0; }

void mainWindowEnd(void) {
    // A pidfd becomes readable when its process exits and does not reap it, so GLib, which started the processes for WebKit, still
    // takes their wait status.
    GArray *children = childProcesses();
    int running = 0;
    for (guint index = 0; index < children->len; index++) {
        int fd = (int)syscall(SYS_pidfd_open, g_array_index(children, pid_t, index), 0);
        // A process that ended after the read of the table has no pidfd.
        if (fd < 0 && errno == ESRCH) continue;
        if (fd < 0) {
            perror("FAIL: pidfd_open of a child process");
            exit(1);
        }
        running++;
        g_unix_fd_add_full(G_PRIORITY_DEFAULT, fd, G_IO_IN, exited, &running, NULL);
    }
    g_array_free(children, TRUE);
    GList *toplevels = gtk_window_list_toplevels();
    for (GList *item = toplevels; item; item = item->next) gtk_widget_destroy(item->data);
    g_list_free(toplevels);
    g_object_unref(checkContext);
    checkContext = NULL;
    eventWait("the web and network processes of the check exit", allExited, &running);
}
