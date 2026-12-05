#include "launcher.h"

#include <errno.h>
#include <gdk/gdk.h>
#include <gio/gdesktopappinfo.h>
#include <gio/gio.h>
#include <json-glib/json-glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "application_log.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"

// The action of the new window, which the desktop entry lists and the GApplication exports. Its title is the title of the new window
// item of the menu table of the host, which the installation receives.
static const char newWindowAction[] = "new-window";
static const char place[] = "dock menu";

// The application that holds the registration on the session bus for the life of the process, its identifier and the desktop entry
// that the installation wrote.
static GApplication *application;
static char *installedIdentifier;
static char *entryPath;

// Stores reason as an error record and returns it as the failure text of the caller, which frees it with free.
static char *refuse(char *reason) {
    sp_log_error(place, reason);
    char *failure = strdup(reason);
    g_free(reason);
    if (!failure) {
        fprintf(stderr, "error: dock menu: no memory for the failure text\n");
        abort();
    }
    return failure;
}

static char *refuseError(const char *what, GError *error) {
    char *reason = g_strdup_printf("%s: %s", what, error->message);
    g_error_free(error);
    return refuse(reason);
}

static void newWindowOnWorker(void *context) {
    (void)context;
    sp_host_callback_dock_new_window();
}

static void newWindowActivated(GSimpleAction *action, GVariant *parameter, gpointer data) {
    (void)action;
    (void)parameter;
    (void)data;
    hostRunOnWorker(newWindowOnWorker, NULL);
}

// A launcher that opens the application while it runs calls Activate, which needs no action of the host, as the activation of a
// running application through the Dock needs none on macOS. The record makes the call observable.
static void activated(GApplication *activatedApplication, gpointer data) {
    (void)activatedApplication;
    (void)data;
    sp_log_info(place, "the session bus activated the application without an action");
}

static void deepLinkOnWorker(void *address) { sp_host_callback_deep_link_opened(address); }

// A desktop opens the addresses of a URL scheme with Open, and GIO makes a GFile of each address, which keeps an address of a scheme
// that GIO does not handle as given (docs/spec/hosts.md#linux-deep-links). The host receives the addresses in the order of the call.
static void opened(GApplication *openedApplication, GFile **files, gint count, const gchar *hint, gpointer data) {
    (void)openedApplication;
    (void)hint;
    (void)data;
    for (gint index = 0; index < count; index++) {
        char *address = g_file_get_uri(files[index]);
        hostRunOnWorker(deepLinkOnWorker, address);
        g_free(address);
    }
}

// Writes contents to the file name in the folder folder of the data folder of the user. A missing folder is created with the mode
// 0700, as the XDG Base Directory Specification requires of a folder that a writer creates. Returns NULL or the failure text.
static char *writeDataFile(const char *folder, const char *name, const char *contents, char **written) {
    char *directory = g_build_filename(g_get_user_data_dir(), folder, NULL);
    if (g_mkdir_with_parents(directory, 0700) != 0) {
        int code = errno;
        char *reason = g_strdup_printf("the folder %s cannot be created: %s", directory, g_strerror(code));
        g_free(directory);
        return refuse(reason);
    }
    char *path = g_build_filename(directory, name, NULL);
    g_free(directory);
    GError *error = NULL;
    if (!g_file_set_contents_full(path, contents, -1, G_FILE_SET_CONTENTS_CONSISTENT, 0644, &error)) {
        char *what = g_strdup_printf("the file %s cannot be written", path);
        g_free(path);
        char *failure = refuseError(what, error);
        g_free(what);
        return failure;
    }
    if (written) *written = path;
    else g_free(path);
    return NULL;
}

// The desktop entry of identifier (Desktop Entry Specification 1.5). The launcher of a desktop that implements D-Bus activation calls
// Activate and ActivateAction under identifier and ignores Exec; the Exec keys call the same methods through gapplication(1) for a
// launcher that does not implement it. StartupWMClass is the class of the X windows of GTK, so the launcher shows the windows of the
// process under this entry and its actions.
static char *desktopEntry(const char *identifier, const char *name, const char *windowClass, const char *newWindowTitle) {
    GKeyFile *entry = g_key_file_new();
    const char *group = G_KEY_FILE_DESKTOP_GROUP;
    g_key_file_set_string(entry, group, G_KEY_FILE_DESKTOP_KEY_TYPE, G_KEY_FILE_DESKTOP_TYPE_APPLICATION);
    g_key_file_set_string(entry, group, G_KEY_FILE_DESKTOP_KEY_VERSION, "1.5");
    g_key_file_set_string(entry, group, G_KEY_FILE_DESKTOP_KEY_NAME, name);
    char *launch = g_strdup_printf("gapplication launch %s", identifier);
    g_key_file_set_string(entry, group, G_KEY_FILE_DESKTOP_KEY_EXEC, launch);
    g_free(launch);
    g_key_file_set_boolean(entry, group, G_KEY_FILE_DESKTOP_KEY_DBUS_ACTIVATABLE, TRUE);
    g_key_file_set_string(entry, group, G_KEY_FILE_DESKTOP_KEY_STARTUP_WM_CLASS, windowClass);
    const char *actions[] = {newWindowAction};
    g_key_file_set_string_list(entry, group, G_KEY_FILE_DESKTOP_KEY_ACTIONS, actions, G_N_ELEMENTS(actions));
    char *actionGroup = g_strdup_printf("Desktop Action %s", newWindowAction);
    g_key_file_set_string(entry, actionGroup, G_KEY_FILE_DESKTOP_KEY_NAME, newWindowTitle);
    char *run = g_strdup_printf("gapplication action %s %s", identifier, newWindowAction);
    g_key_file_set_string(entry, actionGroup, G_KEY_FILE_DESKTOP_KEY_EXEC, run);
    g_free(run);
    g_free(actionGroup);
    char *text = g_key_file_to_data(entry, NULL, NULL);
    g_key_file_unref(entry);
    return text;
}

// The D-Bus service file of identifier, with which the session bus starts the executable of this process for a call under identifier
// while no process owns it (D-Bus Specification, Message Bus Starting Services). dbus-daemon splits Exec as a shell splits a command
// line, so the path is quoted.
static char *serviceFile(const char *identifier, char **failure) {
    GError *error = NULL;
    char *executable = g_file_read_link("/proc/self/exe", &error);
    if (!executable) {
        *failure = refuseError("the executable of the process cannot be read", error);
        return NULL;
    }
    if (strchr(executable, '\n')) {
        *failure = refuse(g_strdup_printf("the executable path %s holds a line feed", executable));
        g_free(executable);
        return NULL;
    }
    char *quoted = g_shell_quote(executable);
    g_free(executable);
    char *text = g_strdup_printf("[D-BUS Service]\nName=%s\nExec=%s\n", identifier, quoted);
    g_free(quoted);
    return text;
}

static char *writeFiles(const char *identifier, const char *newWindowTitle, char **entry) {
    const char *name = g_get_application_name();
    if (!name) return refuse(g_strdup("the application has no name for its desktop entry"));
    const char *windowClass = gdk_get_program_class();
    if (!windowClass) return refuse(g_strdup("GDK has no program class for the desktop entry"));
    char *failure = NULL;
    char *service = serviceFile(identifier, &failure);
    if (!service) return failure;
    char *serviceName = g_strdup_printf("%s.service", identifier);
    failure = writeDataFile("dbus-1/services", serviceName, service, NULL);
    g_free(serviceName);
    g_free(service);
    if (failure) return failure;
    char *text = desktopEntry(identifier, name, windowClass, newWindowTitle);
    char *entryName = g_strdup_printf("%s.desktop", identifier);
    failure = writeDataFile("applications", entryName, text, entry);
    g_free(entryName);
    g_free(text);
    return failure;
}

char *sp_launcher_install(const char *identifier, const char *newWindowTitle) {
    if (application) return refuse(g_strdup("the launcher actions are already installed"));
    if (!identifier || !g_application_id_is_valid(identifier)) {
        return refuse(g_strdup_printf("%s is not a valid application identifier", identifier ? identifier : "(none)"));
    }
    if (!newWindowTitle || !*newWindowTitle) return refuse(g_strdup("the new window action has no title"));
    // A desktop entry is UTF-8 text (Desktop Entry Specification, Basic format of the file).
    if (!g_utf8_validate(newWindowTitle, -1, NULL)) return refuse(g_strdup("the title of the new window action is not UTF-8"));
    // A process has one GApplication under its identifier, because a second one cannot export its objects at the object path of the
    // identifier on the same connection of the session bus. No framework of the hosts creates one under the identifier of the build,
    // so this application receives the launcher actions and the deep links (docs/spec/hosts.md#launcher-actions).
    GApplication *registered = g_application_new(identifier, G_APPLICATION_HANDLES_OPEN);
    GSimpleAction *action = g_simple_action_new(newWindowAction, NULL);
    g_signal_connect(action, "activate", G_CALLBACK(newWindowActivated), NULL);
    g_action_map_add_action(G_ACTION_MAP(registered), G_ACTION(action));
    g_object_unref(action);
    g_signal_connect(registered, "activate", G_CALLBACK(activated), NULL);
    g_signal_connect(registered, "open", G_CALLBACK(opened), NULL);
    GError *error = NULL;
    if (!g_application_register(registered, NULL, &error)) {
        g_object_unref(registered);
        char *what = g_strdup_printf("the application %s is not registered on the session bus", identifier);
        char *failure = refuseError(what, error);
        g_free(what);
        return failure;
    }
    // GApplication registers itself without D-Bus when no session bus is reachable, and no launcher then reaches its actions.
    if (!g_application_get_dbus_connection(registered)) {
        g_object_unref(registered);
        return refuse(g_strdup_printf("the application %s is not registered on the session bus: no session bus is reachable", identifier));
    }
    char *entry = NULL;
    char *failure = writeFiles(identifier, newWindowTitle, &entry);
    if (failure) {
        g_object_unref(registered);
        return failure;
    }
    if (g_application_get_is_remote(registered)) {
        char *text =
            g_strdup_printf("another process of the session owns %s and receives the launcher actions and the deep links", identifier);
        sp_log_info(place, text);
        g_free(text);
    }
    application = registered;
    installedIdentifier = g_strdup(identifier);
    entryPath = entry;
    return NULL;
}

// Reads the desktop entry that the installation wrote, as a launcher reads it. NULL after an error record.
static GDesktopAppInfo *readEntry(void) {
    GDesktopAppInfo *info = g_desktop_app_info_new_from_filename(entryPath);
    if (!info) {
        char *text = g_strdup_printf("the desktop entry %s cannot be read", entryPath);
        sp_log_error(place, text);
        g_free(text);
    }
    return info;
}

char *sp_launcher_items(void) {
    GDesktopAppInfo *info = NULL;
    if (entryPath && !(info = readEntry())) return NULL;
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_array(builder);
    if (info) {
        for (const char *const *action = g_desktop_app_info_list_actions(info); *action; action++) {
            char *title = g_desktop_app_info_get_action_name(info, *action);
            json_builder_add_string_value(builder, title);
            g_free(title);
        }
        g_object_unref(info);
    }
    json_builder_end_array(builder);
    JsonNode *root = json_builder_get_root(builder);
    g_object_unref(builder);
    char *json = json_to_string(root, FALSE);
    json_node_unref(root);
    // The caller frees the text with free.
    char *text = strdup(json);
    g_free(json);
    if (!text) {
        fprintf(stderr, "error: dock menu: no memory for the items\n");
        abort();
    }
    return text;
}

static void selectAnswered(GObject *source, GAsyncResult *result, gpointer data) {
    char *action = data;
    GError *error = NULL;
    GVariant *reply = g_dbus_connection_call_finish(G_DBUS_CONNECTION(source), result, &error);
    if (reply) {
        g_variant_unref(reply);
    } else {
        char *text = g_strdup_printf("the launcher action %s did not run: %s", action, error->message);
        sp_log_error(place, text);
        g_free(text);
        g_error_free(error);
    }
    g_free(action);
}

// The object path of an application identifier: the identifier with each '.' replaced by '/' and each '-' by '_', after a '/'
// (Desktop Entry Specification, D-Bus Activation).
static char *objectPath(const char *identifier) {
    char *path = g_strconcat("/", identifier, NULL);
    for (char *at = path; *at; at++) {
        if (*at == '.') *at = '/';
        else if (*at == '-') *at = '_';
    }
    return path;
}

bool sp_launcher_select(const char *title) {
    GDesktopAppInfo *info = entryPath && title ? readEntry() : NULL;
    char *found = NULL;
    if (info) {
        for (const char *const *action = g_desktop_app_info_list_actions(info); *action && !found; action++) {
            char *name = g_desktop_app_info_get_action_name(info, *action);
            if (strcmp(name, title) == 0) found = g_strdup(*action);
            g_free(name);
        }
        g_object_unref(info);
    }
    if (!found) {
        sp_log_error(place, "the launcher actions have no action with the requested title");
        return false;
    }
    char *path = objectPath(installedIdentifier);
    GVariant *parameters = g_variant_new("(s@av@a{sv})", found, g_variant_new_array(G_VARIANT_TYPE_VARIANT, NULL, 0),
        g_variant_new_array(G_VARIANT_TYPE("{sv}"), NULL, 0));
    g_dbus_connection_call(g_application_get_dbus_connection(application), installedIdentifier, path, "org.freedesktop.Application",
        "ActivateAction", parameters, NULL, G_DBUS_CALL_FLAGS_NONE, -1, NULL, selectAnswered, found);
    g_free(path);
    return true;
}
