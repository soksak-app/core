#include "host_api_dock.h"

#include <glib.h>
#include <stdlib.h>
#include <string.h>
#include "launcher.h"
#include "main_thread_linux.h"
#include "window_facts.h"

// The application menu and the main window (window_facts.h) run on the thread of the default GLib main context.
typedef struct {
    uintptr_t window;
    const char *menu;
    const char *title;
    const char *failure;
} menuSelectCall;

static void menuItemsOnMain(void *context) { *(char **)context = sp_menu_items(); }
static void menuSelectOnMain(void *context) {
    menuSelectCall *call = context;
    call->failure = sp_menu_select((void *)call->window, call->menu, call->title);
}
static void mainWindowOnMain(void *context) { *(void **)context = sp_app_main_window(); }

char *main_sp_menu_items(void) {
    char *items = NULL;
    hostRunOnMain(menuItemsOnMain, &items);
    return items;
}

const char *main_sp_menu_select(uintptr_t window, const char *menu, const char *title) {
    menuSelectCall call = {window, menu, title, NULL};
    hostRunOnMain(menuSelectOnMain, &call);
    return call.failure;
}

uintptr_t main_sp_app_main_window(void) {
    void *window = NULL;
    hostRunOnMain(mainWindowOnMain, &window);
    return (uintptr_t)window;
}

// The actions of the launcher, the counterpart of the Dock menu (launcher.h), run on the thread of the default GLib main context.
typedef struct {
    const char *text;
    const char *title;
    char *answer;
    bool selected;
} launcherCall;

static void launcherInstallOnMain(void *context) {
    launcherCall *call = context;
    call->answer = sp_launcher_install(call->text, call->title);
}
static void launcherItemsOnMain(void *context) { ((launcherCall *)context)->answer = sp_launcher_items(); }
static void launcherSelectOnMain(void *context) {
    launcherCall *call = context;
    call->selected = sp_launcher_select(call->text);
}

char *installDockMenu(const char *identifier, const char *newWindowTitle) {
    launcherCall call = {identifier, newWindowTitle, NULL, false};
    hostRunOnMain(launcherInstallOnMain, &call);
    return call.answer;
}

char *main_sp_dock_items(void) {
    launcherCall call = {NULL, NULL, NULL, false};
    hostRunOnMain(launcherItemsOnMain, &call);
    return call.answer;
}

bool main_sp_dock_select(const char *title) {
    launcherCall call = {title, NULL, NULL, false};
    hostRunOnMain(launcherSelectOnMain, &call);
    return call.selected;
}

// The primary tag of the preferred language of the person (for example "ko", "ja"), which the caller frees with free. The caller's
// table decides which languages are supported, and the caller uses the default language when the tag is not in the table. GLib
// reads the languages of the messages from LANGUAGE, LC_ALL, LC_MESSAGES and LANG in that order (g_get_language_names); the first one
// is the preferred language, and its tag is the part before the territory, the codeset and the modifier. The C locale (C, C.UTF-8,
// POSIX) has English messages, and the list ends with it, so a process without a language setting prefers "en".
static char *preferredLanguage(void) {
    const char *first = g_get_language_names()[0];
    size_t length = strcspn(first, "_.@");
    if ((length == 1 && first[0] == 'C') || (length == 5 && strncmp(first, "POSIX", 5) == 0)) return strdup("en");
    char *tag = strndup(first, length);
    for (char *at = tag; *at; at++) *at = g_ascii_tolower(*at);
    return tag;
}

static void readLanguage(void *context) { *(char **)context = preferredLanguage(); }

char *main_sp_preferred_language(void) {
    char *tag = NULL;
    hostRunOnMain(readLanguage, &tag);
    return tag;
}
