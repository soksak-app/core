#pragma once

// The Objective-C part of the window object counts (window_objects.h): the kinds of library objects and the change
// that their initialization and dealloc report.
#include "window_objects.h"

typedef enum {
    SP_WINDOW_OBJECT_COMPOSITION,
    SP_WINDOW_OBJECT_SURFACE_HOST,
    SP_WINDOW_OBJECT_INPUT_REGISTRATION,
} sp_window_object_kind;

// Called by the initialization (+1) and dealloc (-1) of library objects.
void sp_window_object_change(sp_window_object_kind kind, long delta);
