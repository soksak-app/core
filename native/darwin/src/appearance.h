#include <stdbool.h>

#ifdef __OBJC__
#import <Foundation/Foundation.h>
#endif

// Applies the light or dark appearance, selected by dark, to the WebKit view.
// Returns false if the view or the appearance is not available.
bool sp_webview_set_appearance(void *view, bool dark);

// Reads whether the effective appearance of the application (NSApp.effectiveAppearance) is dark, and stores it in dark. Returns false,
// after an error record of the place appearance, when dark is NULL, the application is not started or the appearance matches neither
// the light nor the dark appearance. The read is valid on the main thread only.
bool sp_application_appearance_is_dark(bool *dark);

// Registers report for each change of the dark flag of the application appearance (a key-value observation of
// NSApp.effectiveAppearance, so no polling). The report runs on the main thread and receives the flag only when it differs from the
// flag delivered before. Returns false, after an error record of the place appearance, when report is missing, an observer is
// already registered or the application is not started. Only one observer is registered at a time.
bool sp_appearance_observe(void (^report)(bool dark));
