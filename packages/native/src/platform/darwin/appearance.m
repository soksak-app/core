#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>

#import "appearance.h"
#import "application_log.h"
#import "observe_objc.h"

bool sp_webview_set_appearance(void *handle, bool dark) {
    if (!handle) {
        sp_log_error("appearance", "the web view handle is missing");
        return false;
    }
    NSAppearance *appearance = [NSAppearance appearanceNamed:(dark ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua)];
    if (!appearance) {
        sp_log_error("appearance", "the system has no appearance of the requested kind");
        return false;
    }
    ((WKWebView *)handle).appearance = appearance;
    return true;
}

bool sp_application_appearance_is_dark(bool *dark) {
    if (!dark) {
        sp_log_error("appearance", "the result of the application appearance is missing");
        return false;
    }
    if (!NSApp) {
        sp_log_error("appearance", "the application is not started, so its appearance is not known");
        return false;
    }
    NSString *match = [NSApp.effectiveAppearance bestMatchFromAppearancesWithNames:@[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]];
    if (!match) {
        sp_log_error("appearance", "the application appearance matches neither the light nor the dark appearance");
        return false;
    }
    *dark = [match isEqualToString:NSAppearanceNameDarkAqua];
    return true;
}

// The observer of NSApp.effectiveAppearance. It delivers the dark flag only when the flag changes.
static const char appearanceSource[] = "appearance.application";
static char appearanceContext;
static void (^appearanceReport)(bool dark);
static bool appearanceDark;
static id appearanceObserver;

@interface SPApplicationAppearanceObserver : NSObject
@end

@implementation SPApplicationAppearanceObserver
- (void)observeValueForKeyPath:(NSString *)keyPath ofObject:(id)object change:(NSDictionary<NSKeyValueChangeKey, id> *)change context:(void *)context {
    if (context != &appearanceContext) {
        [super observeValueForKeyPath:keyPath ofObject:object change:change context:context];
        return;
    }
    sp_observe_delivered(appearanceSource);
    bool dark = false;
    if (!sp_application_appearance_is_dark(&dark) || dark == appearanceDark) return;
    appearanceDark = dark;
    appearanceReport(dark);
}
@end

bool sp_appearance_observe(void (^report)(bool dark)) {
    if (!report) {
        sp_log_error("appearance", "the appearance report is missing");
        return false;
    }
    if (appearanceObserver) {
        sp_log_error("appearance", "an appearance observer is already registered");
        return false;
    }
    bool dark = false;
    if (!sp_application_appearance_is_dark(&dark)) return false;
    SPApplicationAppearanceObserver *observer = [[SPApplicationAppearanceObserver alloc] init];
    if (!sp_observe_key_path(appearanceSource, SP_OBSERVE_RECORD, NSApp, observer, @"effectiveAppearance", NSKeyValueObservingOptionNew,
            &appearanceContext)) {
        [observer release];
        return false;
    }
    appearanceReport = Block_copy(report);
    appearanceDark = dark;
    appearanceObserver = observer;
    return true;
}
