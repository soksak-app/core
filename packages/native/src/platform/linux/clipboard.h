#pragma once

#include <stddef.h>

// The clipboards of the X server through GtkClipboard. A clipboard is an X selection: NULL names CLIPBOARD, the clipboard of the
// person, and a name names the selection of the atom of that name. Every function is called on the thread of the default GLib main
// context, and a read runs that context until the owner of the selection answers.
void *sp_clipboard_open(const char *name);
void sp_clipboard_close(void *clipboard);

// Each result is a UTF-8 JSON string that the caller must free(). The status of a result is one of "ok", "absent" and "error": a
// read is absent when the selection has no owner or its owner offers no target of the type.
// text result: {status, type:"text", text} or {status, error}.
char *sp_clipboard_read_text(void *clipboard);
char *sp_clipboard_write_text(void *clipboard, const char *text);

// PNG result: {status, type:"png", base64} or {status, error}. The PNG is the target image/png and must not exceed
// SP_CLIPBOARD_MAX_BYTES.
char *sp_clipboard_read_png(void *clipboard);

// file URL result: {status, type:"fileURLs", urls:[string, ...]} or {status, error}. The URLs are the target text/uri-list, and
// each must be a file URL.
char *sp_clipboard_read_file_urls(void *clipboard);

#define SP_CLIPBOARD_MAX_BYTES (16u * 1024u * 1024u)
