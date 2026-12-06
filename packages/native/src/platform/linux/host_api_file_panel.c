// The folder panel and the save panel of the gpuikit host for the framework adapter (file_panel.h). Each panel shows on the thread
// that runs the default GLib main context (main_thread_linux.h), and its answer comes on the worker.
#include "file_panel.h"
#include "main_thread_linux.h"

typedef struct {
    uint32_t top;
    const char *title;
    const char *name;
    const char *directory;
    sp_file_panel_answered answered;
    void *context;
    char **error;
    bool done;
} panelCall;

static void chooseFolderOnMain(void *context) {
    panelCall *call = context;
    call->done = sp_file_panel_choose_folder(call->top, call->title, call->answered, call->context, call->error);
}

static void saveOnMain(void *context) {
    panelCall *call = context;
    call->done = sp_file_panel_save(call->top, call->name, call->directory, call->answered, call->context, call->error);
}

bool main_sp_file_panel_choose_folder(uint32_t top, const char *title, sp_file_panel_answered answered, void *context, char **error) {
    panelCall call = {.top = top, .title = title, .answered = answered, .context = context, .error = error};
    hostRunOnMain(chooseFolderOnMain, &call);
    return call.done;
}

bool main_sp_file_panel_save(uint32_t top, const char *name, const char *directory, sp_file_panel_answered answered, void *context,
    char **error) {
    panelCall call = {.top = top, .name = name, .directory = directory, .answered = answered, .context = context, .error = error};
    hostRunOnMain(saveOnMain, &call);
    return call.done;
}
