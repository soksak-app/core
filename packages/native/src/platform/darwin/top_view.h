// The top layer of a gpuikit window on macOS (docs/spec/native-surfaces.md#top-layer): the content view of a second GPUI window,
// moved into the window above its composition, whose hit test takes only the points of its items.
#pragma once

#include <stddef.h>

// Moves view, the content view of the GPUI window of the layer, into the content view of the NSWindow window as its last subview,
// above the composition, sized to the content view and resized with it, and makes its hit test take only the points of its items,
// none until the first set. The window that view came from, which is never shown, states from then on view as its content view and
// the occlusion, the screen, the scale and the pointer of window, so GPUI measures the view there and draws it while window is
// visible, and the view needs display, which draws its first frame. Returns 1, or 0 with the reason in *error, which the caller
// frees with free. Main thread only.
int sp_top_view_adopt(void *window, void *view, char **error);

// Gives the adopted view its items: count items of five numbers each, x, y, width, height and the corner radius, in points from the
// top left of the view. A point lies in an item by the hit rule of the top layer: in its rectangle with the left and top edges inside
// and the right and bottom edges outside, and, in a corner square whose side is the radius limited to half the shorter side, within
// the radius of the centre of that corner. A view that is not adopted, such as the modal web view of a menu, keeps its place in its
// window and takes the hit rule with its first items. Returns 1, or 0 when the view takes no hit test. Main thread only.
int sp_top_view_set_items(void *view, const double *items, size_t count);

// Takes the adopted view out of its window; the window that it came from states its own content view again. Main thread only.
void sp_top_view_remove(void *view);
