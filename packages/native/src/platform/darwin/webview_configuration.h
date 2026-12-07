#include <stdbool.h>

// Gives the WKWebViewConfiguration configuration a new WKUserContentController of its own. A copy of the configuration of a web
// view shares the content controller of that view, whose script message handlers hold their names, so a second web view that
// registers a handler of the same name on the shared controller is refused by WebKit; a controller of its own holds the handlers of
// that web view only. Returns false, after an error record of the place web view configuration, when configuration is missing or is
// no WKWebViewConfiguration. Call it on the main thread, before a web view uses the configuration.
bool sp_webview_configuration_own_controller(void *configuration);
