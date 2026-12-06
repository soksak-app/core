#import <Cocoa/Cocoa.h>
#include <pthread.h>
#include <stdlib.h>
#include <string.h>

#import "framework_panel.h"

static bool refuse(char **failure, const char *reason) {
    *failure = strdup(reason);
    return false;
}

// Whether a panel may run: a call off the main thread or without a window or a path address sets *failure to its reason and may
// not, and a missing failure address is a defect of the caller, which ends the process.
static bool admitted(void *window, char **path, char **failure) {
    if (!failure) abort();
    if (!pthread_main_np()) return refuse(failure, "the panel runs on the main thread");
    if (!window) return refuse(failure, "the window of the panel is missing");
    if (!path) return refuse(failure, "the path address is missing");
    return true;
}

// Runs the panel modal, as the sheet of the window when the window is visible, and writes the path of the chosen URL.
static bool runPanel(NSSavePanel *panel, NSWindow *window, NSURL *(^chosen)(void), char **path, char **failure) {
    // A panel that its window cannot take runs by itself, which the modal answer of runModal holds.
    if (window.isVisible) [window beginSheet:panel completionHandler:nil];
    if ([panel runModal] != NSModalResponseOK) {
        *path = NULL;
        *failure = NULL;
        return true;
    }
    NSURL *url = chosen();
    if (!url) {
        *path = NULL;
        *failure = NULL;
        return true;
    }
    const char *text = url.fileURL ? url.path.fileSystemRepresentation : NULL;
    if (!text) return refuse(failure, "the chosen location has no file path");
    *path = strdup(text);
    *failure = NULL;
    return true;
}

bool sp_framework_choose_folder(void *window, const char *title, char **path, char **failure) {
    if (!admitted(window, path, failure)) return false;
    if (!title) return refuse(failure, "the panel title is missing");
    NSString *text = [NSString stringWithUTF8String:title];
    if (!text) return refuse(failure, "the panel title is no UTF-8 text");
    NSOpenPanel *panel = NSOpenPanel.openPanel;
    panel.title = text;
    panel.canChooseDirectories = YES;
    panel.canChooseFiles = NO;
    panel.canCreateDirectories = YES;
    return runPanel(panel, (NSWindow *)window, ^NSURL * { return panel.URLs.firstObject; }, path, failure);
}

bool sp_framework_save_file(void *window, const char *name, const char *directory, char **path, char **failure) {
    if (!admitted(window, path, failure)) return false;
    if (!name) return refuse(failure, "the proposed file name is missing");
    NSString *text = [NSString stringWithUTF8String:name];
    if (!text) return refuse(failure, "the proposed file name is no UTF-8 text");
    NSSavePanel *panel = NSSavePanel.savePanel;
    panel.nameFieldStringValue = text;
    if (directory) {
        NSString *folder = [NSFileManager.defaultManager stringWithFileSystemRepresentation:directory length:strlen(directory)];
        if (!folder.length) return refuse(failure, "the directory is no file system path");
        panel.directoryURL = [NSURL fileURLWithPath:folder isDirectory:YES];
    }
    return runPanel(panel, (NSWindow *)window, ^NSURL * { return panel.URL; }, path, failure);
}
