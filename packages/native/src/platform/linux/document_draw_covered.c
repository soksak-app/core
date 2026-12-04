// The covered drawing of the document regions of a window (document_view.h, docs/spec/native-surfaces.md#document-regions).
// WebKitGTK 4.1 on GTK 3 judges the visibility of a web view from the mapping of the web view and of the X window of its
// toplevel, and from no cover by another window, so the document of a region of a covered window stays visible and renders
// without a change of the region. The X server keeps no pixels of an unmapped window, so the document of an iconified window,
// which the window manager unmaps, has nothing to draw into in either state.
#include "document_view.h"

#include <gtk/gtk.h>

#include "application_log.h"

bool sp_document_draw_covered(void *window, bool draw) {
    (void)draw;
    if (!window || !GTK_IS_WINDOW(window)) {
        sp_log_error("document view", "the covered drawing names no window");
        return false;
    }
    return true;
}
