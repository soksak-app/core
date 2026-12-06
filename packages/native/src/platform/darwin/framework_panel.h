#pragma once

#include <stdbool.h>

// The folder and save panels of the gpuikit framework adapter (docs/spec/hosts.md#gpuikit-host). A panel runs modal and answers
// before the call returns; a visible window takes the panel as its sheet. Each function runs on the main thread. A call on another
// thread, a missing window, text or address, and a chosen location without a file path return false, set *failure to the reason,
// a text that the caller frees with free, and leave *path unchanged. A call that succeeds sets *failure to NULL and *path to the
// chosen path, a text that the caller frees with free, or to NULL when the person cancelled the panel.

// Shows the folder panel with the title, which chooses one folder and may create one.
bool sp_framework_choose_folder(void *window, const char *title, char **path, char **failure);
// Shows the save panel with the proposed file name, in directory, or in the folder that the panel chooses when directory is NULL.
bool sp_framework_save_file(void *window, const char *name, const char *directory, char **path, char **failure);
