// Checks the held close of a view (docs/spec/native-surfaces.md#view-surfaces): a view that closes while another view of its
// WebContent process loads keeps its page until that load ends, because WebKit gives the loading page the loads of the closing page
// and the stop of the closing page would fail them (tests/view_shared_load_test.m); a view that closes while no view of its process
// loads closes at once.
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#import "support/temporary_folder.h"
#import "support/view_import_map.h"
#import "support/event_wait.h"
#import "support/records.h"
#include "event_ring.h"
#import "document_view.h"
#import "webview_geometry.h"
#import "window_facts.h"

static int failures = 0;

static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

enum { kViews = 3 };
static NSDictionary *states[kViews];

// Keeps the last state of the view whose index is the context.
static void changed(void *context, const char *text) {
    intptr_t index = (intptr_t)context;
    [states[index] release];
    states[index] = [[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:text length:strlen(text)] options:0 error:nil] retain];
}

// The count of the channel messages of the views.
static int viewMessages = 0;

static void viewMessage(void *context, const char *json) {
    (void)context;
    (void)json;
    viewMessages++;
}

static void writeFile(NSString *root, NSString *path, NSString *text) {
    NSString *file = [root stringByAppendingPathComponent:path];
    [[NSFileManager defaultManager] createDirectoryAtPath:file.stringByDeletingLastPathComponent
        withIntermediateDirectories:YES attributes:nil error:nil];
    [text writeToFile:file atomically:YES encoding:NSUTF8StringEncoding error:nil];
}

// The page of a view whose code sends a channel message as it runs, as the code of a view page does through the view bridge.
static NSString *const page = @"<!doctype html><meta charset=utf-8><title>view</title><body>view"
    "<script>window.webkit.messageHandlers['sok-view'].postMessage({ call: 0 });</script></body>";
// The page of a view whose code has sent no channel message yet.
static NSString *const quiet = @"<!doctype html><meta charset=utf-8><title>quiet</title><body>quiet</body>";

// Creates a sharing view of the plugin probe with index as its state slot and starts the load of the page at path.
static void *startView(void *surface, NSString *store, NSString *folder, intptr_t index, const char *path) {
    void *view = sp_document_create(surface, store.fileSystemRepresentation, folder.fileSystemRepresentation, "probe",
        "soksak://plugin/probe", "window.sokView = 1;", true, changed, (void *)index);
    check(view != NULL, [NSString stringWithFormat:@"view %ld is created: %s", (long)index, sp_document_last_error()]);
    if (!view) return NULL;
    sp_document_place(view, 0, 0, 0, 0, true);
    sp_document_set_view_message(view, viewMessage, NULL);
    check(sp_document_load(view, path), [NSString stringWithFormat:@"view %ld loads its page", (long)index]);
    return view;
}

static void waitLoaded(intptr_t index, NSString *url) {
    eventWait([NSString stringWithFormat:@"view %ld ends its load", (long)index], ^BOOL {
        return [states[index][@"url"] isEqual:url] && ![states[index][@"loading"] boolValue];
    });
}

int main(void) { @autoreleasepool {
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
    [NSApp finishLaunching];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];

    NSString *temporary = temporaryFolder(@"soksak-document-view-held-close-");
    sp_view_import_map_set(viewImportMapFixture().UTF8String);
    NSString *folder = [temporary stringByAppendingPathComponent:@"probe"];
    writeFile(folder, @"page.html", page);
    writeFile(folder, @"quiet.html", quiet);
    NSString *store = [temporary stringByAppendingPathComponent:@"store"];

    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(100, 100, 500, 400)
        styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
    [window setReleasedWhenClosed:NO];
    window.contentView = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 500, 400)] autorelease];
    WKWebView *main = [[[WKWebView alloc] initWithFrame:window.contentView.bounds] autorelease];
    [window.contentView addSubview:main];
    [window orderBack:nil];
    void *surface = sp_surface_create(sp_window_set_main_webview(main.window, main));
    webviewSetFrame(surface, 0, 0, 500, 400);
    webviewSetSurfaceHidden(surface, false);

    // The end of each load is a debug event, which the default policy refuses (docs/spec/logging.md#policy).
    const int8_t everything[SP_CLASS_COUNT] = {SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE};
    check(sp_event_set_policy(everything), @"the policy stores every level of every class");
    @autoreleasepool {
        __block void *first = NULL;
        NSArray<NSDictionary *> *events = capturedEvents(^{
            first = startView(surface, store, folder, 0, "soksak://probe/page.html");
            waitLoaded(0, @"soksak://probe/page.html");
        });
        NSPredicate *ended = [NSPredicate predicateWithFormat:@"name == 'native.document.load_ended'"];
        NSArray<NSDictionary *> *ends = [events filteredArrayUsingPredicate:ended];
        check(ends.count == 1 && [ends[0][@"fields"] isEqual:@{@"plugin": @"probe", @"view": @YES}],
            [NSString stringWithFormat:@"the end of the load of the view is one event with its plugin, got %@", ends]);
        // The second view starts its load in this turn, so it loads when the first view closes.
        void *second = startView(surface, store, folder, 1, "soksak://probe/page.html");
        check([states[1][@"loading"] boolValue] || states[1] == nil, @"the second view loads when the first view closes");
        sp_document_close(first);
        check(sp_document_held_closes_for_test() == 1,
            [NSString stringWithFormat:@"the view that closes while a view of its process loads keeps its page: %d held",
                sp_document_held_closes_for_test()]);
        waitLoaded(1, @"soksak://probe/page.html");
        check(sp_document_held_closes_for_test() == 0,
            [NSString stringWithFormat:@"the held close ends when the load of the other view ends: %d held", sp_document_held_closes_for_test()]);
        // The page of a view whose load ended but whose page code has sent no channel message yet may still wait for module loads
        // that it shares with the closing view: WebKit ends the load of such a page while its module graph waits for a load that
        // another page of the process runs. So the close waits for the first message of that page.
        void *third = startView(surface, store, folder, 2, "soksak://probe/quiet.html");
        waitLoaded(2, @"soksak://probe/quiet.html");
        int before = viewMessages;
        sp_document_close(second);
        check(sp_document_held_closes_for_test() == 1,
            [NSString stringWithFormat:@"the view that closes while the page of a view of its process has sent no message keeps its page: %d held",
                sp_document_held_closes_for_test()]);
        [(WKWebView *)third evaluateJavaScript:@"window.webkit.messageHandlers['sok-view'].postMessage({ event: 'view.ready' })"
            completionHandler:nil];
        eventWait(@"the view.ready message of view 2", ^BOOL { return viewMessages >= before + 1; });
        check(sp_document_held_closes_for_test() == 1,
            [NSString stringWithFormat:@"the start message view.ready, which the start script sends before the page code runs, keeps the close held: %d held",
                sp_document_held_closes_for_test()]);
        [(WKWebView *)third evaluateJavaScript:@"window.webkit.messageHandlers['sok-view'].postMessage({ call: 1 })" completionHandler:nil];
        eventWait(@"the first page message of view 2", ^BOOL { return viewMessages >= before + 2; });
        check(sp_document_held_closes_for_test() == 0,
            [NSString stringWithFormat:@"the held close ends at the first message of the page code: %d held", sp_document_held_closes_for_test()]);
        // No view of the process loads, so the close ends at once.
        sp_document_close(third);
        check(sp_document_held_closes_for_test() == 0, @"a view that closes while no view of its process loads closes at once");
    }
    sp_surface_close(surface);
    [window close];
    if (failures) fprintf(stderr, "%d failures\n", failures);
    return failures ? 1 : 0;
}}
