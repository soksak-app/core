// The folder panel and the save panel of the gpuikit host on Linux (file_panel.h): a top-level X window that a client of its own
// creates and maps stands for the X window of a GPUI window. Under Xvfb no file chooser portal runs, so GtkFileChooserNative shows
// the file chooser dialog of GTK, which the check answers through GTK, as a person answers it. The folder panel has the requested
// title and is transient for the window; the acceptance answers the chosen folder and the cancel answers no path, each once on the
// worker; the save panel answers the requested name in the requested folder; a panel for a window that the X server does not know and
// a save panel in a folder that does not exist are refused without an answer.
#include "file_panel.h"
#include "main_thread_linux.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <gdk/gdkx.h>
#include <glib/gstdio.h>
#include <gtk/gtk.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// The installed worker runs each task on the calling thread and records that a task of the worker runs.
static bool inWorkerTask;
static void worker(sp_main_thread_task task, void *context) {
    inWorkerTask = true;
    task(context);
    inWorkerTask = false;
}
static void mainThread(sp_main_thread_task task, void *context) { task(context); }

// The answers of a panel: their count, whether each came in a task of the worker, and the last path and error.
typedef struct {
    int count;
    bool onWorker;
    char *path;
    char *error;
} answers;

static void answered(void *context, const char *path, const char *error) {
    answers *seen = context;
    seen->count++;
    seen->onWorker = inWorkerTask;
    g_free(seen->path);
    g_free(seen->error);
    seen->path = g_strdup(path);
    seen->error = g_strdup(error);
    eventWake();
}

static bool answeredOnce(void *context) { return ((answers *)context)->count >= 1; }

// The one shown file chooser dialog, or NULL.
static GtkFileChooserDialog *shownDialog(void) {
    GList *tops = gtk_window_list_toplevels();
    GtkFileChooserDialog *found = NULL;
    int count = 0;
    for (GList *each = tops; each; each = each->next) {
        if (GTK_IS_FILE_CHOOSER_DIALOG(each->data) && gtk_widget_get_visible(each->data)) {
            found = each->data;
            count++;
        }
    }
    g_list_free(tops);
    return count == 1 ? found : NULL;
}

static bool dialogShown(void *context) {
    (void)context;
    return shownDialog() != NULL;
}

// The window that the X server records as the transient parent of dialog.
static Window transientFor(Display *client, GtkFileChooserDialog *dialog) {
    XSync(GDK_DISPLAY_XDISPLAY(gdk_display_get_default()), False);
    Window parent = None;
    XGetTransientForHint(client, GDK_WINDOW_XID(gtk_widget_get_window(GTK_WIDGET(dialog))), &parent);
    return parent;
}

typedef struct {
    GtkFileChooserDialog *dialog;
    char *folder;
} folderWait;

static bool folderCurrent(void *context) {
    folderWait *wait = context;
    char *current = gtk_file_chooser_get_current_folder(GTK_FILE_CHOOSER(wait->dialog));
    bool same = current && strcmp(current, wait->folder) == 0;
    g_free(current);
    return same;
}

static gboolean respond(gpointer data) {
    GtkFileChooserDialog *dialog = g_object_get_data(G_OBJECT(data), "dialog");
    gtk_dialog_response(GTK_DIALOG(dialog), GPOINTER_TO_INT(g_object_get_data(G_OBJECT(data), "response")));
    g_object_unref(data);
    return G_SOURCE_REMOVE;
}

// Makes folder the current folder of the shown dialog and gives the dialog response from an idle callback, as a person responds
// from an event of the main context: the file chooser loads a folder before it makes it the current folder, and GTK reads the
// widgets of the dialog after it emitted the change.
static GtkFileChooserDialog *answerDialog(const char *folder, int response) {
    eventWait("the file chooser dialog shows", dialogShown, NULL);
    GtkFileChooserDialog *dialog = shownDialog();
    gtk_file_chooser_set_current_folder(GTK_FILE_CHOOSER(dialog), folder);
    folderWait wait = {dialog, (char *)folder};
    eventWait("the folder of the check becomes the current folder of the dialog", folderCurrent, &wait);
    GObject *request = g_object_new(G_TYPE_OBJECT, NULL);
    g_object_set_data(request, "dialog", dialog);
    g_object_set_data(request, "response", GINT_TO_POINTER(response));
    g_idle_add(respond, request);
    return dialog;
}

static void resetAnswers(answers *seen) {
    g_clear_pointer(&seen->path, g_free);
    g_clear_pointer(&seen->error, g_free);
    seen->count = 0;
    seen->onWorker = false;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    hostInstallMainThread(worker, mainThread);
    Display *framework = XOpenDisplay(NULL);
    if (!framework) {
        fprintf(stderr, "FAIL: the stand-in of GPUI opens no connection\n");
        return 1;
    }
    Window top = XCreateSimpleWindow(framework, DefaultRootWindow(framework), 10, 20, 640, 480, 0, 0, 0);
    XMapWindow(framework, top);
    XSync(framework, False);
    char *folder = g_dir_make_tmp("file-panel-XXXXXX", NULL);
    answers seen = {0};
    char *error = NULL;

    check(sp_file_panel_choose_folder((uint32_t)top, "Open Project", answered, &seen, &error) && !error,
        "the folder panel shows for the window");
    GtkFileChooserDialog *dialog = answerDialog(folder, GTK_RESPONSE_ACCEPT);
    check(strcmp(gtk_window_get_title(GTK_WINDOW(dialog)), "Open Project") == 0, "the folder panel has the requested title");
    check(transientFor(framework, dialog) == top, "the folder panel is transient for the window");
    eventWait("the answer of the folder panel", answeredOnce, &seen);
    check(seen.count == 1 && seen.onWorker && seen.path && strcmp(seen.path, folder) == 0 && !seen.error,
        "the acceptance answers the chosen folder once on the worker");

    resetAnswers(&seen);
    check(main_sp_file_panel_choose_folder((uint32_t)top, "Open Project", answered, &seen, &error) && !error,
        "main_sp_file_panel_choose_folder shows the folder panel");
    answerDialog(folder, GTK_RESPONSE_CANCEL);
    eventWait("the answer of the cancelled folder panel", answeredOnce, &seen);
    check(seen.count == 1 && seen.onWorker && !seen.path && !seen.error, "the cancel answers no path and no error");

    resetAnswers(&seen);
    check(main_sp_file_panel_save((uint32_t)top, "new-project", folder, answered, &seen, &error) && !error,
        "the save panel shows for the window");
    dialog = answerDialog(folder, GTK_RESPONSE_ACCEPT);
    check(transientFor(framework, dialog) == top, "the save panel is transient for the window");
    eventWait("the answer of the save panel", answeredOnce, &seen);
    char *expected = g_build_filename(folder, "new-project", NULL);
    check(seen.count == 1 && seen.onWorker && seen.path && strcmp(seen.path, expected) == 0 && !seen.error,
        "the save panel answers the requested name in the requested folder");
    g_free(expected);

    resetAnswers(&seen);
    char *missing = g_build_filename(folder, "missing", NULL);
    check(!sp_file_panel_save((uint32_t)top, "new-project", missing, answered, &seen, &error) && error &&
              strstr(error, "does not open the folder") && !shownDialog(),
        "a save panel in a folder that does not exist is refused without a panel");
    free(error);
    error = NULL;
    check(!sp_file_panel_choose_folder(0x7fffffff, "Open Project", answered, &seen, &error) && error && !shownDialog(),
        "a panel for a window that the X server does not know is refused without a panel");
    free(error);
    error = NULL;
    // The refused panels answer nothing, also after the main context ran.
    while (g_main_context_iteration(NULL, FALSE)) {
    }
    check(seen.count == 0, "a refused panel calls no answer");

    g_free(missing);
    g_rmdir(folder);
    g_free(folder);
    resetAnswers(&seen);
    XDestroyWindow(framework, top);
    XCloseDisplay(framework);
    mainWindowEnd();
    return failures ? 1 : 0;
}
