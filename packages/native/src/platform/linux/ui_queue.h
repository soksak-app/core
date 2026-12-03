#pragma once

#include <stdint.h>

// Calls callback once in a later iteration of the default GLib main context, on the thread that runs that context, regardless
// of the calling thread. Callbacks run in the order of their calls.
void sp_ui_enqueue(void (*callback)(uintptr_t), uintptr_t context);
