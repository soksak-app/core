// The menu bar of the gpuikit host for the framework adapter (menu_bar.h). The set runs on the thread that runs the default GLib
// main context (main_thread_linux.h).
#include "main_thread_linux.h"
#include "menu_bar.h"

typedef struct {
    const char *menus;
    char **error;
    bool done;
} menuBarCall;

static void setOnMain(void *context) {
    menuBarCall *call = context;
    call->done = sp_menu_bar_set(call->menus, call->error);
}

bool main_sp_menu_bar_set(const char *menus, char **error) {
    menuBarCall call = {.menus = menus, .error = error};
    hostRunOnMain(setOnMain, &call);
    return call.done;
}
