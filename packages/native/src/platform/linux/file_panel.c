// The folder panel and the save panel of the gpuikit host on Linux (file_panel.h).
#include "file_panel.h"
#include "foreign_top.h"
#include "main_thread_linux.h"

#include <gtk/gtk.h>
#include <stdlib.h>
#include <string.h>

// A shown panel: its chooser, the parent that sp_foreign_top_parent made, and the answer of the caller.
typedef struct {
    GtkFileChooserNative *chooser;
    void *parent;
    sp_file_panel_answered answered;
    void *context;
} panel;

// The answer of a panel, which the worker gives the caller.
typedef struct {
    const panel *shown;
    const char *path;
    const char *error;
} panelAnswer;

static void answerOnWorker(void *context) {
    const panelAnswer *answer = context;
    answer->shown->answered(answer->shown->context, answer->path, answer->error);
}

// The response of the person: releases the parent, answers once on the worker and frees the panel. A native dialog gives one
// response for each show, and each panel shows once.
static void responded(GtkNativeDialog *dialog, gint response, gpointer data) {
    panel *shown = data;
    char *path = NULL, *error = NULL;
    if (response == GTK_RESPONSE_ACCEPT) {
        GFile *file = gtk_file_chooser_get_file(GTK_FILE_CHOOSER(dialog));
        path = file ? g_file_get_path(file) : NULL;
        if (!file) {
            error = g_strdup("the panel chose no location");
        } else if (!path) {
            char *uri = g_file_get_uri(file);
            error = g_strdup_printf("the chosen location %s has no file path", uri);
            g_free(uri);
        }
        if (file) g_object_unref(file);
    }
    gtk_native_dialog_set_transient_for(dialog, NULL);
    char *released = NULL;
    if (!sp_foreign_top_parent_release(shown->parent, &released)) {
        g_free(error);
        error = g_strdup(released ? released : "the parent of the panel is not released");
        g_clear_pointer(&path, g_free);
    }
    free(released);
    panelAnswer answer = {shown, path, error};
    hostRunOnWorker(answerOnWorker, &answer);
    g_free(path);
    g_free(error);
    g_object_unref(shown->chooser);
    g_free(shown);
}

// Shows chooser modal for top; returns false with *error set when the library makes no parent for top, and frees chooser then.
static bool show(uint32_t top, GtkFileChooserNative *chooser, sp_file_panel_answered answered, void *context, char **error) {
    void *parent = NULL;
    if (!sp_foreign_top_parent(top, &parent, error)) {
        g_object_unref(chooser);
        return false;
    }
    panel *shown = g_new(panel, 1);
    *shown = (panel){chooser, parent, answered, context};
    gtk_native_dialog_set_transient_for(GTK_NATIVE_DIALOG(chooser), GTK_WINDOW(parent));
    gtk_native_dialog_set_modal(GTK_NATIVE_DIALOG(chooser), TRUE);
    // gtk_native_dialog_run would run a nested main loop until the response, which runs no source of the event loop of the
    // framework, so the panel shows and answers from its response.
    g_signal_connect(chooser, "response", G_CALLBACK(responded), shown);
    gtk_native_dialog_show(GTK_NATIVE_DIALOG(chooser));
    return true;
}

bool sp_file_panel_choose_folder(uint32_t top, const char *title, sp_file_panel_answered answered, void *context, char **error) {
    *error = NULL;
    GtkFileChooserNative *chooser = gtk_file_chooser_native_new(title, NULL, GTK_FILE_CHOOSER_ACTION_SELECT_FOLDER, NULL, NULL);
    gtk_file_chooser_set_create_folders(GTK_FILE_CHOOSER(chooser), TRUE);
    return show(top, chooser, answered, context, error);
}

bool sp_file_panel_save(uint32_t top, const char *name, const char *directory, sp_file_panel_answered answered, void *context,
    char **error) {
    *error = NULL;
    GtkFileChooserNative *chooser = gtk_file_chooser_native_new(NULL, NULL, GTK_FILE_CHOOSER_ACTION_SAVE, NULL, NULL);
    gtk_file_chooser_set_do_overwrite_confirmation(GTK_FILE_CHOOSER(chooser), TRUE);
    gtk_file_chooser_set_create_folders(GTK_FILE_CHOOSER(chooser), TRUE);
    gtk_file_chooser_set_current_name(GTK_FILE_CHOOSER(chooser), name);
    if (directory && (!g_file_test(directory, G_FILE_TEST_IS_DIR) ||
                         !gtk_file_chooser_set_current_folder(GTK_FILE_CHOOSER(chooser), directory))) {
        char *text = g_strdup_printf("the save panel does not open the folder %s", directory);
        *error = strdup(text);
        g_free(text);
        g_object_unref(chooser);
        return false;
    }
    return show(top, chooser, answered, context, error);
}
