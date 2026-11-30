// Checks the held close of a view (docs/spec/native-surfaces.md#view-surfaces): a view that closes while another view of its
// WebContent process loads keeps its page until that load ends, because WebKit gives the loading page the loads of the closing page
// and the stop of the closing page would fail them (tests/view_shared_load_test.m); a view that closes while no view of its process
// loads closes at once.
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#import "support/temporary_folder.h"
#import "support/view_import_map.h"
#import "support/event_wait.h"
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

static void writeFile(NSString *root, NSString *path, NSString *text) {
    NSString *file = [root stringByAppendingPathComponent:path];
    [[NSFileManager defaultManager] createDirectoryAtPath:file.stringByDeletingLastPathComponent
        withIntermediateDirectories:YES attributes:nil error:nil];
    [text writeToFile:file atomically:YES encoding:NSUTF8StringEncoding error:nil];
}

static NSString *const page = @"<!doctype html><meta charset=utf-8><title>view</title><body>view</body>";

// Creates a sharing view of the plugin probe with index as its state slot and starts the load of its page.
static void *startView(void *surface, NSString *store, NSString *folder, intptr_t index) {
    void *view = sp_document_create(surface, store.fileSystemRepresentation, folder.fileSystemRepresentation, "probe",
        "soksak://plugin/probe", "window.sokView = 1;", true, changed, (void *)index);
    check(view != NULL, [NSString stringWithFormat:@"view %ld is created: %s", (long)index, sp_document_last_error()]);
    if (!view) return NULL;
    sp_document_place(view, 0, 0, 0, 0, true);
    check(sp_document_load(view, "soksak://probe/page.html"), [NSString stringWithFormat:@"view %ld loads its page", (long)index]);
    return view;
}

static void waitLoaded(intptr_t index) {
    eventWait([NSString stringWithFormat:@"view %ld ends its load", (long)index], ^BOOL {
        return [states[index][@"url"] isEqual:@"soksak://probe/page.html"] && ![states[index][@"loading"] boolValue];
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

    @autoreleasepool {
        void *first = startView(surface, store, folder, 0);
        waitLoaded(0);
        // The second view starts its load in this turn, so it loads when the first view closes.
        void *second = startView(surface, store, folder, 1);
        check([states[1][@"loading"] boolValue] || states[1] == nil, @"the second view loads when the first view closes");
        sp_document_close(first);
        check(sp_document_held_closes_for_test() == 1,
            [NSString stringWithFormat:@"the view that closes while a view of its process loads keeps its page: %d held",
                sp_document_held_closes_for_test()]);
        waitLoaded(1);
        check(sp_document_held_closes_for_test() == 0,
            [NSString stringWithFormat:@"the held close ends when the load of the other view ends: %d held", sp_document_held_closes_for_test()]);
        // No view of the process loads, so the close ends at once.
        sp_document_close(second);
        check(sp_document_held_closes_for_test() == 0, @"a view that closes while no view of its process loads closes at once");
    }
    sp_surface_close(surface);
    [window close];
    if (failures) fprintf(stderr, "%d failures\n", failures);
    return failures ? 1 : 0;
}}
