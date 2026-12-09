// The window composition of a gpuikit window on macOS (composition_view.h).
#import <Cocoa/Cocoa.h>
#include <stdlib.h>
#include <string.h>
#import "composition_view.h"

void *sp_composition_view_open(void *window, char **error) {
    NSCAssert(NSThread.isMainThread, @"the window composition belongs to the UI thread");
    (void)window;
    if (error) *error = strdup("the window composition without a main web view is not implemented on darwin");
    return NULL;
}
