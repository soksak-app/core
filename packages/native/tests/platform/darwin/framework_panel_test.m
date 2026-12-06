// Checks the refusals of the panels of the gpuikit framework adapter (framework_panel.h). A panel that runs waits for a person,
// so the check runs only the calls that are refused before a panel exists. The check does not activate the application.
#import <Cocoa/Cocoa.h>
#import "framework_panel.h"

static int failures;
static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

// Whether a call failed with the reason and left the path, and frees the reason.
static bool refusedWith(bool done, char *failure, char *path, const char *reason) {
    bool refused = !done && failure && strcmp(failure, reason) == 0 && path == (char *)1;
    free(failure);
    return refused;
}

int main(void) { @autoreleasepool {
    [NSApplication sharedApplication];
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 200, 100) styleMask:NSWindowStyleMaskTitled
        backing:NSBackingStoreBuffered defer:YES];
    window.releasedWhenClosed = NO;
    char *failure = NULL;
    char *path = (char *)1;
    check(refusedWith(sp_framework_choose_folder(NULL, "Choose", &path, &failure), failure, path,
        "the window of the panel is missing"), @"a folder panel without a window is refused");
    check(refusedWith(sp_framework_choose_folder(window, NULL, &path, &failure), failure, path, "the panel title is missing"),
        @"a folder panel without a title is refused");
    check(refusedWith(sp_framework_choose_folder(window, "Choose", NULL, &failure), failure, (char *)1,
        "the path address is missing"), @"a folder panel without a path address is refused");
    check(refusedWith(sp_framework_save_file(window, NULL, NULL, &path, &failure), failure, path,
        "the proposed file name is missing"), @"a save panel without a file name is refused");
    check(refusedWith(sp_framework_save_file(window, "a.txt", "", &path, &failure), failure, path,
        "the directory is no file system path"), @"a save panel with an empty directory is refused");
    __block bool done = true;
    __block char *offFailure = NULL;
    __block char *offPath = (char *)1;
    dispatch_sync(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
        done = sp_framework_save_file(window, "a.txt", NULL, &offPath, &offFailure);
    });
    check(refusedWith(done, offFailure, offPath, "the panel runs on the main thread"), @"a panel off the main thread is refused");
    [window release];
    return failures == 0 ? 0 : 1;
} }
