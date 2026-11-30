// Private WebKit declarations that this library and its checks use.
// List and conditions of use: docs/operations/private-native-apis.md
#import <WebKit/WebKit.h>

@interface WKWebViewConfiguration (SPPrivateProcessDisplayName)
// WKWebViewConfigurationPrivate.h: sets the operating-system label of a plugin WebContent process.
- (void)_setProcessDisplayName:(NSString *)displayName API_AVAILABLE(macos(11.0));
// WKWebViewConfigurationPrivate.h: the page of the configuration uses the running WebContent process of relatedWebView. The
// framework header marks it deprecated from macOS 15.2 and keeps it.
- (void)_setRelatedWebView:(WKWebView *)relatedWebView;
@end

// WKUIDelegatePrivate.h (macOS): WebKit calls it on the UI delegate for a wheel event that the page did not use, at the end of the
// scroll of the page or on a page without one; WebKit passes such an event to no other view.
@protocol SPUIDelegateUnusedWheel <WKUIDelegate>
@optional
- (void)_webView:(WKWebView *)webView didNotHandleWheelEvent:(NSEvent *)event;
@end

// _WKInspector.h
@protocol SPInspector <NSObject>
- (void)connect;
- (void)show;
- (void)attach;
- (void)close;
@property (nonatomic, readonly, getter=isVisible) BOOL visible;
@property (nonatomic, readonly, getter=isConnected) BOOL connected;
@property (nonatomic, readonly) WKWebView *inspectorWebView;
@end

// _WKFeature.h
@interface _WKFeature : NSObject
@property (nonatomic, readonly, copy) NSString *key;
@end

@interface WKPreferences (SPPrivate)
// WKPreferencesPrivate.h
+ (NSArray<_WKFeature *> *)_features;
- (BOOL)_isEnabledForFeature:(_WKFeature *)feature;
- (void)_setEnabled:(BOOL)value forFeature:(_WKFeature *)feature;
@end

#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
@interface _WKProcessInfo : NSObject
@property(nonatomic, readonly) pid_t pid;
@end

@interface WKProcessPool (SPPrivate)
// WKProcessPoolPrivate.h: makes the WebContent processes of the pool collect JavaScript objects (for tests).
- (void)_garbageCollectJavaScriptObjectsForTesting;
// WKProcessPoolPrivate.h: the WebContent processes of the pool, with and without the prewarmed process, and those that
// hold a page.
- (size_t)_webProcessCount;
- (size_t)_webProcessCountIgnoringPrewarmed;
- (size_t)_webPageContentProcessCount;
// WKProcessPoolPrivate.h: the number of WebContent processes that the pool keeps without a page; 0 when it keeps none.
- (NSUInteger)_processCacheCapacity;
// WKProcessPoolPrivate.h: the GPU process of the application, which is nil while it does not exist.
+ (_WKProcessInfo *)_gpuProcessInfo;
@end
#pragma clang diagnostic pop

// WKNavigationDelegatePrivate.h: policy that makes a navigation proceed in a new WebContent process.
static const WKNavigationActionPolicy SPNavigationActionPolicyAllowInNewProcess = (WKNavigationActionPolicy)(WKNavigationActionPolicyAllow + 3);

// WKNavigationDelegatePrivate.h: the reason of a WebContent process end (_WKProcessTerminationReason). The values 0 to 3 are
// declared in the WebKit headers of the framework; the value 4 is available from macOS 15.2.
typedef NS_ENUM(NSInteger, SPProcessTerminationReason) {
    SPProcessTerminationReasonExceededMemoryLimit = 0,
    SPProcessTerminationReasonExceededCPULimit = 1,
    SPProcessTerminationReasonRequestedByClient = 2,
    SPProcessTerminationReasonCrash = 3,
    SPProcessTerminationReasonExceededSharedProcessCrashLimit = 4,
};

// WKNavigationDelegatePrivate.h: WebKit calls this method instead of webViewWebContentProcessDidTerminate: when the delegate
// responds to it.
@protocol SPNavigationDelegatePrivate <WKNavigationDelegate>
@optional
- (void)_webView:(WKWebView *)webView webContentProcessDidTerminateWithReason:(SPProcessTerminationReason)reason;
// WKNavigationDelegatePrivate.h: WebKit calls these when the WebContent process of the view stops or resumes answering its
// responsiveness check (ResponsivenessTimer, after 3 seconds without a reply to an event or a navigation message).
- (void)_webViewWebProcessDidBecomeUnresponsive:(WKWebView *)webView;
- (void)_webViewWebProcessDidBecomeResponsive:(WKWebView *)webView;
@end

// WKWebViewPrivate.h: the throttle states of a WebContent process (_WKWebProcessState). WebKit declares 0 not running, 1
// foreground, 2 background and 3 suspended; the native library reads only the suspended state.
typedef NS_ENUM(NSInteger, SPWebProcessState) {
    SPWebProcessStateSuspended = 3,
};

@interface WKWebView (SPPrivate)
@property(nonatomic, readonly) pid_t _webProcessIdentifier;
// WKWebViewPrivate.h: the WebContent process of the navigation that has not committed yet, and the network process of the
// view; each is 0 while it does not exist.
@property(nonatomic, readonly) pid_t _provisionalWebProcessIdentifier;
@property(nonatomic, readonly) pid_t _networkProcessIdentifier;
// WKWebViewPrivate.h: the GPU process of the view; 0 while it does not exist.
@property(nonatomic, readonly) pid_t _gpuProcessIdentifier;
// WKWebViewPrivate.h: terminates the current WebContent process so that a reload starts a new process.
- (void)_killWebContentProcessAndResetState;
// WKWebViewPrivate.h
- (void)_setOverrideDeviceScaleFactor:(double)scale;
- (void)_doAfterNextPresentationUpdate:(void (^)(void))completion;
// WKWebViewPrivate.h: whether the WebContent process of the view answers its responsiveness check. WebKit sends the key-value change
// of this key when the process stops and resumes answering.
@property (nonatomic, readonly) BOOL _webProcessIsResponsive;
// WKWebViewPrivate.h: the throttle state of the WebContent process of the view. WebKit sends the key-value change of this key when
// the state changes, once an observer of the key is added. A suspended process handles no message until it is resumed.
@property (nonatomic, readonly) SPWebProcessState _webProcessState;
// WKWebViewPrivate.h: releases the previous document and its process that were kept paused for back and forward navigation.
- (void)_clearBackForwardCache;
// WKWebViewPrivate.h: whether a media element of the page plays audio that it can produce (playing, not muted, volume above
// zero), the IsPlayingAudio media state of the page.
@property (nonatomic, readonly, getter=_isPlayingAudio) BOOL _playingAudio;
// WKWebViewPrivate.h (mac)
- (void)_setIgnoresMouseMoveEvents:(BOOL)ignore;
@property (nonatomic, setter=_setWindowOcclusionDetectionEnabled:) BOOL _windowOcclusionDetectionEnabled;
- (void)_setShouldSuppressFirstResponderChanges:(BOOL)suppress;
// WKWebViewPrivate.h: for inspector checks only
@property (nonatomic, readonly) id<SPInspector> _inspector;
// WKWebViewPrivateForTesting.h
- (void)_doAfterActivityStateUpdate:(void (^)(void))completion;
- (void)_doAfterProcessingAllPendingMouseEvents:(void (^)(void))completion;
@end

// _WKWebsiteDataStoreConfiguration.h
// The cache model of the C API of WebKit (Source/WebKit/UIProcess/API/C/WKContext.h). WKContextSetCacheModel stores the model
// in LegacyGlobalSettings, which applies it to every process pool; it does not read its context argument.
typedef const struct OpaqueWKContext *WKContextRef;
typedef uint32_t WKCacheModel;
enum { kWKCacheModelDocumentBrowser = 1, kWKCacheModelPrimaryWebBrowser = 2 };
extern void WKContextSetCacheModel(WKContextRef context, WKCacheModel cacheModel);
extern WKCacheModel WKContextGetCacheModel(WKContextRef context);

@interface _WKWebsiteDataStoreConfiguration : NSObject
- (instancetype)initWithDirectory:(NSURL *)directory;
@end

// WKWebsiteDataStorePrivate.h
@interface WKWebsiteDataStore (SPPrivate)
- (instancetype)_initWithConfiguration:(_WKWebsiteDataStoreConfiguration *)configuration;
- (void)_setCompletionHandlerForRemovalFromNetworkProcess:(void (^)(NSError *error))completionHandler;
- (pid_t)_networkProcessIdentifier;
- (BOOL)_networkProcessExists;
- (void)_terminateNetworkProcess;
@end
