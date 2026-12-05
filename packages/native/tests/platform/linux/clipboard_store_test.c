// The text that the library writes to the clipboard of the person stays after the writing process ends. An X selection ends
// with its owner, so the library hands the text to the clipboard manager of the display (the ClipboardManager specification of
// freedesktop.org, the selection CLIPBOARD_MANAGER and its target SAVE_TARGETS) at the quit of the process. The check starts
// xfsettingsd of xfce4-settings, a packaged settings daemon of X11 whose clipboard manager owns CLIPBOARD_MANAGER and answers
// SAVE_TARGETS, with its configuration in a folder of the check and without the wait for a window manager, and a writer, the check
// itself in a second process, that writes a text through the host API, takes the quit path of the host
// (main_sp_quit_request_answer) and ends. The check then reads the text from the clipboard after the writer ended. xfce4-clipman
// 1.6.5 is no such manager: it owns CLIPBOARD_MANAGER but answers no SAVE_TARGETS, so GTK waits until its own limit of the store.
#define _GNU_SOURCE
#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <glib/gstdio.h>
#include <gtk/gtk.h>
#include <json-glib/json-glib.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "host_api_clipboard.h"
#include "host_api_termination.h"
#include "host_api_ui_queue.h"
#include "main_thread_linux.h"
#include "support/event_wait.h"

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static void stop(const char *what, GError *error) {
    fprintf(stderr, "FAIL: %s: %s\n", what, error ? error->message : "no reason");
    exit(1);
}

static void directly(sp_main_thread_task task, void *context) { task(context); }

static const char text[] = "클립보드 text after the writer";

// Whether the reply has status and, when member is not NULL, the string value of member; the reply is printed when it differs.
static bool replyIs(char *reply, const char *status, const char *member, const char *value) {
    JsonParser *parser = json_parser_new();
    GError *error = NULL;
    if (!reply || !json_parser_load_from_data(parser, reply, -1, &error)) stop("the reply is not JSON", error);
    JsonObject *object = json_node_get_object(json_parser_get_root(parser));
    bool same = g_strcmp0(json_object_get_string_member_with_default(object, "status", NULL), status) == 0
                && (!member || g_strcmp0(json_object_get_string_member_with_default(object, member, NULL), value) == 0);
    if (!same) fprintf(stderr, "the reply is %s\n", reply);
    g_object_unref(parser);
    free(reply);
    return same;
}

// The writer: writes the text to the clipboard of the person, takes the quit path of the host and ends with the status 0 when the
// write succeeded.
static int writer(void) {
    void *clipboard = main_sp_clipboard_open(NULL);
    if (!clipboard) return 2;
    bool written = replyIs(main_sp_clipboard_write_text(clipboard, text), "ok", NULL, NULL);
    main_sp_quit_request_answer();
    return written ? 0 : 3;
}

static Atom managerSelection;

static bool managerOwns(void *unused) {
    (void)unused;
    return XGetSelectionOwner(gdk_x11_get_default_xdisplay(), managerSelection) != None;
}

static void managerChanged(GtkClipboard *clipboard, GdkEvent *event, gpointer unused) {
    (void)clipboard;
    (void)event;
    (void)unused;
}

static void removeTree(const char *path) {
    if (g_file_test(path, G_FILE_TEST_IS_DIR) && !g_file_test(path, G_FILE_TEST_IS_SYMLINK)) {
        GError *error = NULL;
        GDir *folder = g_dir_open(path, 0, &error);
        if (!folder) stop("a folder of the clipboard manager cannot be read", error);
        for (const char *name; (name = g_dir_read_name(folder));) {
            char *child = g_build_filename(path, name, NULL);
            removeTree(child);
            g_free(child);
        }
        g_dir_close(folder);
    }
    if (g_remove(path) != 0) {
        fprintf(stderr, "FAIL: %s cannot be removed\n", path);
        exit(1);
    }
}

int main(int argc, char **argv) {
    gdk_set_allowed_backends("x11");
    if (!gtk_init_check(&argc, &argv)) {
        fprintf(stderr, "FAIL: GTK opens no X11 display; the Linux checks run in the display run, which sets DISPLAY\n");
        return 1;
    }
    installMainThread((uintptr_t)directly, (uintptr_t)directly);
    if (argc == 2 && strcmp(argv[1], "write") == 0) return writer();

    GError *error = NULL;
    char *folder = g_dir_make_tmp("clipboard-store-check-XXXXXX", &error);
    if (!folder) stop("the folder of the clipboard manager cannot be created", error);
    char *configuration = g_build_filename(folder, "config", NULL);
    char *cache = g_build_filename(folder, "cache", NULL);
    GSubprocessLauncher *launcher = g_subprocess_launcher_new(G_SUBPROCESS_FLAGS_NONE);
    g_subprocess_launcher_setenv(launcher, "XDG_CONFIG_HOME", configuration, TRUE);
    g_subprocess_launcher_setenv(launcher, "XDG_CACHE_HOME", cache, TRUE);
    // The manager takes CLIPBOARD_MANAGER, whose owner change the display of the check receives through XFixes.
    managerSelection = XInternAtom(gdk_x11_get_default_xdisplay(), "CLIPBOARD_MANAGER", False);
    g_signal_connect(gtk_clipboard_get(gdk_atom_intern_static_string("CLIPBOARD_MANAGER")), "owner-change",
        G_CALLBACK(managerChanged), NULL);
    check(!managerOwns(NULL), "no clipboard manager runs before the check starts one");
    GSubprocess *manager = g_subprocess_launcher_spawn(launcher, &error, "xfsettingsd", "--disable-wm-check", NULL);
    if (!manager) stop("xfsettingsd, the clipboard manager of the check, cannot start", error);
    eventWait("xfsettingsd owns CLIPBOARD_MANAGER", managerOwns, NULL);

    GSubprocess *writing = g_subprocess_new(G_SUBPROCESS_FLAGS_NONE, &error, "/proc/self/exe", "write", NULL);
    if (!writing) stop("the writer cannot start", error);
    if (!g_subprocess_wait(writing, NULL, &error)) stop("the check cannot wait for the writer", error);
    check(g_subprocess_get_if_exited(writing) && g_subprocess_get_exit_status(writing) == 0,
        "the writer writes the text and ends with the status 0");
    g_object_unref(writing);

    void *clipboard = main_sp_clipboard_open(NULL);
    check(replyIs(main_sp_clipboard_read_text(clipboard), "ok", "text", text),
        "the text of the writer is read from the clipboard after the writer ended");

    g_subprocess_send_signal(manager, SIGTERM);
    if (!g_subprocess_wait(manager, NULL, &error)) stop("the check cannot wait for xfsettingsd", error);
    check((g_subprocess_get_if_exited(manager) && g_subprocess_get_exit_status(manager) == 0)
              || (g_subprocess_get_if_signaled(manager) && g_subprocess_get_term_sig(manager) == SIGTERM),
        "xfsettingsd ends after SIGTERM");
    g_object_unref(manager);
    g_object_unref(launcher);
    removeTree(folder);
    g_free(configuration);
    g_free(cache);
    g_free(folder);
    return failures ? 1 : 0;
}
