#include "host_api_appearance.h"

#include <stdbool.h>
#include "appearance.h"
#include "main_thread.h"
#include "host_callbacks.h"

// The change of the appearance runs its host callback on the worker, and the native calls run on the main thread (main_thread.h).
bool main_sp_appearance_observe(void) {
    return ON_MAIN(bool, sp_appearance_observe(^(bool dark) {
        hostRunOnWorker(^{ sp_host_callback_appearance_changed(dark); });
    }));
}
bool main_sp_application_appearance_is_dark(bool *dark) { return ON_MAIN(bool, sp_application_appearance_is_dark(dark)); }
