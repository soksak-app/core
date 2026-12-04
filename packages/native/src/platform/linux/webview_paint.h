#pragma once

#include <stdbool.h>
#include <webkit2/webkit2.h>

// The draw of a web view whose clip covers part of its height (docs/spec/hosts.md#linux-state). WebKitGTK 4.1 before 2.54.2
// paints a page from a buffer in shared memory, which it uses when the display offers no DMA-BUF, by flipping the cairo context
// vertically and then filling the clip rectangle in the flipped coordinates (AcceleratedBackingStore::Buffer::paint), so it paints
// the vertical mirror of the clip, and the part of the clip outside that mirror keeps what the widgets below drew, the background of
// the window. GTK 3 gives a widget a clip of part of its height whenever a region of the window is drawn again, as when a shape over
// the page changes. WebKitGTK 2.54.2 clips in the coordinates of the widget before the flip.
//
// sp_webview_paint_install makes the web view draw such a clip through an image of the full height of the columns of the clip,
// which is its own vertical mirror, and composite that image inside the clip; a clip of the full height draws as WebKit draws it.
// It installs nothing on WebKitGTK 2.54.2 and later, and a second call on the same web view changes nothing. Call it on the main
// thread.
void sp_webview_paint_install(WebKitWebView *view);

// Whether the running WebKitGTK paints the mirror of a clip of part of the height, which sp_webview_paint_install corrects.
bool sp_webview_paint_mirrors_clip(void);
