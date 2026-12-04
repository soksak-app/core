#pragma once

// The Linux part of the window object counts (window_objects.h): the kinds of library objects and the change that their creation
// and their end report. A composition record ends when its GtkOverlay is finalized, a surface host record when its widget is
// finalized, and an input registration when the web view unregisters, is destroyed or is finalized.
#include "window_objects.h"

typedef enum {
    SP_WINDOW_OBJECT_COMPOSITION,
    SP_WINDOW_OBJECT_SURFACE_HOST,
    SP_WINDOW_OBJECT_INPUT_REGISTRATION,
} sp_window_object_kind;

// Called by the creation (+1) and the end (-1) of library objects on the thread of the default main context.
void sp_window_object_change(sp_window_object_kind kind, long delta);
