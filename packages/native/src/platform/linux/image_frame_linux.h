// The frames of an image region on Linux (docs/spec/native-surfaces.md#linux): a view that takes each frame from the descriptor of
// a sealed memfd, copies it into storage that the library owns or, in the lease mode, holds the file, and paints the frame at the
// next paint of its window. Every function runs on the main thread.
#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>

// Creates the view of the frames of one region: a widget that paints the last accepted frame at its origin, one image pixel on
// one device pixel, and paints nothing before the first frame.
GtkWidget *sp_image_frame_view_new(void);

// Takes the frame that descriptor holds: rows of width × 4 bytes of the bgra8 format, top row first, without padding, drawn at
// scale device pixels per point. The view checks the frame in the order of the specification and answers NULL when it accepted
// the frame, which it shows at the next paint of its window, or the reason of the refusal, `notFound`, `unsupported`, `size`,
// `scale` or `presentFailed`, a string that the caller does not free. A refused frame changes nothing that the view shows. The
// caller keeps the descriptor: the view does not close it and holds no reference to the file after the call. detail receives a
// text that the caller frees with g_free(): what the view found for a refusal, NULL for an accepted frame.
const char *sp_image_frame_present(GtkWidget *view, int descriptor, int width, int height, double scale, char **detail);

// Takes the frame that descriptor holds in the lease mode: the checks, refusals and detail of sp_image_frame_present, but the view
// presents the file itself instead of a copy. It keeps a duplicate of the descriptor and a read-only mapping of the file, and
// paints the mapping, until a later frame replaces it, sp_image_frame_drop ends it or the view is destroyed; the caller still
// closes its own descriptor. *ended receives true when the accepted frame replaced a held file other than its own file, whose
// hold therefore ended, and false for the first held frame, for the held file sent again and for a refusal.
const char *sp_image_frame_hold(GtkWidget *view, int descriptor, int width, int height, double scale, bool *ended,
    char **detail);

// Ends what the view shows, a copy or a held file, so the view paints nothing. Returns whether the view held a file.
bool sp_image_frame_drop(GtkWidget *view);

// Blurs the frame that the view shows with a Gaussian blur of the standard deviation sigma in logical pixels, or shows it sharp
// again when sigma is 0. The view keeps the blurred copy of the frame while the blur is set and makes it again at the first paint
// after a frame or the blur changed.
void sp_image_frame_set_blur(GtkWidget *view, double sigma);

// The standard deviation of the blur of the view in logical pixels, 0 without a blur.
double sp_image_frame_blur(GtkWidget *view);

// Writes the width and height in device pixels and the scale of the frame that the view shows to out[0..2]. Returns false when
// the view shows no frame.
bool sp_image_frame_presented(GtkWidget *view, double *out);
