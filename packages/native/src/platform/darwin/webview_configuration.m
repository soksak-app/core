#import <WebKit/WebKit.h>

#import "application_log.h"
#import "webview_configuration.h"

bool sp_webview_configuration_own_controller(void *configuration) {
    if (!configuration) {
        sp_log_error("web view configuration", "the configuration is missing");
        return false;
    }
    id object = (id)configuration;
    if (![object isKindOfClass:[WKWebViewConfiguration class]]) {
        sp_log_error("web view configuration", "the object is no WKWebViewConfiguration");
        return false;
    }
    // The library runs without automatic reference counting: the configuration retains the controller, which this call releases.
    WKUserContentController *controller = [[WKUserContentController alloc] init];
    ((WKWebViewConfiguration *)object).userContentController = controller;
    [controller release];
    return true;
}
