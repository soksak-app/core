#pragma once

#include <stdbool.h>
#include <webkit2/webkit2.h>

// The input registration of a WebKitGTK web view (docs/spec/exposure.md#named-pointers). A script in the separate script world
// SP_WEBVIEW_INPUT_WORLD, which the page cannot see, reports the receipt of each trusted pointerdown and pointerup of the
// documents of the web view in every frame, so a press or a release that the library gives the web view completes when its
// document received it.

// The script world of the receipts.
#define SP_WEBVIEW_INPUT_WORLD "soksak-input"

// Main thread only. Registers view and returns NULL, or returns the reason why it cannot, which the caller frees with free: the
// reason comes from g_strdup, whose memory comes from malloc since GLib 2.46.
// The registration adds the receipt script and its message handler to the user content manager of view; a user content
// manager that serves another registered web view is refused, because a script message of WebKitGTK names no web view. The
// document that view shows at registration gets the script too, and each later document gets it from the user content manager.
// The registration ends when webviewInputUnregister is called or the web view is destroyed.
char *webviewInputRegister(WebKitWebView *view);
void webviewInputUnregister(WebKitWebView *view);
bool webviewInputRegistered(WebKitWebView *view);

// Main thread only. Keeps the page of view from giving view the keyboard of its window, and returns true, or returns false and sets
// *error to the reason, which the caller frees with free, for a handle that is no web view. WebKitGTK gives a web view the keyboard
// through gtk_widget_grab_focus of the web view: for a person's press of the web view, and for its page through its UI client
// (WebKitUIClient::focus and takeFocus), as when the opener of the page calls focus() of its window. The refusal stops the emission
// of grab-focus of the web view before its class handler runs, unless GTK dispatches an input event of a person or of the injection
// of the library (gtk_get_current_event) or the library itself gives the keyboard (sp_widget_take_focus), and records
// native.webview.page_focus_refused. A second call changes nothing.
bool sp_webview_ignore_page_focus(void *view, char **error);

// webviewInputRegister, webviewInputUnregister and sp_webview_ignore_page_focus for the language host libraries, which run them on
// the thread of the default main context (main_thread_linux.h): view is the address of the WebKitWebView.
char *main_webviewInputRegister(void *view);
void main_webviewInputUnregister(void *view);
bool main_sp_webview_ignore_page_focus(void *view, char **error);

// Main thread only. Gives the keyboard of the window of widget to widget (gtk_widget_grab_focus), also when widget is a web view
// whose page focus is ignored. Every move of the keyboard that the library makes goes through it.
void sp_widget_take_focus(GtkWidget *widget);

// Main thread only. Ends the registration and the waits of view as its destroy does, with the end "the web view was closed". The close
// of a document view calls it in the turn of the close, also when the page of the view stays until the loads of the views of its
// process end (document_view.h).
void webviewInputClosed(WebKitWebView *view);

// The ends of a web view: its destruction, which the close of its window causes, its close as a document (webviewInputClosed), the
// end of its web process (WebKitWebView::web-process-terminated) and the end of its input registration, which a view without one
// does not have.
typedef void (*sp_webview_input_ended)(void *context, const char *end);
typedef struct sp_webview_input_end sp_webview_input_end;

// Main thread only. Calls ended once, with the text of the end, at the first end of view, and returns the token that
// webviewInputForgetEnd stops. A token that fired is freed after ended returns; a token is stopped only before it fired.
sp_webview_input_end *webviewInputObserveEnd(WebKitWebView *view, sp_webview_input_ended ended, void *context);
void webviewInputForgetEnd(sp_webview_input_end *token);

// The way a send of webviewInputSendThen ended: the event was not sent, it reached the web view, or it reached another widget.
typedef enum {
    SP_INPUT_SEND_REFUSED = 0,
    SP_INPUT_SEND_DELIVERED = 1,
    SP_INPUT_SEND_ELSEWHERE = 2,
} sp_input_send;

typedef sp_input_send (*sp_webview_input_send)(void *context);
// received is true at the receipt. end names the event that ended the wait without the receipt, and is NULL otherwise.
typedef void (*sp_webview_input_received)(void *context, bool received, const char *end);

// Main thread only. Registers the wait for the next trusted DOM event of type ("pointerdown" or "pointerup") of the documents of
// view, calls send, and calls done once: at the receipt with received true, and without it at the first end of view. A web view
// that ended answers done(false) with its end in the call, without the send. A refused send and a send that reached another widget
// answer done(false) in the turn of the send. A web view that is not registered has
// no receipt and answers done(true) after a delivered send. The wait has no limit (docs/spec/exposure.md#methods). WebKitGTK
// states no end of its handling of a mouse event, so a press that reaches no document, such as a press on a scrollbar of the
// web view, waits until one of the ends of view.
void webviewInputSendThen(WebKitWebView *view, const char *type, sp_webview_input_send send, sp_webview_input_received done,
    void *context);
