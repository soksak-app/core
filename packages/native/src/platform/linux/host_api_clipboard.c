#include "host_api_clipboard.h"

#include "clipboard.h"
#include "main_thread_linux.h"

// The native calls run on the main thread (main_thread_linux.h).
typedef struct {
    void *clipboard;
    const char *text;
    void *handle;
    char *result;
} clipboardCall;

static void openClipboard(void *context) {
    clipboardCall *call = context;
    call->handle = sp_clipboard_open(call->text);
}

static void closeClipboard(void *context) { sp_clipboard_close(((clipboardCall *)context)->clipboard); }

static void readText(void *context) {
    clipboardCall *call = context;
    call->result = sp_clipboard_read_text(call->clipboard);
}

static void writeText(void *context) {
    clipboardCall *call = context;
    call->result = sp_clipboard_write_text(call->clipboard, call->text);
}

static void readPng(void *context) {
    clipboardCall *call = context;
    call->result = sp_clipboard_read_png(call->clipboard);
}

static void readFileUrls(void *context) {
    clipboardCall *call = context;
    call->result = sp_clipboard_read_file_urls(call->clipboard);
}

void *main_sp_clipboard_open(const char *name) {
    clipboardCall call = {.text = name};
    hostRunOnMain(openClipboard, &call);
    return call.handle;
}

void main_sp_clipboard_close(void *clipboard) {
    clipboardCall call = {.clipboard = clipboard};
    hostRunOnMain(closeClipboard, &call);
}

char *main_sp_clipboard_read_text(void *clipboard) {
    clipboardCall call = {.clipboard = clipboard};
    hostRunOnMain(readText, &call);
    return call.result;
}

char *main_sp_clipboard_write_text(void *clipboard, const char *text) {
    clipboardCall call = {.clipboard = clipboard, .text = text};
    hostRunOnMain(writeText, &call);
    return call.result;
}

char *main_sp_clipboard_read_png(void *clipboard) {
    clipboardCall call = {.clipboard = clipboard};
    hostRunOnMain(readPng, &call);
    return call.result;
}

char *main_sp_clipboard_read_file_urls(void *clipboard) {
    clipboardCall call = {.clipboard = clipboard};
    hostRunOnMain(readFileUrls, &call);
    return call.result;
}
