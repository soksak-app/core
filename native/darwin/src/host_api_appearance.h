#pragma once

#include <stdbool.h>

// Host-facing native operations of the application appearance (appearance.h). The report runs its callback on the worker.
bool main_sp_appearance_observe(void);
bool main_sp_application_appearance_is_dark(bool *dark);
