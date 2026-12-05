// The image regions of the surface hosts on Linux (docs/spec/native-surfaces.md#image-regions,
// docs/spec/native-surfaces.md#image-frames-on-linux), as the functions of the same names of the macOS image_region.h. Call every
// function on the thread that runs the default GLib main context.
//
// A region is the view of its frames (image_frame_linux.h), a GtkDrawingArea in the native plane of its surface host. It takes no
// pointer: its GdkWindow has an empty input region, so GDK gives a pointer event over it to the window below, the main web view of
// the page. It takes the keyboard: a key goes first to its GtkIMContext, a GtkIMMulticontext of the input method of the system,
// and the region reports keys, focus changes and the steps of a composition to its owner as input transactions
// (`{type: "input", actions, preedit, errors}`), one for each outer input scope.
#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>
#include <stdint.h>

#include "input_inject.h"

// Receives an event of a region as a JSON object, which the region frees when the call returns.
typedef void (*sp_region_event)(void *context, const char *json);

// Receives the identity of a frame whose file a region in the lease mode stops holding.
typedef void (*sp_region_released)(void *context, uint64_t generation, uint64_t raster, int sequence);

// Creates a hidden region named name in the native plane of the surface host surface. Returns NULL and writes the reason to the
// application log when surface is no surface host in a window or name or event is missing.
GtkWidget *sp_region_create(void *surface, const char *name, sp_region_event event, void *context);

// Places the region at the insets left, top, right and bottom of its surface host in logical pixels, and shows it when visible is
// true and both sides are at least one pixel. A shown region takes the keyboard and the keys that its surface kept for it
// (webview_geometry.h). The region keeps its insets when the frame of its host changes.
void sp_region_place(void *region, double left, double top, double right, double bottom, bool visible);

// Writes the width and height of the placed region in device pixels and the scale of its window to out[0..2]. Returns false for
// a region that is not placed, has no pixel on a side or is in no window.
bool sp_region_raster(void *region, double *out);

// Whether the surface host of the region has a frame of at least one pixel on each side.
bool sp_region_surface_placed(void *region);

// Puts the region in the lease mode (docs/spec/native-surfaces.md#image-frames-on-linux): the region presents the file of each
// accepted frame itself instead of a copy, and released reports each held file that the region stops holding: when a later
// accepted frame of another file replaced it, and at the destroy of the region, by its close or by the close of its surface host,
// before the destroy ends.
void sp_region_lease(void *region, sp_region_released released, void *context);

// Presents the frame that descriptor holds (image_frame_linux.h) with the identity generation, raster and sequence: a copy, or in
// the lease mode the held file. nonce must be NULL: a memfd token has no nonce. Returns false at a refusal, which keeps the frame
// that the region shows, sets the last error and reports `{type: "error", reason}`. The caller keeps the descriptor.
bool sp_region_present(void *region, int descriptor, const unsigned char *nonce, double width, double height, double scale,
    uint64_t generation, uint64_t raster, int sequence);

// The reason of the last refusal as a malloc() string, or NULL when the last frame was presented or none came.
char *sp_region_last_error(void *region);

// Gives the keyboard of the window to the region, as a move of the keyboard of window_keyboard.h, which waits for the release of
// an open left press.
void sp_region_focus(void *region);

// Places the candidate window of the input method at the caret, in the logical pixels of the region.
void sp_region_caret(void *region, double x, double y, double w, double h);

// Sets the accessible description of the region, the screen text of its owner.
void sp_region_text(void *region, const char *utf8);

// Blurs the frame of the region while enabled is true, as a document is blurred while a dialog is open.
void sp_region_background(void *region, bool enabled);

// The facts of the region as a JSON object in a malloc() string: frame, visible, placed, surfaceScale, focused, blurred, layer,
// presented and error. NULL for a handle that is no region.
char *sp_region_facts(void *region);

// Commits the pending composition, gives up the keyboard and removes and destroys the region. Its event is not called afterward.
void sp_region_close(void *region);

// Reports `{type: "frame", refreshRate}` at the next frame of the frame clock of the window, with the refresh rate of the monitor
// of the window in hertz, or null when GDK reports none; a window that is not mapped reports at once. A request while one waits
// asks nothing more.
void sp_region_want_frame(void *region);

// Whether widget is a region that is not closed.
bool sp_region_is(GtkWidget *widget);

// Applies the insets of the region again after the frame of its surface host changed.
void sp_region_surface_resized(GtkWidget *region);

// Gives one step of a composition to the region, as its input method gives it (sp_input_text of input_inject.h). Ranges count
// UTF-16 code units. Returns SP_INPUT_REJECTED and sets *why to a static reason for a step that the region refuses.
sp_input_result sp_region_input_text(GtkWidget *region, sp_input_text_phase phase, const char *text, long selectionStart,
    long selectionLength, long replacementStart, long replacementLength, const char **why);
